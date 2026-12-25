//! The live vehicle reflection cube: the scene around the player's truck, which its paint, chrome
//! and glass reflect (`ENV_VEHICLE` materials, `draw.frag`).
//!
//! Behaviour spec of the stock game (`g_reflection 1`), written from its frames, not its code:
//! - One cube of six faces, [`DEFAULT_SIZE`] px a side (env `WTS_CUBE_SIZE`, 64 to 1024), a full
//!   mip chain, HDR float: scene-linear radiance before exposure, never clipped at 1. Stock uses an
//!   11/11/10 float target; this one is 16-bit float, as the blur passes write it as a storage image.
//! - Fixed to the truck, not the camera: the app sets the centre ([`Renderer::set_vehicle_cube`]).
//!   The faces are world-aligned 90 degree views from 0.1 m to [`FAR_M`]; past that is the sky.
//! - Three faces a frame, the two halves in turn ({+X, -X, +Y}, then {-Y, +Z, -Z}): the whole cube is
//!   new every two frames.
//! - Each face holds the world and the sky only, never the player's truck, cab or trailer (they
//!   carry a non-zero "seen" mark, cull.comp), lit by sun, sky ambient and fog with no shadows and no
//!   lamps (`is_cube_view` in draw.frag).
//! - After a face is drawn it is softened: down to half size with a five-tap filter (centre 1/2,
//!   four diagonal taps 1/8) and back up with a nine-tap tent (four half-texel diagonal taps 1/6,
//!   four one-texel axis taps 1/12). Every tap is weighed by 1 / (1 + 0.1764 x its brightest
//!   channel) and the result unweighed, so single bright texels do not spread (`cube_down.comp`,
//!   `cube_up.comp`). The mips are then plain box filters (blits); there are no roughness levels.
//!
//! The faces are culled once a frame, by the mirror view slot after the app's mirrors (all three
//! faces of the frame together, cull.comp); each face then draws that slot's commands with its own
//! view (`CUBE_BUCKET` in common.glsl). With every mirror slot taken, the cube keeps its last
//! picture that frame.

use anyhow::Result;
use ash::vk;
use glam::{DVec3, Mat4, Vec3, Vec4};

use crate::ctx::{Buf, Img};
use crate::gpu_types::{Frame, MAX_MIRRORS};
use crate::mirrors::{MIRROR_BUCKET, MIRROR_CMDS, Pass};
use crate::timing::BindCounts;
use crate::{BUCKETS, Camera, DEPTH, Renderer};

/// The cube's texel format (HDR float).
pub(crate) const CUBE_FORMAT: vk::Format = vk::Format::R16G16B16A16_SFLOAT;
/// Face size, pixels (stock: 512).
const DEFAULT_SIZE: u32 = 512;
/// Bytes of one face in the stats buffer (8x8 RGBA16F).
const STATS_FACE: u64 = 8 * 8 * 8;
const NEAR_M: f32 = 0.1;
/// Far plane of every face, metres (stock: 80).
const FAR_M: f32 = 80.0;
/// Push value of face 0's first pass (common.glsl `CUBE_BUCKET`).
const CUBE_BUCKET: u32 = MIRROR_BUCKET + MAX_MIRRORS as u32 * 3;
/// Marks the cube's view slot in `mirror_face.w`: no mirror glass shows it, and cull.comp leaves the
/// player's truck out of it.
const CUBE_MARK: f32 = 99.0;
/// Each face (Vulkan cube layer order): where it looks, its right and its up, so that a direction
/// read from the cube lands where the face drew it (the cube map convention: from inside).
const FACES: [(Vec3, Vec3, Vec3); 6] = [
    (Vec3::X, Vec3::NEG_Z, Vec3::Y),
    (Vec3::NEG_X, Vec3::Z, Vec3::Y),
    (Vec3::Y, Vec3::X, Vec3::NEG_Z),
    (Vec3::NEG_Y, Vec3::X, Vec3::Z),
    (Vec3::Z, Vec3::X, Vec3::Y),
    (Vec3::NEG_Z, Vec3::NEG_X, Vec3::Y),
];

struct Gpu {
    cube: Img,
    depth: Img,
    /// The half-size picture of the three faces between the two blur passes.
    small: Img,
    cube_view: vk::ImageView,
    face_views: [vk::ImageView; 6],
    /// Mip 0 of all six faces, as an array (read by the down pass, written by the up pass).
    level0: vk::ImageView,
    small_view: vk::ImageView,
    sampler: vk::Sampler,
    set_layout: vk::DescriptorSetLayout,
    layout: vk::PipelineLayout,
    pool: vk::DescriptorPool,
    /// Down pass, up pass.
    sets: [vk::DescriptorSet; 2],
    pipes: [vk::Pipeline; 2],
    size: u32,
    mips: u32,
    /// Env `WTS_CUBE_STATS=1`: the 8x8 mip of every face, RGBA16F, copied each frame for `cube_stats`.
    stats: Option<Buf>,
}

#[derive(Default)]
pub(crate) struct Cube {
    gpu: Option<Gpu>,
    /// World position of the centre; `None`: off.
    at: Option<[f64; 3]>,
    /// Env `WTS_NO_CUBE=1` (read once).
    off: Option<bool>,
    /// The half drawn this frame: 0 faces 0..3, 1 faces 3..6.
    half: usize,
    /// The mirror view slot that culls for the cube this frame.
    slot: Option<usize>,
    /// Bit f: face f holds a picture.
    done: u32,
    /// Reflection quality, 1 or 3 (0: not read yet; env `WTS_REFLECTION_QUALITY`, else 3).
    quality: u32,
    /// The game's static cube (quality 1), once the app has handed it over.
    static_cube: Option<std::sync::Arc<wts_formats::texture::CubeTexture>>,
    /// The cube image holds the static cube (no live faces are drawn).
    is_static: bool,
}

#[allow(clippy::too_many_arguments)]
fn barrier(
    d: &ash::Device,
    cb: vk::CommandBuffer,
    image: vk::Image,
    aspect: vk::ImageAspectFlags,
    (layer, layers): (u32, u32),
    (mip, mips): (u32, u32),
    old: vk::ImageLayout,
    new: vk::ImageLayout,
    src: (vk::PipelineStageFlags2, vk::AccessFlags2),
    dst: (vk::PipelineStageFlags2, vk::AccessFlags2),
) {
    let b = [vk::ImageMemoryBarrier2::default()
        .image(image)
        .old_layout(old)
        .new_layout(new)
        .src_stage_mask(src.0)
        .src_access_mask(src.1)
        .dst_stage_mask(dst.0)
        .dst_access_mask(dst.1)
        .subresource_range(vk::ImageSubresourceRange::default().aspect_mask(aspect).base_array_layer(layer).layer_count(layers).base_mip_level(mip).level_count(mips))];
    unsafe { d.cmd_pipeline_barrier2(cb, &vk::DependencyInfo::default().image_memory_barriers(&b)) };
}

impl Cube {
    /// Records this frame's three faces, their blur and their mips. The mirror passes, which read the
    /// cube as it was, are recorded before; the camera passes, which read it new, after.
    pub(crate) unsafe fn record(&self, p: &Pass<'_>) -> BindCounts {
        let mut binds = BindCounts::default();
        let (Some(g), Some(slot)) = (&self.gpu, self.slot) else { return binds };
        let (d, cb) = (p.d, p.cb);
        let first_layer = 3 * self.half as u32;
        let layers = (first_layer, 3);
        let color = vk::ImageAspectFlags::COLOR;
        let none = (vk::PipelineStageFlags2::NONE, vk::AccessFlags2::NONE);
        let sampled = (vk::PipelineStageFlags2::FRAGMENT_SHADER, vk::AccessFlags2::SHADER_SAMPLED_READ);
        let attach = (vk::PipelineStageFlags2::COLOR_ATTACHMENT_OUTPUT, vk::AccessFlags2::COLOR_ATTACHMENT_WRITE | vk::AccessFlags2::COLOR_ATTACHMENT_READ);
        let depth_rw = (
            vk::PipelineStageFlags2::EARLY_FRAGMENT_TESTS | vk::PipelineStageFlags2::LATE_FRAGMENT_TESTS,
            vk::AccessFlags2::DEPTH_STENCIL_ATTACHMENT_WRITE | vk::AccessFlags2::DEPTH_STENCIL_ATTACHMENT_READ,
        );
        let compute_rw = (vk::PipelineStageFlags2::COMPUTE_SHADER, vk::AccessFlags2::SHADER_SAMPLED_READ | vk::AccessFlags2::SHADER_STORAGE_WRITE);
        let xfer_read = (vk::PipelineStageFlags2::BLIT, vk::AccessFlags2::TRANSFER_READ);
        let xfer_write = (vk::PipelineStageFlags2::BLIT, vk::AccessFlags2::TRANSFER_WRITE);
        let ro = vk::ImageLayout::SHADER_READ_ONLY_OPTIMAL;
        let general = vk::ImageLayout::GENERAL;
        unsafe {
            barrier(d, cb, g.cube.image, color, layers, (0, 1), ro, vk::ImageLayout::COLOR_ATTACHMENT_OPTIMAL, sampled, attach);
            let first_cmd = u64::from(BUCKETS as u32) * u64::from(p.draw_cap);
            let full = vk::Rect2D { offset: vk::Offset2D::default(), extent: vk::Extent2D { width: g.size, height: g.size } };
            for face in first_layer..first_layer + 3 {
                barrier(d, cb, g.depth.image, vk::ImageAspectFlags::DEPTH, (0, 1), (0, 1), vk::ImageLayout::UNDEFINED, vk::ImageLayout::DEPTH_ATTACHMENT_OPTIMAL, depth_rw, depth_rw);
                let color_att = [vk::RenderingAttachmentInfo::default()
                    .image_view(g.face_views[face as usize])
                    .image_layout(vk::ImageLayout::COLOR_ATTACHMENT_OPTIMAL)
                    .load_op(vk::AttachmentLoadOp::DONT_CARE)
                    .store_op(vk::AttachmentStoreOp::STORE)];
                let depth_att = vk::RenderingAttachmentInfo::default()
                    .image_view(g.depth.view)
                    .image_layout(vk::ImageLayout::DEPTH_ATTACHMENT_OPTIMAL)
                    .load_op(vk::AttachmentLoadOp::CLEAR)
                    .store_op(vk::AttachmentStoreOp::DONT_CARE)
                    .clear_value(vk::ClearValue { depth_stencil: vk::ClearDepthStencilValue { depth: 0.0, stencil: 0 } });
                d.cmd_begin_rendering(cb, &vk::RenderingInfo::default().render_area(full).layer_count(1).color_attachments(&color_att).depth_attachment(&depth_att));
                d.cmd_set_viewport(cb, 0, &[vk::Viewport { x: 0.0, y: 0.0, width: g.size as f32, height: g.size as f32, min_depth: 0.0, max_depth: 1.0 }]);
                d.cmd_set_scissor(cb, 0, &[full]);
                for pass in 0..3u32 {
                    let local = slot as u32 * 3 + pass;
                    d.cmd_push_constants(cb, p.layout, vk::ShaderStageFlags::ALL, 0, &(CUBE_BUCKET + face * 3 + pass).to_le_bytes());
                    if pass == 2 {
                        // The sky after everything that writes depth, as in the camera view.
                        d.cmd_bind_pipeline(cb, vk::PipelineBindPoint::GRAPHICS, p.sky);
                        d.cmd_draw(cb, 3, 1, 0, 0);
                        binds.pipelines += 1;
                        binds.direct_draws += 1;
                    }
                    d.cmd_bind_pipeline(cb, vk::PipelineBindPoint::GRAPHICS, p.draw[pass as usize]);
                    let offset = (first_cmd + u64::from(local) * u64::from(MIRROR_CMDS)) * p.stride;
                    let count_at = (2 * BUCKETS + u64::from(local)) * 4;
                    if let Some(m) = p.mesh {
                        m.cmd_draw_mesh_tasks_indirect_count(cb, p.cmds, offset, p.counts, count_at, MIRROR_CMDS, p.stride as u32);
                    } else {
                        d.cmd_draw_indexed_indirect_count(cb, p.cmds, offset, p.counts, count_at, MIRROR_CMDS, p.stride as u32);
                    }
                    binds.pipelines += 1;
                    binds.push_constants += 1;
                    binds.indirect_draws += 1;
                }
                d.cmd_end_rendering(cb);
            }
            // Blur: down to half size, back up.
            barrier(d, cb, g.cube.image, color, layers, (0, 1), vk::ImageLayout::COLOR_ATTACHMENT_OPTIMAL, general, attach, compute_rw);
            barrier(d, cb, g.small.image, color, (0, 3), (0, 1), vk::ImageLayout::UNDEFINED, general, none, compute_rw);
            let half = g.size / 2;
            for (k, (src_layer, dst_layer, side)) in [(first_layer, 0, half), (0, first_layer, g.size)].into_iter().enumerate() {
                if k == 1 {
                    barrier(d, cb, g.small.image, color, (0, 3), (0, 1), general, general, compute_rw, compute_rw);
                    barrier(d, cb, g.cube.image, color, layers, (0, 1), general, general, compute_rw, compute_rw);
                }
                d.cmd_bind_pipeline(cb, vk::PipelineBindPoint::COMPUTE, g.pipes[k]);
                d.cmd_bind_descriptor_sets(cb, vk::PipelineBindPoint::COMPUTE, g.layout, 0, &[g.sets[k]], &[]);
                let push: [u32; 4] = [src_layer, dst_layer, side, 0];
                d.cmd_push_constants(cb, g.layout, vk::ShaderStageFlags::COMPUTE, 0, bytemuck::cast_slice(&push));
                d.cmd_dispatch(cb, side.div_ceil(8), side.div_ceil(8), 3);
            }
            // Mips: each level a box filter of the one above.
            barrier(d, cb, g.cube.image, color, layers, (0, 1), general, vk::ImageLayout::TRANSFER_SRC_OPTIMAL, compute_rw, xfer_read);
            for mip in 1..g.mips {
                barrier(d, cb, g.cube.image, color, layers, (mip, 1), ro, vk::ImageLayout::TRANSFER_DST_OPTIMAL, sampled, xfer_write);
                let (s, t) = ((g.size >> (mip - 1)).max(1) as i32, (g.size >> mip).max(1) as i32);
                let sub = |m: u32| vk::ImageSubresourceLayers::default().aspect_mask(color).mip_level(m).base_array_layer(first_layer).layer_count(3);
                let blit = [vk::ImageBlit::default()
                    .src_subresource(sub(mip - 1))
                    .src_offsets([vk::Offset3D::default(), vk::Offset3D { x: s, y: s, z: 1 }])
                    .dst_subresource(sub(mip))
                    .dst_offsets([vk::Offset3D::default(), vk::Offset3D { x: t, y: t, z: 1 }])];
                d.cmd_blit_image(cb, g.cube.image, vk::ImageLayout::TRANSFER_SRC_OPTIMAL, g.cube.image, vk::ImageLayout::TRANSFER_DST_OPTIMAL, &blit, vk::Filter::LINEAR);
                barrier(d, cb, g.cube.image, color, layers, (mip, 1), vk::ImageLayout::TRANSFER_DST_OPTIMAL, vk::ImageLayout::TRANSFER_SRC_OPTIMAL, xfer_write, xfer_read);
            }
            if let Some(s) = &g.stats {
                let m = g.mips.saturating_sub(4);
                let regions: [vk::BufferImageCopy; 3] = std::array::from_fn(|i| {
                    let layer = first_layer + i as u32;
                    vk::BufferImageCopy::default()
                        .buffer_offset(u64::from(layer) * STATS_FACE)
                        .image_subresource(vk::ImageSubresourceLayers::default().aspect_mask(color).mip_level(m).base_array_layer(layer).layer_count(1))
                        .image_extent(vk::Extent3D { width: 8, height: 8, depth: 1 })
                });
                d.cmd_copy_image_to_buffer(cb, g.cube.image, vk::ImageLayout::TRANSFER_SRC_OPTIMAL, s.buf, &regions);
            }
            barrier(d, cb, g.cube.image, color, layers, (0, g.mips), vk::ImageLayout::TRANSFER_SRC_OPTIMAL, ro, xfer_read, sampled);
        }
        binds
    }
}

impl Renderer {
    /// Sets where the vehicle reflection cube is drawn from (world position), or turns it off.
    /// The cube is made on the first call with a position; later calls allocate nothing.
    pub fn set_vehicle_cube(&mut self, at: Option<[f64; 3]>) -> Result<()> {
        let off = *self.cube.off.get_or_insert_with(|| std::env::var("WTS_NO_CUBE").is_ok_and(|v| v.trim() == "1"));
        let at = at.filter(|_| !off);
        if at.is_some() && self.cube.gpu.is_none() {
            self.create_vehicle_cube()?;
        }
        if at.is_none() {
            self.cube.done = if self.cube.is_static { 63 } else { 0 };
        }
        self.cube.at = at;
        Ok(())
    }

    /// The reflection quality (the player setting `g_reflection`): 1 samples the game's static cube
    /// (`material/environment/vehicle_static/vehicle_static.tobj`, strength 4.377, `docs/` spec
    /// vehicle-reflection-numbers section 5), 3 the live cube times 0.761. Default 3, env
    /// `WTS_REFLECTION_QUALITY=1|3` overrides until the app sets one.
    pub fn reflection_quality(&mut self) -> u32 {
        if self.cube.quality == 0 {
            self.cube.quality = if std::env::var("WTS_REFLECTION_QUALITY").is_ok_and(|v| v.trim() == "1") { 1 } else { 3 };
        }
        self.cube.quality
    }

    /// Sets the reflection quality (1 or anything else for 3). A change rebuilds the cube.
    pub fn set_reflection_quality(&mut self, q: u32) {
        let q = if q == 1 { 1 } else { 3 };
        if self.reflection_quality() != q {
            self.free_vehicle_cube();
            self.cube.quality = q;
            self.cube.done = 0;
        }
    }

    /// True while quality 1 is set and the static cube has not been handed over (`set_static_vehicle_cube`).
    pub fn wants_static_cube(&mut self) -> bool {
        self.reflection_quality() == 1 && self.cube.static_cube.is_none()
    }

    /// The game's static vehicle cube (BC1, 6 faces with mips), read by the app.
    pub fn set_static_vehicle_cube(&mut self, c: std::sync::Arc<wts_formats::texture::CubeTexture>) {
        self.free_vehicle_cube();
        self.cube.static_cube = Some(c);
        self.cube.done = 0;
    }

    /// The cube image of the static cube: RGBA16F linear, every face and mip, copied from a staging buffer.
    fn upload_static_cube(&mut self, image: vk::Image, c: &wts_formats::texture::CubeTexture, mips: u32) -> Result<()> {
        let to_lin = |v: u8| {
            let x = f32::from(v) / 255.0;
            if x <= 0.04045 { x / 12.92 } else { ((x + 0.055) / 1.055).powf(2.4) }
        };
        let mut bytes: Vec<u8> = Vec::new();
        let mut regions = Vec::new();
        for m in 0..mips {
            let n = (c.size >> m).max(1) as usize;
            for (f, face) in c.faces.iter().enumerate() {
                let Some(level) = face.get(m as usize) else { continue };
                let mut rgba = vec![0u8; n * n * 4];
                if n >= 4 {
                    for (i, b) in level.chunks_exact(8).enumerate() {
                        let (bx, by) = (i % (n / 4), i / (n / 4));
                        let mut blk = [0u8; 64];
                        bcdec_rs::bc1(b, &mut blk, 16);
                        for y in 0..4 {
                            rgba[((by * 4 + y) * n + bx * 4) * 4..][..16].copy_from_slice(&blk[y * 16..y * 16 + 16]);
                        }
                    }
                } else if let Some(b) = level.get(..8) {
                    // 1x1 and 2x2 levels sit in one block.
                    let mut blk = [0u8; 64];
                    bcdec_rs::bc1(b, &mut blk, 16);
                    for y in 0..n {
                        rgba[y * n * 4..][..n * 4].copy_from_slice(&blk[y * 16..y * 16 + n * 4]);
                    }
                }
                regions.push(vk::BufferImageCopy::default()
                    .buffer_offset(bytes.len() as u64)
                    .image_subresource(vk::ImageSubresourceLayers::default().aspect_mask(vk::ImageAspectFlags::COLOR).mip_level(m).base_array_layer(f as u32).layer_count(1))
                    .image_extent(vk::Extent3D { width: n as u32, height: n as u32, depth: 1 }));
                for px in rgba.chunks_exact(4) {
                    for k in 0..3 {
                        bytes.extend_from_slice(&f32_to_f16(if c.srgb { to_lin(px[k]) } else { f32::from(px[k]) / 255.0 }).to_le_bytes());
                    }
                    bytes.extend_from_slice(&0x3c00u16.to_le_bytes());
                }
            }
        }
        let mut stage = self.ctx.buffer(bytes.len() as u64, vk::BufferUsageFlags::TRANSFER_SRC, gpu_allocator::MemoryLocation::CpuToGpu, "static cube staging")?;
        stage.mapped()[..bytes.len()].copy_from_slice(&bytes);
        let d = self.ctx.device.clone();
        let buf = stage.buf;
        self.ctx.once(|cb| {
            let all = (0, 6);
            let w = (vk::PipelineStageFlags2::COPY, vk::AccessFlags2::TRANSFER_WRITE);
            barrier(&d, cb, image, vk::ImageAspectFlags::COLOR, all, (0, mips), vk::ImageLayout::UNDEFINED, vk::ImageLayout::TRANSFER_DST_OPTIMAL, (vk::PipelineStageFlags2::NONE, vk::AccessFlags2::NONE), w);
            unsafe { d.cmd_copy_buffer_to_image(cb, buf, image, vk::ImageLayout::TRANSFER_DST_OPTIMAL, &regions) };
            barrier(&d, cb, image, vk::ImageAspectFlags::COLOR, all, (0, mips), vk::ImageLayout::TRANSFER_DST_OPTIMAL, vk::ImageLayout::SHADER_READ_ONLY_OPTIMAL, w, (vk::PipelineStageFlags2::FRAGMENT_SHADER, vk::AccessFlags2::SHADER_SAMPLED_READ));
        })?;
        self.ctx.free_buffer(stage);
        Ok(())
    }

    fn create_vehicle_cube(&mut self) -> Result<()> {
        let stat = if self.reflection_quality() == 1 { self.cube.static_cube.clone() } else { None };
        let size = match &stat {
            Some(c) => c.size,
            None => std::env::var("WTS_CUBE_SIZE").ok().and_then(|v| v.trim().parse::<u32>().ok()).unwrap_or(DEFAULT_SIZE).clamp(64, 1024).next_power_of_two(),
        };
        let mips = size.ilog2() + 1;
        let d = self.ctx.device.clone();
        let image_info = |extent: u32, layers: u32, mips: u32, format, usage, flags| {
            vk::ImageCreateInfo::default()
                .flags(flags)
                .image_type(vk::ImageType::TYPE_2D)
                .format(format)
                .extent(vk::Extent3D { width: extent, height: extent, depth: 1 })
                .mip_levels(mips)
                .array_layers(layers)
                .samples(vk::SampleCountFlags::TYPE_1)
                .usage(usage)
        };
        let usage = vk::ImageUsageFlags::COLOR_ATTACHMENT | vk::ImageUsageFlags::SAMPLED | vk::ImageUsageFlags::STORAGE | vk::ImageUsageFlags::TRANSFER_SRC | vk::ImageUsageFlags::TRANSFER_DST;
        let cube = self.ctx.image(&image_info(size, 6, mips, CUBE_FORMAT, usage, vk::ImageCreateFlags::CUBE_COMPATIBLE), vk::ImageAspectFlags::COLOR, "vehicle cube")?;
        let depth = self.ctx.image(&image_info(size, 1, 1, DEPTH, vk::ImageUsageFlags::DEPTH_STENCIL_ATTACHMENT, vk::ImageCreateFlags::empty()), vk::ImageAspectFlags::DEPTH, "vehicle cube depth")?;
        let small = self.ctx.image(
            &image_info(size / 2, 3, 1, CUBE_FORMAT, vk::ImageUsageFlags::SAMPLED | vk::ImageUsageFlags::STORAGE, vk::ImageCreateFlags::empty()),
            vk::ImageAspectFlags::COLOR,
            "vehicle cube blur",
        )?;
        let view = |image: vk::Image, ty: vk::ImageViewType, (layer, layers): (u32, u32), levels: u32| -> Result<vk::ImageView> {
            let range = vk::ImageSubresourceRange::default().aspect_mask(vk::ImageAspectFlags::COLOR).base_array_layer(layer).layer_count(layers).level_count(levels);
            Ok(unsafe { d.create_image_view(&vk::ImageViewCreateInfo::default().image(image).view_type(ty).format(CUBE_FORMAT).subresource_range(range), None)? })
        };
        let cube_view = view(cube.image, vk::ImageViewType::CUBE, (0, 6), mips)?;
        let mut face_views = [vk::ImageView::null(); 6];
        for (f, v) in face_views.iter_mut().enumerate() {
            *v = view(cube.image, vk::ImageViewType::TYPE_2D, (f as u32, 1), 1)?;
        }
        let level0 = view(cube.image, vk::ImageViewType::TYPE_2D_ARRAY, (0, 6), 1)?;
        let small_view = view(small.image, vk::ImageViewType::TYPE_2D_ARRAY, (0, 3), 1)?;
        unsafe {
            let sampler = d.create_sampler(
                &vk::SamplerCreateInfo::default()
                    .mag_filter(vk::Filter::LINEAR)
                    .min_filter(vk::Filter::LINEAR)
                    .address_mode_u(vk::SamplerAddressMode::CLAMP_TO_EDGE)
                    .address_mode_v(vk::SamplerAddressMode::CLAMP_TO_EDGE)
                    .address_mode_w(vk::SamplerAddressMode::CLAMP_TO_EDGE),
                None,
            )?;
            let stage = vk::ShaderStageFlags::COMPUTE;
            let bindings = [
                vk::DescriptorSetLayoutBinding::default().binding(0).descriptor_type(vk::DescriptorType::COMBINED_IMAGE_SAMPLER).descriptor_count(1).stage_flags(stage),
                vk::DescriptorSetLayoutBinding::default().binding(1).descriptor_type(vk::DescriptorType::STORAGE_IMAGE).descriptor_count(1).stage_flags(stage),
            ];
            let set_layout = d.create_descriptor_set_layout(&vk::DescriptorSetLayoutCreateInfo::default().bindings(&bindings), None)?;
            let push = [vk::PushConstantRange::default().stage_flags(stage).size(16)];
            let layout = d.create_pipeline_layout(&vk::PipelineLayoutCreateInfo::default().set_layouts(&[set_layout]).push_constant_ranges(&push), None)?;
            let sizes = [
                vk::DescriptorPoolSize { ty: vk::DescriptorType::COMBINED_IMAGE_SAMPLER, descriptor_count: 2 },
                vk::DescriptorPoolSize { ty: vk::DescriptorType::STORAGE_IMAGE, descriptor_count: 2 },
            ];
            let pool = d.create_descriptor_pool(&vk::DescriptorPoolCreateInfo::default().max_sets(2).pool_sizes(&sizes), None)?;
            let got = d.allocate_descriptor_sets(&vk::DescriptorSetAllocateInfo::default().descriptor_pool(pool).set_layouts(&[set_layout, set_layout]))?;
            let sets = [got[0], got[1]];
            for (set, (read, write)) in sets.iter().zip([(level0, small_view), (small_view, level0)]) {
                let r = [vk::DescriptorImageInfo::default().sampler(sampler).image_view(read).image_layout(vk::ImageLayout::GENERAL)];
                let w = [vk::DescriptorImageInfo::default().image_view(write).image_layout(vk::ImageLayout::GENERAL)];
                d.update_descriptor_sets(
                    &[
                        vk::WriteDescriptorSet::default().dst_set(*set).dst_binding(0).descriptor_type(vk::DescriptorType::COMBINED_IMAGE_SAMPLER).image_info(&r),
                        vk::WriteDescriptorSet::default().dst_set(*set).dst_binding(1).descriptor_type(vk::DescriptorType::STORAGE_IMAGE).image_info(&w),
                    ],
                    &[],
                );
            }
            let mut pipes = [vk::Pipeline::null(); 2];
            for (p, code) in pipes.iter_mut().zip([&include_bytes!(concat!(env!("OUT_DIR"), "/cube_down.comp.spv"))[..], &include_bytes!(concat!(env!("OUT_DIR"), "/cube_up.comp.spv"))[..]]) {
                let module = crate::shader(&d, code)?;
                let made = d.create_compute_pipelines(
                    vk::PipelineCache::null(),
                    &[vk::ComputePipelineCreateInfo::default().layout(layout).stage(vk::PipelineShaderStageCreateInfo::default().stage(stage).module(module).name(c"main"))],
                    None,
                );
                d.destroy_shader_module(module, None);
                *p = made.map_err(|(_, e)| e)?[0];
            }
            // Black until the first faces are drawn, in the layout the frame expects between frames.
            let image = cube.image;
            self.ctx.once(|cb| {
                let all = (0, 6);
                let w = (vk::PipelineStageFlags2::CLEAR, vk::AccessFlags2::TRANSFER_WRITE);
                barrier(&d, cb, image, vk::ImageAspectFlags::COLOR, all, (0, mips), vk::ImageLayout::UNDEFINED, vk::ImageLayout::TRANSFER_DST_OPTIMAL, (vk::PipelineStageFlags2::NONE, vk::AccessFlags2::NONE), w);
                let range = [vk::ImageSubresourceRange::default().aspect_mask(vk::ImageAspectFlags::COLOR).layer_count(6).level_count(mips)];
                d.cmd_clear_color_image(cb, image, vk::ImageLayout::TRANSFER_DST_OPTIMAL, &vk::ClearColorValue { float32: [0.0; 4] }, &range);
                barrier(&d, cb, image, vk::ImageAspectFlags::COLOR, all, (0, mips), vk::ImageLayout::TRANSFER_DST_OPTIMAL, vk::ImageLayout::SHADER_READ_ONLY_OPTIMAL, w, (vk::PipelineStageFlags2::FRAGMENT_SHADER, vk::AccessFlags2::SHADER_SAMPLED_READ));
            })?;
            if let Some(c) = &stat {
                self.upload_static_cube(image, c, mips.min(c.faces[0].len() as u32))?;
                self.cube.is_static = true;
                self.cube.done = 63;
            } else {
                self.cube.is_static = false;
            }
            let info = [vk::DescriptorImageInfo::default().image_view(cube_view).image_layout(vk::ImageLayout::SHADER_READ_ONLY_OPTIMAL)];
            d.update_descriptor_sets(&[vk::WriteDescriptorSet::default().dst_set(self.set).dst_binding(14).descriptor_type(vk::DescriptorType::SAMPLED_IMAGE).image_info(&info)], &[]);
            let stats = if std::env::var("WTS_CUBE_STATS").is_ok_and(|v| v.trim() == "1") {
                Some(self.ctx.buffer(6 * STATS_FACE, vk::BufferUsageFlags::TRANSFER_DST, gpu_allocator::MemoryLocation::GpuToCpu, "cube stats")?)
            } else {
                None
            };
            self.cube.gpu = Some(Gpu { cube, depth, small, cube_view, face_views, level0, small_view, sampler, set_layout, layout, pool, sets, pipes, size, mips, stats });
        }
        Ok(())
    }

    pub(crate) fn free_vehicle_cube(&mut self) {
        let Some(g) = self.cube.gpu.take() else { return };
        let d = &self.ctx.device;
        unsafe {
            for v in g.face_views.into_iter().chain([g.cube_view, g.level0, g.small_view]) {
                d.destroy_image_view(v, None);
            }
            for p in g.pipes {
                d.destroy_pipeline(p, None);
            }
            d.destroy_pipeline_layout(g.layout, None);
            d.destroy_descriptor_pool(g.pool, None);
            d.destroy_descriptor_set_layout(g.set_layout, None);
            d.destroy_sampler(g.sampler, None);
        }
        for img in [g.cube, g.depth, g.small] {
            self.ctx.free_image(img);
        }
        if let Some(s) = g.stats {
            self.ctx.free_buffer(s);
        }
    }

    /// Picks this frame's half of the cube and the view slot that culls for it (the first one the
    /// mirrors leave free). Runs after the mirrors' plan has cleared `drawn`.
    pub(crate) fn plan_cube(&mut self) {
        let c = &mut self.cube;
        c.slot = None;
        if c.at.is_none() || c.gpu.is_none() || c.is_static || self.mirrors.n >= MAX_MIRRORS {
            return;
        }
        c.half ^= 1;
        c.slot = Some(self.mirrors.n);
        c.done |= 7 << (3 * c.half);
        self.mirrors.drawn |= 1 << self.mirrors.n;
    }

    /// The cube's part of the frame's uniforms.
    pub(crate) fn cube_frame(&self, cam: &Camera, f: &mut Frame) {
        let c = &self.cube;
        let (Some(at), Some(g)) = (c.at, &c.gpu) else {
            f.cube_info = [u32::MAX, 0, 0, 0];
            return;
        };
        let e = (DVec3::from_array(at) - DVec3::from_array(cam.position)).as_vec3();
        f.cube_eye = [e.x, e.y, e.z, FAR_M];
        // Reverse Z with a far plane: depth 1 at the near plane, 0 at FAR_M, past it clipped.
        let (n, fr) = (NEAR_M, FAR_M);
        let proj = Mat4::from_cols(Vec4::new(1.0, 0.0, 0.0, 0.0), Vec4::new(0.0, -1.0, 0.0, 0.0), Vec4::new(0.0, 0.0, n / (fr - n), -1.0), Vec4::new(0.0, 0.0, n * fr / (fr - n), 0.0));
        for (k, (fw, r, u)) in FACES.iter().enumerate() {
            let view = Mat4::from_cols(Vec4::new(r.x, u.x, -fw.x, 0.0), Vec4::new(r.y, u.y, -fw.y, 0.0), Vec4::new(r.z, u.z, -fw.z, 0.0), Vec4::new(-r.dot(e), -u.dot(e), fw.dot(e), 1.0));
            let vp = proj * view;
            f.cube_vp[k] = vp.to_cols_array_2d();
            f.cube_inv_vp[k] = vp.inverse().to_cols_array_2d();
        }
        // Word 3: the paint's reflection strength as float bits (quality 1: the static cube's constant
        // 4.377; quality 3: the live cube times 0.761, the reflection occlusion at the hood, the sun and
        // cloud term being 1 with the cloud shadow off). Bit 31 of word 1: the static cube is bound.
        let strength: f32 = if c.is_static { 4.377 } else { 0.761 };
        let mut info = [u32::MAX, if c.is_static { 1 << 31 } else { 0 }, u32::from(c.done == 63), strength.to_bits()];
        if let Some(s) = c.slot {
            info[0] = s as u32;
            info[1] |= 7 << (3 * c.half);
            f.mirror_n[0] = f.mirror_n[0].max(s as u32 + 1);
            // Projection scale: pixels per unit at 1 m (a 90 degree face spans 2 units).
            f.mirror_eye[s] = [e.x, e.y, e.z, g.size as f32 / 2.0];
            f.mirror_face[s] = [e.x, e.y, e.z, CUBE_MARK];
        }
        f.cube_info = info;
    }
}

impl Renderer {
    /// Env `WTS_CUBE_STATS=1`: the vehicle cube's mean scene-linear luminance per face (layer order
    /// +X, -X, +Y, -Y, +Z, -Z), as (whole face, top half, bottom half) of its 8x8 mip; read after
    /// the frame's fence. For side faces the top half is above the horizon (sky), the bottom below.
    /// The lower-half mean colour (scene-linear RGB) of each face's 8x8 mip, same order as [`Renderer::cube_stats`].
    pub fn cube_stats_rgb(&mut self) -> Option<[[f32; 3]; 6]> {
        let g = self.cube.gpu.as_mut()?;
        let m = g.stats.as_mut()?.mapped();
        Some(std::array::from_fn(|face| {
            let mut sum = [0.0f32; 3];
            for y in 4..8 {
                for x in 0..8 {
                    let o = face * STATS_FACE as usize + (y * 8 + x) * 8;
                    for (k, s) in sum.iter_mut().enumerate() {
                        *s += f16_to_f32(u16::from_le_bytes([m[o + 2 * k], m[o + 2 * k + 1]]));
                    }
                }
            }
            sum.map(|v| v / 32.0)
        }))
    }

    pub fn cube_stats(&mut self) -> Option<[[f32; 3]; 6]> {
        let g = self.cube.gpu.as_mut()?;
        let s = g.stats.as_mut()?;
        let m = s.mapped();
        Some(std::array::from_fn(|face| {
            let mut sums = [0.0f32; 2];
            for y in 0..8 {
                for x in 0..8 {
                    let o = face * STATS_FACE as usize + (y * 8 + x) * 8;
                    let h = |k: usize| f16_to_f32(u16::from_le_bytes([m[o + 2 * k], m[o + 2 * k + 1]]));
                    sums[y / 4] += 0.2126 * h(0) + 0.7152 * h(1) + 0.0722 * h(2);
                }
            }
            [(sums[0] + sums[1]) / 64.0, sums[0] / 32.0, sums[1] / 32.0]
        }))
    }
}

/// f32 to IEEE half (round to nearest, no NaN handling: pixel values only).
fn f32_to_f16(v: f32) -> u16 {
    let b = v.to_bits();
    let sign = ((b >> 16) & 0x8000) as u16;
    let e = ((b >> 23) & 0xff) as i32 - 127 + 15;
    let m = b & 0x7f_ffff;
    if e >= 31 {
        return sign | 0x7bff;
    }
    if e <= 0 {
        if e < -10 {
            return sign;
        }
        let m = (m | 0x80_0000) >> (1 - e);
        return sign | ((m + 0x1000) >> 13) as u16;
    }
    sign | (((e as u32) << 10) + ((m + 0x1000) >> 13)) as u16
}

/// IEEE half to f32 (no `half` crate in this workspace's renderer).
fn f16_to_f32(h: u16) -> f32 {
    let (s, e, f) = ((h >> 15) as u32, ((h >> 10) & 31) as i32, (h & 1023) as f32);
    let v = match e {
        0 => f * (-24f32).exp2(),
        31 => f32::INFINITY,
        _ => (1.0 + f / 1024.0) * ((e - 15) as f32).exp2(),
    };
    if s == 1 { -v } else { v }
}
