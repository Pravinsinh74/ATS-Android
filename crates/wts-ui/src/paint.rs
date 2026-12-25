//! egui's output into the renderer's overlay: the font texture as an atlas, the meshes as overlay meshes.
//!
//! egui keeps colours premultiplied; the overlay's shader takes straight alpha, so vertex colours and
//! the font texture are converted here. Positions are scaled from points to window pixels.

use anyhow::Result;
use egui::epaint::{ImageData, Primitive};
use egui::{Context, FullOutput, TextureId};
use wts_render::Renderer;
use wts_render::overlay::{AtlasId, MeshVertex, Overlay};

#[derive(Default)]
pub struct Painter {
    atlas: Option<AtlasId>,
    /// The font texture as straight-alpha RGBA, kept to apply partial updates.
    pixels: Vec<u8>,
    size: [usize; 2],
    verts: Vec<MeshVertex>,
}

fn straight(c: egui::Color32) -> [u8; 4] {
    let [r, g, b, a] = c.to_array();
    if a == 0 || a == 255 {
        return [r, g, b, a];
    }
    let un = |v: u8| ((u32::from(v) * 255 + u32::from(a) / 2) / u32::from(a)).min(255) as u8;
    [un(r), un(g), un(b), a]
}

impl Painter {
    fn apply_textures(&mut self, out: &FullOutput, overlay: &mut Overlay, r: &mut Renderer) -> Result<()> {
        let Some(deltas) = out.textures_delta.set.get(&TextureId::Managed(0)) else { return Ok(()) };
        wts_trace::zone!("ui font texture");
        for d in deltas {
            let ImageData::Color(img) = &d.image;
            let [w, h] = img.resolution();
            match d.pos {
                None => {
                    self.size = [w, h];
                    self.pixels.clear();
                    self.pixels.extend(img.pixels().iter().flat_map(|&c| straight(c)));
                }
                Some([x0, y0]) => {
                    let [aw, ah] = self.size;
                    for row in 0..h.min(ah.saturating_sub(y0)) {
                        for col in 0..w.min(aw.saturating_sub(x0)) {
                            let at = ((y0 + row) * aw + x0 + col) * 4;
                            self.pixels[at..at + 4].copy_from_slice(&straight(img.pixels()[row * w + col]));
                        }
                    }
                }
            }
        }
        let [w, h] = self.size;
        match self.atlas {
            None => self.atlas = Some(overlay.add_atlas(r, &self.pixels, w as u32, h as u32)?),
            Some(id) => overlay.replace_atlas(r, id, &self.pixels, w as u32, h as u32)?,
        }
        Ok(())
    }

    pub fn paint(&mut self, ctx: &Context, overlay: &mut Overlay, r: &mut Renderer, window: (u32, u32), ppp: f32, mut out: FullOutput) -> Result<()> {
        self.apply_textures(&out, overlay, r)?;
        let Some(atlas) = self.atlas else { return Ok(()) };
        wts_trace::zone!("ui tessellate and add");
        let ppp_out = out.pixels_per_point;
        let shapes = std::mem::take(&mut out.shapes);
        out.textures_delta.clear(); // applied above (the font texture); egui asserts that deltas are not dropped
        let prims = ctx.tessellate(shapes, ppp_out);
        let (ww, wh) = (window.0 as f32, window.1 as f32);
        for p in &prims {
            let Primitive::Mesh(m) = &p.primitive else { continue };
            if m.texture_id != TextureId::Managed(0) || m.indices.is_empty() {
                continue;
            }
            let c = p.clip_rect;
            let x0 = (c.min.x * ppp).clamp(0.0, ww);
            let y0 = (c.min.y * ppp).clamp(0.0, wh);
            let x1 = (c.max.x * ppp).clamp(x0, ww);
            let y1 = (c.max.y * ppp).clamp(y0, wh);
            self.verts.clear();
            self.verts.extend(m.vertices.iter().map(|v| MeshVertex { pos: [v.pos.x * ppp, v.pos.y * ppp], uv: [v.uv.x, v.uv.y], color: straight(v.color) }));
            overlay.mesh(atlas, Some([x0, y0, x1 - x0, y1 - y0]), &self.verts, &m.indices);
        }
        Ok(())
    }
}
