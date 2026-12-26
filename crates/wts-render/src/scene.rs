//! Turns a built world scene into the renderer's flat GPU arrays, and its
//! materials into texture indices and flags.

use std::collections::HashMap;
use std::sync::Arc;

use wts_cook::{Cache, CookedTexture};
use wts_formats::material::{Material as Mat, MaterialClass};
use wts_formats::vfs::Vfs;
use wts_jobs::Jobs;
use wts_world::Scene;

use glam::DVec3;
use wts_cook::CookedMesh;
use wts_stream::SectorId;

use crate::gpu_types::{DrawItem, FX_AMOD, FX_DIF, FX_GLASS, FX_GRASS, FX_LEAVES, FX_MULT, FX_MSDF, FX_MULT_IAMOD, FX_OCLU, FX_OVER_OPAC, FX_SIGN, FX_UNLIT, FX_WEIGHT, FX_WEIGHT_TG, FX_GROUND2, Instance, MAT_BLEND, MAT_CUTOUT, MAT_DECAL, MAT_MULT, MAT_GLOW, MAT_LIGHT, MAT_VEG, MAT_WATER, Material, NO_TEXTURE, split};

const FALLBACK_DESERT_SAND: [f32; 3] = [0.36, 0.29, 0.20];
const FALLBACK_ASPHALT: [f32; 3] = [0.14, 0.14, 0.15];
const FALLBACK_BUILDING: [f32; 3] = [0.30, 0.27, 0.23];

#[cfg(target_os = "android")]
#[link(name = "log")]
unsafe extern "C" {
    fn __android_log_write(prio: i32, tag: *const std::os::raw::c_char, text: *const std::os::raw::c_char) -> i32;
}

/// Logs up to 15 unresolved `.mat`/`.tobj`/`.dds` paths to Android logcat (or stderr when verbose).
fn log_unresolved_path(msg: &str) {
    use std::sync::atomic::{AtomicUsize, Ordering};
    static LOGGED: AtomicUsize = AtomicUsize::new(0);
    let n = LOGGED.fetch_add(1, Ordering::Relaxed);
    if n >= 15 {
        return;
    }
    let line = format!("UNRESOLVED_PATH[{}/15] {msg}", n + 1);
    #[cfg(target_os = "android")]
    unsafe {
        let tag = b"OpenTruckSim\0";
        let mut text = line.into_bytes();
        text.push(0);
        __android_log_write(
            4,
            tag.as_ptr() as *const std::os::raw::c_char,
            text.as_ptr() as *const std::os::raw::c_char,
        );
    }
    #[cfg(not(target_os = "android"))]
    {
        if std::env::var_os("WTS_VERBOSE").is_some() {
            eprintln!("{line}");
        }
    }
}

fn log_missing_texture(vfs: &Vfs, mat: &str, tobj: &str) {
    if !vfs.contains(tobj) {
        log_unresolved_path(&format!(".tobj {tobj} (from .mat {mat})"));
        return;
    }
    match vfs.read(tobj) {
        Ok(bytes) => match wts_formats::texture::loose_tobj(&bytes) {
            Ok((dds, _)) => {
                if !vfs.contains(&dds) {
                    log_unresolved_path(&format!(".dds {dds} (from .tobj {tobj}, .mat {mat})"));
                } else {
                    log_unresolved_path(&format!(".tobj {tobj} -> .dds {dds} decode failed (from .mat {mat})"));
                }
            }
            Err(e) => log_unresolved_path(&format!(".tobj {tobj} parse failed: {e} (from .mat {mat})")),
        },
        Err(e) => log_unresolved_path(&format!(".tobj {tobj} read failed: {e} (from .mat {mat})")),
    }
}

fn cache_texture_checked(
    vfs: &Vfs,
    cache: &Cache,
    mat: &str,
    tobj: &str,
) -> Option<Arc<CookedTexture>> {
    let texture = cache.texture(vfs, tobj);
    if texture.is_none() {
        log_missing_texture(vfs, mat, tobj);
    }
    texture
}

/// Everything the GPU reads, flattened.
#[derive(Default, Clone)]
pub struct Flat {
    pub vertices: Vec<u8>,
    pub indices: Vec<u32>,
    pub meshlets: Vec<u8>,
    pub meshlet_vertices: Vec<u32>,
    pub meshlet_triangles: Vec<u32>,
    pub draws: Vec<DrawItem>,
    pub instances: Vec<Instance>,
    pub materials: Vec<Material>,
    pub textures: Vec<Arc<CookedTexture>>,
    pub hidden_draws: usize,
    pub missing_textures: usize,
    /// Draws whose material is vegetation.
    pub vegetation_draws: usize,
}

/// What a material needs beyond its base texture: the effect's formula, its
/// extra texture layers and its light attributes.
#[derive(Clone, Default)]
pub struct Shading {
    /// `FX_*`.
    pub kind: u32,
    /// Second and third layer (which slots depends on the kind, see [`effect_kind`]).
    pub layers: [Option<Arc<CookedTexture>>; 2],
    /// The normal map (`tsnmap` family, `texture_nmap`) and its UV set (0, or 1 for `tsnmapuv`).
    pub nmap: Option<Arc<CookedTexture>>,
    pub nmap_uv: u32,
    /// Single-layer `heightmap` ground: the height texture and (range max - min) / world-to-uv scale (effects/heightmap.md 6 and 7).
    pub height: Option<Arc<CookedTexture>>,
    pub height_k: f32,
    pub add_ambient: f32,
    pub specular: [f32; 3],
    pub shininess: f32,
    /// Second to fourth word of the material.s `k` (`pack_env`): glass carries its reflection and tint here.
    pub k: [u32; 3],
}

/// The formula an effect name stands for and the texture slots of its second
/// and third layer. Names and slots: docs/materials.md section 4 (SCS Blender
/// Tools `eut2/*/__init__.py`, SCS modding wiki "Supported shaders").
pub fn effect_kind(effect: &str) -> (u32, [&'static str; 2]) {
    let e = effect;
    // `tg1`: the second layer's UV is generated from the world position, which
    // the shader does not do yet; such a material draws its base layer only.
    // Sign boards (wts-world signs.rs): font pages and atlas or frame images.
    let kind = if e.starts_with("ui.font.msdf") {
        FX_MSDF
    } else if e.starts_with("ui.") || e == "ui" {
        FX_SIGN
    } else if e.split('.').any(|p| p == "glass") {
        // World glass (shop panes, the pane over a price totem.s digits): docs/materials.md 4.18.
        FX_GLASS
    } else if e.contains("unlit.tex") {
        // Before the layered kinds: the name may end in the `mult` blend flavor.
        FX_UNLIT
    } else if e.contains(".weight.weight.dif") && e.contains(".tg0") && e.contains(".tg1") {
        // Behaviour spec yard-rows-14-17.md 4.1: both layers tiled from the world position, mixed by vertex alpha.
        FX_WEIGHT_TG
    } else if e.contains(".tg1") {
        FX_DIF
    } else if e.contains(".amod.") {
        FX_AMOD
    } else if e.contains(".iamod.") {
        FX_MULT_IAMOD
    } else if e.contains(".mult.dif") {
        FX_MULT
    } else if e.contains(".weight.dif") {
        FX_WEIGHT
    } else if e.contains(".over.dif.opac") {
        FX_OVER_OPAC
    } else if e.contains(".oclu") {
        FX_OCLU
    } else if e.contains(".leaves") {
        FX_LEAVES
    } else if e.contains(".grass") {
        FX_GRASS
    } else {
        FX_DIF
    };
    (kind, effect_slots(kind))
}

/// One material file as the renderer needs it, its textures named but not
/// loaded. This is the one description both draw paths build their material
/// records from: the static scene ([`flatten`]) loads the textures through the
/// file cache, streamed chunks (`ots fly`, `ots play`) through the cooked store.
#[derive(Clone)]
pub struct MaterialInfo {
    /// `MAT_*` bits.
    pub flags: u32,
    pub tint: [f32; 3],
    /// The base texture (`.tobj` path).
    pub texture: Option<String>,
    pub hidden: bool,
    /// `FX_*`, before the layers were tried: see [`MaterialInfo::settled_kind`].
    pub kind: u32,
    /// The second and third texture layer (`.tobj` paths) of the kind.
    pub layers: [Option<String>; 2],
    /// The normal map (`.tobj` path) of a `tsnmap`-family effect, and its UV set. `WTS_NMAP=0`: none.
    pub nmap: Option<String>,
    pub nmap_uv: u32,
    /// See [`Shading::height`]: the `.tobj` path.
    pub height: Option<String>,
    pub height_k: f32,
    pub add_ambient: f32,
    pub specular: [f32; 3],
    pub shininess: f32,
    /// See [`Shading::k`].
    pub k: [u32; 3],
}

impl MaterialInfo {
    /// What a material that will not load becomes.
    pub fn hidden() -> Self {
        MaterialInfo { flags: 0, tint: [1.0; 3], texture: None, hidden: true, kind: FX_DIF, layers: [None, None], nmap: None, nmap_uv: 0, height: None, height_k: 0.0, add_ambient: 0.0, specular: [0.0; 3], shininess: 1.0, k: [0; 3] }
    }

    /// The kind to draw with once the layers were loaded: a layered effect
    /// whose second layer is not named or will not load draws its base alone
    /// (leaves take a default mask in the shader instead).
    pub fn settled_kind(&self, second_layer_loaded: bool) -> u32 {
        Self::settled(self.kind, second_layer_loaded)
    }

    /// [`MaterialInfo::settled_kind`] for a kind kept apart from its info.
    pub fn settled(kind: u32, second_layer_loaded: bool) -> u32 {
        let needs_layer = !effect_slots(kind)[0].is_empty();
        if needs_layer && !second_layer_loaded && kind != FX_LEAVES { FX_DIF } else { kind }
    }
}

/// `WTS_NMAP=0` turns normal maps off (truck and world).
pub fn nmap_on() -> bool {
    static ON: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *ON.get_or_init(|| std::env::var("WTS_NMAP").map_or(true, |v| v.trim() != "0"))
}

/// The single-layer ground bump from `texture_heightmap` (effects/heightmap.md 6). `WTS_HEIGHT_BUMP=1` turns it on
/// while it is measured on the census.
pub fn height_bump_on() -> bool {
    static ON: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *ON.get_or_init(|| std::env::var("WTS_HEIGHT_BUMP").is_ok_and(|v| v.trim() == "1"))
}

/// The texture slots of a kind's second and third layer.
fn effect_slots(kind: u32) -> [&'static str; 2] {
    match kind {
        FX_AMOD => ["texture_over", "texture_mask"],
        FX_MULT_IAMOD => ["texture_mult", "texture_iamod"],
        FX_MULT => ["texture_mult", ""],
        FX_WEIGHT | FX_WEIGHT_TG | FX_OVER_OPAC => ["texture_over", ""],
        // The second layer is material B's base texture (`ground_pair_info`).
        FX_GROUND2 => ["texture_base", ""],
        FX_OCLU => ["texture_oclu", ""],
        FX_LEAVES => ["texture_mask", ""],
        _ => ["", ""],
    }
}

/// Joins the two materials of a two-layer ground key: `A.mat` + this + `B.mat` ([`ground_pair`]).
pub const GROUND_PAIR: char = '+';

/// The two `.mat` paths of a generated two-layer ground material key (`/a.mat+/b.mat`), or `None` for any other
/// key. Each half may carry its own `#rrggbb` suffix.
pub fn ground_pair(key: &str) -> Option<(&str, &str)> {
    key.split_once(GROUND_PAIR).filter(|(a, b)| a.contains(".mat") && b.starts_with('/'))
}

/// The generated two-layer ground material of a quad whose materials A and B differ (spec format-unknowns, answers
/// 2026-12-07 (b)): a copy of A with B's base texture as the over layer and B's diffuse, specular and shininess as the
/// secondary values (terrain-transition-placeholder.md 3, 4), mixed by vertex alpha ([`FX_GROUND2`]).
/// Not done: the `heightmap` transition stock uses when the grounds have height maps (effects/heightmap.md 2-3: the
/// curvature and projected feather limit are not decoded), and B's normal map. A hidden A stays hidden; a B that
/// will not load leaves A alone.
pub fn ground_pair_info(a: MaterialInfo, b: &MaterialInfo) -> MaterialInfo {
    if a.hidden || b.hidden || b.texture.is_none() {
        return a;
    }
    let pack = crate::gpu_types::pack_paint;
    MaterialInfo { kind: FX_GROUND2, layers: [b.texture.clone(), None], k: [pack(b.tint), pack(b.specular), b.shininess.to_bits()], height: None, height_k: 0.0, ..a }
}

/// Reads a material file. `path` may carry a `#rrggbb` suffix (a terrain
/// colour multiplied into the material), or name a two-layer ground pair ([`ground_pair`]). A material that will not
/// load is hidden.
pub fn material_info(vfs: &Vfs, path: &str) -> MaterialInfo {
    if let Some((a, b)) = ground_pair(path) {
        return ground_pair_info(material_info(vfs, a), &material_info(vfs, b));
    }
    let (file, hex) = path.rsplit_once('#').map_or((path, None), |(p, h)| (p, Some(h)));
    // Intercept SCS's red NOTFOUND error material AND synthetic desert/cloud ground tags
    // BEFORE calling Mat::load so base.scs's red error texture never paints terrain blood-red.
    if file == wts_formats::material::NOTFOUND
        || file.starts_with("__DESERT_GROUND__")
        || file.starts_with("__CLOUD_")
    {
        let lin = |v: u32| ((v & 0xff) as f32 / 255.0).powf(2.2);
        let tint = hex
            .and_then(|h| u32::from_str_radix(h, 16).ok())
            .map_or([0.48, 0.39, 0.27], |c| [lin(c >> 16), lin(c >> 8), lin(c)]);
        let flags = if file.starts_with("__DESERT_GROUND__") {
            crate::gpu_types::MAT_SKIRT
        } else if file == wts_formats::material::NOTFOUND {
            crate::gpu_types::MAT_TERRAIN
        } else {
            0
        };
        return MaterialInfo {
            flags,
            tint,
            texture: None,
            hidden: false,
            kind: FX_DIF,
            layers: [None, None],
            nmap: None,
            nmap_uv: 0,
            height: None,
            height_k: 0.0,
            add_ambient: 0.0,
            specular: [0.0; 3],
            shininess: 1.0,
            k: [0; 3],
        };
    }
    match Mat::load(vfs, file) {
        Ok(m) => material_info_of(&m, hex),
        Err(e) => {
            log_unresolved_path(&format!(".mat {path} ({e:#})"));
            if std::env::var_os("WTS_VERBOSE").is_some() {
                eprintln!("material {path}: {e:#}");
            }
            let lower = file.to_ascii_lowercase();
            let is_ground = lower.contains("/terrain/")
                || lower.contains("/bezier")
                || lower.contains("shoulder")
                || lower.contains("grass")
                || lower.contains("sand")
                || lower.contains("desert")
                || lower.contains("dirt");
            let is_road = lower.contains("/road/")
                || lower.contains("asphalt")
                || lower.contains("curb");
            let is_building = lower.contains("building") || lower.contains("/prefab/");
            if is_ground || is_road || is_building {
                let lin = |v: u32| ((v & 0xff) as f32 / 255.0).powf(2.2);
                let fallback_tint = if is_road {
                    FALLBACK_ASPHALT
                } else if is_building {
                    FALLBACK_BUILDING
                } else {
                    FALLBACK_DESERT_SAND
                };
                let tint = hex
                    .and_then(|h| u32::from_str_radix(h, 16).ok())
                    .map_or(fallback_tint, |c| [lin(c >> 16), lin(c >> 8), lin(c)]);
                MaterialInfo {
                    flags: if is_ground { crate::gpu_types::MAT_TERRAIN } else { 0 },
                    tint,
                    texture: None,
                    hidden: false,
                    kind: FX_DIF,
                    layers: [None, None],
                    nmap: None,
                    nmap_uv: 0,
                    height: None,
                    height_k: 0.0,
                    add_ambient: 0.0,
                    specular: [0.0; 3],
                    shininess: 1.0,
                    k: [0; 3],
                }
            } else {
                MaterialInfo::hidden()
            }
        }
    }
}

/// [`material_info`] of a material already in hand. `hex` is the `rrggbb` of
/// the name's suffix, if it has one (sRGB).
pub fn material_info_of(m: &Mat, hex: Option<&str>) -> MaterialInfo {
    let lin = |v: u32| ((v & 0xff) as f32 / 255.0).powf(2.2);
    let color = hex.and_then(|h| u32::from_str_radix(h, 16).ok()).map_or([1.0; 3], |c| [lin(c >> 16), lin(c >> 8), lin(c)]);
    let d = m.diffuse();
    let class = match m.class() {
        MaterialClass::AlphaTest => MAT_CUTOUT,
        MaterialClass::Blend => MAT_BLEND,
        MaterialClass::Water => MAT_WATER,
        MaterialClass::Hidden | MaterialClass::Opaque => 0,
    };
    // `billboard` (with or without `asafew`) always rejects at alpha < 0.05 (specs/effects/asafew.md 2).
    let class = if class == 0 && m.effect.contains(".billboard") { MAT_CUTOUT } else { class };
    let veg = if is_vegetation(&m.effect, m.base_texture()) { MAT_VEG } else { 0 };
    // Effects without a `.shadow` token have no shadow-map program in stock (specs/terrain-edges.md 4); the sector loader
    // turns this into MAT_NOCAST for ground meshes only.
    let veg = veg | if m.effect.split('.').any(|p| p == "shadow") { 0 } else { crate::gpu_types::MAT_NO_SHADOW_FX };
    let (kind, slots) = effect_kind(&m.effect);
    let one = |k: &str, d: f32| m.attribute(k).and_then(|v| v.first().copied()).unwrap_or(d);
    // Only effects with a `spec` part, and leaves, have a highlight (docs/materials.md section 4).
    let has_spec = kind == FX_LEAVES || m.effect.split('.').any(|p| p == "spec");
    let specular = match m.attribute("specular") {
        Some(v) if has_spec && v.len() >= 3 => [v[0], v[1], v[2]],
        _ => [0.0; 3],
    };
    // Night light (docs/day-night.md): textures that shine by their alpha, and quads that
    // only add light. The second kind is hidden by day in the shader, not left out here.
    let e = m.effect.as_str();
    let light = (e.contains("light.tex") || e.contains("lightmap.night")) && m.base_texture().is_some();
    let glow = if e.contains(".lum") || e.starts_with("eut2.building") { MAT_GLOW } else { 0 };
    let class = if light { MAT_BLEND | MAT_LIGHT } else { class | glow };
    // Sign text is blended (smooth glyph edges); images and frames are cut out so they hide
    // each other by depth. The distance field's range is twice the padding in `aux[0]`
    // (width, height, padding), carried where other effects keep their shininess.
    let class = match kind {
        FX_MSDF => MAT_BLEND,
        FX_SIGN => MAT_CUTOUT,
        _ => class,
    };
    let range = m.attribute("aux").or_else(|| m.attribute("aux[0]")).and_then(|v| v.get(2).copied()).filter(|p| *p > 0.0).map_or(5.5, |p| 2.0 * p);
    let specular = if kind == FX_MSDF || kind == FX_SIGN { [0.0; 3] } else { specular };
    // Glass: the tint and its opacity for the blend (as `truck_model.rs` packs vehicle glass; SCS Blender
    // Tools eut2/glass/__init__.py). Its reflection is left off: the material names its own reflection
    // cube (`texture_reflection`), which is not read yet, and the sky stood in too bright (a price
    // totem.s black boxes went gray; stock shows them black).
    // It has a highlight though its name carries no `spec` part.
    let three = |k: &str, d: [f32; 3]| m.attribute(k).filter(|v| v.len() >= 3).map_or(d, |v| [v[0], v[1], v[2]]);
    let (k, specular) = if kind == FX_GLASS {
        let tint = three("glass_tint_color", three("tint", [1.0; 3]));
        let opacity = m.attribute("glass_tint_opacity").or_else(|| m.attribute("tint_opacity")).and_then(|v| v.first().copied()).unwrap_or(0.0);
        let fresnel = m.attribute("fresnel").filter(|v| v.len() >= 2).map_or([0.07, 0.9], |v| [v[0], v[1]]);
        (crate::gpu_types::pack_env([0.0; 3], 0, fresnel, [tint[0], tint[1], tint[2], opacity]), three("specular", [0.0; 3]))
    } else if kind == FX_WEIGHT_TG {
        // Tile sizes (m) of the two layers: `texgen_0_gen`, `texgen_1_gen` (the first number of each).
        let tile = |k: &str| m.attribute(k).and_then(|v| v.first().copied()).filter(|t| *t > 0.0).unwrap_or(8.0);
        ([0, tile("texgen_0_gen").to_bits(), tile("texgen_1_gen").to_bits()], specular)
    } else {
        ([0; 3], specular)
    };
    // The `mult` blend flavor (SCS Blender Tools `shader.py`, flavors/blend_mult.py): a part `mult`
    // that is not the start of a `mult.dif` layer. Only on blended materials; the shader has the rule.
    let mult = {
        let p: Vec<&str> = m.effect.split('.').collect();
        let flavor = p.iter().enumerate().any(|(i, x)| *x == "mult" && p.get(i + 1) != Some(&"dif"));
        if flavor && class & MAT_BLEND != 0 { MAT_MULT } else { 0 }
    };
    // Single-layer `heightmap` ground (effects/heightmap.md 6): the bump normal from the height texture. Height step
    // (range max - min) over the world-to-uv scale: `heightmap_world_to_uv_scale` when both are above 0, else
    // `texgen_0_gen` when both are above 0, else 3 m (heightmap.md 7). The two-layer effect uses its heights for the blend.
    let height = (height_bump_on() && kind != FX_WEIGHT_TG && m.effect.split('.').any(|p| p == "heightmap"))
        .then(|| m.texture("texture_heightmap"))
        .flatten()
        .and_then(|t| {
            let pair = |k: &str| m.attribute(k).filter(|v| v.len() >= 2 && v[0] > 0.0 && v[1] > 0.0).map(|v| v[0]);
            let s = pair("heightmap_world_to_uv_scale").or_else(|| pair("texgen_0_gen")).unwrap_or(3.0);
            let range = m.attribute("heightmap_height_range").filter(|v| v.len() >= 2)?;
            Some((t.to_string(), (range[1] - range[0]) / s))
        });
    let base_tex_l = m.base_texture().unwrap_or("").to_ascii_lowercase();
    let is_decal = m.effect.contains("decal") || class & (MAT_BLEND | MAT_CUTOUT) != 0;
    let is_asphalt_road = !is_decal
        && (base_tex_l.contains("asphalt")
            || base_tex_l.contains("tarmac")
            || base_tex_l.contains("bitumen"))
        && !base_tex_l.contains("line")
        && !base_tex_l.contains("mark")
        && !base_tex_l.contains("stripe")
        && !base_tex_l.contains("arrow")
        && !base_tex_l.contains("crosswalk")
        && !base_tex_l.contains("curb")
        && !base_tex_l.contains("sidewalk")
        && !base_tex_l.contains("concrete");
    let road_scale = if is_asphalt_road { 0.68 } else { 1.0 };
    let is_terrain_tex = base_tex_l.contains("/terrain/")
        || base_tex_l.contains("desert")
        || base_tex_l.contains("sand")
        || base_tex_l.contains("dirt")
        || base_tex_l.contains("grass")
        || base_tex_l.contains("shoulder");
    let is_building_tex = base_tex_l.contains("building")
        || base_tex_l.contains("/prefab/")
        || m.effect.contains(".building");
    let raw_tint = [
        d[0] * color[0] * road_scale,
        d[1] * color[1] * road_scale,
        d[2] * color[2] * road_scale,
    ];
    let tint_max = raw_tint[0].max(raw_tint[1]).max(raw_tint[2]);
    let tint = if (is_terrain_tex || is_asphalt_road || is_building_tex)
        && (m.base_texture().is_none() || tint_max < 0.04)
    {
        if is_asphalt_road {
            FALLBACK_ASPHALT
        } else if is_building_tex {
            FALLBACK_BUILDING
        } else {
            FALLBACK_DESERT_SAND
        }
    } else {
        raw_tint
    };
    let final_class = if is_terrain_tex && (class & MAT_CUTOUT != 0) && m.base_texture().is_none() {
        class & !MAT_CUTOUT
    } else {
        class
    };
    MaterialInfo {
        flags: final_class | veg | mult | if hex == Some("detail") { crate::gpu_types::MAT_DETAIL } else { 0 } | if m.effect.contains("decal") { MAT_DECAL } else { 0 },
        tint,
        texture: m.base_texture().map(str::to_string),
        hidden: if is_terrain_tex || is_asphalt_road { false } else { matches!(m.class(), MaterialClass::Hidden) && !light },
        kind,
        layers: slots.map(|s| if s.is_empty() { None } else { m.texture(s).map(str::to_string) }),
        // Normal maps (behaviour specs effects/tsnmap.md, tsnmapuv.md); `tsnmapuv` reads UV set 1.
        nmap: if nmap_on() && ["tsnmap", "tsnmapuv", "tsnmapcalc"].iter().any(|f| m.effect.split('.').any(|p| p == *f)) { m.texture("texture_nmap").map(str::to_string) } else { None },
        nmap_uv: u32::from(m.effect.split('.').any(|p| p == "tsnmapuv")),
        height: height.as_ref().map(|h| h.0.clone()),
        height_k: height.map_or(0.0, |h| h.1),
        add_ambient: one("add_ambient", 0.0),
        specular,
        shininess: if kind == FX_MSDF { range } else { one("shininess", 1.0) },
        k,
    }
}

/// Loads every material and its textures (cooked through the cache) on the jobs.
fn resolve(vfs: &Vfs, jobs: &Jobs, cache: &Cache, paths: &[String]) -> Vec<MaterialDesc> {
    wts_trace::zone!("materials");
    jobs.map(paths, 1, &|p| {
        let i = material_info(vfs, p);
        if i.hidden {
            return MaterialDesc { hidden: true, tint: [1.0; 3], ..Default::default() };
        }
        let texture = i
            .texture
            .as_deref()
            .and_then(|t| cache_texture_checked(vfs, cache, p, t));
        let layers = [0, 1].map(|l| {
            i.layers[l]
                .as_deref()
                .and_then(|t| cache_texture_checked(vfs, cache, p, t))
        });
        let kind = i.settled_kind(layers[0].is_some());
        let nmap = i
            .nmap
            .as_deref()
            .and_then(|t| cache_texture_checked(vfs, cache, p, t));
        let height = i
            .height
            .as_deref()
            .and_then(|t| cache_texture_checked(vfs, cache, p, t));
        let mut tint = i.tint;
        if texture.is_none() && tint.iter().all(|&c| c <= 0.001) {
            let lower = format!("{} {}", p, i.texture.as_deref().unwrap_or("")).to_ascii_lowercase();
            tint = if lower.contains("/road/")
                || lower.contains("asphalt")
                || lower.contains("curb")
                || lower.contains("tarmac")
            {
                FALLBACK_ASPHALT
            } else if lower.contains("/terrain/")
                || lower.contains("desert")
                || lower.contains("sand")
                || lower.contains("dirt")
                || lower.contains("grass")
                || lower.contains("shoulder")
            {
                FALLBACK_DESERT_SAND
            } else {
                FALLBACK_BUILDING
            };
        }
        if std::env::var_os("WTS_MATDUMP").is_some() {
            let t = texture.as_ref().map(|t| format!("{}x{} {:?} srgb {}", t.width, t.height, t.format, t.srgb)).unwrap_or_else(|| "NONE".into());
            eprintln!("mat {p} | tint {:?} | tex {:?} {t}", tint, i.texture);
            eprintln!("    kind {kind} layers {:?} add_ambient {} specular {:?} shininess {}", layers.iter().map(Option::is_some).collect::<Vec<_>>(), i.add_ambient, i.specular, i.shininess);
        }
        MaterialDesc { flags: i.flags, tint, texture, hidden: false, shading: Shading { kind, layers, nmap, nmap_uv: i.nmap_uv, height_k: if height.is_some() { i.height_k } else { 0.0 }, height, add_ambient: i.add_ambient, specular: i.specular, shininess: i.shininess, k: i.k } }
    })
}

/// One material as the renderer needs it.
#[derive(Clone, Default)]
pub struct MaterialDesc {
    /// `MAT_*` bits.
    pub flags: u32,
    pub tint: [f32; 3],
    pub texture: Option<Arc<CookedTexture>>,
    /// Draws with this material are left out.
    pub hidden: bool,
    /// Effect formula, extra layers and light attributes.
    pub shading: Shading,
}

/// Trees, bushes and grass: the `leaves` and `billboard` effects (named on the
/// SCS modding wiki), or a base texture kept under a `vegetation` folder (trunks).
fn is_vegetation(effect: &str, texture: Option<&str>) -> bool {
    effect.contains(".leaves") || effect.contains(".billboard") || texture.is_some_and(|t| t.contains("/vegetation/") && !t.contains("/decal/"))
}

/// The whole scene with 64-bit world positions split into two floats per
/// instance. For the static scene of `Renderer::set_scene`.
pub fn flatten(scene: &Scene, vfs: &Vfs, jobs: &Jobs, cache: &Cache) -> Flat {
    let mut materials = resolve(vfs, jobs, cache, &scene.materials);
    wts_trace::zone!("flatten");
    let draws = ground_casts_none(scene, &mut materials, &scene.draws);
    assemble(&scene.meshes, &scene.instances, &draws, &materials, None)
}

/// Terrain, road and sidewalk ground casts no sun shadow (spec terrain-edges.md 4): a draw of such a generated mesh whose
/// effect has no `.shadow` token takes a copy of its material with `MAT_NOCAST`, as the sector loader does for `ots play`
/// (`wts-app` fly.rs). Returns the draws with their materials moved; the copies are pushed onto `materials`.
pub fn ground_casts_none(scene: &Scene, materials: &mut Vec<MaterialDesc>, draws: &[wts_world::Draw]) -> Vec<wts_world::Draw> {
    use wts_world::MeshClass;
    let mut copies: HashMap<u32, u32> = HashMap::new();
    draws
        .iter()
        .map(|d| {
            let class = d.mesh.checked_sub(scene.first_generated_mesh).and_then(|g| scene.generated_classes.get(g as usize));
            let is_terrain = matches!(class, Some(MeshClass::Terrain | MeshClass::Patch));
            let ground = matches!(class, Some(MeshClass::Terrain | MeshClass::Road | MeshClass::Sidewalk | MeshClass::Patch));
            let add_nocast = ground && materials[d.material as usize].flags & crate::gpu_types::MAT_NO_SHADOW_FX != 0;
            let add_terrain = is_terrain && materials[d.material as usize].flags & crate::gpu_types::MAT_TERRAIN == 0;
            if !add_nocast && !add_terrain {
                return *d;
            }
            let key_flag = if add_terrain { d.material | (1u32 << 31) } else { d.material };
            let material = *copies.entry(key_flag).or_insert_with(|| {
                let mut m = materials[d.material as usize].clone();
                if add_nocast {
                    m.flags |= crate::gpu_types::MAT_NOCAST;
                }
                if add_terrain {
                    m.flags |= crate::gpu_types::MAT_TERRAIN;
                }
                materials.push(m);
                materials.len() as u32 - 1
            });
            wts_world::Draw { material, ..*d }
        })
        .collect()
}

/// The scene for the ID view of `ots parity --ids`: every distinct (mesh, submesh, material) of the
/// draws gets a material slot of its own (a copy of the material), so the material index a pixel
/// shows names the draw. Returns the flat scene and, per slot, `(mesh, submesh, scene material)`.
pub fn flatten_ids(scene: &Scene, vfs: &Vfs, jobs: &Jobs, cache: &Cache) -> (Flat, Vec<(u32, u32, u32)>) {
    let mut base = resolve(vfs, jobs, cache, &scene.materials);
    let ground = ground_casts_none(scene, &mut base, &scene.draws);
    let mut slots: HashMap<(u32, u32, u32), u32> = HashMap::new();
    let (mut keys, mut materials) = (Vec::new(), Vec::new());
    let draws: Vec<wts_world::Draw> = scene
        .draws
        .iter()
        .zip(&ground)
        .map(|(d, g)| {
            let slot = *slots.entry((d.mesh, d.submesh, d.material)).or_insert_with(|| {
                keys.push((d.mesh, d.submesh, d.material));
                materials.push(base[g.material as usize].clone());
                keys.len() as u32 - 1
            });
            wts_world::Draw { material: slot, ..*d }
        })
        .collect();
    (assemble(&scene.meshes, &scene.instances, &draws, &materials, None), keys)
}

/// One sector's scene for `Renderer::add_chunk`: instance positions are stored
/// relative to the sector origin (subtracted in 64-bit), so no absolute
/// 32-bit world position reaches the GPU.
pub fn flatten_chunk(scene: &Scene, sector: SectorId, vfs: &Vfs, jobs: &Jobs, cache: &Cache) -> Flat {
    let materials = resolve(vfs, jobs, cache, &scene.materials);
    wts_trace::zone!("flatten chunk");
    assemble(&scene.meshes, &scene.instances, &scene.draws, &materials, Some(sector.origin()))
}

/// Flattens meshes, instances, draws and materials into GPU arrays. With an
/// `origin`, instance positions are stored as `position - origin` in 32-bit
/// (chunk content); without, as two 32-bit halves of the 64-bit position.
pub fn assemble(meshes: &[Arc<CookedMesh>], instances: &[wts_world::Instance], draws: &[wts_world::Draw], materials: &[MaterialDesc], origin: Option<DVec3>) -> Flat {
    let mut f = Flat::default();
    let mut tex_ids: HashMap<*const CookedTexture, u32> = HashMap::new();
    for m in materials {
        let mut id = |t: &Arc<CookedTexture>| {
            *tex_ids.entry(Arc::as_ptr(t)).or_insert_with(|| {
                f.textures.push(t.clone());
                f.textures.len() as u32 - 1
            })
        };
        let tex = m.texture.as_ref().map(&mut id);
        let layers = [0, 1].map(|l| m.shading.layers[l].as_ref().map(&mut id).unwrap_or(NO_TEXTURE));
        if tex.is_none() {
            f.missing_textures += 1;
        }
        let s = &m.shading;
        let nmap = s.nmap.as_ref().map(&mut id).unwrap_or(NO_TEXTURE);
        let height = s.height.as_ref().map(&mut id).unwrap_or(NO_TEXTURE);
        f.materials.push(Material {
            m: [tex.unwrap_or(NO_TEXTURE), m.flags, layers[0], layers[1]],
            tint: [m.tint[0], m.tint[1], m.tint[2], s.add_ambient],
            k: [s.kind, s.k[0], s.k[1], s.k[2]],
            spec: [s.specular[0], s.specular[1], s.specular[2], s.shininess.max(1.0)],
            n: [nmap, if nmap == NO_TEXTURE { 0 } else { s.nmap_uv }, height, if height != NO_TEXTURE { s.height_k.to_bits() } else { 0 }],
        });
    }
    // Meshes, one after another.
    struct Base {
        vertex: u32,
        index: u32,
        meshlet: u32,
        mv: u32,
        mt: u32,
    }
    let mut bases = Vec::with_capacity(meshes.len());
    for m in meshes {
        bases.push(Base {
            vertex: (f.vertices.len() / 24) as u32,
            index: f.indices.len() as u32,
            meshlet: (f.meshlets.len() / 48) as u32,
            mv: f.meshlet_vertices.len() as u32,
            mt: f.meshlet_triangles.len() as u32,
        });
        f.vertices.extend_from_slice(bytemuck::cast_slice(&m.vertices));
        // The extras (colour, UV sets 1 and 2) follow the vertices: one row per vertex, or packed
        // per submesh (`shared::extras_bits` gives each draw its place).
        if crate::shared::extras_rows(m) != 0 {
            f.vertices.extend_from_slice(bytemuck::cast_slice(&m.extras));
        }
        f.indices.extend_from_slice(&m.indices);
        f.meshlets.extend_from_slice(bytemuck::cast_slice(&m.meshlets));
        f.meshlet_vertices.extend_from_slice(&m.meshlet_vertices);
        f.meshlet_triangles.extend_from_slice(&m.meshlet_triangles);
    }
    for i in instances {
        let b = i.basis;
        let len = |c: [f32; 3]| (c[0] * c[0] + c[1] * c[1] + c[2] * c[2]).sqrt();
        let scale = len(b[0]).max(len(b[1])).max(len(b[2]));
        let (hi, lo) = match origin {
            Some(o) => {
                let p = (DVec3::from_array(i.position) - o).as_vec3();
                ([p.x, p.y, p.z, scale], [0.0; 4])
            }
            None => {
                let (hx, lx) = split(i.position[0]);
                let (hy, ly) = split(i.position[1]);
                let (hz, lz) = split(i.position[2]);
                ([hx, hy, hz, scale], [lx, ly, lz, 0.0])
            }
        };
        f.instances.push(Instance { hi, lo, c0: [b[0][0], b[0][1], b[0][2], 0.0], c1: [b[1][0], b[1][1], b[1][2], 0.0], c2: [b[2][0], b[2][1], b[2][2], 0.0] });
    }
    for d in draws {
        let mat = &materials[d.material as usize];
        if mat.hidden {
            f.hidden_draws += 1;
            continue;
        }
        if mat.flags & MAT_VEG != 0 {
            f.vegetation_draws += 1;
        }
        let base = &bases[d.mesh as usize];
        let s = &meshes[d.mesh as usize].submeshes[d.submesh as usize];
        let mut item = DrawItem {
            a: [d.instance, d.material, base.vertex + s.vertex_base, base.index],
            b: [base.meshlet, base.mv, base.mt, s.lod_count.max(1) | crate::shared::extras_bits(&meshes[d.mesh as usize], d.submesh as usize)],
            sphere: [s.center[0], s.center[1], s.center[2], s.radius],
            ..Default::default()
        };
        for (l, lod) in s.lods.iter().enumerate().take(4) {
            item.lods[l] = [lod.first_index, lod.index_count, lod.first_meshlet, lod.meshlet_count];
            item.lod_error[l] = lod.error;
        }
        f.draws.push(item);
    }
    f
}


#[cfg(test)]
mod tests {
    use super::*;

    fn info(tex: &str) -> MaterialInfo {
        MaterialInfo { hidden: false, texture: Some(tex.to_string()), tint: [0.25; 3], specular: [0.5; 3], shininess: 30.0, ..MaterialInfo::hidden() }
    }

    #[test]
    fn a_ground_pair_takes_b_as_its_over_layer() {
        assert_eq!(ground_pair("/umatlib/a.mat+/umatlib/b.mat"), Some(("/umatlib/a.mat", "/umatlib/b.mat")));
        assert_eq!(ground_pair("/umatlib/a.mat#eccaca"), None);
        let p = ground_pair_info(info("/a.tobj"), &info("/b.tobj"));
        assert_eq!((p.kind, p.texture.as_deref(), p.layers[0].as_deref()), (FX_GROUND2, Some("/a.tobj"), Some("/b.tobj")));
        assert_eq!(p.k, [crate::gpu_types::pack_paint([0.25; 3]), crate::gpu_types::pack_paint([0.5; 3]), 30.0f32.to_bits()]);
        assert_eq!(MaterialInfo::settled(FX_GROUND2, false), FX_DIF);
        // B that will not load: A alone.
        assert_eq!(ground_pair_info(info("/a.tobj"), &MaterialInfo::hidden()).kind, FX_DIF);
    }
}
