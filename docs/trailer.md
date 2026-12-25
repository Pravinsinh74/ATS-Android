# The trailer in `ots play`

`ots play --trailer` starts the truck coupled to the install's stock dry van: on ATS the 53 ft
one (`scs.box.single_53.dryvan`, chassis `ch_53`, body `box_53` variant `dry_van`), on ETS2 the
three-axle box semi-trailer (`scs.box.single_3.dryvan`, chassis `ch_3`, body `dry_van_136`). See
"Which trailer" below. `--cargo-kg N` adds a load. Without `--trailer`
nothing here runs and `ots play` is as before.

Code: `crates/wts-app/src/trailer_model.rs` (model, coupling, scripted checks), a small hook in
`play.rs`, `SharedChunk::append` in `wts-render`, `Truck::attach_trailer_turned` in `wts-drive`.
Every file is read from the player's install at run time. Formats: SCS modding wiki (units,
accessory definitions) and ConverterPIX (model files), cited in the source.

## Which trailer (2026-12-06)

- The stock trailer is the first of `wts_freight::assets::STOCK` whose definition file and files
  the install has: `scs.box.single_53.dryvan`, then `scs.box.single_3.dryvan`. Chassis and body
  come from the resolver in `wts-freight/src/assets.rs` (body set file, then the frame whose mass
  and axle count match).
- Wheel parts (`wts_drive::trailer_wheel_part`): the trailer family's `data.sii` names them in
  `fallback[]: "<slot>|<file>"` lines (ETS2 box: `r_tire|385_55_r22_t.sii`, `r_disc`, `r_hub`,
  `r_nuts`; ATS dropdeck: `d_tire|1.sii` and so on). Where it names none (ATS box) the first file
  of `/def/vehicle/trailer_wheel/<slot>/` by name is taken, which on ATS is the set used before.
- Wheel positions are the chassis model's `wheel_r_<n>` locators or, on a drop deck, its
  `wheel_d_<n>` locators; those trailers take the `d_*` wheel parts (smaller wheels).
- `TrailerChoice::ATS_DRY_VAN` in `wts-drive` is only for the physics examples tied to ATS.

## What is read and drawn

| Piece | Source in the definitions | Drawn |
|---|---|---|
| Chassis | `chassis/ch_53.sii` `model`, variant `default` | yes |
| Axle group | `axle_model[]` on locator `axle_0` | yes, where the model puts it |
| Body | `body/box_53.sii`, variant `dry_van`, on locator `body` | yes |
| Rear doors, front wall, bumper, mud flaps, side markers | the trailer's default accessories, each on its locator | yes |
| Paint | `paint_job` base color 0.83 0.83 0.83 | yes, flat color |
| Wheels | rear tire, disc, hub and nuts from the trailer wheel definitions, left and right variants | yes, 4 positions, each spins and follows its suspension |
| Landing gear | chassis parts `brace_on` (down) and `brace_off` (up) | down when uncoupled, up when coupled |

Measured on the default trailer: 13 parts, 13 models, 20 materials, 16 textures, 26 instances,
50 draws, 24,310 triangles, read and cooked in 0.01 s (models already in the file cache).

The renderer has one moving object. The trailer's meshes, materials and instances are appended to
the truck's chunk, and each frame the trailer's instances are written in the truck's frame from
the trailer's own pose.

## Coupling

- `--trailer`: the trailer is attached before the first step, kingpin on the fifth wheel.
- Key `T` uncouples, or couples when all of these hold: speed under 1.5 m/s, fifth wheel within
  0.6 m of the kingpin, truck and trailer facing the same way (within 90 degrees).
- Uncoupled, the trailer keeps the pose it had and takes no part in the physics. It does not roll,
  cannot be hit and has no collision.
- Coupling moves the kingpin onto the fifth wheel and keeps the trailer's own heading
  (`attach_trailer_turned`).

Physics is the existing `wts-drive` trailer: mass 6,759 kg empty from the definitions, two axles,
the truck's fifth wheel at z 3.25 m, the kingpin at z -3.38 m. Cargo is a plain mass up to the
body's 20,441 kg; a value outside that range stops the program with a message.

## Camera

The chase camera moves back and up by the trailer's reach while the trailer is coupled, or while
its origin is closer to the truck than that reach plus 10 m. It eases back when the truck drives
away. From straight behind, the trailer hides the truck (same box cross-section); `--orbit 60`
shows both.

## Scripted check

`ots play --spot barstow --script --hidden --trailer` drives the junction turn, stops, uncouples at
3 s before the end, couples again 1.5 s later, and fails when any of these is true: yaw between
truck and trailer over 60 degrees, kingpin more than 0.1 m off the fifth wheel, trailer up vector
under 0.95, trailer body on the ground, uncouple or couple did not happen, uncoupled trailer moved
more than 0.01 m, any value not a number.

Runs on 2026-12-05, 1920x1080, view step 2, RTX 4090 shared with other workers:

| Run | Result | Largest yaw | Kingpin gap | Lowest up.y | Uncoupled drift | Frame mean |
|---|---|---|---|---|---|---|
| `--trailer` (empty, 5,080 kg on the fifth wheel) | PLAY PASS | 47.1 deg | 0.000 m | 0.999 | 0.000 m | 33.6 ms (GPU busy) |
| `--trailer --cargo-kg 20000` (20,114 kg on the fifth wheel) | PLAY PASS | 46.8 deg | 0.000 m | 1.000 | 0.000 m | 4.12 ms |
| no flag (control) | PLAY PASS | - | - | - | - | median 4.17 ms |

The 33.6 ms run and the control's long tail came while other workers used the GPU. The loaded
trailer run right after measured 4.12 ms, so the trailer's own cost is not visible at this load.
A timing run with the GPU held exclusively has not been done.

## Picture defects (1920x1080 pictures, pixel positions)

Side view, coupled (`side-coupled.png`, trailer at x 1005-1540, y 465-790):
- No air and electric lines between the cab and the trailer nose (x 985-1010, y 500-560). The
  truck's `trlr_cables` accessory and the chassis parts `cables_on` / `cables_off` are not drawn.
- No license plate at the rear (x 1480, y 740; locator `lp` is unused).
- Rear lamps and side markers are drawn but never lit.

Side view, uncoupled (`side-uncoupled.png`):
- The legs are down (x 1085-1145, y 590-635) with no movement between up and down
  (`trailer_brace_anim` is not read).
- The truck still stands at the nose: the script couples again in place and never drives away.
- The grey panel at x 1270-1490, y 540-640 is a road sign seen from behind, in front of the
  trailer. It is not part of the trailer.

From behind (`behind-coupled-20t.png`, `behind-uncoupled.png`):
- The truck is hidden behind the trailer.

Not the trailer's: the sky-colored ground patches (x 800-1300, y 430-480 in the uncoupled side
view) are a known world defect.

## Not compared with the stock game

None of the trailer's behavior has a stock comparison. The stock telemetry runs in
`docs/bench-drive.md` were driven without a trailer. Open items, each needing a stock run:
- off-tracking of the trailer axles through the junction turn;
- pitch and squat under braking and the load moved onto the fifth wheel;
- acceleration and braking distance at 0 and 20,000 kg cargo;
- suspension travel and wheel height on the trailer axles;
- yaw damping after a lane change, and the jackknife limit;
- the picture of this trailer at the same spot in the game.

## Still missing

| Item | Why |
|---|---|
| Collision and rolling of an uncoupled trailer | it is a frozen pose, no body in the physics |
| Landing gear animation, up and down sounds | skinned model and `.pma` not read |
| Air and electric lines, license plate, lit lamps | not drawn |
| Sliding axle position, steered axles | axle group stays at the model's position |
| Cargo models | drawn for a job: the `custom` loading method uses the game's own offset and rotation from the body's `cargo` locator (`cargo_custom_load_data`); the `area` method lays units end to end on `cargo_areas[]` (our layout). Lashing chains and straps are not drawn. Not compared with a stock picture: the runner's map preview has no trailer |
| Other bodies | not read |
| Paint jobs | a job trailer wears its pick-up company's livery (`trailer_look` in `def/company/<id>.sui`, `def/vehicle/trailer/<family>/company_paint_job/<look>.sii`, airbrush mask on UV set 1); a look the family has no file for keeps the flat chassis paint (spec: the empty `default.sii`, its base colour unknown). The company is the pick-up one (inferred). `OTS_TRAILER_LOOK=<look>` forces one. Picture: `sellgoods` on the 53 ft box |
| Lift axles | key U raises or lowers the `liftable_axle[]` axles at 0.2 a second; auto-lower above 21,000 kg or above 16,000 kg and 20 km/h; spring and damper off above 0.9. Raised height is `residual_travel` (0.12 m, spec 8.6); only the wheels move (the axle group model is one piece); the load moves to the other axles by the lever routine of spec 8.7 (kingpin as front support), in one jump when the lift fraction leaves 0. `OTS_TRAILER_DEF=scs.box.single_53_3.dryvan` builds a 3-axle box, `OTS_LIFT_AXLE=raise` presses the key at the start |
| Coupling by backing under a parked trailer in the scripted test | the script couples in place |
| Saving the parked trailer between runs | not kept |
