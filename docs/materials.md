# Material effects: what each one computes

This is the reference our material shaders are written from. It says, for each SCS material
effect, which textures and attributes it reads, how it uses vertex color, and the final color
as math. Section 6 lists where our renderer differs today. Section 7 lists what these sources
cannot tell us.

## 1. Sources and rules

- **BT**: SCS Blender Tools, GPL-2.0-or-later, published by SCS on GitHub, read at commit
  `34dff52` (2023-10-25). Every path below is relative to
  `addon/io_scs_tools/internals/shaders/` in that repository. Default attribute values come
  from `addon/io_scs_tools/shader_presets.txt`.
- **Wiki**: <https://modding.scssoft.com/wiki/Documentation/Tools/SCS_Blender_Tools/Supported_shaders>
  and, for lamps,
  <https://modding.scssoft.com/wiki/Documentation/Tools/SCS_Blender_Tools/Materials/Lamp_system>.
- **Counts**: effect names counted over the cooked ATS material cache (59,122 materials, 421
  distinct effect names, world definitions only, so vehicle effects are undercounted).

Clean room: the formulas here are our own restatement of what the node graphs compute. No
Blender Tools source text is copied. A GLSL shader written from this page cites the BT file
named in the effect's "Source" line.

BT is a preview of the game shaders, built for Blender's viewport. Where it says it skips
something the game does, this page says so. Anything marked **unknown** needs a frame capture
(section 7).

Notation used in every formula:

```text
base, over, mult, mask ...  texel of that texture slot; .rgb color, .a alpha
vc        stored vertex color rgb (0..1, as in the file)     vc2 = 2 * vc
va        stored vertex alpha                                va2 = 2 * va
N, V, L   unit surface normal, direction to eye, direction to sun
sat(x)    clamp to 0..1          mix(a, b, t) = a + (b - a) * t
diffuse, specular, shininess, add_ambient, env_factor, tint, aux[n] ...  material attributes
sun_amb, sun_dif, sun_spec, sun_env   light values of the current sun profile
```

## 2. Which effects matter (ATS, cooked world materials)

An effect name is a base plus flavor suffixes: `eut2.dif.spec.tsnmapuv.asafew.a.rfx` is base
`dif.spec` with flavors `tsnmapuv`, `asafew` and `a`.

| Materials | Effect family | In BT | Section |
|---:|---|---|---|
| 20,707 | `dif.spec.amod.dif.spec` (14,675 with `tsnmapuv` alone) | no | 4.31 |
| 10,562 | `baked`, `baked.spec`, `baked.spec.add.env` (with `.day`) | no | 4.31 |
| about 9,900 | `dif.spec` (2,841 of them `decal.over`) | yes | 4.2 |
| 1,974 | `leaves` | no | 4.31 |
| about 1,800 | `dif.spec.mult.dif.spec.iamod.dif.spec` | yes | 4.13 |
| about 1,500 | `dif.spec.add.env` | yes | 4.4 |
| about 1,300 | `dif.spec.weight` (most with `tg0`, `heightmap` or `tsnmapcalc`) | yes | 4.3 |
| about 1,170 | `dif.spec.mult.dif.spec` | yes | 4.12 |
| about 1,030 | `dif.spec.weight.weight.dif.spec.weight` | yes | 4.14 |
| 854 + 150 | `lightmap.night`, `lightmap.day` | night only | 4.9 |
| 798 | `dif.spec.mult.dif.iamod.dif.add.env` | no | 4.31 |
| about 750 | `building.*` (`day`, `night`, `lvcol`, `add.env`) | day only | 4.10 |
| 412 | `retroreflective` | yes | 4.24 |
| 267 | `interior.curtain.lit` | no | 4.31 |
| 200 + 101 | `dif.lum`, `dif.lum.spec` | yes | 4.5 |
| about 195 | `glass` | yes | 4.18 |
| 149 | `unlit.vcol.tex` | yes | 4.26 |
| 116 | `dif.anim` | yes | 4.22 |
| 118 | `water` | yes | 4.20 |
| 91 | `billboard` | no | 4.31 |
| 55 | `window.day`, `window.night`, `window.lit` | `lit` only | 4.11 |
| 52 | `lamp`, `lamp.add.env` | yes | 4.7 |
| 43 | `shadowonly` | yes | 4.28 |
| 29 | `light.tex` | yes | 4.8 |

Texture slots across all materials: `texture_base` 58,999, `texture_nmap` 32,139,
`texture_over` 30,819, `texture_mask` 28,097, `texture_reflection` 9,450, `texture_lightmap`
5,868, `texture_mult` 4,537, `texture_iamod` 2,692, `texture_heightmap` 1,185,
`texture_nmap_over` 1,007.

The three largest families that BT does not model (`amod`, `baked`, `leaves`) are 55% of all
ATS world materials. That is the main limit of this page.

## 3. Shared building blocks

### 3.1 Vertex color

Source: `eut2/std_node_groups/vcolor_input_ng.py`.

The stored vertex color is used as stored, with no gamma step. Effects multiply it by 2, so a
stored 0.5 leaves the texture unchanged, lower values darken and higher values brighten up to
2x. Vertex alpha gets the same 2x.

```text
vc2 = 2 * vc        va2 = 2 * va
```

The wiki agrees without stating the factor: blend effects driven by vertex alpha use 0 and
0.5 as their two end points.

### 3.2 Lighting

Source: `eut2/std_node_groups/lighting_evaluator_ng.py`.

```text
NdotL    = dot(N, L)
dif_l    = sun_amb + sun_dif * max(0, NdotL)
H        = normalize(V + L)
spec_l   = sun_spec * max(0, dot(N, H))^shininess * sat(10 * NdotL)
```

With the `flat` flavor: `dif_l = sun_amb + 0.4 * sun_dif` and `spec_l = 0`.

BT's preview light values are ambient 0.3, diffuse 0.9, specular 0.5, env 1.0, noted in BT as
taken from the game's default light settings. The game drives all four from the sun profile
of the current time and weather (section 7).

### 3.3 Composition

Source: `eut2/std_node_groups/compose_lighting_ng.py`.

Each lit effect fills in four inputs: diffuse color `Cd`, specular color `Cs`, environment
color `Ce` (zero unless the effect has `add.env`) and alpha `A`.

```text
rgb   = Cd * (dif_l + add_ambient * sun_amb) + Cs * spec_l + Ce
alpha = A
```

`add_ambient` adds a second helping of ambient light. It is how a material is made to look
less shadowed on its dark side.

### 3.4 Environment reflection (`add.env`)

Sources: `eut2/std_passes/add_env.py`, `eut2/std_node_groups/add_env_ng.py`,
`refl_normal_ng.py`, `fresnel_legacy_ng.py`, `fresnel_schlick_ng.py`.

```text
R       = reflect(-V, N)
F_old   = sat((1 - dot(N, R)) * fresnel.y + fresnel.x)          attribute fresnel = (bias, scale), usual value (0.2, 0.9)
F_new   = sat((1 - dot(N, R))^5 * (1 - bias) + bias)            Schlick; used by glass, truckpaint, window.lit
Ce      = cube(texture_reflection, R).rgb * env_factor * specular * mask_a * weight * F * sun_env * strength
```

- `mask_a` is the same alpha that scales specular in the effect (base alpha for `dif.spec`).
- `weight` is 1 unless the effect says otherwise (`vc2` in the weight variants).
- `strength` is 1 unless the effect says otherwise.
- `indenv` flavor: drop the `specular` factor. `nofresnel` effect: `F = 1`.
- The game multiplies in one more global factor from the sun profile. BT names it but fixes it
  at 1.

### 3.5 Luminance value `L(aux[5])`

Source: `eut2/parameters.py`. `aux[5]` holds (boost, unused) for emissive effects.

```text
boost < 0      L = |boost|
boost = 0      nits = 50
otherwise      nits = boost
nits <= 50     L = 0.25 * nits / 50
nits > 50      p = 0.5 + 0.5 * sat(log2(nits / 50) / 10),   L = p * p
```

This is BT's mapping of an HDR value into its preview range. The game's own HDR scale is
**unknown**.

### 3.6 Alpha remap

Source: `eut2/std_node_groups/alpha_remap_ng.py`, `flavors/asafew.py`.

Specular effects read `spec_a = sat(base.a * f1 + f2)` with `f1 = 1`, `f2 = 0`. The `asafew`
flavor changes that so one alpha channel carries both cutout and specular:

```text
spec_a = sat((base.a - 0.125) / 0.875)        base.a below 0.125 (32 of 255) is the cutout range
```

## 4. Effects

Each entry lists textures, attributes, vertex color use and the formula. "Std attributes"
means `diffuse`, `specular`, `shininess`, `add_ambient`. In BT `reflection` and `shadow_bias`
change nothing visible, and `queue_bias` only changes draw order. Unless noted, base uses UV
set 0.

### 4.1 `dif`

Source: `eut2/dif/__init__.py`. Textures: `texture_base`. Std attributes.
Flavors: `flat`, `shadow`, `paint`, `tg0`, `a`, `decal`, `over`/`mult`/`add`.

```text
Cd = diffuse * vc2 * base.rgb
Cs = specular
A  = base.a * va2
```

Vertex color tints and darkens the texture. Alpha only matters with `a` or a blend flavor.

### 4.2 `dif.spec`

Source: `eut2/dif_spec/__init__.py`. As `dif`, plus flavors `tsnmap*` and `asafew`.

```text
Cd = diffuse * vc2 * base.rgb
Cs = specular * spec_a              spec_a from 3.6 (base alpha is the specular map)
A  = base.a * va2
```

### 4.3 `dif.spec.weight`

Source: `eut2/dif_spec_weight/__init__.py`. Mostly roads and terrain.

```text
Cd = diffuse * vc2 * base.rgb
Cs = specular * spec_a * vc2        vertex color also weights the highlight
A  = base.a * va2
```

`dif.spec.weight.add.env` (`eut2/dif_spec_weight_add_env/__init__.py`) adds 3.4 with
`weight = vc2`.

### 4.4 `dif.spec.add.env`

Source: `eut2/dif_spec_add_env/__init__.py`, and `nofresnel.py` for the variant.
Textures: `texture_base`, `texture_reflection` (cube). Attributes: std, `env_factor`,
`fresnel`.

```text
Cd, Cs, A as dif.spec
Ce = cube(R).rgb * env_factor * specular * base.a * F_old * sun_env
```

### 4.5 `dif.lum` and `dif.lum.spec`

Sources: `eut2/dif_lum/__init__.py`, `eut2/dif_lum_spec/__init__.py`,
`eut2/std_passes/lum.py`. Attributes: std, `aux[5]`. Flavor `lvcol`.

```text
lit  = dif (or dif.spec) result
rgb  = lit.rgb + base.rgb * base.a^2 * L(aux[5])
       with lvcol: the added term is also multiplied by vc2 * va2
A    = lit alpha
```

Base alpha is the glow mask: where it is 1 the texture shines by itself. The wiki words it as
a blend from the lit result toward the raw texture by base alpha, for night lighting.

### 4.6 `sign`

Source: `eut2/sign/__init__.py`. Same math as `dif` in BT. The wiki says the game also makes it
answer to the player's headlights; that part is **unknown**.

### 4.7 `lamp` and `lamp.add.env`

Sources: `eut2/lamp/__init__.py`, `eut2/lamp/add_env.py`,
`eut2/std_node_groups/lampmask_mixer_ng.py`, wiki Lamp system page.
Textures: `texture_base` (UV 0), `texture_mask` (UV 1). Std attributes; `env_factor` and
`fresnel` with `add.env`.

```text
lit  = dif.spec result (or dif.spec.add.env)
m    = mask texel at UV 1
on   = sum over lamp kinds k of  state_k * channel_k(m) * tile_k(UV1)
rgb  = lit.rgb + base.rgb * on            (BT decodes the mask with a 2.2 power first)
```

`tile_k` is 1 when floor(UV1.x) equals the tile for that lamp and 0 otherwise.

| UV1.x tile | Vehicle meaning |
|---|---|
| 0 | front left |
| 1 | front right |
| 2 | rear left |
| 3 | rear right |
| 4 | middle (DRL) |

| Mask channel | Front tiles | Rear tiles |
|---|---|---|
| R | turn signal of that side | turn signal of that side |
| G | high beam | brake |
| B | low beam (DRL on tile 4) | reverse |
| A | parking lights | parking lights |

Auxiliary lamps: R is the dim beam, G the full beam; tile 0 white, tile 1 orange.
Traffic lights: the alpha channel, tile 0 red, tile 1 yellow, tile 2 green. BT reads the mask
alpha here while the wiki text says base alpha; check on a real traffic light model.

Every `state_k` is 0 in BT until its user ticks a box. Nothing in BT says how the game sets
them. Without lamp state a `lamp` surface is plain `dif.spec`: dark glass.

### 4.8 `light.tex`

Source: `eut2/light_tex/__init__.py`. A flat quad that fakes a pool of light on the surface
under it. Wiki: always on, day and night.

```text
rgb   = diffuse * vc2 * base.rgb       unlit, no sun or ambient term; the game adds it to the frame
A     = luminance of base.rgb          BT stand-in for the additive draw: normal blend by this alpha
```

`aux[0]` is a depth offset toward the eye; BT skips it. In the game `shininess` scales how
much the pool also brightens reflections; BT skips that too. The preset carries `aux[5]`, so
the game most likely scales the result by `L(aux[5])` as in 4.26; BT does not.

### 4.9 `lightmap.night`

Source: `eut2/lightmap/night.py`. Same math as `light.tex`, drawn only at night (wiki).
`lightmap.day` is not in BT or the wiki: **unknown**, by name the daytime pair.

### 4.10 `building.day`, `building.lvcol.day`, `building.add.env.day`

Sources: `eut2/building/day.py`, `lvcol_day.py`, `add_env_day.py`.

```text
day:    building.day, building.lvcol.day  = dif.spec          building.add.env.day = dif.spec.add.env
night:  all three                         = dif.lum.spec      (wiki; no BT graph)
lvcol:  by day vc2 multiplies the specular term; by night it multiplies the glow term
```

`aux[5]` is the night glow strength and is not used by day. The game swaps `.day` and
`.night` materials by itself; the hour it does so is **unknown**.

### 4.11 `window.lit`, `window.day`, `window.night`

Source: `eut2/window/lit.py` (BT has only `lit`). Textures: `texture_base` (interior picture),
`texture_reflection`, `texture_lightmap` (UV 1). Attributes: std, `fresnel`.

```text
uv'  = uv + view-angle offset        fake room depth: the picture slides as the eye moves, step 1/512 per half tile
Cd   = diffuse * vc2 * base(uv').rgb
Cs   = specular                      not scaled by alpha
Ce   = 3.4 with F_new (bias 0.14)
rgb  = lit + diffuse * base(uv').rgb * base.a * lightmap(UV1).rgb
```

Wiki: `window.day` uses the base texture only, `window.night` multiplies base by the lightmap,
and the game switches between them.

### 4.12 `dif.spec.mult.dif.spec` (and `.add.env`)

Sources: `eut2/dif_spec_mult_dif_spec/__init__.py`, `add_env.py`.
Textures: `texture_base` (UV 0), `texture_mult` (UV 1, or generated with `tg1`).

```text
Cd = diffuse * vc2 * base.rgb * mult.rgb
Cs = specular * base.a * mult.a
A  = va2
Ce = 3.4 with strength = mult.a           (add.env variant)
```

### 4.13 `dif.spec.mult.dif.spec.iamod.dif.spec`

Source: `eut2/dif_spec_mult_dif_spec_iamod_dif_spec/__init__.py`. Building walls (wiki).
Textures: base (UV 0), mult (UV 1), `texture_iamod` (UV 2, dirt or decal layer).

```text
t  = sat(va2)                              stored vertex alpha 0 = full dirt, 0.5 = none
Cd = diffuse * vc2 * base.rgb * mult.rgb * mix(iamod.rgb, 1, t)
Cs = specular * base.a * mult.a * mix(iamod.a, 1, t)
```

### 4.14 `dif.spec.weight.weight.dif.spec.weight`

Source: `eut2/dif_spec_weight_weight_dif_spec_weight/__init__.py`. Two-material blend, used
for terrain and road edges. Textures: base (UV 0), `texture_over` (UV 1).
Attributes: std, `aux[3]` = (second specular rgb, second shininess).

```text
t         = sat(va2)
Cd        = diffuse * vc2 * mix(base.rgb, over.rgb, t)
Cs        = mix(specular, aux[3].rgb, t) * mix(base.a, over.a, t) * vc2
shininess = mix(shininess, aux[3].w, t)
A         = base.a
```

### 4.15 `dif.weight.dif`

Source: `eut2/dif_weight_dif/__init__.py`.

```text
Cd = diffuse * vc2 * mix(base.rgb, over.rgb, sat(va2))
Cs = specular * vc2
```

### 4.16 `dif.spec.over.dif.opac`

Source: `eut2/dif_spec_over_dif_opac/__init__.py`. The over texture (UV 1) is laid on by its
own alpha.

```text
Cd = diffuse * vc2 * mix(base.rgb, over.rgb, over.a)
Cs = specular * base.a
```

### 4.17 `dif.spec.oclu` (and `.add.env`, `.weight.add.env`)

Sources: `eut2/dif_spec_oclu/__init__.py`, `eut2/dif_spec_oclu_add_env/__init__.py`,
`eut2/dif_spec_oclu_weight_add_env/__init__.py`. `texture_oclu` on UV 1, red channel.

```text
Cd = diffuse * vc2 * base.rgb * oclu.r
Cs = specular * base.a * oclu.r           (weight variant: also * vc2)
Ce = 3.4 with strength = oclu.r
```

### 4.18 `glass`

Source: `eut2/glass/__init__.py`. Textures: `texture_base` (alpha is the specular map),
`texture_reflection`. Attributes: std, `tint`, `tint_opacity`, `env_factor`, `fresnel`.
Always blended.

```text
Cd  = diffuse * tint * vc2
Cs  = specular * base.a
Ce  = 3.4 with F_new (bias from fresnel.x, 0.07 when unset) and strength 0.5
see = max( max(Ce + Cs * spec_l),                          reflections stay visible on clear glass
           1 - tint brightness, tint saturation,            darker or more colored tint = less see-through
           tint_opacity * va2 )
A   = see
```

### 4.19 `truckpaint` (flavors `colormask`, `airbrush`)

Sources: `eut2/truckpaint/__init__.py`, `airbrush.py`, `colormask.py`.
Textures: base, `texture_reflection`, `texture_paintjob` with a flavor.

```text
paint = base paint color of the truck
        colormask: start from aux[8], then mix in aux[7] by paintjob.b, aux[6] by paintjob.g, aux[5] by paintjob.r
        airbrush:  mix(base paint color, paintjob.rgb, paintjob.a)
Cd    = diffuse * vc2 * base.rgb * paint
Cs    = specular * base.a * vc2          (colormask: also * paintjob.a)
Ce    = 3.4 with F_new (bias 0.025), env_factor * vc2
```

### 4.20 `water`

Sources: `eut2/water/__init__.py`, `eut2/water/mix_factor_ng.py`,
`eut2/water/water_stream_ng.py`. No base texture. Textures: `texture_layer0`,
`texture_layer1` (wave normal maps), `texture_reflection`.
Attributes: `diffuse`, `specular`, `shininess`, `env_factor`, `fresnel`, `aux[0]` = (near
distance, far distance, scramble distance), `aux[1]` near color, `aux[2]` horizon color,
`aux[3]` and `aux[4]` = (yaw degrees, speed m/s, scale x, scale y) for layer 0 and 1.

```text
uv_i  = (world.xz + dir(yaw_i) * speed_i * time) / scale_i
N     = normalize(nmap0(uv_0) + nmap1(uv_1)), faded toward straight up as distance passes the scramble distance
f     = sat((near - dist) / (near - far))             0 near the eye, 1 at the horizon
Cd    = vc2 * diffuse * mix(aux[1], aux[2], f)
Cs    = specular
Ce    = 3.4 * (1 - f)
```

`aux[5]` switches world-space reflections in the game; BT skips it.

### 4.21 `sky`

Source: `eut2/sky/__init__.py`. Unlit. Textures: `texture_sky_weather_base_a`, `_base_b`,
`_over_a`, `_over_b`. Attributes: `diffuse`, `aux[0]` = (a to b blend, base to over blend,
stars opacity), `aux[1]` V cutoff per texture, `aux[2]` V scale per texture.
Flavors `back`, `stars`.

```text
s    = mix( mix(base_a, base_b, aux[0].x), mix(over_a, over_b, aux[0].x), aux[0].y )
rgb  = diffuse * vc2 * s.rgb
A    = s.a * va2             back: opaque        stars: also * aux[0].z
```

A texel past its V cutoff counts as zero. The game moves the blend values through the day and
with the weather.

### 4.22 `dif.anim`

Source: `eut2/dif_anim/__init__.py`, sheet helpers in `flavors/fadesheet/__init__.py`,
`flavors/flipsheet/__init__.py`, `std_node_groups/animsheet_frame_ng.py`.

```text
plain:      Cd = diffuse * vc2 * mix(base.rgb, over.rgb, 0.5 + 0.5 * sin(2 * pi * time * aux[0] / 3))
flipsheet:  frame = floor(time * fps) mod total;  uv += (frame mod per_row, -floor(frame / per_row)) * frame_size
fadesheet:  as flipsheet, blended with the next frame by sat(2 * fract(time * fps))
            aux[0] = (fps, frames per row, total frames),  aux[1] = frame size in UV
```

### 4.23 `grass`

Source: `eut2/grass/__init__.py`. `dif` with the normal replaced by straight up, so a clump is
lit like the ground under it. Alpha = base.a * va2.

### 4.24 `retroreflective`

Source: `eut2/retroreflective/__init__.py`. Road signs and markers.

```text
Cd = vc2 * base.rgb             the diffuse attribute is not applied
Cs = 0.2 * base.a,  shininess = 60
```

`decal.over` flavor blends it. The answer to headlights (`dim.alldir`, `piko.alldir`) is not
modeled in BT: **unknown**.

### 4.25 `reflective`

Source: `eut2/reflective/__init__.py`. BT shows the base texture only, blended. Wiki: an
additive surface that lights up in the player's headlights.

### 4.26 `unlit.tex`, `unlit.vcol.tex`, `flare`

Sources: `eut2/unlit_tex/__init__.py`, `eut2/unlit_vcol_tex/__init__.py`,
`eut2/flare/__init__.py`.

```text
unlit.tex:       rgb = diffuse * base.rgb * L(aux[5])               A = base.a
unlit.vcol.tex:  rgb = diffuse * vc2 * base.rgb * L(aux[5])         A = base.a * va2
                 awhite flavor: rgb = mix(white, rgb, A)
flare:           unlit.vcol.tex, drawn additive
```

### 4.27 `shadowmap`, `decalshadow`

Sources: `eut2/shadowmap/__init__.py`, `eut2/decalshadow/__init__.py`. Painted contact
shadows, always blended. BT draws black with the texture as opacity. The wiki gives the game
form, which we follow:

```text
shadowmap:    rgb = base.rgb * diffuse                  A = base.a
decalshadow:  rgb = base.rgb * diffuse * vc2            A = base.a * va2
```

### 4.28 `shadowonly`, `fakeshadow`, `none`, `mlaaweight`

Sources: `eut2/shadowonly/__init__.py`, `eut2/fakeshadow/__init__.py`,
`eut2/none/__init__.py`, `eut2/mlaaweight/__init__.py`. None of these draws in the color
pass. `shadowonly` is drawn only into the sun shadow map (`nocull` = both faces).
`fakeshadow` is the wheel shadow outline. `none` and `mlaaweight` are skipped.

### 4.29 `dif.spec.fade.dif.spec`

Source: `eut2/dif_spec_fade_dif_spec/__init__.py`. A detail texture that fades out with
distance. `aux[5]` = (fade from, fade range, blend bias, detail UV scale).

```text
k  = sat(1 + (aux[5].x - dist) / aux[5].y) * (1 - aux[5].z)
c  = mix(base, detail(uv * aux[5].w), k)            color and alpha both
Cd = diffuse * vc2 * c.rgb          Cs = specular * c.a
```

### 4.30 `dif.spec.weight.mult2` (and `.weight2`)

Sources: `eut2/dif_spec_weight_mult2/__init__.py`,
`eut2/dif_spec_weight_mult2_weight2/__init__.py`, `eut2/std_node_groups/mult2_mix_ng.py`.
Asphalt with a tiled detail layer. `aux[5]` = UV scale of base and of mult.

```text
c.rgb = base.rgb * mix(2 * mult.g, 1, base.a)
c.a   = mix(mult.a, base.a, base.a)
Cd    = diffuse * vc2 * c.rgb         Cs = specular * c.a * vc2
weight2: a second pair (texture_base_1, texture_mult_1, UV 1) built the same way, mixed in by sat(va2);
         specular and shininess mixed toward aux[3] as in 4.14
```

### 4.31 Effects with no public graph

Not in BT and not on the wiki. Texture slots are from our cooked materials. The math is
**unknown** until a capture or a behavior spec says otherwise; the guesses come from the
names and from the closest documented effect and are labeled as guesses.

| Effect | Slots seen (ATS count) | Guess |
|---|---|---|
| `dif.spec.amod.dif.spec` | base + over + mask, with nmap on 20,049 of 20,707, reflection on 342 | Two `dif.spec` layers blended by a mask ("alpha modulated"), like 4.14 with the mask texture in place of vertex alpha. Which mask channel, and which UV set, is unknown. |
| `baked`, `baked.spec`, `baked.spec.add.env` (+`.day`) | base alone 1,163; + over 1,753; + lightmap, with or without over, 1,401; + mask + over + reflection 770; + lightmap + mask + over + reflection 4,313; nmap on 1,697 | A base layer with a second `over` layer, lighting baked into `texture_lightmap`, and a mask that most likely gates the reflection or the layers. `.day` implies a night twin with glow, as in 4.10. |
| `leaves` | base + mask on all 1,974, nmap on 252 | Cutout foliage: `dif` with alpha test, lit from both sides. The mask texture on every material is not explained by any public effect; it may carry light passing through the leaf or shade. Vertex color most likely holds baked shading. Wind is unknown. |
| `billboard` | base, nmap on 70 of 91, lightmap on 21 | Camera-facing distant tree, cutout. |
| `dif.spec.mult.dif.iamod.dif.add.env` | base + mult + iamod + reflection on 902, nmap on 798 of them | 4.13 without specular maps on the second and third layer, plus 3.4. |
| `interior.curtain.lit` | base, over, mask, layer0, layer1, nmap_detail, reflection | A window with a curtain layer and lit rooms behind it; night glow as in 4.11. Seven textures, so more than a guess needs a capture. |
| `lightmap.day`, `building.night`, `window.day`, `window.night` | see 4.9 to 4.11 | Day or night twins. |

## 5. Flavors

| Suffix | Source | What it changes |
|---|---|---|
| `a` | `flavors/alpha_test.py`, `std_node_groups/alpha_test_ng.py` | Alpha test (cutout). BT cuts below 0.05; the wiki says any opacity above 0 shows. The game's value is unknown. |
| `asafew` | `flavors/asafew.py` | 3.6: alpha below 0.125 is cutout, the rest is specular. Needs `a`. |
| `over` | `flavors/blend_over.py` | Normal alpha blend: `dst = src * A + dst * (1 - A)`. |
| `add` | `flavors/blend_add.py` | Additive: `dst = dst + src`. |
| `mult` | `flavors/blend_mult.py` | Multiply: `dst = dst * src`. |
| `decal` | preset type DEPTH | Drawn after opaque geometry in the same spot; `queue_bias` orders decals among themselves. The wiki calls it draw order. Whether the game also offsets depth is unknown. |
| `shadow` | preset type SHADOW | The surface is drawn into the sun shadow map; `shadow_bias` offsets it. No change to color. |
| `tsnmap`, `tsnmap16` | `flavors/nmap/__init__.py`, `dds16_ng.py`, `scale_ng.py` | Tangent-space normal map `texture_nmap` on the base UV. The 16-bit form stores x and y only: `z = sqrt(1 - x*x - y*y)`. |
| `tsnmapuv`, `tsnmapuv16` | same | Normal map on its own UV set. |
| `tsnmapcalc`, `heightmap` | none | Not in BT or the wiki. By name: tangents computed in the shader, and a height texture for terrain blending. Unknown. |
| `tg0`, `tg1` | `flavors/tg0.py`, `tg1.py` | Ignore the mesh UV for texture 1 or 2: `uv = world.xz / aux[0].xy` (`aux[1]` for `tg1`). Tiled terrain. |
| `paint` | `flavors/paint.py` | `Cd` is multiplied by the vehicle's base paint color. |
| `flat` | section 3.2 | No N dot L term and no specular. |
| `lvcol` | `eut2/std_passes/lum.py` | Glow term multiplied by vertex color (4.5). |
| `indenv` | `eut2/std_passes/add_env.py` | Reflection not scaled by `specular`. |
| `add.env` | 3.4 | Adds the reflection term to `lamp` and others. |
| `awhite` | `flavors/awhite.py` | 4.26. |
| `fadesheet`, `flipsheet` | 4.22 | Sprite-sheet animation of the UV. |
| `back`, `stars` | `flavors/sky_back.py`, `sky_stars.py` | Sky layers (4.21). |
| `nocull` | preset type NOCULL | Both faces drawn. |
| `altuv`, `colormask`, `airbrush` | 4.19 | Truck paint options. |
| `day`, `night` | wiki | Not flavors: twin materials the game swaps by time of day. |

"Luminance" in an effect name (`lum`) and "tex anim" are covered in 4.5 and 4.22. A depth
bias toward the eye exists only on `light.tex` and `lightmap.*` (`aux[0]`).

## 6. What this changes in our renderer

Our whole surface shader is `crates/wts-render/shaders/draw.frag` lines 44 to 62: one texture
times a tint, a sun term, a two-color ambient, fog and a tonemap. Differences, most visible
first:

1. **No vertex color.** `fetch_vertex` in `crates/wts-render/shaders/common.glsl:140` reads
   six floats (position, normal, UV) and the cooked vertex has no color. Every lit effect in
   section 4 multiplies by `vc2`. Artists store baked shade and tint there, so we draw each
   surface at the texture's full brightness. Needs color and alpha in the vertex format, the
   cooker and the shader.
2. **One texture per material.** `Material` in `common.glsl:23` and
   `crates/wts-render/src/gpu_types.rs:32` holds one texture index, and
   `crates/wts-render/src/scene.rs:45` loads only `base_texture()`
   (`crates/wts-formats/src/material.rs:183`). The second and third layers of 4.12 to 4.14 and
   of the `amod` family (over, mask, mult, iamod: over 60,000 slot uses) are dropped, so walls
   lose their darkening multiply and dirt, and blended terrain shows one layer. The same goes
   for `texture_lightmap` on 5,792 `baked` materials, which by its name holds their baked
   shading.
3. **No emissive path.** `draw.frag:60` has no added term. `dif.lum`, `building.*.night`,
   `window.night` and lamp masks cannot glow. `material.rs:199` goes further and hides
   `light.tex`, `lightmap.night`, `window.night`, `flare` and `sky`.
4. **No lamp mask and no lamp state.** `lamp` falls through to opaque in
   `material.rs:199`, `texture_mask` is never loaded and there is no second UV set.
5. **No specular and no reflection.** `draw.frag:60` is diffuse only. Roads, glass, windows,
   wet-looking asphalt and vehicle paint lose their highlights; `glass` (4.18) gets its
   opacity from the base alpha, which is its specular map.
6. **Light levels are our own.** `crates/wts-render/src/lib.rs:1849` sets sun
   (4.2, 3.6, 2.8), sky ambient (0.22, 0.30, 0.45), ground ambient (0.15, 0.13, 0.11), blue
   fog and exposure 1.0, then `common.glsl:123` applies an ACES curve. BT's preview uses
   ambient 0.3 and sun 0.9 with no tonemap. Neither is the game's sun profile.
7. **Foliage lighting is invented.** `draw.frag:55` lights cutouts with
   `abs(d) * 0.8 + 0.2`, and `scene.rs:84` picks vegetation by name. `grass` (4.23) wants the
   up normal; `leaves` is unknown.
8. **`diffuse` only, as tint.** `scene.rs:45` multiplies `diffuse` into the tint, which is
   right, but `add_ambient`, `specular`, `shininess`, `env_factor`, `tint`, `tint_opacity` and
   every `aux` are ignored. `retroreflective` should not apply `diffuse` at all (4.24).
9. **Alpha rules.** `draw.frag:46` cuts at 0.5 for every cutout. `asafew` needs the 0.125
   split (3.6), and alpha should be `base.a * va2`. `material.rs:199` treats any name part
   `a` as cutout, which is right, but never sees `add` or `mult` blending, so those draw as
   normal blends or opaque.
10. **Water is one color.** `draw.frag:48` returns a constant. 4.20 gives the near and
    horizon colors, two scrolling normal layers and a reflection.
11. **Sky is procedural.** `crates/wts-render/shaders/sky.frag` does not use the four sky
    textures of 4.21.
12. **Shadow-only geometry.** `shadowonly` and `fakeshadow` are not named in
    `material.rs:199`; with no base texture they are hidden, which is right for color, but
    they must still reach the shadow pass. `decalshadow` is blended by the word "decal", by
    luck.

### The three defects in the compare picture

**Pale buildings. Confidence: medium (about 60%) that items 1 and 2 together are the main
cause.** Building walls are `dif.spec.mult.dif.spec[.iamod...]`, `amod` and `baked`
materials. For the first family we know the game multiplies base by a second texture and by
`vc2`; we draw base alone, which can only come out lighter and flatter. For `amod` and
`baked` (most buildings by count) there is no public graph, so the same cause is a guess.
The slot counts support it: over half of the `baked` materials carry a `texture_lightmap`
and an `over` layer that we never sample.
Item 6 adds to it for certain: an ambient near 0.4 on top of a sun above 4, then ACES and
blue fog, lifts and desaturates every wall. A quick test that needs no new data: set fog to
zero and halve the ambient. If the walls are still pale, the cause is in the material, not
the light.

**Unlit traffic light lamps. Confidence: high (about 90%).** They are `lamp` materials. The
lit look is `base.rgb * mask` added on top (4.7), and we have no mask texture, no second UV
and no state, so the lens is drawn as dark glass. What stays open is the driving: which state
is on, when, and how bright in HDR terms. A fixed "red on" per signal would already match
the picture.

**Vegetation too green. Confidence: low (about 35%) for any single cause.** `leaves` has no
public graph, and every one of the 1,974 `leaves` materials has a `texture_mask` we do not
load. Candidates in order: missing vertex color (trees usually carry baked shade well
under 0.5, which would turn our bright yellow-green toward the game's olive); our
`abs(d) * 0.8 + 0.2` cutout lighting plus a blue sky ambient at full strength on every leaf;
ACES pushing saturated greens; a `diffuse` or `add_ambient` value we skip. Dumping the vertex
colors of one tree model settles the first candidate in minutes.

## 7. What these sources do not answer

For a later frame-capture task. Each item names what to capture.

1. Sun profile values through the day: ambient, diffuse, specular and environment colors, sun
   direction, and the extra global reflection factor (3.4).
2. Fog: color, density, height falloff, and how it changes with weather.
3. HDR and tonemapping: the exposure, the curve, bloom, and what a nit value in `aux[5]`
   means on screen (3.5).
4. Lamp driving: how traffic light phase, vehicle lights and street lamps set the lamp
   states, and their brightness (4.7).
5. Day and night twins: the hour of the swap and whether it fades (4.9 to 4.11).
6. The math of `amod`, `baked`, `leaves`, `billboard`, `interior.curtain`,
   `dif.spec.mult.dif.iamod.dif.add.env`, and the `heightmap` and `tsnmapcalc` flavors (4.31).
7. Headlight response of `sign`, `reflective` and `retroreflective`.
8. The real alpha test threshold, and whether `decal` also offsets depth.
9. Color space: whether vertex color and attribute colors are used as stored (BT) and which
   textures are sRGB.
10. Where the reflection cube comes from in the game (a fixed texture per material, as the
    presets suggest, or a captured scene), and what `aux[5]` on `water` changes.
11. Shadow handling: `shadow_bias`, cascade layout, and how painted shadows (4.27) mix with
    sun shadows.
12. Vegetation wind and light passing through leaves.
