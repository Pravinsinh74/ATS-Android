# Input: wheels, pedals, shifters and force feedback

Code: `crates/wts-input`. This page maps the stock game's input options onto ours and
lists what still has to be measured against the stock game or tried on a real wheel.

Status on 2026-12-05: everything here was tested with the simulated wheel only. No
physical wheel has been connected yet.

## Device API: Windows.Gaming.Input

Wheels are read through `Windows.Gaming.Input` (`RacingWheel`, `RawGameController`,
`ForceFeedbackMotor`) with the `windows` crate. DirectInput was the other choice.

Why Windows.Gaming.Input:

- `gilrs` already uses it for gamepads, so the `windows` crate is in the build and one
  API covers gamepads, wheels and force feedback.
- It needs no window handle. DirectInput force feedback needs exclusive access tied to a
  window, which would pull device code into the frame loop's thread.
- `RacingWheel` gives named axes (wheel, throttle, brake, clutch, handbrake, H-shifter
  gear) and the wheel's rotation, with no per-device axis guessing.
- Loading an effect is asynchronous and every call is safe Rust. DirectInput through the
  `windows` crate needs a hand-built joystick data format and far more `unsafe`.

What it costs:

- Windows only reports input to the focused program. Force feedback is faded out without
  focus anyway, so this fits, but `wheel_probe` must be the focused window to see input.
- A wheel Windows does not classify as a racing wheel shows up as a raw controller
  (`joyN`) and has to be bound by axis number.
- The stock game uses DirectInput (its `controls.sii` names devices `di8.'{GUID}|{GUID}'`,
  SCS wiki [Advanced input configuration][adv]). Axis numbering of raw devices may differ
  from the stock game's `joy.x`, `joy.y` names.

Behind the `WheelBackend` trait, so a DirectInput backend can be added without touching
the rest.

## How it runs

- One worker thread (`wheel-io`, 250 Hz by default) reads every device, looks for plugged
  and unplugged devices once a second, and sends force feedback.
- The frame loop reads the latest device state and leaves the latest force in lock-free
  slots (`slot::Latest`). It never waits for a device. A test with a counting allocator
  checks that a frame of input allocates nothing (`tests/no_alloc.rs`).
- When a device is unplugged its sources become "absent" and its bindings stop counting,
  so a pedal cannot stay pressed.
- Force feedback fades to zero in 0.25 s when the game is not active (pause, no focus),
  when the frame loop stops sending frames for 0.2 s, and on exit. The constant force is
  slew-limited so a sudden change cannot kick the rim.

## Stock steering and pedal options

Sources: [input_config][ic] is SCS's own page on `controls.sii`; [adv] and [cvars] are the
SCS modding wiki; [f1] and [f2] are SCS forum posts where players quote their own
`controls.sii` and options screen; [gp] is a third-party guide to the options screen.

| Stock option | Source | Ours | Status |
|---|---|---|---|
| "Steering Sensitivity" slider | [f2] | `wheel.sensitivity`, `shaping::sensitivity` (a clamped gain) | Needs measuring against stock (M1). No public page shows how the slider enters the math. |
| "Steering non-linearity" slider; `c_steer_func` in `mix steering` | [f2], [f1] | `wheel.nonlinearity`, `shaping::non_linearity`: `sign(x) * abs(x)^(1 + n/2)` | Formula taken from the `mix steering` line players quote ([f1]). Needs measuring (M1): the line is secondhand, and how the slider value maps to `c_steer_func` is not public. |
| Steering dead zone, `constant c_steer_dz` (default 0) | [ic] | `wheel.deadzone`, `shaping::dead_zone` | Same shape as the wiki's `normalize(x, lo)` ([adv]). Confirm with M1. |
| Invert steering, `c_jisteer` inside `mix steering` | [f1] | `invert` after the source in a binding | The meaning of `c_jisteer` is inferred from the quoted line, not documented. |
| Steering axis, `input j_steer` | [ic] | `steer = dev:wheel.steer` (or `dev:joyN.aK centered`) | Done. |
| Combined pedals, `constant c_jcombined` (1 combined, 0 split) | [ic] | `pedals = dev:<axis>`, `shaping::split_combined` | Which half of the axis is the throttle on stock needs checking (M2). |
| Throttle and brake axes, `input j_throttle`, `input j_brake` | [ic] | `throttle = dev:wheel.throttle`, `brake = dev:wheel.brake` | Done. |
| Pedal dead zones, `c_throt_dz`, `c_brake_dz` (default 0) | [ic] | `wheel.pedal_deadzone` | Gap: stock has one per pedal, ours is one value for all pedals. |
| `g_pedal_clutch_range` (default 1.0) | [cvars] | `clutch.range = <released> <pressed>` | Needs measuring (M3): the wiki gives the name and default only. |
| "Braking intensity", `g_brake_intensity` (default 1.0) | [gp], [cvars] | None here. Belongs to the truck (`wts-drive`). | Not an input-shaping option. |
| "Steering autocenter", `g_steer_autocenter` (default 1) | [gp], [cvars] | `keyboard.steer_return` (keyboard only) | Return rate needs measuring (M4). |
| "Gearbox type" | [gp] | Sequential: `gear_up`, `gear_down` (wheel paddles by default). H-shifter: `gear_r`, `gear_1` to `gear_18`, reported as `Extras::h_gear`. | The truck side does not read `Extras` yet. |
| "Shifter layout", `g_hshifter_layout` (0), `g_hshifter_layout_shifting` (1), `g_hshifter_synchronized` (1) | [ic], [cvars] | None | Gap. |
| "Shifter Position: Reverse / 1 / N" | [ic] | `gear_r`, `gear_1` ... | Done as slots. |
| "Shifter Toggle: 1", "Shifter Toggle: 2" (range, splitter) | [ic] | None | Gap: bind as plain buttons once the truck side has range and splitter. |
| "Steering Animation Range", `g_steer_anim_range` | [f2], [f1] | None | Cab animation, not input. |
| Device alias, `device joy` with a `di8` name | [adv] | Device slots: `wheel`, `joy1` to `joy4` | Different naming by design. |

Ours with no stock option found on any page read:

| Ours | What it does |
|---|---|
| `wheel.rotation`, `wheel.device_rotation`, `shaping::rotation` | Degrees lock to lock that count as full lock. Stock appears to leave this to the wheel's driver. |
| `throttle.range`, `brake.range`, `shaping::calibrate` | Raw value released and pressed, for pedals that do not report 0 to 1. |
| `centered` after a binding's source | A raw 0-to-1 axis whose centre is 0.5. |
| `deadzone.steer`, `deadzone.pedal` | Gamepad sticks and triggers (unchanged). |

Order of shaping for a wheel: centered, invert, rotation, dead zone, non-linearity,
sensitivity. For a pedal: calibrate, invert, dead zone. The quoted stock line runs invert,
dead zone, then the exponent, which is the same order for the parts it has.

### Measurements that would settle the open rows

Each uses the stock game through `rw-runner` and the public SCS telemetry SDK, which
reports both the raw steering input and the effective steering.

- **M1, steering curve.** Feed a virtual joystick axis in 41 steps from -1 to 1 and log
  input steering against effective steering. Repeat at sensitivity and non-linearity
  slider settings 0, 0.5 and 1, and at dead zone 0 and 0.2. Fit our three functions to
  the 41 points per setting. Done when the worst error is under 0.005 of full lock.
- **M2, combined pedals.** With combined pedals on, hold the axis at +0.5 and at -0.5 and
  read the throttle and brake telemetry.
- **M3, clutch range.** Sweep a clutch axis from 0 to 1 at `g_pedal_clutch_range` 1.0 and
  0.5 and log the clutch telemetry channel.
- **M4, keyboard return.** Tap and release a steering key at 0, 30 and 60 mph and log
  effective steering over time; fit `keyboard.steer_rate` and `keyboard.steer_return`.

## Stock force feedback options

Source: SCS blog, [Force Feedback FAQ][ffb] (October 2021), unless marked.

| Stock option | Ours | Status |
|---|---|---|
| "Overall gain" (scales every effect; the FAQ gives the slider in newtons, up to 10) | `ffb.gain`, 0 to 1 of what the device can do | Mapping from the stock unit to a fraction needs measuring (M5). |
| "Centering at high speed" (fully applied from 90 km/h) | `ffb.centering_high` | 90 km/h is used (`CENTERING_FULL_SPEED`, 25 m/s). |
| "Centering at low speed" (fully applied at 0 km/h) | `ffb.centering_low` | We blend linearly between the two gains by speed. The stock blend shape needs measuring (M5). |
| "Internal friction" | `ffb.damper` | Ours is a damper effect, stock names friction. Needs measuring (M5). |
| "Engine resonance" | `ffb.engine` | Our amplitude and frequency (rpm / 20 Hz) are placeholders. Needs measuring (M5). |
| "Terrain surface" | `ffb.road` | Placeholder shape, and `wts-drive` does not report surface roughness yet. |
| "Bumps", "Collisions", "Vibration effects" | None | Gap. |
| "Gearbox Grind", "Understeer slip" (labels only, [f2]) | None | Gap. Their meaning is not described on any page read. |
| `ffb_lut.sii` output table ([lut]) | None | Gap. |
| (none) | `ffb.spring`: a fixed spring to centre | Ours only, off by default. |

The centering force itself is a stand-in: `ffb::SpeedCentering` pushes the rim back in
proportion to the steering input. `wts-drive` is meant to implement `ffb::SteeringFeel`
and report real steering torque, engine load and surface.

- **M5, force feedback.** Run the stock game against a virtual force-feedback device that
  logs every effect it is sent (type, magnitude, frequency) while replaying the drive
  baseline route (`docs/bench-drive.md`). Compare with what `wheel_probe --replay`
  prints for the same inputs, one stock slider at a time.

## What needs a real wheel

None of these can be shown with the simulated wheel.

1. A wheel is found as a `RacingWheel` with a force-feedback motor, and stand-alone
   pedals or a shifter are found as `joyN`.
2. Axis directions and rest values: steering sign, pedals 0 released and 1 pressed.
3. The unit of `MaxWheelAngle` (lock to lock, or each side). `wheel.device_rotation`
   overrides it if it is wrong.
4. The sign of the constant force: positive must push the rim clockwise.
5. Changing a running effect's parameters takes hold without restarting it, and how long
   each call takes at 250 Hz.
6. Effects are restarted when their 10-minute duration ends, without a felt gap.
7. Whether input is reported while the window is not focused.
8. USB unplug and re-plug: the slot empties within a second and the same device returns.
9. H-shifter gear numbers (reverse as -1).
10. The force is gone after the process is killed, not only after a clean exit.

## Bindings file additions

```
steer = dev:wheel.steer            # sources: see the table in src/wheel.rs
pedals = dev:joy1.a2 centered      # combined pedals on a raw axis
clutch = dev:wheel.clutch
gear_r = dev:wheel.gear_r          # H-shifter slots: gear_r, gear_1 .. gear_18
throttle = dev:joy2.a1 invert      # options after the source: invert, centered

wheel.deadzone = 0.0               # fraction of travel
wheel.sensitivity = 1.0            # gain
wheel.nonlinearity = 0.0           # exponent is 1 + n/2
wheel.rotation = 0                 # degrees that count as full lock; 0 = all of the device
wheel.device_rotation = 0          # degrees the device turns; 0 = ask the device
wheel.pedal_deadzone = 0.0
throttle.range = 0 1               # raw value released, then pressed (also brake., clutch.)

ffb.gain = 0.5                     # all 0 to 1
ffb.centering_low = 0.2
ffb.centering_high = 0.6
ffb.spring = 0.0
ffb.damper = 0.1
ffb.road = 0.1
ffb.engine = 0.05
```

## Trying it without a wheel

```
cargo run --release -p wts-input --example wheel_probe -- --sim --seconds 4 --ffb
cargo run --release -p wts-input --example wheel_probe -- --sim --record drive.axis
cargo run --release -p wts-input --example wheel_probe -- --replay drive.axis --ffb
```

Without `--sim` or `--replay` it reads the real devices. `--ffb` makes a real rim pull.

[ic]: https://eurotrucksimulator2.com/input_config.php
[adv]: https://modding.scssoft.com/wiki/Documentation/Engine/Advanced_input_configuration
[lut]: https://modding.scssoft.com/wiki/Documentation/Engine/Advanced_input_configuration/Force_feedback_LUT
[cvars]: https://modding.scssoft.com/wiki/Documentation/Engine/Configuration_variables
[f1]: https://forum.scssoft.com/viewtopic.php?p=1825374
[f2]: https://forum.scssoft.com/viewtopic.php?p=2132404
[gp]: https://www.gamepressure.com/eurotrucksimulator2/steering-configuration/z345d6
[ffb]: https://blog.scssoft.com/2021/10/force-feedback-faq.html
