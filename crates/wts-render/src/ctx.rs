//! Vulkan instance, device, queue and allocator. Headless: no surface.

use std::ffi::{CStr, c_char};

use anyhow::{Context, Result, anyhow, bail};
use ash::vk;
use gpu_allocator::MemoryLocation;
use gpu_allocator::vulkan::{Allocation, AllocationCreateDesc, AllocationScheme, Allocator, AllocatorCreateDesc};

pub struct Buf {
    pub buf: vk::Buffer,
    pub alloc: Option<Allocation>,
    pub size: u64,
    /// Index into `Ctx::tags` (what the memory report files it under).
    pub tag: u16,
}

impl Buf {
    pub fn mapped(&mut self) -> &mut [u8] {
        self.alloc.as_mut().and_then(|a| a.mapped_slice_mut()).expect("buffer is not host visible")
    }
}

pub struct Img {
    pub image: vk::Image,
    pub view: vk::ImageView,
    pub alloc: Option<Allocation>,
    pub tag: u16,
}

/// Live memory of every buffer or image made under one name.
#[derive(Debug, Default, Clone)]
pub struct MemTag {
    pub name: String,
    pub bytes: u64,
    pub count: u32,
    /// The most `bytes` has been.
    pub peak: u64,
    /// Allocations made under this name since start.
    pub made: u64,
}

/// One memory heap of the device.
#[derive(Debug, Default, Clone, Copy)]
pub struct Heap {
    pub size: u64,
    pub device_local: bool,
    /// What this process holds on the heap, by the driver's count (0 without `VK_EXT_memory_budget`).
    pub usage: u64,
    /// What the driver says this process may hold before it starts to page.
    pub budget: u64,
}

pub struct Ctx {
    pub _entry: ash::Entry,
    pub instance: ash::Instance,
    pub pdev: vk::PhysicalDevice,
    pub device: ash::Device,
    pub queue: vk::Queue,
    pub family: u32,
    pub alloc: Option<Allocator>,
    pub mesh: Option<ash::ext::mesh_shader::Device>,
    pub props: vk::PhysicalDeviceProperties,
    pub name: String,
    /// Textures one descriptor set may hold.
    pub max_textures: u32,
    /// The texture array uses update-after-bind (larger limits).
    pub update_after_bind: bool,
    pub pool: vk::CommandPool,
    /// Bytes of every buffer and image alive (what the allocator handed out).
    pub live_bytes: u64,
    /// `live_bytes` split by the name each buffer and image was made with.
    pub tags: Vec<MemTag>,
    /// `VK_EXT_memory_budget` is on: [`Ctx::heaps`] has the driver's usage and budget.
    pub has_budget: bool,
    /// Sparse buffers can be used (`sparse.rs`).
    pub sparse: bool,
    /// Memory bound to sparse buffers, bytes. Allocated straight from the driver,
    /// one allocation per page, so it is not in the allocator's report.
    pub sparse_bytes: u64,
    pub sparse_q: crate::sparse::SparseQueue,
    /// The instance and device carry the surface and swapchain extensions.
    pub can_present: bool,
    /// Native BC1–BC7 block-compressed texture support (`false` on most Android mobile GPUs).
    pub has_bc: bool,
}

pub struct Wants {
    /// Use mesh shaders when the device has them (None: when available).
    pub mesh_shaders: Option<bool>,
}

impl Ctx {
    pub fn new(wants: &Wants) -> Result<Self> {
        wts_trace::zone!("vk init");
        let load = wts_trace::load::scope("vk loader + instance");
        let entry = unsafe { ash::Entry::load() }.context("loading the Vulkan loader")?;
        let app = vk::ApplicationInfo::default().application_name(c"Open Truck Sim").api_version(vk::API_VERSION_1_3);
        let mut layers: Vec<*const c_char> = Vec::new();
        if std::env::var_os("WTS_VALIDATE").is_some() {
            layers.push(c"VK_LAYER_KHRONOS_validation".as_ptr());
        }
        // Window output (`present.rs`): the surface extensions, where the loader has them.
        let have: Vec<vk::ExtensionProperties> = unsafe { entry.enumerate_instance_extension_properties(None) }.unwrap_or_default();
        let has = |name: &CStr| have.iter().any(|e| unsafe { CStr::from_ptr(e.extension_name.as_ptr()) } == name);
        #[cfg(windows)]
        let platform_surface = Some(ash::khr::win32_surface::NAME);
        #[cfg(target_os = "android")]
        let platform_surface = Some(ash::khr::android_surface::NAME);
        #[cfg(not(any(windows, target_os = "android")))]
        let platform_surface: Option<&CStr> = None;

        let surface_ok = platform_surface.is_some_and(|p| has(ash::khr::surface::NAME) && has(p));
        let instance_exts: Vec<*const c_char> = match (surface_ok, platform_surface) {
            (true, Some(p)) => vec![ash::khr::surface::NAME.as_ptr(), p.as_ptr()],
            _ => Vec::new(),
        };
        let instance = unsafe { entry.create_instance(&vk::InstanceCreateInfo::default().application_info(&app).enabled_layer_names(&layers).enabled_extension_names(&instance_exts), None) }
            .context("creating the Vulkan instance")?;

        drop(load);
        let load = wts_trace::load::scope("vk pick device + features");
        // Pick a device: WTS_GPU (part of the name) first, then a discrete GPU.
        let devices = unsafe { instance.enumerate_physical_devices()? };
        let want = std::env::var("WTS_GPU").ok().map(|s| s.to_lowercase());
        let named: Vec<(vk::PhysicalDevice, vk::PhysicalDeviceProperties, String)> = devices
            .iter()
            .map(|&d| {
                let p = unsafe { instance.get_physical_device_properties(d) };
                let n = unsafe { CStr::from_ptr(p.device_name.as_ptr()) }.to_string_lossy().into_owned();
                (d, p, n)
            })
            .filter(|(_, p, _)| p.api_version >= vk::API_VERSION_1_3)
            .collect();
        let pick = named
            .iter()
            .find(|(_, _, n)| want.as_ref().is_some_and(|w| n.to_lowercase().contains(w)))
            .or_else(|| named.iter().find(|(_, p, _)| p.device_type == vk::PhysicalDeviceType::DISCRETE_GPU))
            .or_else(|| named.first())
            .ok_or_else(|| anyhow!("no Vulkan 1.3 device"))?;
        let (pdev, props, name) = (pick.0, pick.1, pick.2.clone());

        let family = unsafe { instance.get_physical_device_queue_family_properties(pdev) }
            .iter()
            .position(|q| q.queue_flags.contains(vk::QueueFlags::GRAPHICS | vk::QueueFlags::COMPUTE))
            .ok_or_else(|| anyhow!("{name}: no graphics+compute queue"))? as u32;

        // What the device has.
        let mut has_mesh = vk::PhysicalDeviceMeshShaderFeaturesEXT::default();
        let mut has12 = vk::PhysicalDeviceVulkan12Features::default();
        let mut has13 = vk::PhysicalDeviceVulkan13Features::default();
        let mut has11 = vk::PhysicalDeviceVulkan11Features::default();
        let exts = unsafe { instance.enumerate_device_extension_properties(pdev)? };
        let ext_mesh = exts.iter().any(|e| unsafe { CStr::from_ptr(e.extension_name.as_ptr()) } == ash::ext::mesh_shader::NAME);
        let has_bc = {
            let mut f2 = vk::PhysicalDeviceFeatures2::default().push_next(&mut has11).push_next(&mut has12).push_next(&mut has13);
            if ext_mesh {
                f2 = f2.push_next(&mut has_mesh);
            }
            unsafe { instance.get_physical_device_features2(pdev, &mut f2) };
            let f = f2.features;
            if f.multi_draw_indirect == 0 || f.shader_storage_buffer_array_dynamic_indexing == 0 {
                bail!("{name}: needs multiDrawIndirect and SSBO dynamic indexing");
            }
            f.texture_compression_bc != 0
        };
        if has12.draw_indirect_count == 0 || has12.runtime_descriptor_array == 0 || has12.descriptor_binding_partially_bound == 0 || has12.shader_storage_buffer_array_non_uniform_indexing == 0 {
            bail!("{name}: needs drawIndirectCount and descriptor indexing");
        }
        if has13.dynamic_rendering == 0 || has13.synchronization2 == 0 || has11.shader_draw_parameters == 0 {
            bail!("{name}: needs dynamic rendering, synchronization2 and shader draw parameters");
        }
        let mesh_ok = ext_mesh && has_mesh.mesh_shader != 0 && has_mesh.task_shader != 0;
        let use_mesh = match wants.mesh_shaders {
            Some(true) if !mesh_ok => bail!("{name}: no mesh shaders"),
            Some(m) => m,
            None => mesh_ok,
        };

        // Sparse buffers (`sparse.rs`): the device has them, the queue can bind them, and
        // the address space holds every mesh array at its largest. `WTS_NO_SPARSE` turns them off.
        let has10 = unsafe { instance.get_physical_device_features(pdev) };
        let sparse = has10.sparse_binding != 0
            && has10.sparse_residency_buffer != 0
            && unsafe { instance.get_physical_device_queue_family_properties(pdev) }[family as usize].queue_flags.contains(vk::QueueFlags::SPARSE_BINDING)
            && props.limits.sparse_address_space_size >= 64 << 30
            && std::env::var_os("WTS_NO_SPARSE").is_none();
        let features = vk::PhysicalDeviceFeatures::default()
            .multi_draw_indirect(true)
            .texture_compression_bc(has_bc)
            .shader_storage_buffer_array_dynamic_indexing(true)
            .sparse_binding(sparse)
            .sparse_residency_buffer(sparse)
            .sampler_anisotropy(has10.sampler_anisotropy != 0);
        let mut f11 = vk::PhysicalDeviceVulkan11Features::default().shader_draw_parameters(true);
        let uab = has12.descriptor_binding_sampled_image_update_after_bind != 0;
        let max_textures = {
            let mut p12 = vk::PhysicalDeviceVulkan12Properties::default();
            let mut p2 = vk::PhysicalDeviceProperties2::default().push_next(&mut p12);
            unsafe { instance.get_physical_device_properties2(pdev, &mut p2) };
            let l = p2.properties.limits;
            let n = if uab {
                p12.max_per_stage_descriptor_update_after_bind_sampled_images.min(p12.max_descriptor_set_update_after_bind_sampled_images)
            } else {
                l.max_per_stage_descriptor_sampled_images.min(l.max_descriptor_set_sampled_images)
            };
            n.min(65536)
        };
        let mut f12 = vk::PhysicalDeviceVulkan12Features::default()
            .draw_indirect_count(true)
            .descriptor_indexing(true)
            .runtime_descriptor_array(true)
            .shader_sampled_image_array_non_uniform_indexing(true)
            .shader_storage_buffer_array_non_uniform_indexing(true)
            .descriptor_binding_partially_bound(true)
            .descriptor_binding_variable_descriptor_count(true)
            .descriptor_binding_sampled_image_update_after_bind(uab);
        let mut f13 = vk::PhysicalDeviceVulkan13Features::default().dynamic_rendering(true).synchronization2(true).maintenance4(has13.maintenance4 != 0).shader_demote_to_helper_invocation(has13.shader_demote_to_helper_invocation != 0);
        let mut fmesh = vk::PhysicalDeviceMeshShaderFeaturesEXT::default().mesh_shader(true).task_shader(true);
        let mut ext_names: Vec<*const c_char> = Vec::new();
        let can_present = surface_ok && exts.iter().any(|e| unsafe { CStr::from_ptr(e.extension_name.as_ptr()) } == ash::khr::swapchain::NAME);
        if can_present {
            ext_names.push(ash::khr::swapchain::NAME.as_ptr());
        }
        let has_budget = exts.iter().any(|e| unsafe { CStr::from_ptr(e.extension_name.as_ptr()) } == ash::ext::memory_budget::NAME);
        if has_budget {
            ext_names.push(ash::ext::memory_budget::NAME.as_ptr());
        }
        let queue_info = [vk::DeviceQueueCreateInfo::default().queue_family_index(family).queue_priorities(&[1.0])];
        let mut info = vk::DeviceCreateInfo::default()
            .queue_create_infos(&queue_info)
            .enabled_features(&features)
            .push_next(&mut f11)
            .push_next(&mut f12)
            .push_next(&mut f13);
        if use_mesh {
            ext_names.push(ash::ext::mesh_shader::NAME.as_ptr());
            info = info.push_next(&mut fmesh);
        }
        let info = info.enabled_extension_names(&ext_names);
        drop(load);
        let load = wts_trace::load::scope("vk create device");
        let device = unsafe { instance.create_device(pdev, &info, None) }.with_context(|| format!("{name}: creating the device"))?;
        drop(load);
        let load = wts_trace::load::scope("vk allocator + command pool");
        let queue = unsafe { device.get_device_queue(family, 0) };
        let mesh = use_mesh.then(|| ash::ext::mesh_shader::Device::new(&instance, &device));
        let alloc = Allocator::new(&AllocatorCreateDesc {
            instance: instance.clone(),
            device: device.clone(),
            physical_device: pdev,
            debug_settings: Default::default(),
            buffer_device_address: false,
            allocation_sizes: Default::default(),
        })?;
        let pool = unsafe {
            device.create_command_pool(&vk::CommandPoolCreateInfo::default().queue_family_index(family).flags(vk::CommandPoolCreateFlags::RESET_COMMAND_BUFFER), None)?
        };
        drop(load);
        Ok(Ctx { _entry: entry, instance, pdev, device, queue, family, alloc: Some(alloc), mesh, props, name, max_textures, update_after_bind: uab, pool, live_bytes: 0, tags: Vec::with_capacity(64), has_budget, sparse, sparse_bytes: 0, sparse_q: Default::default(), can_present, has_bc })
    }

    pub fn buffer(&mut self, size: u64, usage: vk::BufferUsageFlags, loc: MemoryLocation, name: &str) -> Result<Buf> {
        let size = size.max(16);
        let buf = unsafe { self.device.create_buffer(&vk::BufferCreateInfo::default().size(size).usage(usage), None)? };
        let requirements = unsafe { self.device.get_buffer_memory_requirements(buf) };
        let alloc = self.alloc.as_mut().unwrap().allocate(&AllocationCreateDesc {
            name,
            requirements,
            location: loc,
            linear: true,
            allocation_scheme: AllocationScheme::GpuAllocatorManaged,
        })?;
        unsafe { self.device.bind_buffer_memory(buf, alloc.memory(), alloc.offset())? };
        let tag = self.tag_add(name, alloc.size());
        Ok(Buf { buf, alloc: Some(alloc), size, tag })
    }

    fn tag_add(&mut self, name: &str, bytes: u64) -> u16 {
        let tag = self.tag_index(name);
        self.tag_add_to(tag, bytes);
        tag
    }

    pub(crate) fn tag_index(&mut self, name: &str) -> u16 {
        match self.tags.iter().position(|t| t.name == name) {
            Some(i) => i as u16,
            None => {
                self.tags.push(MemTag { name: name.into(), ..Default::default() });
                self.tags.len() as u16 - 1
            }
        }
    }

    pub(crate) fn tag_add_to(&mut self, tag: u16, bytes: u64) {
        self.live_bytes += bytes;
        let t = &mut self.tags[tag as usize];
        t.bytes += bytes;
        t.count += 1;
        t.made += 1;
        t.peak = t.peak.max(t.bytes);
    }

    pub(crate) fn tag_sub(&mut self, tag: u16, bytes: u64) {
        self.live_bytes = self.live_bytes.saturating_sub(bytes);
        if let Some(t) = self.tags.get_mut(tag as usize) {
            t.bytes = t.bytes.saturating_sub(bytes);
            t.count = t.count.saturating_sub(1);
        }
    }

    /// The device's memory heaps as the driver sees them. Usage covers everything
    /// the process holds on the heap: the swapchain, pipelines and the driver's
    /// own tables as well as what the allocator handed out.
    pub fn heaps(&self) -> Vec<Heap> {
        let mut budget = vk::PhysicalDeviceMemoryBudgetPropertiesEXT::default();
        let (count, sizes) = {
            let mut p2 = vk::PhysicalDeviceMemoryProperties2::default();
            if self.has_budget {
                p2 = p2.push_next(&mut budget);
            }
            unsafe { self.instance.get_physical_device_memory_properties2(self.pdev, &mut p2) };
            (p2.memory_properties.memory_heap_count as usize, p2.memory_properties.memory_heaps)
        };
        (0..count).map(|i| Heap { size: sizes[i].size, device_local: sizes[i].flags.contains(vk::MemoryHeapFlags::DEVICE_LOCAL), usage: budget.heap_usage[i], budget: budget.heap_budget[i] }).collect()
    }

    pub fn free_buffer(&mut self, mut b: Buf) {
        unsafe { self.device.destroy_buffer(b.buf, None) };
        if let Some(a) = b.alloc.take() {
            self.tag_sub(b.tag, a.size());
            let _ = self.alloc.as_mut().unwrap().free(a);
        }
    }

    pub fn image(&mut self, info: &vk::ImageCreateInfo<'_>, aspect: vk::ImageAspectFlags, name: &str) -> Result<Img> {
        let image = unsafe { self.device.create_image(info, None)? };
        let requirements = unsafe { self.device.get_image_memory_requirements(image) };
        let alloc = self.alloc.as_mut().unwrap().allocate(&AllocationCreateDesc {
            name,
            requirements,
            location: MemoryLocation::GpuOnly,
            linear: false,
            allocation_scheme: AllocationScheme::GpuAllocatorManaged,
        })?;
        unsafe { self.device.bind_image_memory(image, alloc.memory(), alloc.offset())? };
        let tag = self.tag_add(name, alloc.size());
        let view = unsafe {
            self.device.create_image_view(
                &vk::ImageViewCreateInfo::default().image(image).view_type(vk::ImageViewType::TYPE_2D).format(info.format).subresource_range(
                    vk::ImageSubresourceRange::default().aspect_mask(aspect).level_count(info.mip_levels).layer_count(1),
                ),
                None,
            )?
        };
        Ok(Img { image, view, alloc: Some(alloc), tag })
    }

    pub fn free_image(&mut self, mut i: Img) {
        unsafe {
            self.device.destroy_image_view(i.view, None);
            self.device.destroy_image(i.image, None);
        }
        if let Some(a) = i.alloc.take() {
            self.tag_sub(i.tag, a.size());
            let _ = self.alloc.as_mut().unwrap().free(a);
        }
    }

    /// Records with `f`, submits, and waits.
    pub fn once(&self, f: impl FnOnce(vk::CommandBuffer)) -> Result<()> {
        let d = &self.device;
        unsafe {
            let cb = d.allocate_command_buffers(&vk::CommandBufferAllocateInfo::default().command_pool(self.pool).command_buffer_count(1))?[0];
            d.begin_command_buffer(cb, &vk::CommandBufferBeginInfo::default().flags(vk::CommandBufferUsageFlags::ONE_TIME_SUBMIT))?;
            f(cb);
            d.end_command_buffer(cb)?;
            let fence = d.create_fence(&vk::FenceCreateInfo::default(), None)?;
            d.queue_submit(self.queue, &[vk::SubmitInfo::default().command_buffers(&[cb])], fence)?;
            d.wait_for_fences(&[fence], true, u64::MAX)?;
            d.destroy_fence(fence, None);
            d.free_command_buffers(self.pool, &[cb]);
        }
        Ok(())
    }

    /// A device-local buffer filled with `data` through a staging buffer.
    pub fn upload(&mut self, data: &[u8], usage: vk::BufferUsageFlags, name: &str) -> Result<Buf> {
        let dst = self.buffer(data.len() as u64, usage | vk::BufferUsageFlags::TRANSFER_DST, MemoryLocation::GpuOnly, name)?;
        if !data.is_empty() {
            let mut staging = self.buffer(data.len() as u64, vk::BufferUsageFlags::TRANSFER_SRC, MemoryLocation::CpuToGpu, "staging")?;
            staging.mapped()[..data.len()].copy_from_slice(data);
            let (s, d, n) = (staging.buf, dst.buf, data.len() as u64);
            self.once(|cb| unsafe { self.device.cmd_copy_buffer(cb, s, d, &[vk::BufferCopy::default().size(n)]) })?;
            self.free_buffer(staging);
        }
        Ok(dst)
    }
}

impl Drop for Ctx {
    fn drop(&mut self) {
        unsafe {
            let _ = self.device.device_wait_idle();
            self.sparse_q.destroy(&self.device);
            self.device.destroy_command_pool(self.pool, None);
            drop(self.alloc.take());
            self.device.destroy_device(None);
            self.instance.destroy_instance(None);
        }
    }
}
