//! One moving object (the player's truck) among the streamed chunks.
//!
//! The object is a [`SharedChunk`] like a sector's, so its meshes and
//! materials go through the same upload path. What differs:
//! - its chunk origin is a 64-bit world position set every frame
//!   ([`Renderer::set_dynamic_pose`]) instead of a sector corner;
//! - its instances are kept on the CPU in the object's own frame and written
//!   to the instance array again each frame, turned by the object's rotation
//!   (a copy of at most [`MAX_DYNAMIC_INSTANCES`] records in the frame's
//!   command buffer, before any shader reads the array).
//!
//! Nothing here allocates per frame.

use anyhow::{Result, bail};
use ash::vk;
use glam::{DVec3, Mat3, Quat, Vec3};
use gpu_allocator::MemoryLocation;
use wts_stream::SectorId;

use crate::chunks::ChunkId;
use crate::ctx::Buf;
use crate::gpu_types::Instance;
use crate::shared::SharedChunk;
use crate::{A_INST, Camera, ELEM, Renderer};

/// Most instances the moving object may have (a truck is one per part model and wheel part: about 80).
pub const MAX_DYNAMIC_INSTANCES: usize = 256;

pub(crate) struct Dynamic {
    chunk: Option<ChunkId>,
    /// Host-visible copy source for the instances.
    buf: Option<Buf>,
    /// Instances in the object's frame: position, largest scale, basis columns.
    locals: Vec<(Vec3, f32, Mat3)>,
    origin: DVec3,
    rotation: Quat,
    /// Per instance: 0 drawn in every view, 1 not in mirror views, 2 in mirror views alone.
    seen: Vec<u8>,
}

impl Default for Dynamic {
    fn default() -> Self {
        Dynamic { chunk: None, buf: None, locals: Vec::new(), origin: DVec3::ZERO, rotation: Quat::IDENTITY, seen: Vec::new() }
    }
}

impl Renderer {
    /// Adds the moving object. Its instances' positions and bases are in the
    /// object's own frame. One object at a time. It is drawn once its data is
    /// on the GPU ([`Renderer::chunk_ready`]).
    pub fn add_dynamic(&mut self, chunk: SharedChunk) -> Result<ChunkId> {
        if self.dynamic.chunk.is_some() {
            bail!("there is a moving object already");
        }
        let n = chunk.flat.instances.len();
        if n > MAX_DYNAMIC_INSTANCES {
            bail!("a moving object has at most {MAX_DYNAMIC_INSTANCES} instances, got {n}");
        }
        let col = |c: [f32; 4]| Vec3::new(c[0], c[1], c[2]);
        self.dynamic.locals = chunk.flat.instances.iter().map(|i| (col(i.hi), i.hi[3], Mat3::from_cols(col(i.c0), col(i.c1), col(i.c2)))).collect();
        // The moving object is the player's own vehicle: by default every view but the vehicle cube draws it
        // (3; behaviour spec effects/ssao.md section 3, vehicle-reflection.md 1.4: no player vehicle in any cube face).
        self.dynamic.seen = vec![3; n];
        if self.dynamic.buf.is_none() {
            self.dynamic.buf = Some(self.ctx.buffer(MAX_DYNAMIC_INSTANCES as u64 * ELEM[A_INST], vk::BufferUsageFlags::TRANSFER_SRC, MemoryLocation::CpuToGpu, "dynamic instances")?);
        }
        // The sector only stands in until the first pose; the offset is written from the pose.
        let id = self.add_chunk_shared(SectorId::new(0, 0), chunk)?;
        self.dynamic.chunk = Some(id);
        Ok(id)
    }

    /// The chunk slot of the moving object, if there is one.
    pub(crate) fn dynamic_slot(&self) -> Option<u32> {
        self.dynamic.chunk.map(|id| id.slot)
    }

    /// Which of the object's lamps are lit, 0 to 1 each: parking lights, low
    /// beam, brake, reverse. Read by `eut2.lamp` materials (`shaders/draw.frag`).
    pub fn set_lamps(&mut self, parking: f32, low_beam: f32, brake: f32, reverse: f32) {
        self.lamps = [parking, low_beam, brake, reverse];
    }

    /// The moving object's signal lamps, 0 to 1 each: left arrow lit, right arrow lit (already
    /// flashing, hazard on both), high beam. Read by `eut2.lamp` materials (`shaders/fx_lamps.glsl`):
    /// the mask's red channel on the tiles of that side, its green channel on the front tiles.
    pub fn set_lamp_signals(&mut self, left: f32, right: f32, high_beam: f32) {
        self.signals = [left, right, high_beam, self.signals[3]];
    }

    /// The dash backlight's slot colours 0 to 7 (the interior's `dashboard_color[]`, padded with white).
    pub fn set_dash_colors(&mut self, colors: [[f32; 4]; 8]) {
        self.dash = colors;
    }

    /// The engine is off: screens and gauges that glow without the light switch go dark.
    /// `OTS_ENGINE=off` in the environment forces it for stills.
    pub fn set_engine_off(&mut self, off: bool) {
        // Called every frame: the environment is read once (a read per frame takes the env lock
        // and allocates the value when it is set).
        static FORCED: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
        let forced = *FORCED.get_or_init(|| std::env::var("OTS_ENGINE").is_ok_and(|v| v == "off"));
        self.signals[3] = f32::from(u8::from(off || forced));
    }

    /// Takes the moving object out and frees its copy buffer.
    pub fn remove_dynamic(&mut self) {
        if let Some(id) = self.dynamic.chunk.take() {
            self.remove_chunk(id);
        }
        if let Some(b) = self.dynamic.buf.take() {
            self.deferred.push(b);
        }
        self.dynamic.locals.clear();
    }

    /// Where the object is this frame: world position of its origin and its
    /// rotation as a quaternion (x, y, z, w).
    pub fn set_dynamic_pose(&mut self, origin: [f64; 3], rotation: [f32; 4]) {
        self.dynamic.origin = DVec3::from_array(origin);
        self.dynamic.rotation = Quat::from_array(rotation).normalize();
    }

    /// Moves one instance inside the object's frame (a wheel that steers and spins).
    pub fn set_dynamic_instance(&mut self, index: usize, local: [f32; 3], basis: [[f32; 3]; 3]) {
        if let Some(l) = self.dynamic.locals.get_mut(index) {
            l.0 = Vec3::from_array(local);
            l.2 = Mat3::from_cols_array_2d(&basis);
        }
    }

    /// Which views draw one instance (default 3): 0 every view, 1 not the mirror views, 2 the mirror views
    /// alone (the cab's outside, seen in the mirrors from the driver's seat). Sun shadows follow the camera view.
    pub fn set_dynamic_seen(&mut self, index: usize, seen: u8) {
        if let Some(s) = self.dynamic.seen.get_mut(index) {
            *s = seen;
        }
    }

    /// The object's chunk slot and instance range, once everything it needs has been recorded for upload.
    fn dynamic_range(&self) -> Option<(u32, u32, u32)> {
        let id = self.dynamic.chunk?;
        let c = self.chunks.get(id.slot as usize)?.as_ref().filter(|c| c.generation == id.generation)?;
        (c.ready_seq <= self.done_seq).then_some((id.slot, c.ranges[A_INST].0, c.ranges[A_INST].1))
    }

    /// Writes this frame's instances and records their copy. Called while the
    /// frame's command buffer is open, after the streaming transfers.
    pub(crate) fn record_dynamic(&mut self) {
        let Some((slot, first, count)) = self.dynamic_range() else { return };
        let n = (count as usize).min(self.dynamic.locals.len());
        let (Some(buf), true) = (self.dynamic.buf.as_mut(), n > 0) else { return };
        let rot = Mat3::from_quat(self.dynamic.rotation);
        let out: &mut [Instance] = bytemuck::cast_slice_mut(&mut buf.mapped()[..n * ELEM[A_INST] as usize]);
        for ((o, (pos, scale, basis)), seen) in out.iter_mut().zip(&self.dynamic.locals).zip(&self.dynamic.seen) {
            let p = rot * *pos;
            let b = rot * *basis;
            *o = Instance {
                hi: [p.x, p.y, p.z, *scale],
                lo: [f32::from(*seen), 0.0, 0.0, (slot + 1) as f32],
                c0: [b.x_axis.x, b.x_axis.y, b.x_axis.z, 0.0],
                c1: [b.y_axis.x, b.y_axis.y, b.y_axis.z, 0.0],
                c2: [b.z_axis.x, b.z_axis.y, b.z_axis.z, 0.0],
            };
        }
        let region = [vk::BufferCopy::default().dst_offset(u64::from(first) * ELEM[A_INST]).size(n as u64 * ELEM[A_INST])];
        unsafe { self.ctx.device.cmd_copy_buffer(self.cb, buf.buf, self.arenas[A_INST].buf.buf, &region) };
    }

    /// Replaces the object's chunk offset (written from its stand-in sector)
    /// with its origin minus the camera, in 64-bit.
    pub(crate) fn write_dynamic_offset(&mut self, cam: &Camera) {
        let Some(id) = self.dynamic.chunk else { return };
        let o = (self.dynamic.origin - DVec3::from_array(cam.position)).as_vec3();
        let at = id.slot as usize * 16;
        let Some(out) = self.chunk_buf.mapped().get_mut(at..at + 16) else { return };
        let out: &mut [f32; 4] = bytemuck::from_bytes_mut(out);
        if out[3] != 0.0 {
            *out = [o.x, o.y, o.z, 1.0];
        }
    }
}
