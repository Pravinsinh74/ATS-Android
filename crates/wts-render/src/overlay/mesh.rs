//! Triangle meshes for the overlay (egui and other tool panels).
//!
//! The quads of `overlay.rs` are axis-aligned; a menu library hands out indexed triangles (rounded
//! corners, feathered edges, glyph quads). A mesh uses the overlay's own pipeline and shaders: the
//! vertex is the quad vertex (pixel position, atlas coordinate, sRGB colour with straight alpha), so
//! nothing new is compiled. Staging arrays and both GPU buffers are made once at start-up; adding a
//! mesh copies into the staging arrays and never allocates. Meshes that do not fit are dropped
//! and counted in `Overlay::dropped`.

use anyhow::Result;
use ash::vk;
use bytemuck::{Pod, Zeroable};
use gpu_allocator::MemoryLocation;

use crate::ctx::{Buf, Ctx};

/// Vertices a frame's meshes can hold, all meshes together.
pub const MAX_MESH_VERTICES: usize = 98_304;
/// Indices a frame's meshes can hold.
pub const MAX_MESH_INDICES: usize = 393_216;

/// A mesh vertex: window pixels (y down), atlas coordinate 0..1, sRGB colour with straight alpha.
#[repr(C)]
#[derive(Debug, Clone, Copy, Pod, Zeroable)]
pub struct MeshVertex {
    pub pos: [f32; 2],
    pub uv: [f32; 2],
    pub color: [u8; 4],
}

pub(super) struct Stage {
    verts: Box<[MeshVertex]>,
    idx: Box<[u32]>,
    nv: usize,
    ni: usize,
    pub(super) vbuf: Buf,
    pub(super) ibuf: Buf,
}

impl Stage {
    pub(super) fn new(ctx: &mut Ctx) -> Result<Self> {
        let vbuf = ctx.buffer((MAX_MESH_VERTICES * size_of::<MeshVertex>()) as u64, vk::BufferUsageFlags::VERTEX_BUFFER, MemoryLocation::CpuToGpu, "overlay mesh vertices")?;
        let ibuf = ctx.buffer((MAX_MESH_INDICES * 4) as u64, vk::BufferUsageFlags::INDEX_BUFFER, MemoryLocation::CpuToGpu, "overlay mesh indices")?;
        Ok(Stage { verts: vec![MeshVertex::zeroed(); MAX_MESH_VERTICES].into_boxed_slice(), idx: vec![0; MAX_MESH_INDICES].into_boxed_slice(), nv: 0, ni: 0, vbuf, ibuf })
    }

    pub(super) fn clear(&mut self) {
        self.nv = 0;
        self.ni = 0;
    }

    /// Copies a mesh in: the first index and the base vertex to draw it with. `None` when it does not fit.
    pub(super) fn push(&mut self, verts: &[MeshVertex], indices: &[u32]) -> Option<(u32, i32)> {
        if self.nv + verts.len() > MAX_MESH_VERTICES || self.ni + indices.len() > MAX_MESH_INDICES || indices.iter().any(|&i| i as usize >= verts.len()) {
            return None;
        }
        let at = (self.ni as u32, self.nv as i32);
        self.verts[self.nv..self.nv + verts.len()].copy_from_slice(verts);
        self.idx[self.ni..self.ni + indices.len()].copy_from_slice(indices);
        self.nv += verts.len();
        self.ni += indices.len();
        Some(at)
    }


    /// The frame's mesh data to the GPU buffers (no command buffer that reads them is running).
    pub(super) fn upload(&mut self) {
        let v: &[u8] = bytemuck::cast_slice(&self.verts[..self.nv]);
        self.vbuf.mapped()[..v.len()].copy_from_slice(v);
        let i: &[u8] = bytemuck::cast_slice(&self.idx[..self.ni]);
        self.ibuf.mapped()[..i.len()].copy_from_slice(i);
    }

    pub(super) fn free(self, ctx: &mut Ctx) {
        ctx.free_buffer(self.vbuf);
        ctx.free_buffer(self.ibuf);
    }
}
