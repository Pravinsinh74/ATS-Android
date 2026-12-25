//! Per-pass GPU timestamps and frame counters for measuring runs
//! (`wts fly --gpu-times`). Off unless [`crate::Renderer::set_pass_timing`]
//! turns it on: when off the frame records no extra command and reads nothing
//! back, each mark site costs one `Option` test on the render thread.
//!
//! A mark is a Vulkan timestamp written once every command before it has
//! finished (`ALL_COMMANDS`). A pass time is the gap between two marks, so
//! work of one pass that the GPU overlaps with the next is charged to the
//! later pass. The times are for telling passes apart, not for adding up to
//! more precision than the frame total has.

use std::cell::Cell;

use anyhow::Result;
use ash::vk;

/// Marks per frame: start, then the end of uploads, culling, shadows,
/// opaque, cut-out, sky and blended.
const MARKS: u32 = 8;

/// The camera-distance bands used for cost splits, metres (edges of four bands).
pub const BAND_EDGES_M: [f32; 5] = [0.0, 250.0, 750.0, 1500.0, f32::INFINITY];

/// Which materials a measuring filter keeps.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BandClass {
    All,
    /// Vegetation materials only (`MAT_VEG`).
    Plants,
    /// Everything that is not vegetation.
    Rest,
}

/// A measuring filter on the culling pass: only draws whose distance from the
/// camera (nearest point of the bounding sphere, the distance the view-distance
/// test uses) is in `min_m..max_m` and whose material is in `class` are
/// emitted, to the camera passes and to the shadow cascades alike.
#[derive(Debug, Clone, Copy)]
pub struct MeasureBand {
    pub min_m: f32,
    pub max_m: f32,
    pub class: BandClass,
}

impl MeasureBand {
    pub(crate) fn uniform(band: Option<MeasureBand>) -> [f32; 4] {
        match band {
            None => [0.0; 4],
            Some(b) => {
                let class = match b.class {
                    BandClass::All => 0.0,
                    BandClass::Plants => 1.0,
                    BandClass::Rest => 2.0,
                };
                // A finite far edge: the shader takes `y > 0` as "filter on".
                [b.min_m, b.max_m.min(1.0e30), class, 0.0]
            }
        }
    }
}

/// State changes and draw calls the render thread recorded for one frame.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct BindCounts {
    pub descriptor_sets: u32,
    pub pipelines: u32,
    pub index_buffers: u32,
    /// Always 0: vertices are read from one storage buffer, never bound.
    pub vertex_buffers: u32,
    pub push_constants: u32,
    /// Indirect-count draw calls: one per bucket drawn, however many draws it holds.
    pub indirect_draws: u32,
    /// Plain draw calls (the sky triangle).
    pub direct_draws: u32,
    pub dispatches: u32,
}

/// One frame's pass times, milliseconds.
#[derive(Debug, Default, Clone, Copy)]
pub struct PassTimes {
    /// Upload copies and the clear of the draw counters, before culling.
    pub upload_ms: f64,
    /// The culling compute pass.
    pub cull_ms: f64,
    /// Sun-shadow cascades redrawn this frame.
    pub shadow_ms: f64,
    pub opaque_ms: f64,
    /// Alpha-tested materials (with their depth pre-pass when it is on).
    pub cutout_ms: f64,
    pub sky_ms: f64,
    /// Blended materials (decals).
    pub blend_ms: f64,
    /// First mark to last.
    pub total_ms: f64,
    /// CPU: recording the frame's command buffer (includes copying upload slices).
    pub record_ms: f64,
    /// CPU: the `vkQueueSubmit` call.
    pub submit_ms: f64,
    pub binds: BindCounts,
}

impl PassTimes {
    pub const NAMES: [&'static str; 10] = ["upload", "cull", "shadow", "opaque", "cutout", "sky", "blend", "gpu_total", "cpu_record", "cpu_submit"];

    pub fn as_array(&self) -> [f64; 10] {
        [self.upload_ms, self.cull_ms, self.shadow_ms, self.opaque_ms, self.cutout_ms, self.sky_ms, self.blend_ms, self.total_ms, self.record_ms, self.submit_ms]
    }
}

pub(crate) struct PassTimer {
    pool: vk::QueryPool,
    /// Milliseconds per timestamp tick.
    period_ms: f64,
    pub submit_ms: Cell<f64>,
    pub record_ms: f64,
    pub binds: BindCounts,
    pub last: PassTimes,
}

impl PassTimer {
    pub fn new(d: &ash::Device, timestamp_period_ns: f32) -> Result<Self> {
        let pool = unsafe { d.create_query_pool(&vk::QueryPoolCreateInfo::default().query_type(vk::QueryType::TIMESTAMP).query_count(MARKS), None)? };
        Ok(PassTimer { pool, period_ms: f64::from(timestamp_period_ns) / 1e6, submit_ms: Cell::new(0.0), record_ms: 0.0, binds: BindCounts::default(), last: PassTimes::default() })
    }

    /// Resets the marks and writes mark 0. First thing in the frame's command buffer.
    pub fn begin(&self, d: &ash::Device, cb: vk::CommandBuffer) {
        unsafe {
            d.cmd_reset_query_pool(cb, self.pool, 0, MARKS);
            d.cmd_write_timestamp2(cb, vk::PipelineStageFlags2::ALL_COMMANDS, self.pool, 0);
        }
    }

    pub fn mark(&self, d: &ash::Device, cb: vk::CommandBuffer, index: u32) {
        debug_assert!(index > 0 && index < MARKS);
        unsafe { d.cmd_write_timestamp2(cb, vk::PipelineStageFlags2::ALL_COMMANDS, self.pool, index) };
    }

    /// Reads the marks of a frame the GPU has finished.
    pub fn read(&mut self, d: &ash::Device) -> Result<()> {
        let mut t = [0u64; MARKS as usize];
        unsafe { d.get_query_pool_results(self.pool, 0, &mut t, vk::QueryResultFlags::TYPE_64 | vk::QueryResultFlags::WAIT)? };
        let ms = |a: usize, b: usize| t[b].saturating_sub(t[a]) as f64 * self.period_ms;
        self.last = PassTimes {
            upload_ms: ms(0, 1),
            cull_ms: ms(1, 2),
            shadow_ms: ms(2, 3),
            opaque_ms: ms(3, 4),
            cutout_ms: ms(4, 5),
            sky_ms: ms(5, 6),
            blend_ms: ms(6, 7),
            total_ms: ms(0, 7),
            record_ms: self.record_ms,
            submit_ms: self.submit_ms.get(),
            binds: self.binds,
        };
        Ok(())
    }

    pub fn destroy(&self, d: &ash::Device) {
        unsafe { d.destroy_query_pool(self.pool, None) };
    }
}
