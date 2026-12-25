# Vehicle physics data in ATS 1.62 definition files

Scope: what the player's own ATS install carries as text data for truck and trailer physics, so
the M2 physics (one stock truck, our own model) knows what it can load and what it must invent.
Read from the local install, game version 1.62. Nothing from `amtrucks.exe` was used. No game
file is copied here; values are short examples.

How it was read: `roadwright ls` and `roadwright extract <archive> <prefix> <outdir>` (the
`rw-hashfs` reader in the Roadwright repo). The `.sii` files in these archives are plain text
(`SiiNunit { unit : name { attr: value } }`), not the binary 3nK form. Arrays are `attr[]: v`
(append) or `attr[0]: v` (indexed). `@include "x.sui"` pulls in a fragment. Text between `@@..@@`
is a localization key.

Marks used below: **[data]** read from the files; **[guess]** my reading of what it controls,
unverified against the game.

## Where the data lives (archives)

| Content | Archive | Path |
| --- | --- | --- |
| Global physics constants | `def.scs` | `def/vehicle/physics.sii` |
| Interior (driver seat) camera physics | `def.scs` | `def/vehicle/physics_interior_camera.sii` |
| Stock wheel parts (tires, discs, hubs, rims) | `def.scs` | `def/vehicle/{f,r}_{tire,disc,hub,nuts,wheel}/*.sii`, `rim_data.sii` |
| Trailer parts and defs | `def.scs` | `def/vehicle/trailer/<family>/*.sii`, `trailer_owned/scs.<family>/chassis/*.sii`, `trailer_defs/*.sii`, `trailer_chain_types/*.sii` |
| One truck brand | its DLC archive, e.g. `dlc_peterbilt_579.scs` | `def/vehicle/truck/peterbilt.579/{engine,transmission,chassis,cabin}/*.sii`, `data.sii` |

The Peterbilt 579 tree is 491 files, 317 KB. There is no `truck_physics` or `trailer_physics`
unit anywhere; the only global physics unit is `physics_data : .phdata` in `physics.sii`.

## Big finding: geometry and suspension are not in the .sii files

The `.sii` files give engine, gearbox, per-axle mass, powered axles and tuning scalars. They do
not give: wheel positions, wheel radius, track width, wheelbase, steerable axles, spring rate,
damper rate, suspension travel, fifth-wheel position, trailer axle positions, center of mass
or inertia. `chassis/*.sii` points at `/vehicle/truck/peterbilt_579/truck.pmd` and `truck.pmc`
(model descriptor and collision). `truck.pmd` is only 1.8 KB and lists materials. So the
per-vehicle layout is in binary model data (`.pmd` locators, `.pmc`, `.pmg`) or is derived by
the engine. **[guess]** Wheel and hookup locators are named points in the `.pmd`. This needs a
`.pmd` parser (public format docs: SCS modding wiki) before it is confirmed.

Second source: the public SCS telemetry SDK exposes truck and trailer config (wheel count,
per-wheel position, radius, steerable, simulated, powered, liftable; gear ratios; differential
ratio; rpm limit; brake air pressure; fifth-wheel position). `rw-bridge` today registers only
the live channels (see the last section), not these config channels. Registering them is the
cheapest way to get the geometry. **[guess]** from memory of the SDK header; check the header
in the SDK folder before relying on exact channel names.

## 1. Global physics: `physics_data` (`def/vehicle/physics.sii`)

One unit, `physics_data: .phdata`, `version: 2`. All values below are the shipped ones **[data]**.
Meanings are **[guess]** from the file's own comments plus the name.

| Attribute | Value | Units | Probably controls |
| --- | --- | --- | --- |
| `steering_speed_coef` | 4.0 | factor at 100 km/h | Auto-centering speed rises with speed; this is the speed term. File comment says coefficient 1 equals full-turn speed. |
| `steering_angle_coef` | 2.0 | factor at full lock (30 deg) | Angle term of the same auto-centering. Result = speed term x angle term. |
| `steering_ratio_coef` | 0.95 | ratio | Upper limit of the result, relative to what the player steers. |
| `steering_sensitivity_multiplier_0kmh` / `_100kmh` | 1.25 / 0.5 | factor | Keyboard and gamepad (relative steering) sensitivity versus speed, linear. |
| `steering_sensitivity_multiplier_minimum` / `_maximum` | 0.25 / 10.0 | factor | Clamp on that multiplier. |
| `fifth_wheel_pitch` / `_roll` | 20 / 3 | deg | Max relative pitch and roll between truck and semitrailer at the hitch. |
| `trailer_joint_pitch` / `_roll` | 20 / 3 | deg | Same for trailer-to-trailer joints (doubles, B-doubles). |
| `spreader_joint_pitch` / `_roll` | 5 / 3 | deg | Same for spreader-bar joints (heavy cargo). |
| `brake_torque_factor` | 1.0 | scale | Global brake strength. |
| `braking_curve_peak_rel` | 1.5 | ratio | Brakes are this much stronger at low speed than at the plateau. |
| `brake_characteristic_rpm` | 250.0 | wheel rpm **[guess]** | Where the braking curve bends. |
| `brake_balance` | 1.1 | ratio | Front brakes stronger than rear by this factor. |
| `max_brake_temperature` | 200.0 | deg C **[guess]** | Brake fade ceiling. |
| `brake_cooling_rate` | 0.01 | per s **[guess]** | Cooling speed. |
| `brake_friction_warming_rate` | 4.0 | per unit work **[guess]** | Heating while braking. |
| `cabin_max_pitch_angle_front` / `_rear` / `_roll_angle` | 2.25 each | deg | Cab body tilt limit on its mounts. |
| `cabin_suspension_travel` | 0.05 | m | Vertical cab mount travel. |
| `cabin_suspension_damping_factor` | 1.0 | scale | Cab damper strength. |
| `cabin_sway_bar_factor` | 1.0 | scale | Cab roll stiffness. |
| `cabin_cog_height_offset` | 0.5 | m **[guess]** | Pivot height of cab motion. |
| `cabin_mass` | 650.0 | kg | Mass of the cab on its mounts. |
| `damping_scaling_front_factor` / `_rear_` / `_trailer_` | 1.0 / 0.5 / 0.5 | scale | Per-axle-group damper strength. Front is twice rear and trailer. |
| `sway_bar_stiffness_factor` | 1.0 | scale | Anti-roll bar, front axle only (file comment). |
| `thrust_characteristic_viscosity_factor` | 1.0 | scale | Strength of engine drag ("engine braking", not the exhaust brake). |
| `transmission_viscosity_factor` | 1.0 | scale | Gearbox drag. |
| `transmission_viscosity_retarder_factor` | 1.0 | scale | Retarder drag strength. |
| `wheel_viscosity_factor` | 1.0 | scale | Rotational wheel resistance. |
| `clutch_viscosity_factor` / `clutch_connected_viscosity_factor` | 1.0 / 10.0 | scale | Clutch coupling strength, slipping and engaged (automatic). |
| `manual_clutch_viscosity_factor` / `manual_clutch_connected_viscosity_factor` | 0.5 / 10.0 | scale | Same for the manual clutch. |
| `torque_converter_viscosity_factor` / `torque_converter_locked_viscosity_factor` | 0.2 / 10.0 | scale | Torque converter coupling, open and locked (Allison boxes). |
| `inertia_scaling_const` | 1.0 | scale | Overall flywheel inertia scale. |
| `transmission_rel_flywheel_inertia` | 0.5 | ratio | Gearbox inertia as a fraction of the flywheel's. |
| `air_resistance` | 3.0 | per speed squared | File comment: resisting force = `air_resistance` x speed squared. Unit system unstated (probably m/s and N, so 3.0 N per (m/s)^2 is about drag area x half air density; **[guess]**, check against coast-down). |
| `bristle_stiffness_longitudinal_factor` / `_lateral_` | 1.0 | scale | Tire bristle (brush) model stiffness. |
| `bristle_damping_longitudinal_factor` / `_lateral_` | 1.0 | scale | Tire bristle damping. |
| `slip_longitudinal_factor` / `slip_lateral_factor` | 1.0 | scale | Slip response scaling. |

Notes:
- Almost every factor is 1.0, so the real numbers sit in the engine, in per-part data and in
  code. The factors are multipliers on constants that are not in the files.
- The bristle and slip factors say the game uses a bristle (brush) tire model. The base
  stiffness, damping and friction coefficients it multiplies are not in any file.
- Chassis and trailer chassis have no mass-distribution fields beyond per-axle weight.

`physics_interior_camera.sii` (`physics_interior_camera_data: .picdata`) is driver-view
head motion, not vehicle physics: `pitch_limit_forward` 5.0, `pitch_limit_backward` 8.0,
`height_limit` 0.16, `driver_seat_restitution` 0.8, pitch and height stiffness and damping
factors (1.0, 0.55, 0.5, 0.4), `centrifugal_acceleration_compensation_factor` 1.0. Useful for
camera feel only.

## 2. Truck: Peterbilt 579 (`dlc_peterbilt_579.scs`)

A truck is assembled from accessory units chosen per slot. `data.sii`
(`accessory_truck_data : vehicle.peterbilt.579`) lists cameras, a fallback part per slot
(chassis `long`, cabin `standard`, engine `isx12`, transmission `10_speed`, tire `1`, ...) and
required slots. For M2 use the fallbacks: `chassis|long.sii`, `cabin|standard.sii`,
`engine|isx12.sii`, `transmission|10_speed.sii`.

### 2.1 Engine (`accessory_engine_data`, `engine/*.sii`, 10 variants)

Example `isx15_450.sii` (Cummins ISX15, 450 hp) **[data]**:

| Attribute | Example | Units | Probably controls |
| --- | --- | --- | --- |
| `torque` | 2237 | N m | Peak torque; scales the curve. Matches 1,650 lb-ft in `info`. |
| `torque_curve[]` | `(0,0.0) (500,0.5) (1150,1) (1400,1) (1800,0.79) (2000,0.71) (2400,0)` | (rpm, fraction of `torque`) | Full-throttle torque versus rpm, piecewise linear **[guess]**. |
| `rpm_idle` | 650 | rpm | Idle target. |
| `rpm_limit` | 2000 | rpm | Governed maximum. Others: 2100, 2200. |
| `rpm_limit_neutral` | 1600 | rpm | Rev limit with no gear (present on 6 of 10 engines; absent means the normal limit **[guess]**). |
| `rpm_range_low_gear` | (800, 1500) | rpm | Automatic shifter's target band in low gears. |
| `rpm_range_high_gear` | (1100, 1500) | rpm | Band in high gears. |
| `rpm_range_power` | (1500, 2000) | rpm | Band used when shifting for power (kick-down or heavy load). |
| `engine_brake` | 2.0 | scale **[guess]** | Strength of the exhaust/engine brake. |
| `engine_brake_positions` | 3 | count | Number of exhaust-brake steps. |
| `engine_brake_downshift` | 0 | flag **[guess]** | Whether the box downshifts to hold speed with the brake. |
| `volume` | 14.9 | L | Displacement. Likely cosmetic or used for sound and fuel **[guess]**. |
| `info[]` | "450 hp (336 kw)", "1,650 lb-ft", "1,200 rpm" | text | UI only; the last is the peak-torque rpm. |
| `price`, `unlock`, `name`, `icon` | - | - | Economy and UI. Not physics. |
| `@include "sound.sui"` | - | - | Sound set. Not physics. |

Checks done on the data: peak power from the curve for ISX15_450 is 2237 N m x 0.71 x
(2000 rpm x 2 pi / 60) = about 332 kW at 2000 rpm, against the 336 kW in `info`. So `torque`
and the curve are real engine-output numbers, not a game scaling.

Other engines, same shape. Peak torque (N m): ISX12 1830 (370 hp), ISX12_425 2237, MX13_405 1966,
MX13_430 2102, ISX15_450 2237, ISX15_550 2508, MX_500 2508, ISX15_600 2779. All curves start
`(0, 0.0)`, jump to `(500, 0.5)`, reach 1.0 between 900 and 1150 rpm, hold to 1300-1400, then
fall, ending at `(2400, 0)`.

Not in the file: flywheel inertia, internal friction or pumping loss, throttle response lag,
turbo lag, fuel flow, engine-brake torque curve, starter. `engine_brake` and the global
`thrust_characteristic_viscosity_factor` are the only drag controls.

### 2.2 Transmission (`accessory_transmission_data`, `transmission/*.sii`, 11 variants)

Example `13_speed.sii` (Eaton UltraShift 13-speed) **[data]**:

| Attribute | Example | Units | Probably controls |
| --- | --- | --- | --- |
| `ratios_forward[i]` | 12.29, 8.51, 6.05, 4.38, 3.2, 2.29, 1.95, 1.62, 1.38, 1.17, 1.0, 0.86, 0.73 | ratio, input rev per output rev | One entry per forward gear, low to high. |
| `ratios_reverse[i]` | -15.06, -12.85, -4.03 | ratio (negative) | Reverse gears. 1 to 4 entries depending on the box. |
| `differential_ratio` | 3.55 | ratio | Final drive (rear axle). Overall = gear x differential. 3.55 here, 2.85 on the 10-speed, 3.25 on the 18-speed, 2.64 to 3.55 on Allisons. |
| `retarder` | 3 | steps | Retarder positions; absent means no retarder (5 of 11 variants have it). |
| `stall_torque_ratio` | 2.42 | ratio | Torque converter multiplication at stall (only the 5 Allison automatics). |

The default 10-speed (fallback transmission): 15.42, 11.52, 8.55, 6.28, 4.67, 3.3, 2.46, 1.83,
1.34, 1.0; reverse -18.18 and -3.89; differential 2.85. Allison 6-speed: 4.7, 2.21, 1.53, 1.0,
0.76, 0.67; differential 3.42. Box sizes: 10, 13, 18 forward (Eaton) and 6, 7, 10 (Allison).

Not in the file: shift time, clutch torque capacity, per-gear efficiency, torque converter
curve (only the stall ratio), retarder torque, auto-shift thresholds beyond the engine's rpm
bands, shift logic.

Sanity check from ratios: 10-speed top gear 1.0 x 2.85 differential. With a ~1.05 m tire
diameter (**guess**, not in data) the truck does about 62 mph at 1450 rpm and about 86 mph at
2000 rpm, which is plausible for cruising on a 10-speed with an ISX. The tire diameter is a
missing parameter (see the last section).

### 2.3 Chassis (`accessory_chassis_data`, `chassis/*.sii`, 14 variants)

Example `long2.sii` (6x4, 300 gal) **[data]**; one entry per axle in the arrays, front first:

| Attribute | Example | Units | Probably controls |
| --- | --- | --- | --- |
| `kerb_weight[]` | 5202, 2027, 2027 | kg per axle | Empty truck mass carried by each axle. Total 9256 kg. Short 4x2: 4645, 1805 (6450 kg). |
| `powered_axle[]` | false, true, true | per axle | Which axles get drive torque. 4x2 is `[false,true]`; 6x2 powers one rear axle. |
| `liftable_axle[]` | false, true, false | per axle | Which axle can lift (`_ml` variants, with a mid-lift axle). Absent on non-lift chassis. |
| `residual_travel[]` | 0.1, 0.088, 0.088 | m (**[guess]**) | Suspension travel left when empty, or its working point. The comment in `physics.sii` says "travel and working point" were tuned in 1.33. |
| `tank_size` | 1136 | L | Fuel tank size. 568 to 1136. |
| `air_tank_pressure` | 8.5 | bar **[guess]** | Air brake reservoir pressure. |
| `nominal_voltage` | 12 | V | Electrics. Not physics. |
| `model`, `collision`, `variant`, `look` | pmd/pmc paths | - | Where the geometry and collision are. Locators and physics layout live there. |
| `defaults[]`, `conflict_with[]`, `price`, `unlock`, `info[]` | - | - | Part compatibility and UI. |
| `extended_shadow_*`, `ui_shadow` | - | - | Shadow only. |

The 14 chassis: long, long2 (6x4), short, short2 (6x4), short_4x2, short2_4x2, plus 6x2
(pusher or tag axle) versions of each and `_ml` (mid-lift) versions. 4x2 has two entries in the
arrays, everything else three. Front axle is 4645 to 5202 kg because it carries engine, cab and
sleeper.

Not in the file: wheelbase, axle spacing, track width, frame stiffness, center-of-mass
position, yaw/pitch/roll inertia, steer lock angle, steering geometry (Ackermann), steering
ratio, spring rate, damper rate, anti-roll bar rate, travel limits.

### 2.4 Cabin (`accessory_cabin_data`, `cabin/*.sii`)

Three cabs: `standard`, `duty`, `exclusive`. Physics-relevant attributes **[data]**:
`suspension: false` (no per-cab air suspension flag on `standard`; **[guess]** meaning the
cab-mount suspension simulation is off for it, with cab motion otherwise from
`physics_data`), and model paths. Everything else is window and wiper animation and part
compatibility. Cab mass comes from `physics_data.cabin_mass` (650 kg) globally, not per cab.

### 2.5 Wheels and tires (`def/vehicle/{f,r}_tire`, `_disc`, `_hub`, `_nuts`, `_wheel`)

Tire units (`accessory_wheel_data`, `f_tire/1..3.sii`, `r_tire/1..3.sii`) hold only:
`name`, `price`, `unlock`, `icon`, `model` (a front or rear tire mesh), `look` (texture
variant, for example `dynamix` or `vortex`), `suitable_for[]` (which disc fits). The disc unit
(`accessory_rim_data`) adds `tire_shift: -0.02` (m **[guess]**, visual offset of tire on rim).
Hub and nuts units are cosmetic. `rim_data.sii` lists default parts per wheel type
(`f`, `r`, `p`, `q`, and trailer types).

So there is **no** tire radius, width, load rating, grip coefficient, rolling resistance,
cornering stiffness or friction value in any `.sii` file. The tire name in the UI names a size
(285/75R24.5 "dynamix"), which gives a nominal radius (about 0.52 m **[guess]** from the size
code, 285 mm x 0.75 + 12.25 in), but the physics radius is likely from the model. Tire
choice (`dynamix`, `vortex`, a third) does not carry different physics numbers in these files.
**[guess]** Any grip difference between tires would come from code keyed on the name, or
there is none.

Ground surfaces (`wheel_substance` in the bridge, `def/.../surface*` not found in `def.scs`
under this name) are a separate topic; where friction per surface lives is not found yet.

### 2.6 Brakes

Brake data is only in `physics_data` (section 1): `brake_torque_factor`,
`braking_curve_peak_rel`, `brake_characteristic_rpm`, `brake_balance`, the three temperature
fields, plus `air_tank_pressure` in the chassis and `retarder` in the transmission. There is no
per-truck brake size or torque. **[guess]** The base brake torque is a code constant scaled
by axle load or wheel size.

### 2.7 Suspension

Per truck: `residual_travel[]` per axle (chassis) and the global damping and sway-bar factors.
There is no spring rate, damper curve or axle geometry. The `physics.sii` header says the
spring "linearity curve" and chassis damping "linearity curve" exist (progressive, to mimic air
springs; compression and rebound differ) but those curves are not in any `.sii` file; they are
in code or model data. **[guess]**

## 3. Trailer: SCS 53 ft dry van, 2 axles (`def.scs`)

A stock trailer in a job is a `trailer_def` that names a body type and chain type; its parts
come from a chassis unit.

`trailer_defs/scs.box.single_53.dryvan.sii` (`trailer_def`) **[data]**:

| Attribute | Example | Units | Probably controls |
| --- | --- | --- | --- |
| `chassis_mass` | 6758.53 | kg | Empty trailer chassis mass (14,900 lb). |
| `body_mass` | 0 | kg | Extra body mass (the box is folded into the chassis mass for this one). |
| `gross_trailer_weight_limit` | 27200 | kg | Max total trailer weight; cargo cap is the difference. |
| `length` | 16.1544 | m | Overall length (53 ft). |
| `axles` | 2 | count | Axle count. |
| `volume` | 112.56 | m3 | Cargo volume. |
| `body_type`, `chain_type` | dryvan, single | enum | Category. `chain_type` is `single`, `double`, `rmdouble` or `bdouble` (trailer combination). |
| `mass_ratio[]` | 1 | fraction | Split of the cargo mass across trailers in a chain. |

`trailer_owned/scs.box/chassis/ch_53.sii` (`accessory_chassis_data`) **[data]**:
`trailer_mass` 6758.53 kg; `cog_cargo_mass_min` 0.0 and `cog_cargo_mass_max` 23600.0 kg (range
over which the cargo's center of mass is applied **[guess]**); `residual_travel[]` 0.12, 0.12
(m, one per axle, trailer suspension working point **[guess]**); `axle_model_sliding_limits`
(2.62, 0.0) m (how far the tandem slides forward and back, front and rear limits);
`axle_model[]`/`axle_model_collision[]` mesh paths; `trailer_brace_*` (landing legs,
cosmetic). Variants: `ch_53_3a` has three axles, `liftable_axle[]: false,false,true`, mass
7393.56 kg; `ch_53_f` and `ch_53_r` are front or rear halves of doubles.

The non-owned (job traffic) chassis `trailer/scs_box/dry_53_f.sii` has the same fields
(`trailer_mass` 6531.8, `residual_travel[]` 0.12 x2) with `lods[]` and `detail_model`.

Hitch: `fifth_wheel_pitch/roll` and `trailer_joint_*` in `physics_data`, trailer cables
(`trlr_cables`, visual and air-line model only). Hookup position, kingpin height, kingpin
overhang and any coupling stiffness are not in the files. **[guess]** They are locators in the
trailer and truck `.pmd`.

Trailer wheels (`trailer_wheel/{d,f,r,s}_{tire,disc,hub,nuts,cover}`, `t_wheel`): same
cosmetic-only structure as truck wheels. Example `d_tire/t1.sii`: `look: dyna_255_70`,
`suitable_for`. No tire size or brake data.

Not in the file: trailer axle positions, trailer brake force, trailer tire data, landing-gear
or kingpin geometry, trailer inertia, air-suspension rate, braking proportion between truck and
trailer.

## 4. Quick map: where each requested item lives

| Item | In .sii? | Where |
| --- | --- | --- |
| Engine torque curve, rpm limits, peak torque | yes | `engine/*.sii` |
| Engine power | derived | torque x curve x rpm; `info[]` text agrees |
| Gear ratios, differential, retarder step count | yes | `transmission/*.sii` |
| Truck mass | per axle only | `chassis/*.sii` `kerb_weight[]`; cab 650 kg in `physics.sii` |
| Axle count, powered, liftable | yes | `chassis/*.sii` |
| Wheelbase, axle positions, wheel radius, track | no | model locators or telemetry config |
| Suspension rate, damping, travel limits | partly | only `residual_travel`, scaling factors; rates not found |
| Tire grip, stiffness, rolling resistance | no | bristle factors (all 1.0) only; base values in code |
| Brake torque | partly | global factors in `physics.sii`; no base value |
| Cabin | partly | `cabin_*` in `physics.sii` |
| Trailer mass, length, axles, sliding tandem | yes | `trailer_defs`, `trailer_owned/*/chassis` |
| Hitch geometry | no | model locators; angle limits in `physics.sii` |
| Air drag | partly | one scalar `air_resistance` |
| Surface friction | not found | not in `def.scs` vehicle dir; look under `def/` for substances later |

## 5. What our physics needs that the data does not give

Parameters we must invent, measure from the model files, or tune against `rw-bridge`
telemetry. Marks: **M** read from model/SDK config once parsed; **T** tune against telemetry;
**I** invent and pick a sane default.

1. **Wheel layout**: wheel positions, radius, track width, wheelbase, which are steerable
   (**M**; also available as SDK config channels).
2. **Tire force model**: peak friction coefficient, longitudinal and lateral stiffness, relaxation
   length, load sensitivity, rolling resistance, per-surface friction (**T**, start **I**). The
   `bristle_*` and `slip_*` factors only scale constants we do not have.
3. **Suspension**: spring rate and progression, damper compression/rebound curves, bump stops,
   anti-roll stiffness, travel limits per axle (**T** against `wheel_deflection`; kerb weight and
   `residual_travel` give the static working point: rate roughly axle load / travel).
4. **Center of mass and inertia** of truck, cab, trailer and cargo (**I**; `cog_cargo_mass_*` hints
   at the cargo range; chassis gives only per-axle loads, from which the longitudinal CoM follows
   once wheel positions are known).
5. **Steering**: max lock angle (the file comment says 30 deg for the wheel, but the truck lock
   angle is not given), steering ratio, Ackermann, rack speed, auto-center torque (**T**).
6. **Engine dynamics**: flywheel inertia, internal friction and engine-brake torque curve, throttle
   response time, exhaust-brake torque per step (**I**/**T** from rpm decay in `engine_rpm`
   telemetry on lift-off).
7. **Drivetrain**: clutch capacity and engage curve, shift time and torque cut, per-gear
   efficiency, torque-converter curve, retarder torque per step, driveline inertia, differential
   lock behavior (**I**/**T**). `transmission_rel_flywheel_inertia` 0.5 is the only hint.
8. **Automatic shift logic**: when to up/downshift. The engine's three rpm bands are the only
   input; the rule itself is ours (**I**; compare `gear` telemetry).
9. **Brakes**: base brake torque per axle, air-brake lag, front/rear/trailer split, fade
   (`brake_*` factors only scale) (**T** from deceleration versus brake input in telemetry).
10. **Aero and drag**: drag area, rolling resistance, one scalar `air_resistance` is all (**T**
    from coast-down in `speed` telemetry).
11. **Hitch**: kingpin position and height, coupling stiffness and damping, angle limits are in
    `physics.sii` (use them), the geometry is not (**M**).
12. **Trailer**: axle positions, tandem slide positions, air-suspension rate, trailer brake
    proportion, landing gear, inertia (**M** where locators exist, else **I**).
13. **Cargo**: load as mass at a CoM, shift/slosh behavior (**I**).
14. **Cab motion**: spring and damper rate. Travel 0.05 m, mass 650 kg and pitch limits are given,
    not the rates (**I**).
15. **Ground contact**: surface types and their friction (the bridge reports `wheel_substance`
    names; the table of substance to friction was not found in the files) (**T**).

### Telemetry we have to tune against (from `rw-bridge`)

Live channels registered today: `truck.speed`, `truck.local.velocity.linear`,
`truck.local.acceleration.linear`, world placement, engine rpm and gear, input and effective
steering/throttle/brake, per-wheel `substance`, `on_ground`, `suspension.deflection` and
`angular_velocity`, plus trailer placement and heading. Missing for tuning, to add: wheel
config channels (radius, position, steerable, powered, liftable), truck and trailer config
(rpm limit, ratios, brake air pressure, fifth-wheel position), fuel flow, brake air pressure,
engine torque output, and trailer wheel channels. Use fixed-input scripts (full throttle from
rest, lift-off coast-down, full brake from 40 mph, constant-radius steering, step bumps) so each
unknown has an isolated test.

## 6. Ten parameters that decide driving feel

1. Engine `torque_curve` and `torque` (shape of pull and rpm dips).
2. Gear ratios and `differential_ratio` (shift points, top speed, launch).
3. Tire friction and stiffness (grip, understeer, trailer sway). Not in data.
4. Suspension rates and damping per axle (body roll, pitch, bounce). Not in data.
5. Per-axle `kerb_weight[]` plus center of mass (weight transfer, traction). Partly in data.
6. Brake torque, `brake_balance`, `braking_curve_peak_rel` (stopping distance, nose dive).
7. Steering lock, ratio and auto-centering (`steering_*` coefficients, speed dependence).
8. Hitch behavior and trailer mass, axle layout (`trailer_mass`, `fifth_wheel_*`, `residual_travel`).
9. Engine drag and engine brake (`engine_brake`, `thrust_characteristic_viscosity_factor`,
   `retarder`) for downhill feel.
10. Drag and rolling resistance (`air_resistance`) for coasting and top speed.
