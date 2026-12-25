//! Window output: a swapchain the finished frame is copied to.
//!
//! The renderer itself stays headless: [`Renderer::render`] leaves the frame
//! in its colour image, and [`Presenter::present`] blits that image to the
//! window's swapchain (scaled when the window is another size) and queues it.
//! Nothing here waits for the display: the present mode is mailbox or
//! immediate unless vsync is asked for, and a swapchain image that is not
//! free at once skips the frame.
//!
//! Windows only for now (a Win32 surface from the window's raw handles).

use anyhow::{Context, Result, bail};
use ash::vk;

use crate::overlay::Overlay;
use crate::{Renderer, image_barrier};

pub struct Presenter {
    surfaces: ash::khr::surface::Instance,
    swapchains: ash::khr::swapchain::Device,
    surface: vk::SurfaceKHR,
    swapchain: vk::SwapchainKHR,
    images: Vec<vk::Image>,
    /// One view per swapchain image, for the overlay pass.
    views: Vec<vk::ImageView>,
    format: vk::SurfaceFormatKHR,
    mode: vk::PresentModeKHR,
    extent: vk::Extent2D,
    cb: vk::CommandBuffer,
    fence: vk::Fence,
    acquired: vk::Semaphore,
    /// Signalled when an image is ready to present: one per swapchain image, because presenting
    /// holds the semaphore until that image is acquired again.
    drawn: Vec<vk::Semaphore>,
    /// The command buffer has been submitted and its fence not waited for yet.
    in_flight: bool,
    /// Frames queued for the window, and frames skipped (no free image, or a stale swapchain).
    pub presented: u64,
    pub skipped: u64,
}

impl Presenter {
    /// A swapchain on the window with the given Win32 handles. `vsync` waits
    /// for the display (FIFO); without it the newest frame replaces the one
    /// in the queue.
    #[cfg(windows)]
    pub fn new(r: &Renderer, hwnd: isize, hinstance: isize, width: u32, height: u32, vsync: bool) -> Result<Self> {
        let ctx = &r.ctx;
        if !ctx.can_present {
            bail!("{}: no surface or swapchain extension", ctx.name);
        }
        let win32 = ash::khr::win32_surface::Instance::new(&ctx._entry, &ctx.instance);
        let surface = unsafe { win32.create_win32_surface(&vk::Win32SurfaceCreateInfoKHR::default().hinstance(hinstance).hwnd(hwnd), None) }.context("creating the window surface")?;
        Self::from_surface(r, surface, width, height, vsync)
    }

    /// A swapchain on an Android `ANativeWindow*` using `VK_KHR_android_surface`.
    #[cfg(target_os = "android")]
    pub fn from_android_window(r: &Renderer, window: *mut core::ffi::c_void, width: u32, height: u32, vsync: bool) -> Result<Self> {
        let ctx = &r.ctx;
        if !ctx.can_present {
            bail!("{}: no surface or swapchain extension", ctx.name);
        }
        let android = ash::khr::android_surface::Instance::new(&ctx._entry, &ctx.instance);
        let surface = unsafe {
            android.create_android_surface(
                &vk::AndroidSurfaceCreateInfoKHR::default().window(window),
                None,
            )
        }
        .context("creating the Android window surface")?;
        Self::from_surface(r, surface, width, height, vsync)
    }

    fn from_surface(r: &Renderer, surface: vk::SurfaceKHR, width: u32, height: u32, vsync: bool) -> Result<Self> {
        let ctx = &r.ctx;
        let surfaces = ash::khr::surface::Instance::new(&ctx._entry, &ctx.instance);
        if !unsafe { surfaces.get_physical_device_surface_support(ctx.pdev, ctx.family, surface)? } {
            unsafe { surfaces.destroy_surface(surface, None) };
            bail!("{}: the render queue cannot present to this window", ctx.name);
        }
        let formats = unsafe { surfaces.get_physical_device_surface_formats(ctx.pdev, surface)? };
        // The frame is sRGB-encoded: an sRGB swapchain format keeps the blit a plain copy.
        let format = formats
            .iter()
            .find(|f| matches!(f.format, vk::Format::B8G8R8A8_SRGB | vk::Format::R8G8B8A8_SRGB) && f.color_space == vk::ColorSpaceKHR::SRGB_NONLINEAR)
            .or(formats.first())
            .copied()
            .context("the window surface has no format")?;
        let modes = unsafe { surfaces.get_physical_device_surface_present_modes(ctx.pdev, surface)? };
        let mode = if vsync {
            vk::PresentModeKHR::FIFO
        } else {
            [vk::PresentModeKHR::MAILBOX, vk::PresentModeKHR::IMMEDIATE].into_iter().find(|m| modes.contains(m)).unwrap_or(vk::PresentModeKHR::FIFO)
        };
        let d = &ctx.device;
        let (cb, fence, acquired) = unsafe {
            (
                d.allocate_command_buffers(&vk::CommandBufferAllocateInfo::default().command_pool(ctx.pool).command_buffer_count(1))?[0],
                d.create_fence(&vk::FenceCreateInfo::default(), None)?,
                d.create_semaphore(&vk::SemaphoreCreateInfo::default(), None)?,
            )
        };
        let mut p = Presenter {
            surfaces,
            swapchains: ash::khr::swapchain::Device::new(&ctx.instance, d),
            surface,
            swapchain: vk::SwapchainKHR::null(),
            images: Vec::new(),
            views: Vec::new(),
            format,
            mode,
            extent: vk::Extent2D::default(),
            cb,
            fence,
            acquired,
            drawn: Vec::new(),
            in_flight: false,
            presented: 0,
            skipped: 0,
        };
        p.resize(r, width, height)?;
        Ok(p)
    }

    pub fn mode_name(&self) -> &'static str {
        match self.mode {
            vk::PresentModeKHR::MAILBOX => "mailbox",
            vk::PresentModeKHR::IMMEDIATE => "immediate",
            _ => "fifo (vsync)",
        }
    }

    fn settle(&mut self, r: &Renderer) -> Result<()> {
        if self.in_flight {
            unsafe { r.ctx.device.wait_for_fences(&[self.fence], true, u64::MAX)? };
            self.in_flight = false;
        }
        Ok(())
    }

    /// Makes the swapchain anew for a window of this size. Call it when the
    /// window changes size and when [`Presenter::present`] returns false.
    /// A window with no area (minimized) leaves no swapchain; presenting then skips.
    pub fn resize(&mut self, r: &Renderer, width: u32, height: u32) -> Result<()> {
        wts_trace::zone!("swapchain");
        self.settle(r)?;
        let ctx = &r.ctx;
        let caps = unsafe { self.surfaces.get_physical_device_surface_capabilities(ctx.pdev, self.surface)? };
        let extent = if caps.current_extent.width != u32::MAX {
            caps.current_extent
        } else {
            vk::Extent2D { width: width.clamp(caps.min_image_extent.width, caps.max_image_extent.width), height: height.clamp(caps.min_image_extent.height, caps.max_image_extent.height) }
        };
        let old = self.swapchain;
        for view in self.views.drain(..) {
            unsafe { ctx.device.destroy_image_view(view, None) };
        }
        if extent.width == 0 || extent.height == 0 {
            if old != vk::SwapchainKHR::null() {
                unsafe { self.swapchains.destroy_swapchain(old, None) };
            }
            self.swapchain = vk::SwapchainKHR::null();
            self.images.clear();
            return Ok(());
        }
        let count = (caps.min_image_count + 1).min(if caps.max_image_count == 0 { u32::MAX } else { caps.max_image_count });
        let composite_alpha = [
            vk::CompositeAlphaFlagsKHR::OPAQUE,
            vk::CompositeAlphaFlagsKHR::INHERIT,
            vk::CompositeAlphaFlagsKHR::PRE_MULTIPLIED,
            vk::CompositeAlphaFlagsKHR::POST_MULTIPLIED,
        ]
        .into_iter()
        .find(|&f| caps.supported_composite_alpha.contains(f))
        .unwrap_or(vk::CompositeAlphaFlagsKHR::OPAQUE);
        let pre_transform = if caps
            .supported_transforms
            .contains(vk::SurfaceTransformFlagsKHR::IDENTITY)
        {
            vk::SurfaceTransformFlagsKHR::IDENTITY
        } else {
            caps.current_transform
        };
        let info = vk::SwapchainCreateInfoKHR::default()
            .surface(self.surface)
            .min_image_count(count)
            .image_format(self.format.format)
            .image_color_space(self.format.color_space)
            .image_extent(extent)
            .image_array_layers(1)
            .image_usage(vk::ImageUsageFlags::TRANSFER_DST | vk::ImageUsageFlags::COLOR_ATTACHMENT)
            .image_sharing_mode(vk::SharingMode::EXCLUSIVE)
            .pre_transform(pre_transform)
            .composite_alpha(composite_alpha)
            .present_mode(self.mode)
            .clipped(true)
            .old_swapchain(old);
        self.swapchain = unsafe { self.swapchains.create_swapchain(&info, None) }.context("creating the swapchain")?;
        if old != vk::SwapchainKHR::null() {
            unsafe { self.swapchains.destroy_swapchain(old, None) };
        }
        self.images = unsafe { self.swapchains.get_swapchain_images(self.swapchain)? };
        while self.drawn.len() < self.images.len() {
            self.drawn.push(unsafe { ctx.device.create_semaphore(&vk::SemaphoreCreateInfo::default(), None)? });
        }
        for &image in &self.images {
            let info = vk::ImageViewCreateInfo::default()
                .image(image)
                .view_type(vk::ImageViewType::TYPE_2D)
                .format(self.format.format)
                .subresource_range(vk::ImageSubresourceRange::default().aspect_mask(vk::ImageAspectFlags::COLOR).level_count(1).layer_count(1));
            self.views.push(unsafe { ctx.device.create_image_view(&info, None)? });
        }
        self.extent = extent;
        Ok(())
    }

    /// Size of the swapchain images, pixels (0 x 0 while the window has no area).
    pub fn extent(&self) -> (u32, u32) {
        if self.swapchain == vk::SwapchainKHR::null() { (0, 0) } else { (self.extent.width, self.extent.height) }
    }

    /// Copies the frame [`Renderer::render`] just finished to the window.
    /// Returns false when the swapchain no longer fits the window: call
    /// [`Presenter::resize`] with the window's size. Does not wait for the display.
    pub fn present(&mut self, r: &Renderer) -> Result<bool> {
        self.present_with(r, None)
    }

    /// [`Presenter::present`], with the overlay's quads of this frame drawn
    /// over the copied frame at the window's own resolution.
    pub fn present_with(&mut self, r: &Renderer, mut overlay: Option<&mut Overlay>) -> Result<bool> {
        wts_trace::zone!("present");
        if self.swapchain == vk::SwapchainKHR::null() {
            self.skipped += 1;
            return Ok(true);
        }
        self.settle(r)?;
        let d = &r.ctx.device;
        if let Some(o) = overlay.as_deref_mut() {
            // The last frame's command buffer is done: its time can be read.
            o.collect(d, r.ctx.props.limits.timestamp_period);
            o.prepare(d, self.format.format)?;
        }
        let index = match unsafe { self.swapchains.acquire_next_image(self.swapchain, 0, self.acquired, vk::Fence::null()) } {
            Ok((index, _suboptimal)) => index,
            Err(vk::Result::TIMEOUT | vk::Result::NOT_READY) => {
                self.skipped += 1;
                return Ok(true);
            }
            Err(vk::Result::ERROR_OUT_OF_DATE_KHR) => {
                self.skipped += 1;
                return Ok(false);
            }
            Err(e) => return Err(e).context("acquiring a swapchain image"),
        };
        let image = self.images[index as usize];
        let ss = r.opts.supersample;
        let (w, h) = (r.opts.width * ss, r.opts.height * ss);
        let cb = self.cb;
        let none = (vk::PipelineStageFlags2::NONE, vk::AccessFlags2::NONE);
        let write = (vk::PipelineStageFlags2::BLIT, vk::AccessFlags2::TRANSFER_WRITE);
        unsafe {
            d.reset_command_buffer(cb, vk::CommandBufferResetFlags::empty())?;
            d.begin_command_buffer(cb, &vk::CommandBufferBeginInfo::default().flags(vk::CommandBufferUsageFlags::ONE_TIME_SUBMIT))?;
            // The image is ours only once the acquire semaphore is passed, and the submit waits for it
            // at the blit stage. A layout change with no source stage is free to run before that wait;
            // naming the blit stage as its source puts it after.
            let acquired = (vk::PipelineStageFlags2::BLIT, vk::AccessFlags2::NONE);
            image_barrier(d, cb, image, vk::ImageAspectFlags::COLOR, vk::ImageLayout::UNDEFINED, vk::ImageLayout::TRANSFER_DST_OPTIMAL, acquired, write);
            let layers = vk::ImageSubresourceLayers::default().aspect_mask(vk::ImageAspectFlags::COLOR).layer_count(1);
            let region = [vk::ImageBlit2::default()
                .src_subresource(layers)
                .src_offsets([vk::Offset3D::default(), vk::Offset3D { x: w as i32, y: h as i32, z: 1 }])
                .dst_subresource(layers)
                .dst_offsets([vk::Offset3D::default(), vk::Offset3D { x: self.extent.width as i32, y: self.extent.height as i32, z: 1 }])];
            // The renderer leaves its colour image in the transfer-source layout.
            d.cmd_blit_image2(
                cb,
                &vk::BlitImageInfo2::default()
                    .src_image(r.color.image)
                    .src_image_layout(vk::ImageLayout::TRANSFER_SRC_OPTIMAL)
                    .dst_image(image)
                    .dst_image_layout(vk::ImageLayout::TRANSFER_DST_OPTIMAL)
                    .regions(&region)
                    .filter(vk::Filter::LINEAR),
            );
            if let Some(o) = overlay {
                // Nothing is running on the GPU that reads the overlay's vertices (settled above).
                o.upload();
                let draw = (vk::PipelineStageFlags2::COLOR_ATTACHMENT_OUTPUT, vk::AccessFlags2::COLOR_ATTACHMENT_READ | vk::AccessFlags2::COLOR_ATTACHMENT_WRITE);
                image_barrier(d, cb, image, vk::ImageAspectFlags::COLOR, vk::ImageLayout::TRANSFER_DST_OPTIMAL, vk::ImageLayout::COLOR_ATTACHMENT_OPTIMAL, write, draw);
                o.record(d, cb, self.views[index as usize], self.extent, self.format.format, true);
                image_barrier(d, cb, image, vk::ImageAspectFlags::COLOR, vk::ImageLayout::COLOR_ATTACHMENT_OPTIMAL, vk::ImageLayout::PRESENT_SRC_KHR, draw, none);
            } else {
                image_barrier(d, cb, image, vk::ImageAspectFlags::COLOR, vk::ImageLayout::TRANSFER_DST_OPTIMAL, vk::ImageLayout::PRESENT_SRC_KHR, write, none);
            }
            d.end_command_buffer(cb)?;
            d.reset_fences(&[self.fence])?;
            let wait = [vk::SemaphoreSubmitInfo::default().semaphore(self.acquired).stage_mask(vk::PipelineStageFlags2::BLIT)];
            let signal = [vk::SemaphoreSubmitInfo::default().semaphore(self.drawn[index as usize]).stage_mask(vk::PipelineStageFlags2::ALL_COMMANDS)];
            let cbs = [vk::CommandBufferSubmitInfo::default().command_buffer(cb)];
            d.queue_submit2(r.ctx.queue, &[vk::SubmitInfo2::default().wait_semaphore_infos(&wait).command_buffer_infos(&cbs).signal_semaphore_infos(&signal)], self.fence)?;
            self.in_flight = true;
            let (swapchains, indices, waits) = ([self.swapchain], [index], [self.drawn[index as usize]]);
            match self.swapchains.queue_present(r.ctx.queue, &vk::PresentInfoKHR::default().wait_semaphores(&waits).swapchains(&swapchains).image_indices(&indices)) {
                Ok(suboptimal) => {
                    self.presented += 1;
                    // On Android, using IDENTITY pre_transform when the display prefers ROTATE_90/270
                    // returns VK_SUBOPTIMAL_KHR on every frame. Recreating the swapchain in response
                    // stalls every frame by 50–100 ms. Only rebuild on ERROR_OUT_OF_DATE_KHR.
                    #[cfg(target_os = "android")]
                    let _ = suboptimal;
                    #[cfg(target_os = "android")]
                    return Ok(true);
                    #[cfg(not(target_os = "android"))]
                    Ok(!suboptimal)
                }
                Err(vk::Result::ERROR_OUT_OF_DATE_KHR) => Ok(false),
                Err(e) => Err(e).context("presenting"),
            }
        }
    }

    /// Frees the swapchain and the surface. Call it before the renderer is dropped.
    pub fn destroy(mut self, r: &Renderer) {
        let d = &r.ctx.device;
        unsafe {
            let _ = d.device_wait_idle();
            self.in_flight = false;
            d.destroy_fence(self.fence, None);
            d.destroy_semaphore(self.acquired, None);
            for s in self.drawn.drain(..) {
                d.destroy_semaphore(s, None);
            }
            d.free_command_buffers(r.ctx.pool, &[self.cb]);
            for view in self.views.drain(..) {
                d.destroy_image_view(view, None);
            }
            if self.swapchain != vk::SwapchainKHR::null() {
                self.swapchains.destroy_swapchain(self.swapchain, None);
            }
            self.surfaces.destroy_surface(self.surface, None);
        }
    }
}
