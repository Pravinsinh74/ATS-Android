# Teaser stills: a truck from one game in the other game's world

`ots play` can load the truck from a second game folder and stand it at a map position for
scripted stills. The code is `crates/wts-app/src/teaser.rs`; `play.rs` and `truck_model.rs`
hold short hooks. The pictures are the renderer's frame as saved: no compositing, no
retouching, no HUD.

## How two games load in one run

- The world (map, sectors, models, materials, cook store) comes from `--game`.
- The truck's definitions, models and textures are read from a second file system opened on
  `--truck-from`. The two file systems are never merged. A path both games have
  (`/vehicle/truck/share/...`, `/material/...`) is read by whichever reader asked, and each
  reader holds one game only.
- The renderer shares textures by key. A truck from another game gets its texture keys salted
  (`/play/other-game` + path), so a truck texture cannot take the place of a world texture
  with the same path. Truck mesh and material keys already sit under `/play/truck/`.
- `--truck-preset def/vehicle/truck_desktop/<name>.sii` reads the game's own showroom truck:
  cab, chassis, engine, bumpers, mirrors and paint color. ETS2 trucks need it, because their
  `data.sii` lists required slots with no defaults.
- ETS2 cab locators carry a cab suffix (`mirror_s`, `doorhndl_s`). A part whose locator is
  missing by its plain name is placed on the suffixed one.
- `--paint r,g,b` sets the base paint color (linear, 0 to 1).

## Standing the truck

`--stand x,z,heading` (or `x,y,z,heading`; heading in degrees, 0 north, 90 east) sets the truck
down without running the simulation: collision rays under each wheel, a plane through the hits,
suspension at rest. `--stand x,z,lane` snaps to the nearest lane and prints the full pose.
`--cam dist,azimuth,height,fov[,aim_up[,aim_ahead]]` orbits the truck (azimuth 0 behind, 180 in
front); `--cam-abs x,y,z,yaw,pitch_down,fov` is a free pose. Each camera saves one PNG once
every needed sector is drawn and no upload is pending for `--settle` seconds.

`ots probe find WORD...` lists every placed model whose path contains a word, with its first
position. The landmarks below were found with it.

## The six pictures (2026-12-05)

All: `--time 14:00 --frame 2560x1440 --ss 2 --settle 6 --hidden --mute`, run through
`spira-tool heavy --gpu -n teaser-run -t 580 --`. `ATS` and `ETS2` stand for the two install
folders. The ETS2 world was read from the `ets2drive` worker's cook
(`A:/dev/cache/wts-cook-ets2-3002-ets2drive`); `wts-cook-ets2-v3` is cooker version 3001 and
the current code refuses it.

Kenworth W900 (ATS) in the ETS2 world, common flags
`ots play --game ETS2 --map europe --cook <ets2 cook> --truck-from ATS --truck kenworth.w900 --paint 0.20,0.004,0.004`:

| Picture | Place | Flags |
|---|---|---|
| `run/teaser/ets2-gate.png` (pick) | Brandenburg Gate, Berlin | `--stand 10711.0,38.7,-10026.8,-55.6 --cam 14,150,1.8,44,3.0,0` |
| `run/teaser/ets2-berlin.png` | TV tower, St. Mary's Church, Red City Hall, Berlin | `--stand 11242.5,38.7,-10185.7,-125.8 --cam 18,215,1.8,36,3.5,0` |
| `run/teaser/ets2-bridge.png` | Arch bridge, Rotterdam | `--stand -19477.7,18.8,-9155.8,-179.1 --cam 14,168,1.6,42,3.0,0` |

Scania S (ETS2) in the ATS world, common flags
`ots play --game ATS --truck-from ETS2 --truck scania.s_2016 --truck-preset def/vehicle/truck_desktop/scania_s_2016.sii --paint 0.02,0.10,0.45`:

| Picture | Place | Flags |
|---|---|---|
| `run/teaser/ats-vegas.png` (pick) | Welcome sign, Las Vegas | `--stand -85280.3,39.4,7746.8,192 --cam 16,160,1.7,48,3.0,0` |
| `run/teaser/ats-us93.png` | US 93 near Hoover Dam | `--stand -81909.4,79.0,7307.3,-44.9 --cam 15,152,1.8,40,2.6,0` |
| `run/teaser/ats-vegas-close.png` | Las Vegas, truck 12 m farther south | `--stand -85282.8,7758.5,192 --cam 13,150,1.7,44,3.2,0` |

`run/teaser/shoot.sh NAME ets2|ats STAND CAM...` wraps these; the exact command of each run is
in `run/teaser/NAME.cmd.txt`. `run/` is not in git.

## Defects still visible, by position

Both trucks stand without a trailer. The sky is the engine's own procedural sky.

`ets2-gate.png`
- W900 bumper, exhaust stacks, air cleaner and fuel tank (center): chrome reads as flat pale
  gray or white. The engine reflects its procedural sky, not the game's reflection map.
- White office building (right half): walls overexposed to plain white, windows plain black.
- Pavement left of the truck: overexposed, tile pattern nearly gone.
- Gate: cut off by the left and top edges; its side wing fills the middle instead.
- Street lamp (left): glass globes are opaque gray.
- Trees (right): leaf cards show hard square edges.
- Seen from higher up, a sky-colored strip runs between the road edge and the curb here. It is
  hidden at this camera height.

`ets2-berlin.png`
- TV tower (top center): shaft is an untextured pale cylinder.
- Tree (top left): leaves are large flat blurred cards with square edges.
- Pavement (bottom left): dark triangular slivers between slabs, and a dark wedge at the
  frame's bottom edge.
- Lamp post (right): crosses the whole frame in front of the scene.
- Trees behind the truck: some are dark, flat silhouettes (right of the City Hall tower).
- W900 chrome as above.

`ets2-bridge.png`
- W900 hood (center): paint turns pink where it reflects the sky at a shallow angle.
- W900 bumper: flat off-white, no reflection.
- Road: lane lines draw pink (left foreground and right lane).
- Tree (left, behind the rail): a bright flat green card.
- Truck is seen nearly head-on, not three-quarter.

`ats-vegas.png`
- Scania cab front (center): the visor edge above the windshield draws as a jagged pale line.
- Scania paint: the cab side has faint lighter streaks from the showroom paint job texture.
- Power lines (top): eight thick black cables cross the whole sky.
- Fence (bottom left): thin bars alias into broken lines.
- Truck takes about a fifth of the frame width; it could be larger.

`ats-us93.png`
- Terrain behind the guard rail (left): a flat dark blue wall where a far hillside should be,
  and a dark wedge behind the concrete structures (right of the rock).
- Sand: flat, with straight texture seams.
- Guard rail (left): very dark, almost black.
- Far right edge: a dark slanted slab (unlit terrain).
- Scania as above.

`ats-vegas-close.png`
- The truck hides most of the welcome sign; only "WELCOME to Fabulous" shows above the roof.
- Power lines and fence as in `ats-vegas.png`.
- Pale square slab on the lawn (bottom left) with no texture detail.

## Not done

- Chrome that mirrors the surroundings (needs the game's reflection map or a rendered one).
- Golden Gate, Monument Valley, Gateway Arch, Eiffel Tower, Atomium and the Dutch windmill were
  scouted and dropped: the landmark was a far-off backdrop model or hidden, or the spot had
  larger faults (sky-colored holes in the ground, wrong fence texture, a rock over the road).

## Trucks with no cross-game mod (checked 2026-12-05)

Checked by web search of the mod sites (modland, allmods, Steam Workshop, the SCS forum).

- ATS trucks in ETS2: every released ATS truck already has an ETS2 port. The "American truck
  pack" v2.3 lists the whole set, including the VNL 2025, VNR Electric, 57X and Cascadia 2024.
  No ATS truck passes this test, so the Brandenburg Gate picture still uses the W900.
- ETS2 trucks in ATS: ports exist for the Scania S, Volvo FH6, DAF XD, MAN TGX 2020 and Iveco
  S-Way. No ATS port was found for the three electric trucks: Scania S BEV, Renault E-Tech T
  and DAF XF Electric.

Three more stills at the Las Vegas sign, same stand and camera as `ats-vegas.png`, with
`--truck` and `--truck-preset` swapped (exact flags in each `.cmd.txt`):

| Picture | Truck | Defects |
|---|---|---|
| `ats-vegas-bev.png` (pick) | `scania.s_2024e` | Same as `ats-vegas.png`. It looks like the diesel Scania S apart from the "45 S" badge. |
| `ats-vegas-etech.png` | `renault.etech_t` | Windshield is opaque pale white. Road surface in the foreground is blurred. "100% ELECTRIC" door text reads well. |
| `ats-vegas-dafe.png` | `daf.xf_electric` | Windshield is opaque white. Red paint. |

The white windshields come from the glass rule in `draw.frag`: these two trucks have a pale
glass tint and a stronger reflection value than the Scania, and the rule turns that into
opacity. Not changed here, because the shader is shared and fitted to stock pictures.
