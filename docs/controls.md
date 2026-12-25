# Controls in `ots play` against the stock game's defaults (2026-12-06)

Code: `crates/wts-app/src/controls.rs` (keys, mouse look, gamepad buttons, the key-press check) on top of
`crates/wts-input` (axes, key ramps, wheels; see `input.md`).

## Sources

- `/def/default_input_setup.sii` in the player's install (read with `ots probe cat`). It holds the keyboard key
  of each driving action that a gamepad can also do, the XInput gamepad layout with short and long presses, and
  the dead zones. Read as data; nothing from it is in the repo.
- SCS's page on `controls.sii`: <https://eurotrucksimulator2.com/input_config.php>.
- Rows marked "manual" are stock defaults from the game's printed key list and the options screen. They are not
  in the install file above, and no stock `controls.sii` was on this PC to check them against (the test homes
  that `rw-runner` makes hold none).

## Keyboard and mouse

| Action | Stock default | Source | Ours now | Ours before | State |
|---|---|---|---|---|---|
| Throttle | W, Up | manual | W, Up | same | Match |
| Brake and reverse | S, Down | manual | S, Down (brake only) | S, Down, Space | Key matches. Stock's automatic box backs up when the brake is held at a stop; ours does not. |
| Steer | A / D, Left / Right | manual | same | same | Keys match. Ramp not measured, see below. |
| Shift up, down | Left Shift, Right Shift / Left Ctrl, Right Ctrl | install file | same (range up, down) | E / Q | Match |
| Parking brake | Space | install file | Space | P | Match |
| Engine start, stop | E | install file | E | none | `Truck::set_engine`: off runs the engine down (no throttle or torque, no restart by itself); on cranks 1.2 s (an estimate, the engine def has no cranking time) and idles. The sound stops while it is off; there is no starter sound. The dash needle falls to 0; no dark-dash state yet. |
| Lights (off, parking, low beam) | L | install file | L | L | Matches: off, parking, low beam, off (`truck_lights::switch`). High beam needs the low beam. |
| High beam | K | install file | K | K | Matches the key. State and the dash lamp only (lit with the light switch on); the beams on the road and the lens do not change: the renderer has no high-beam lamp. |
| Light horn | J | install file | none (J opens the job list) | none | Missing; J is taken by the job list, which stock opens from its menus. |
| Beacon | O | install file | none | none | Missing |
| Wipers | P | install file | P | V | Match |
| Left, right indicator | [ , ] | install file | [ , ] | [ , ] | Matches the keys. Dash arrows flash, the cab tick plays, and the signal cancels when the wheel goes past 30% toward its side and comes back under 8% (both shares and the flash rate are not measured against stock). The lenses on the truck do not flash: the renderer has no turn-signal lamp. |
| Hazard lights | F | install file | F | F | Matches the key. Both arrows and the hazard lamp flash, the tick plays. Lenses as above. |
| Horn, air horn | H, N | install file | H, N | H, N | Both keys sound the one horn sample while held. No separate air horn. |
| Couple or drop the trailer | T | install file | T | H | Match |
| Cruise control | C | install file | C | C | Matches the key. Holds the speed the truck has at the press, from 30 km/h up; C again or the brake lets go. It only adds throttle, so the truck runs over the set speed downhill. A line above the speed dial shows the set speed in both units; the route advisor's own cruise items (2311, 2312) stay hidden. Stock has no default keys for faster, slower and resume; none here. The 30 km/h floor and the pull back to the set speed are not measured against stock. |
| Engine brake, retarder up and down | B, ; and ' | install file | B held, ; and ' | none | `brakes.rs`: B held is the engine brake (off the throttle only for the sound), ; and ' step the retarder (the W900 has 3 levels). Gamepad: none. |
| Cruise set speed up, down | none on keyboard (wheel buttons) | install file | 0 and - | none | Ours: steps of 5 km/h like the stock `g_cruise_control_grid`. |
| Differential lock, lift axle | V, U | install file | none | none | Missing |
| Camera 1, cab | 1 | install file | 1 | C switched | Match |
| Camera 2, behind the truck | 2 | manual | 2 | C switched | Match |
| Cameras 3 to 8 (top, roof, window, bumper, wheel, drive-by) | 3 to 8 | manual (3 is in the install file) | 3 to 8 | none | Matches the keys. Heights, offsets, default look and fields of view come from the camera units in `/def/camera/units` (`cameras.rs`). Estimated, not measured against stock: which way is up in camera 3, the roof spot of camera 4, the roadside spot of camera 8, and what camera 6 measures its offset from. None of them rolls, shakes, turns with the mouse or zooms. 9 still switches only between cameras 1 and 2. |
| Next camera | 9 | install file | 9 (the other of the two) | C | Match for what exists |
| Look around in the cab | mouse | manual | mouse, raw motion | none | New. Sensitivity (0.08 degrees per count) and limits (150 degrees each side, 35 up, 50 down) are ours, not measured. |
| Zoom the cab view | middle mouse button | install file | none | none | Missing |
| World map | M | install file | M | M | Match |
| Route advisor zoom | F5 | install file | F5 | F5 | Match |
| Route advisor pages, options | F6, F7, F1 (mouse on the advisor) | install file | none | none | Missing. Ours use F1, F6, F7 for other things, see the next table. |
| Mirrors on or off | F2 | install file | none | F2 was next city | Missing |
| HUD on or off | F3 | install file | F3 shows frame times | F3 | Differs: `--no-hud` hides the HUD. |
| Seat and mirror adjuster | F4 | install file | none | F4 was the collision view | Missing |
| Picture | F10 | install file | F10, F12 | F12 | Match |
| Menu, pause | Esc | install file | Esc opens a pause menu | Esc opens a pause menu | Matches the key. The menu has three rows (Resume, Job list, Quit); Up/Down or W/S move, Enter or Space takes a row, Esc resumes. The run clock and the simulation stop while it is up. Stock opens its full menu here; ours is not that menu. |
| Activate (enter a yard, take a job) | Enter | install file | none in `controls.rs` | none | Belongs to the job menu's files. |
| Radio | R | install file | none | R was reset | Missing |

Keys of ours that stock has no match for, moved off stock keys:

| Action | Key now | Key before |
|---|---|---|
| Key list | F1 (off until pressed) | F1 (on at start) |
| Quick save | F6 | F6 |
| Back on the nearest lane (test) | F7 | R |
| Collision view (test) | F8 | F4 |
| Next city (test) | F9 | F2 |
| Clock back, forward 30 minutes; clock runs or stops (test) | , . / | G T Y |

## Keyboard steering and pedals

- Ours: the steering value moves toward the key at 1.2 per second and back to center at 2.5 per second; pedals
  move at 3.0 per second (`keyboard.steer_rate`, `keyboard.steer_return`, `keyboard.pedal_rate`). In the check
  run the steering crossed half lock 0.41 s after the key went down.
- Stock: not measured. `rw-runner` drives the stock game through its SDK input device, which is an analog axis,
  so it cannot show what stock does with a held key. Measuring it needs key presses sent to the stock game's
  window and the effective steering read back from telemetry (M1 in `input.md`). Until then the rates are ours.

## Gamepad

Stock XInput layout from the install file, and what `controls.rs` does with it. The workspace already has
`gilrs`; no crate change was needed. Not tried on a real gamepad: the press rules are covered by a unit test
with a simulated device.

| Stock | Action | Ours |
|---|---|---|
| Left stick, left and right (dead zone 0.16) | Steer | Same, same dead zone. Stock treats the stick as relative steering; ours is absolute. |
| Right trigger, left trigger (dead zone 0.1) | Throttle, brake | Same |
| Right stick | Look | Same, in the cab |
| LB held + right stick up, down | Shift up, down | Same |
| D-pad up: short, long | Next camera, cab camera | Same |
| D-pad down: short, long | Wipers, parking brake | Same |
| D-pad left, right: short | Indicators | Same |
| D-pad left: long | Couple or drop the trailer | Same |
| D-pad right: long | Engine | Missing |
| A | Activate | Takes the pause menu row; nothing else yet (job menu) |
| B: short, long | Reset the camera, cruise control | Long press: cruise control. No camera reset. |
| X: short, long | Lights, high beam | Same |
| Y: short | Route advisor zoom | Same |
| Left stick press | Horn | Same |
| Right stick press | Zoom the cab view | Missing |
| Back: short, long | Map, hazard lights | Same |
| Start: short, long | Menu, route advisor | Short opens and closes the pause menu; d-pad up/down move, A takes the row. No long press. |

A long press is 0.4 s or more. Stock's own limit is not public and was not measured.

## The check

`OTS_KEYS` sends key presses through the same path as the keyboard and prints what each did:

```
OTS_KEYS="1:KeyL,2:KeyP,3:Digit1,7:KeyW:3,27:KeyT,47:Escape,48:ArrowDown,49:ArrowDown,50:Enter" ots play --spot barstow --trailer --hidden --mute
```
Pause menu run of 2026-12-06 (14 presses, no trailer): Esc stopped the run clock at 6.004 s and Resume restarted itat 6.004 s six seconds later; the Job list row opened the job list; the Quit row ended the run. The picture key workswhile paused. The scripted keys keep their own time through a pause.
Lights run of 2026-12-06 (20 presses): left signal on and off with [; right signal on with ], cancelled 0.2 s aftera 1.5 s right turn came back to the middle; hazards on and off with F (both arrows and the hazard lamp lit in thepicture); high beam lamp lit with K once L had the lights on; horn on for the 1.5 s H was held. The run was muted:the tick and the horn were not listened to. The left arrow alone is not in a picture (its two pictures fell in thedark half of the flash).
Cruise run of 2026-12-06: C at a standstill was refused; C at 21.9 mph held it, and 5 s later with the pedal up thetruck did 22.5 mph (it peaked at 24.1 mph just after the press); C let go; C again took 22.4 mph and the brake let go.
Camera run of 2026-12-06 at Barstow with a trailer (pictures of each): 3 shows truck and trailer from above, noseup; 4 the road over the hood; 5 looks back along the driver's side, with the air cleaner filling the left third ofthe picture; 6 was black on the W900 (the file's offset from the truck's origin is inside the hood) until it waskept 1.6 m ahead of the front axle, and now shows the road with no truck in it; 7 shows the front left wheel andthe road from behind the wheel; 8 stands 60 m ahead by the road and shows the truck small, with no zoom.

Each item is `seconds:Key[:seconds held]`. Run of 2026-12-06 at Barstow with a trailer, 37 presses: lights on;
wipers to mode 1; cab camera on with 1, off with 2, on and off with 9; parking brake on and off with Space;
throttle, brake and both steering directions from W, S, A, D and from the arrows; range up and down asked from
both Shift and both Ctrl keys; trailer dropped with T; map, zoom, key list, frame times; clock keys; collision
view; back on the lane; picture; quick save; next city; quit.

Defects seen in that run:
- T at 29 s, standing where the trailer was dropped 2 s earlier, did not couple again. The trailer was coupled
  again only after F7 put the truck back on the lane. Trailer rules are in `trailer.md`; not looked into here.
- The range keys were pressed at a standstill and the gear stayed 0, so the check shows the request, not a shift.

## Not done

- Stock keyboard steering ramp (needs the measurement above).
- Engine key: the features
  do not exist yet; the keys are free for them.
- Mouse look also turns the head while the world map is open.
- A real gamepad.

Run of 2026-12-06 (`OTS_KEYS`, I-15 east of Barstow): cruise taken at 72.4 km/h, 0 then - and - stepped the set speed 75, 70, 65 km/h; B held logged on and off; `;` `;` `'` took the retarder 1, 2, 1 of 3. Camera 3 refit: its lane lines are 305 and 645 px in both stock's picture and ours at the Barstow start (height 10.2 m, centre 1.9 m behind our front bumper). Still differs: our W900 is not the preview truck stock draws, so cab and hood shapes are not comparable; cameras 4 to 8 and the cruise overshoot and settle time have no stock picture or telemetry yet (the bridge has no buttons for them); engine start and stop (E) needs a starter input in `wts-drive`; no keyboard defaults exist for look left and right. Night check: the parking-only picture shows a beam pool on the road, which should come from the low beam only. Not resolved.

Cameras 4 to 8 against stock (2026-12-06, Barstow start, stock pictures from the bridge buttons `cam4` to `cam8`; branch `ots-buttons` of Roadwright adds them): camera 6 already matched (horizon 188 vs 190 px, lane lines on the same pixels). Camera 7 matched in framing (wheel at the right, stack above it). Camera 4 now looks 2 degrees above the truck's heading (stock's horizon sat 5 % of the frame lower). Camera 8 now stands on the truck's line, 4.4 m from the grille at rest, 0.9 m above the unit's road uplift, with a zoom that holds the truck's size as it leaves (the 59 m side stand was wrong: stock's picture is square on to the grille). Still differs by position: camera 5 shows our left exhaust stack large at the left edge, stock shows the cab's flat door (different truck); camera 8's stand distance at speed is an estimate (3 s of travel); stock's look-down of camera 8 (about 8 degrees) is estimated from one still.

Cruise control against stock (2026-12-06): new script `cruise` in `wts-baseline` (`script.rs`: full throttle to 45 mph, then no pedals and one press of the bridge button `cruiectrl`, 40 s); stock side through the Roadwright buttons branch `ots-buttons`, ours through `drive_scripts` with `cruise.rs` included. Stock at the Barstow strip: taken at 45.12 mph, peak 45.88 (0.76 over), back to the set speed at 2.3 s, throttle 0 until 1.0 s then rising to 0.16, held at 45.12, undershoot 0.04 mph, settle to 0.3 mph in 1.45 s. Ours before: peak 45.79, dipped to 44.53 (0.6 under), settle 5.08 s, because the throttle only rose once the truck was under the set speed. Ours now (an acceleration term, `GAIN_ACCEL` 0.8, integral 0.10, hold starts from at most 0.35 of the pedal): peak 45.79 (0.64 over; stock's 0.12 more is the pipe's two frames of full pedal after the press), low 45.06, high 45.23 on the way back, held 45.10, settle 1.27 s, throttle at 0.16 like stock. Not compared: a grade (our strip is level, stock's start is a road), other speeds, the lowest speed cruise control takes, whether stock's brake cancel threshold matches.

## Closed-loop hand drive (`OTS_DRIVE_PORT`, 2026-12-07)
`OTS_DRIVE_PORT=48711 ots play --job 9 --seed 1 --city barstow --fixed-step --hidden --mute` waits for a driver on that localhost port (`drive_port.rs`, three hooks in `play.rs`) and plays the player: the driver sends steer, throttle and brake for N frames and reads time, position, heading, speed, gear, coupled and the trailer's pose back; it can tap range up or down, press T, E, Space or F12, and read the shown route. The world stands still between commands. `crates/wts-app/examples/handdrive.rs` is a driver that follows plan files (`docs/handdrive-starter-job.txt` is the starter job: a three-point turn in the Bitumen yard, out of the gate, then the route). Reverse is selected with two range-down taps at a standstill (a raw brake press does nothing). This is not the data bus (its socket is read-only).
