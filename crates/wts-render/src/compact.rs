//! Draw-command compaction: the culling in three steps, so every command list is in
//! draw-slot order each frame (shaders/compact.glsl).
//!
//! 1. `cull.comp` decides, per draw slot, which lists the draw goes to, and counts them per
//!    group of 64 slots.
//! 2. `prefix.comp` sums the counts, first inside each block of 64 groups, then over the blocks.
//! 3. `emit.comp` writes each command at the place the sums give it.
//!
//! Before, a draw took the next free command with an atomic add, so the order of a list
//! depended on thread timing: blended surfaces (no depth write) and surfaces at equal depth
//! could composite differently from frame to frame. The blended list is also split into 32
//! distance bins, the farthest first.

use anyhow::Result;
use ash::vk;
use gpu_allocator::MemoryLocation;

use crate::ctx::{Buf, Ctx};
use crate::{Renderer, barrier, shader};

/// Lists the culling fills (`COLS` in compact.glsl): opaque, cut-out, 32 blend bins,
/// 4 cascades, 15 mirror buckets.
const COLS: u64 = 53;
const NAMES: [&str; 4] = ["compaction: decisions", "compaction: group counts", "compaction: block counts", "compaction: list starts"];

pub(crate) struct Compact {
    set_layout: vk::DescriptorSetLayout,
    /// Set 0 the scene's, set 1 the compaction buffers.
    pub layout: vk::PipelineLayout,
    pool: vk::DescriptorPool,
    pub set: vk::DescriptorSet,
    /// The decide step, the two prefix steps, the emit step.
    pipes: [vk::Pipeline; 4],
    /// Decisions (8 bytes a draw slot), group counts, block counts, list starts.
    bufs: [Buf; 4],
    /// Draw slots the buffers have room for.
    cap: u32,
}

/// Bytes of the four buffers for `cap` draw slots. Groups are rounded up to whole blocks.
fn sizes(cap: u32) -> [u64; 4] {
    let blocks = u64::from(cap).div_ceil(4096).max(1);
    [u64::from(cap.max(1)) * 8, blocks * 64 * COLS * 4, blocks * COLS * 4, COLS * 4]
}

impl Compact {
    pub fn new(ctx: &mut Ctx, scene_layout: vk::DescriptorSetLayout) -> Result<Self> {
        let d = ctx.device.clone();
        let ssbo = vk::DescriptorType::STORAGE_BUFFER;
        let bindings: [vk::DescriptorSetLayoutBinding<'_>; 4] =
            std::array::from_fn(|b| vk::DescriptorSetLayoutBinding::default().binding(b as u32).descriptor_type(ssbo).descriptor_count(1).stage_flags(vk::ShaderStageFlags::COMPUTE));
        let bufs = Self::buffers(ctx, 1)?;
        unsafe {
            let set_layout = d.create_descriptor_set_layout(&vk::DescriptorSetLayoutCreateInfo::default().bindings(&bindings), None)?;
            let push = [vk::PushConstantRange::default().stage_flags(vk::ShaderStageFlags::ALL).size(4)];
            let layout = d.create_pipeline_layout(&vk::PipelineLayoutCreateInfo::default().set_layouts(&[scene_layout, set_layout]).push_constant_ranges(&push), None)?;
            let pool_sizes = [vk::DescriptorPoolSize { ty: ssbo, descriptor_count: 4 }];
            let pool = d.create_descriptor_pool(&vk::DescriptorPoolCreateInfo::default().max_sets(1).pool_sizes(&pool_sizes), None)?;
            let set = d.allocate_descriptor_sets(&vk::DescriptorSetAllocateInfo::default().descriptor_pool(pool).set_layouts(&[set_layout]))?[0];
            let mut pipes = [vk::Pipeline::null(); 4];
            for (p, code) in pipes.iter_mut().zip(crate::compact_spirv()) {
                let _load = wts_trace::load::scope("pipeline").text(|| "cull (compute)".into());
                let module = shader(&d, code)?;
                let made = d.create_compute_pipelines(
                    vk::PipelineCache::null(),
                    &[vk::ComputePipelineCreateInfo::default()
                        .layout(layout)
                        .stage(vk::PipelineShaderStageCreateInfo::default().stage(vk::ShaderStageFlags::COMPUTE).module(module).name(c"main"))],
                    None,
                );
                d.destroy_shader_module(module, None);
                *p = made.map_err(|(_, e)| e)?[0];
            }
            let c = Compact { set_layout, layout, pool, set, pipes, bufs, cap: 1 };
            c.write_set(&d);
            Ok(c)
        }
    }

    /// The set layout of the compaction buffers, for a pipeline layout that adds a third set.
    pub fn set_layout(&self) -> vk::DescriptorSetLayout {
        self.set_layout
    }

    fn buffers(ctx: &mut Ctx, cap: u32) -> Result<[Buf; 4]> {
        let usage = vk::BufferUsageFlags::STORAGE_BUFFER | vk::BufferUsageFlags::TRANSFER_DST;
        let s = sizes(cap);
        Ok([
            ctx.buffer(s[0], usage, MemoryLocation::GpuOnly, NAMES[0])?,
            ctx.buffer(s[1], usage, MemoryLocation::GpuOnly, NAMES[1])?,
            ctx.buffer(s[2], usage, MemoryLocation::GpuOnly, NAMES[2])?,
            ctx.buffer(s[3], usage, MemoryLocation::GpuOnly, NAMES[3])?,
        ])
    }

    fn write_set(&self, d: &ash::Device) {
        let infos: [[vk::DescriptorBufferInfo; 1]; 4] = std::array::from_fn(|b| [vk::DescriptorBufferInfo::default().buffer(self.bufs[b].buf).range(vk::WHOLE_SIZE)]);
        let writes: [vk::WriteDescriptorSet<'_>; 4] =
            std::array::from_fn(|b| vk::WriteDescriptorSet::default().dst_set(self.set).dst_binding(b as u32).descriptor_type(vk::DescriptorType::STORAGE_BUFFER).buffer_info(&infos[b]));
        unsafe { d.update_descriptor_sets(&writes, &[]) };
    }

    pub fn destroy(&mut self, ctx: &mut Ctx) {
        unsafe {
            for p in self.pipes {
                ctx.device.destroy_pipeline(p, None);
            }
            ctx.device.destroy_pipeline_layout(self.layout, None);
            ctx.device.destroy_descriptor_pool(self.pool, None);
            ctx.device.destroy_descriptor_set_layout(self.set_layout, None);
        }
        for b in self.bufs.iter_mut() {
            let b = std::mem::replace(b, Buf { buf: vk::Buffer::null(), alloc: None, size: 0, tag: 0 });
            ctx.free_buffer(b);
        }
    }
}

impl Renderer {
    /// Room for `draw_cap` draw slots. Only while the GPU is idle (before a frame is recorded).
    pub(crate) fn compact_reserve(&mut self, draw_cap: u32) -> Result<()> {
        if draw_cap <= self.compact.cap {
            return Ok(());
        }
        wts_trace::zone!("grow compaction buffers");
        let new = Compact::buffers(&mut self.ctx, draw_cap)?;
        let old = std::mem::replace(&mut self.compact.bufs, new);
        self.deferred.extend(old);
        self.compact.cap = draw_cap;
        self.compact.write_set(&self.ctx.device);
        Ok(())
    }

    /// Records the culling of `draw_top` draw slots: from cleared counts to finished commands.
    /// `masked` swaps the decide step for the measuring one (its layout, its set 2, its pipeline).
    /// The caller has made earlier transfers visible to compute and makes the commands visible
    /// to the draws.
    pub(crate) fn record_cull(&self, cb: vk::CommandBuffer, draw_top: u32, masked: Option<(vk::PipelineLayout, vk::DescriptorSet, vk::Pipeline)>) {
        let d = &self.ctx.device;
        let c = &self.compact;
        let groups = draw_top.div_ceil(64).max(1);
        let blocks = groups.div_ceil(64);
        let write = (vk::PipelineStageFlags2::COMPUTE_SHADER, vk::AccessFlags2::SHADER_STORAGE_WRITE);
        let read_write = (vk::PipelineStageFlags2::COMPUTE_SHADER, vk::AccessFlags2::SHADER_STORAGE_READ | vk::AccessFlags2::SHADER_STORAGE_WRITE);
        unsafe {
            d.cmd_fill_buffer(cb, c.bufs[1].buf, 0, u64::from(blocks) * 64 * COLS * 4, 0);
            barrier(d, cb, (vk::PipelineStageFlags2::CLEAR, vk::AccessFlags2::TRANSFER_WRITE), read_write);
            d.cmd_bind_descriptor_sets(cb, vk::PipelineBindPoint::COMPUTE, c.layout, 0, &[self.set, c.set], &[]);
            match masked {
                Some((layout, set, pipe)) => {
                    d.cmd_bind_descriptor_sets(cb, vk::PipelineBindPoint::COMPUTE, layout, 2, &[set], &[]);
                    d.cmd_bind_pipeline(cb, vk::PipelineBindPoint::COMPUTE, pipe);
                }
                None => d.cmd_bind_pipeline(cb, vk::PipelineBindPoint::COMPUTE, c.pipes[0]),
            }
            d.cmd_dispatch(cb, groups, 1, 1);
            barrier(d, cb, write, read_write);
            d.cmd_bind_pipeline(cb, vk::PipelineBindPoint::COMPUTE, c.pipes[1]);
            d.cmd_dispatch(cb, blocks, 1, 1);
            barrier(d, cb, write, read_write);
            d.cmd_bind_pipeline(cb, vk::PipelineBindPoint::COMPUTE, c.pipes[2]);
            d.cmd_push_constants(cb, c.layout, vk::ShaderStageFlags::ALL, 0, &blocks.to_le_bytes());
            d.cmd_dispatch(cb, 1, 1, 1);
            barrier(d, cb, write, read_write);
            d.cmd_bind_pipeline(cb, vk::PipelineBindPoint::COMPUTE, c.pipes[3]);
            d.cmd_dispatch(cb, groups, 1, 1);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn buffers_hold_whole_blocks() {
        // 2 + 32 blend bins + 4 cascades + MAX_MIRRORS (5) x 3 mirror passes.
        assert_eq!(COLS, 2 + 32 + 4 + crate::gpu_types::MAX_MIRRORS as u64 * 3);
        assert_eq!(sizes(1), [8, 64 * COLS * 4, COLS * 4, COLS * 4]);
        assert_eq!(sizes(4096)[1], 64 * COLS * 4);
        assert_eq!(sizes(4097)[1], 2 * 64 * COLS * 4);
        assert_eq!(sizes(1_000_000)[0], 8_000_000);
    }
}
