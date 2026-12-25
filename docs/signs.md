# Road signs: boards, text, shields

What a Sign map item draws, how the boards are built, how sure each part is, and what is left.
Code: `crates/wts-world/src/signs.rs` (boards), `crates/wts-world/src/items.rs` (the hook),
`crates/wts-render/shaders/draw.frag` (`FX_SIGN`, `FX_MSDF`). First run 2026-12-06 at Barstow.

## How the game describes a sign

All of this is in plain text definition files of the player's install; nothing was decompiled.

| Piece | Where | What it holds |
|---|---|---|
| Sign item | map sector (`Sign`, docs/formats/map-sectors.md) | model token, node, template name (`sign_templ.0o1j8`), board swaps, attribute overrides |
| Sign model | `def/world/sign*.sii` (`sign_model`) | the `.pmd`; its locators are the areas a board can lie on (`board1`, `sb0`, `ml3`) |
| Area size | `unit/hookup/sign_area.sii` (`sign_editable_area`), named by the locator's hookup (`sign.390x150.reflective`) | width and height in metres |
| Template | `def/sign/templates*.sii` gives the file; unit `sign_template` | `model_name`, `stand_model_name`, board bindings (area to board), items put straight on an area |
| Board | `def/sign/boards*.sii` gives the file; unit `sign_board_template` | `width`, `height` (metres), `model_name` (its own panel, or empty), items |
| Item | `sign_template_text`, `sign_template_image`, `sign_template_frame` | `id`, `coords_l/r/t/b` in metres from the sheet's bottom left, `z_order`, and the fields below |
| Atlas | `def/sign/atlas/*.sii` (`image_atlas`) | a material and one pixel box per image (left, right, bottom, top; top is the smaller number) |
| Frame | `def/sign/frame/*.sii` (`sign_frame_template`) | a material, a border size in metres and four pixel tiles (corner, horizontal, vertical, centre) |
| Font | `/font/sign/*.font` | pages (material, size, scale, padding) and a glyph table; the file's own comment header explains the columns |
| Stand | `def/world/sign_stand*.sii` (`sign_stand_model`) | the posts: model, look, variant |
| Board panel | `def/world/sign_board_model*.sii` (`sign_board_model`) | the panel a board brings (overhead boards): model, look, variant |

Numbers are decimal or `&` plus the eight hex digits of the float's bits (`&3fc00000` is 1.5).
Colours are one integer, blue in the high byte (`52479` is yellow `ffcc00`); `nil` is white.

## What we build

For each Sign item with a template:

1. The stand, at the sign's node. The template names one; the map item can name another or none (below).
2. Per board binding: the board's panel model on the area's locator, if the board has one. The
   sheet then lies on the panel's own area (the locator whose size equals the board's, else `board1`).
3. Per item of the board, and per item the template puts straight on an area: flat quads.
   - Image: one quad, UVs from the atlas box, mirrored by `hflip`/`vflip`.
   - Frame: nine quads (four corners from the one corner tile mirrored, four edges, centre).
   - Text: one quad per glyph. The line box (`vert_span`) is `font_size` metres tall, so a
     glyph pixel is `font_size * page scale / vert_span` metres. Lines are placed by the two
     align fields inside the item's box; `letter_spacing` (metres) is added after each glyph.
   - Items with opacity under one half are left out. Boards carry spare shields and arrows
     at opacity 0 that a map item switches on.
4. The sheet's centre is the locator. The reader's right is the locator's -X, up is +Y, and the
   reader stands on the -Z side. Layers (`z_order`) are 1 mm apart toward the reader.

The quads go into one generated mesh per sign with a batch per material, so a far sign is
dropped by the size cut like any small model.

### Text tags

Three tags occur in the stock texts: `<br>` (new line), `<sub scale=S>` (shrunk, kept on the
baseline: the small capitals of `N<sub scale=0.8>ORTH</sub>`), `<sup scale=S>` (shrunk, capital
tops kept level). They nest (`<sub scale=0.9><sup scale=0.75>EXIT</sup></sub>`). `\r` is dropped.
Texts of the form `@@fp_ca_diesel@@` are fuel prices (`fp`, state, grade). Regular is the
state's `petrol_price` and diesel its `fuel_price` in `def/country.sii`, times 3.7854118 litres a
gallon, shown as the nearest price ending in nine tenths of a cent without that last digit.
Plus and premium are 1.093 and 1.214 times regular (fitted, see the third parity pass).

### Drawing

| Material | Effect | Kind | Pass |
|---|---|---|---|
| atlas, frame | `ui.rfx` | `FX_SIGN`: texture times colour, lit like the panel, cut at alpha 0.5 | cut-out (writes depth) |
| font page | `ui.font.msdf.rfx` | `FX_MSDF`: median of the three channels against 0.5, scaled by the screen size of the field's range (twice the padding in `aux[0]`) | blend |

Neither kind casts a sun shadow. Images are cut out and not blended because blended draws have
no fixed order in the GPU-culled list and a frame behind a shield would flicker; text is blended
for smooth edges and nothing blended lies over it.

## Override attribute numbers

A map item overrides `{item id, area name, [{number, typed value}]}`. No public source lists the
numbers. They were read off the stock map: for every number, which value kinds occur (88,391 sign
items within 40 km of Barstow), matched to the item kinds they are applied to.

| Item | Number: field | Sure? |
|---|---|---|
| text | 0 text, 1 font path, 2 size, 3 colour, 4 opacity, 7 line spacing, 8 letter spacing | yes: value kinds fit only these, and the pictures match stock |
| text | 5 horizontal align, 6 vertical align (1 left or top, 2 centre, 3 right or bottom) | the fields yes; the numbering of the three values is a guess (see open points) |
| image | 0 atlas path, 1 image number, 3 opacity, 4 mirrored | yes, seen in pictures (logos, shields, arrows) |
| image | 2 colour, 5 upside down | by position between the others |
| frame | 0 frame path, 1 colour, 2 opacity | by the order of the unit's fields; not seen in a picture |
| none (id 4294967295) | 1: stand token (0 is no stand); 0: a traffic rule name | stand: decoded tokens are stand names and stock shows those posts |
| none (id 4294967295) | 100, 102, 104 | unknown, ignored |

## Tools

- `ots probe signs X Z R [-v]`: every sign item within R of X Z as fully, partly or not drawn,
  before and after boards, with each failure counted. `-v` lists each sign and a camera for `ots shot`.
- `ots probe near X Z R`: now prints each sign's model, template, board swaps and overrides.
- `bench/sign-spots.json`: eight truck poses at Barstow that put one sign each in the clear
  upper left of the chase camera. Stock and ours:
  `ots parity --spots bench/sign-spots.json --out DIR ...` (docs/parity-set.md).
  `south_shield` ends under a bridge and `totem` and `green320` inside vegetation: move them
  before using them again.

## Result at Barstow (2026-12-06)

Counted with `ots probe signs`: a sign is drawn fully when its model and every item of its
template are drawn, partly when the model is drawn and at least one item is not.

| Area | Sign items | With a template | Before: fully / partly / not at all | After: fully / partly / not at all |
|---|---|---|---|---|
| 300 m around the start (-95851, 12555) | 170 | 34 | 136 / 34 / 0 | 169 / 1 / 0 |
| 4000 m around the start (the scripted route lies inside) | 1612 | 472 | 1146 / 466 / 0 | 1599 / 13 / 0 |

The 4000 m "after" was counted before fuel prices were added, so it is a lower bound. The signs
still partly drawn are price totems (plus and premium lines) and
`us_gas_station_totem_aron.pmd`, whose template names areas `ml7` to `ml10` that the model lacks.
The count says an item produced quads; it does not say the quads look like stock.

`just drive-check` prints PLAY PASS with boards on (0 models and 0 textures missing). Its frame
mean was 48.45 ms on a GPU shared with other jobs (main: 36.06 ms earlier the same day under a
different load) and 7.02 ms after merging main, with `--vsync` and the GPU throttled for the
owner. None of these says what the boards cost; a quiet-GPU on/off timing is owed.

### Stock against ours, by sign

Pictures are outside the repository (they hold game pictures), stock left and ours right, taken
with `ots parity` at 1:00 pm, clear weather. The two cameras stand a few metres apart, so only
the boards themselves are compared.

| Sign | Matches stock | Differs from stock |
|---|---|---|
| Green 390x150 board, Needles / Las Vegas / San Bernardino (`green390`) | three text lines and their places, the up arrow at left, the Interstate 40 shield at right, the white border, two posts, the FREEWAY ENTRANCE plate and the 15 / SOUTH / arrow stack under it | all letters are thinner and a little smaller than stock |
| Blue 270 service board, FUEL (`blue270`) | FUEL heading, three brand logos, both arrows, white border, two posts | FUEL letters thinner than stock; posts thinner and darker |
| TO / Interstate 15 shield (`to15`) | TO plate, shield shape and colours, INTERSTATE, CALIFORNIA, 15 | letters and digits thinner than stock |
| Overhead board, Las Vegas / 15 NORTH (`overhead`; `totem2` top centre) | panel, left arrow, Las Vegas, shield, NORTH | compared only from about 60 m and from a frame that cuts the stock board; letter weight as above |
| Vortex price totem (`totem2`, upper left) | logo, brand name, four grade labels, Regular 6.01 | Plus (stock 6.57) and Premium (stock 7.30) are empty; Diesel reads 8.21, stock 8.20 |

In the cab picture of the drive check (`run/coord-shots/interior.png`):

- Right of centre, at the fence: the green board is still a plain green rectangle. It is the back
  of the 320x150 board, which faces the other road. Its model has a gray metal piece, so stock is
  probably gray there. Not compared with a stock picture, not fixed.
- Left of the palm trees: the stack now shows a yellow plate over a white TACO plate when the
  full-size frame is enlarged; in the 1280 px preview it is too small to read. No stock picture
  from the cab.

## Open points

1. Letter weight. Our text is thinner than stock on every board. The cut is at 0.5 of the field;
   stock may cut lower or widen with distance. Needs a close stock picture of one line.
2. The back of side boards draws green (above).
3. Plus and premium fuel prices: done in the third pass (factors fitted on three states).
4. Diesel one cent over stock: done in the third pass (rounding rule from the state files).
5. The numbering of the three align values (1, 2, 3) is a guess that fits the boards seen.
6. Not built: the older `boards` kind of sign (road and city names; none within 4 km of the
   start), board swap offsets, override numbers 100, 102 and 104, hiding areas by model variant,
   mipmaps for the atlases (they have one level, so far boards shimmer).
7. Not checked: night, rain, anywhere outside Barstow, ETS2, and the signs along the scripted
   route one by one (they are counted, not looked at).

## The cooked store must hold the sign materials (2026-12-06 fix)

`ots play` and `ots fly` take materials only from the cooked store. The store was cooked from
`def/world` alone, and no model names a board's atlas, frame or font page, so in a streamed run
every board material was hidden ("materials not in the store 160" at Barstow) and the boards'
text, shields, logos and frames were not drawn there. `ots shot` and `ots parity` read the
archives, which is why the comparison pictures above showed them.

`wts-cook all` now also scans `def/sign` and `font/sign` (a `.font` names its pages on unquoted
`image:` lines). On an existing store the run only adds what is new: 1985 materials and 1979
textures, 12 MiB, 2.5 s for ATS. With that store the drive check prints 0 for all three counts.
One name stays missing because the game does not ship it: `/material/sign/atlas/sign_t_offset_2.mat`.

## Second parity pass (2026-12-06)

Spots: `bench/sign-spots2.json` (Barstow green board from the front and from behind, Barstow
blue fuel board, Los Angeles green 244x229 board). Stock and ours with `ots parity`; pictures are
outside the repository in `A:/dev/wts-parity/signs2/` (`<id>.game.png`, `<id>.ours.png`,
`<id>.side.png`).

### Letter weight: fitted

Measured on the "Needles" line of the Barstow green board, both pictures at 1920x1080 with the
board about 25 m from the camera: the white of the letters summed over the line's box, in linear
light, divided by the square of the line's length.

| | Stock | Ours, cut at 0.5 | Ours, cut at 0.33 |
|---|---|---|---|
| Letter ink (fraction of a 124x29 px box, linear light) | 0.200 to 0.202 | 0.148 | 0.194 |
| Ratio to stock | 1 | 0.77 | 0.96 |

The digits of the Interstate 40 shield, which are an image and not font text, are not heavier in
stock, so the difference is in how the font field is cut and not a blur of the whole board. The
page itself is as the font says: across the stem of `I` in `us_sign_em_0` the median channel
falls by 46 of 255 per texel (a range of 5.5 texels, twice the padding), and the half contour
is 6.6 texels wide, 0.20 of the capital height, which is the real typeface's stroke.

The cut is now `MSDF_CUT = 0.33` (`common.glsl`), about one texel outward per edge. It is fitted
to one stock picture at one distance. Not known: whether stock widens the strokes by the same
amount close up. The font materials carry `aux[4] = (0, 0, 0, 0.5)` and `aux[6] = (1, 0, 0, 0)`,
whose meaning no public source gives; if one of them is a weight, the fit should be replaced by
it. A stock picture with a board filling the frame would settle it (the chase camera cannot get
closer than about 15 m; it needs the cab camera).

### Board backs

At the Barstow green 390x150 board seen from behind (`green390_back`): stock shows a gray panel
with the two posts in front of it and gray backs on the three small plates beside it. Ours shows
the same. No difference found there beyond brightness (ours is lighter).

Board sheets (text, images, frames) are now drawn from the reader's side only
(`draw.frag`: `FX_SIGN` and `FX_MSDF` are discarded when the sheet's normal points away from the
camera). Before, a sheet could show mirrored from behind wherever no panel covered it.

Not looked at again: the back of the 320x150 board at the drive-check start, which the first
pass described as plain green. Its model has four face parts (`blue`, `brown`, `brown_no_brd`,
`green`) and a `vis` part with the metal, all within 5 mm, and the default variant shows `green`
and `vis`. The renderer draws every face from both sides, and the game culls back faces unless
the effect says `nocull` (docs/materials.md), so a green face 5 mm from the gray back can show
through or fight with it. A general fix is back-face culling per material in the renderer, which
is outside the sign code.

### The bright green ground under signs: cause (fixed in the third pass, below)

`ots pick` on the green ground at the foot of the Barstow green board names a piece of the
junction prefab's model with the material `/automat/90/903d975982b76827.mat`
(`eut2.dif.spec.weight.weight.dif.spec.weight.tsnmapcalc.tg0.tg1.rfx`), whose two textures are
`/material/ground/ter_trans_placeholder.tobj`: the flat green stand-in. Stock draws sand there.
It is the same fault `docs/parity-set.md` lists for the drive spot ("bright green strips and
island"). Road templates already swap this stand-in for the ground next to the road
(`build.rs`, `StandIn`); prefab models do not. It has nothing to do with the sign: the board
stands on such a piece. The fix belongs in the prefab build: emit the stand-in pieces as ground
with the material of the prefab item's terrain quads (`PrefabData::quads`, as `inner_ground`
does for a road side) and world-position UVs.

### Differences by position, stock against ours

`green390` (Barstow, front; board upper left):
- Board: wording, arrow, shield, border, posts and the plates under it match. Letter ink 4 %
  under stock. Whites are brighter in ours (letters 180 against 135 of 255) and the green is
  lighter (42 against 30).
- Ground at the board's foot and along the kerb at lower right: bright green in ours, sand and
  concrete in stock (the stand-in above).
- Right half, the planted island: same plants; ours has no truck in the picture (the parity
  camera draws none).

`green390_back` (Barstow, behind the same board; board upper left):
- Board back, posts, small plate backs: match.
- Ground left of the fence: a bright green area and a blue patch in ours, sand in stock.
- Centre: a thick gray pole crosses our picture from top to bottom, 4 m from the camera; stock
  shows no pole there (the stock truck stands a little further right, so the pole may be just
  outside its frame; not picked in stock).
- Guard rail behind the board: present in both.

`blue270` (Barstow, blue FUEL board at left):
- Board: FUEL, three logos, two arrows, border, posts match.
- Left of the board: ours shows a chain-link fence panel that stock does not show.
- Right: the gray wall is nearer the camera in stock; the two cameras do not stand at the same
  place by a few metres, so only the board is compared.

`la_green244` (Los Angeles, Crenshaw Blvd; board right of centre):
- Board: arrow, NORTH, Interstate 405 shield, SOUTH, LEFT LANE, the dividing line and the border
  match; letter weight matches by eye. Whites brighter in ours.
- Behind the board: green bushes in stock, a bare sand slope with sparse dry plants in ours.
- Left, the median: ours shows yellow, blue, green and white patches where stock shows a strip
  of dry grass (`eut2.dif.spec.weight.tg0` on a prefab piece with `dirt.tobj`; not a sign fault).
- Right kerb: a dark band along the sidewalk edge in ours, light concrete in stock.

### Store

`wts-cook all` now also reads every `.font` a definition file names in quotes (a sign text's
`font:` can lie outside `font/sign`, for example `/font/lcd_italic.font`) and cooks its pages.
On a copy of the store this added 9 materials and 9 textures in 5 s. With it the scripted
Los Angeles and Oakland drives end with 0 models, 0 textures and 0 materials missing.
`ots play` prints the names of missing materials after the count.

### `ots play` pictures (streamed run, own store)

`ots play --at POSE --script --seconds 6 --time 13:00 --cook <own store>` at the four poses; the
chase picture is `<id>.play.png` next to the parity pictures. All four runs end with 0 models,
0 textures and 0 materials missing.

- `la_green244`: the lane is 0.1 m from the stock pose, so the picture is the stock view. Board
  right of centre: arrow, NORTH, shield, SOUTH, LEFT LANE all drawn. Median at left: coloured
  patches (above). Right kerb: dark band. Lower right: the hedge is a row of square blocks.
- `green390`: the nearest lane heads another way (-0.752, 0.659), so the board is at upper left
  from a different angle than stock. All three lines, arrow, shield and border drawn. Bright
  green ground at the board's foot and a green strip along the right kerb (stand-in).
- `blue270`: the nearest lane is 9.3 m off and the truck faces along the road; board right of
  centre with FUEL, logos and arrows drawn; chain-link fence behind it.
- `green390_back`: the lane heads away from the board, so this picture does not show the back.
  The TO / NORTH / 15 plates at right are drawn; bright green strip under the fence at right.
  A play picture of a board's back is still owed (`--at` takes no heading).

## Third parity pass (2026-12-06, branch `claude/ots-signs3`)

Spots: `bench/sign-spots3.json`. Pictures: `A:/dev/wts-parity/signs3` (`<id>.game.png`,
`<id>.ours.png`, `<id>.side.png`; previews under `preview/`, ours before the fixes under `before/`).

### 1. Green ground under signs: fixed

The green pieces are in two kinds of model: the prefab's own model and the corner models placed
at its nodes (the strip along the right kerb at `green390` is a corner model). Both now leave
their stand-in pieces out of the placed model (`ModelWant::ground_swap`) and
`sidewalk::stand_in_ground` draws the same triangles as ground: each takes the ground material
of the nearest prefab node that has a painted grid, with ground texture coordinates. A node
without a grid lists one material (token `0`) that is not its ground; it is skipped (it drew dry
grass at the board's foot in the first try). A prefab none of whose nodes is painted keeps the
green pieces: there is no ground to take. Which node's ground the game takes is our guess.
`BUILDER_VERSION` went from 17 to 20 so cached sectors are rebuilt.

After the merge of `coord-batch5` (2026-12-06): that batch fixed the same green pieces for the
prefab's own model (`standin::prefab_ground`, `ModelWant::hide`), so this branch's
`ground_swap` and `sidewalk::stand_in_ground` were dropped and the batch's code kept. The batch
does not cover the corner models, and `green390` showed the green strips again with it alone
(score 17.3). `standin::corner_model_ground` adds that case on the batch's code: a corner
model's stand-in pieces take the ground of its node, or of any painted node of the prefab
(score 16.1, no green left in the picture). `BUILDER_VERSION` is 34. Pictures:
`A:/dev/wts-parity/signs3/merged`.

`green390`, stock against ours after the change:
- Foot of the board (left of centre): pale sand in both. Before: flat bright green.
- Right kerb, lower right: pink gravel with a dark seam where two ground materials meet. The
  stock frame has the route map over that corner, so this strip is not compared. Before: green.
- Unchanged from pass 2: whites brighter and green lighter on the board, guard rail and road
  marks as before.

### 2. Board backs: none blank

- `green320_back`: the back of the 320x150 board is plain gray in both pictures (stock upper
  left next to the traffic light, ours left of centre). The two cameras differ by about 20 m
  sideways at this spot; the board is still in both frames.
- `blue270_back`: the stock truck came to rest 1 m behind the board: the back is a plain
  blue-gray sheet with three ribs on two wooden posts. Our frame at that pose is inside a bush,
  so ours is a free camera 5 m behind the same board (`preview/aron_and_blueback.ours.jpg`,
  right half): plain gray-blue sheet, posts thin and near black where stock's are thick brown wood.
- `green390_back` (pass 2): gray in both.
No board checked shows a printed face or a blank hole from behind.

### 3. Price totems: prices fixed, Vortex digits hidden by the model's glass (renderer)

Prices. The state files give each price per litre and, in a comment, the gallon price to a
tenth of a cent with the nearest price ending in nine tenths in brackets (`8.212 [8.209]`,
`6.234 [6.239]`). The board shows the bracket price without its last digit. Plus and premium
are not in any definition; they follow regular by a fixed factor. Read off stock boards:

| State (totem, spot) | Regular | Plus | Premium | Diesel |
|---|---|---|---|---|
| California (Vortex, `totem2`) | 6.01 | 6.57 | 7.30 | 8.20 |
| Colorado (NAF at Barstow, `totem_co`) | 4.30 | 4.70 | 5.22 | 5.86 |
| Arizona (Vortex at Kingman, `totem_az`) | 4.57 | 5.00 | 5.55 | 6.23 |

Any plus factor from 1.0928 to 1.0941 and any premium factor from 1.2137 to 1.2151 gives all
six middle prices; we use 1.093 and 1.214. Diesel is about 1.36 times regular in all three
states, so a rule that mixes regular and diesel fits as well; a state where that ratio differs
would tell them apart. `signs::tests::fuel_prices_match_the_stock_boards` holds the table.

`totem_co` after: ours reads 4.30, 4.70, 5.22, 5.86, the same as stock, with the small mark
after each price. Differences left at that spot: two bright blue strips on the ground left and
right of the totem in ours (another stand-in, not a sign; stock has sand there).

Vortex totems (`totem2`, `totem_az`): ours shows four black boxes with no digits; stock shows
white digits in them. The digits are there (`ots pick` names the font quad 5 mm in front of the
pane; `preview/vortex_close.pair.jpg` shows the pane as its own material over the boxes). The
pane is the model's `eut2.glass` piece. World glass is not drawn as glass: `effect_kind` in
`crates/wts-render/src/scene.rs` has no glass case (it falls to `FX_DIF`) and `assemble` writes
`k: [s.kind, 0, 0, 0]`, so the pane is a dark blended texture drawn over the text. Only truck
models pack glass (`crates/wts-app/src/truck_model.rs`, `pack_env` with `glass_tint_color` and
`glass_tint_opacity`). This material has tint 0.89 and opacity 0, which the glass shader would
draw 11 % opaque. Not changed here (renderer file). Done 2026-12-06 (`claude/ots-cabexp`): `effect_kind` has a glass case, `MaterialInfo::k` carries the tint and its opacity, and the shader blends world glass by the vehicle rule (the tint multiplies what is behind the pane). The reflection is off for world glass: the material.s own reflection cube is not read yet, and the sky as stand-in turned the boxes gray. Picture `A:/dev/wts-parity/cabexp/glass/totem2.ours.png`: black boxes, white digits, as stock. The NAF and Aron totems have no pane and
show their digits.

### 4. The 13 partly drawn sign items within 4000 m of Barstow: 0 left

All 13 were price totems. 11 lacked only the plus and premium lines. The two Aron totems also
name areas `ml7` to `ml10`, which the model does not have (its locators stop at `ml6`), so
nothing can be drawn there; `ots probe signs` lists them and counts the sign as whole.
`ots probe signs -95800 12500 4000`: fully 1610, partly 0, not at all 0 (before: 1597 / 13 / 0
of 1610; the count was 1612 in pass 1). No stock picture of an Aron totem: both poses tried
ended behind trees. Ours: `preview/aron_and_blueback.ours.jpg`, left half, four price lines.

## Signs on the job routes (2026-12-06, branch `claude/ots-signs3`)

The owner's finish line is a hand-driven job at Barstow (`docs/slice.md`). This pass looks at every
sign a driver passes on jobs 9 and 11 of `ots jobs --city barstow --seed 1` (Bitumen to American
Lines, 1985 m; Bitumen to Coastline Mining, 6585 m).

Tool: `ots probe route-signs N [--city C] [--seed S] [--r M] [--back M] [--gap M] [--spots FILE]`
(`crates/wts-app/src/sign_route.rs`). It lists each Sign item within `--r` metres (40) of the
route, in driving order, with whether it faces the driver and what of it builds, and writes a
spot file: one truck pose `--back` metres (30) before each sign that faces the driver, poses
closer than `--gap` metres to the one before left out. `bench/sign-route9.json` (22 spots) and
`bench/sign-route11.json` (40 spots) were written with `--gap 70`.

What the probe counts: job 9 passes 244 sign items (85 face the driver), job 11 passes 247 (121
face the driver). All 491 build whole (no template item or text missing).

Pictures: stock and ours at all 62 spots, `A:/dev/wts-parity/route9` and
`A:/dev/wts-parity/route11` (`<id>.side.png`; sheets in `preview/`). Mean score 24.4 on route 9
(22 spots, one stock picture black) and 21 to 22 on route 11.

Sign defects found, by position:

1. Route 9 at 1465 m, right side, the JD Motel board (`/model/advert/motel_sign/jd_motel`, a
   model item, not a Sign item): its face is black in ours, beige with the motel's name in stock
   (`route9/preview/j9_1465.top.jpg`). Cause, from `ots pick`: the face's material is
   `eut2.unlit.tex.decal.mult` with vertex colour 0. The renderer has no case for `unlit.tex`
   (`effect_kind` in `wts-render/src/scene.rs` falls to the lit diffuse kind, which multiplies
   by the vertex colour), so the face is texture times zero. `docs/materials.md` section 4.26
   already has the math: `rgb = diffuse * base.rgb * L(aux[5])`, no vertex colour, no sun or
   ambient. The `.mult` ending is a blend flavor (SCS Blender Tools `shader.py`: the layer
   multiplies what is behind it), which the renderer does not have either. Not changed here
   (renderer files belong to another worker). The change: a kind for `unlit.tex` that skips the
   vertex colour and the lighting, and a blend state of destination colour times source for
   names with `.mult` that is not `.mult.dif` or `.mult2`. Done 2026-12-06 (renderer): kind `FX_UNLIT` skips the vertex colour, and `MAT_MULT` writes the product through the one source-over blend state (`fx_base.glsl` `mult_blend`: exact for a grey factor or a white surface behind). The face now draws; `unlit.tex` without `mult` is still lit by the sun.
2. Route 9 at 420 m and route 11 at 420 m, right side: the lane arrow sign and a street name
   sign stand behind a tree whose crown hangs lower and wider in ours than in stock, so they
   cannot be seen from the pose. The probe counts both as built.

Everything else a driver reads on the two routes is there and reads the same at picture scale:
street names on the signal masts, speed limits, the freeway entrance boards, the green overhead
and roadside guide boards (San Bernardino, Bakersfield, Borax Rd, Rocket Site Rd), exit and
advisory speed signs, the yellow warning diamonds, stop and yield signs, the railroad crossing
signs, the Chemso arrow board, the price totem at the drive-through, billboards.

Seen on the routes and not signs (for the owners of those parts), by position:

- Route 11 from 4400 m to about 5900 m: a dark surface hangs over the road and covers most of
  the sky. `ots pick` at `j11_4570`: the hill model `/model/rock/hills/mountains1_semidry`, 60 m
  from the camera.
- Route 11 at 6435 m and 6550 m (the Coastline Mining plant, the job's destination): bright
  green ground patches. `ots pick`: a generated ground mesh whose own material samples
  `ter_trans_placeholder.tobj`.
- Both routes, at most crossings: large worn yellow and white paint patches on the asphalt that
  stock does not have; route 9 from 1835 m, the rail yard road: manhole covers, grates and
  patches drawn several times too large.
- Both routes, right kerb in town: light blue strips along the sidewalk.
- Route 9 at 590 m and 675 m, right side: bushes on the road edge that stock does not have.

Not checked: the stock picture at `j9_1060` is black (the game's driver fell asleep), so that
spot has no comparison; ours shows no sign near it. Text was compared at picture scale
(1920x1080 frames read as 1280 px previews, four crops at full size), not letter by letter.
The camera of our picture sits a few metres further back than the game's at these spots, so a
sign right beside the truck can be in ours and outside the stock frame.
