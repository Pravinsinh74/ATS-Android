# Sound: what the games store and what we can play

Written 2026-12-05. Numbers come from `cargo run --release -p wts-audio --example sound_survey`
and `--example play_sound -- --check-all` on the local ATS and ETS2 installs that day.

## Short answer

- Every sound sample in both games decodes today with open code: 5,124 sounds in ATS and
  5,717 in ETS2, none failed.
- The samples sit in FMOD Studio `.bank` files as FSB5 images coded with Vorbis. The offline
  radio is plain Ogg Vorbis.
- What we cannot read is the event data in the same banks: which samples an event plays, how
  engine loops crossfade over rpm and load, and how buses and effects are wired. No public
  description or open parser of that part was found.
- FMOD's own runtime is proprietary and cannot ship in a GPLv3 program.
- Recommended path: play samples under our own rules now, and write our own reader of the
  event data in stages.
- Update, same day: the first stages of that reader exist. `docs/audio-bank-format.md` lists what
  is decoded (events, parameters, sample ranges, auto-pitch, crossfade and volume curves, loop
  regions), how sure each field is, and what is still unknown.

Each claim below carries a mark:

- **[file]** read from the game's files today with our own tools;
- **[web]** read on the linked page today;
- **[memory]** not checked today.

## 1. Where the sound is

All of it is inside the `.scs` archives, read through `wts-formats::vfs`. [file]

| | ATS | ETS2 |
|---|---|---|
| Files of every kind | 413,742 | 618,832 |
| `.bank` files | 187 (491.9 MB) | 312 |
| Banks that hold samples | 174 | 295 |
| Banks with events only | 13 | 17 |
| Samples | 4,993 | 5,586 |
| Play time of the samples | 7.43 h | 8.20 h |
| Coded sample bytes | 485.6 MB | 556.9 MB |
| Offline radio `.ogg` | 130 files, 466.4 MB | 130 files, 466.4 MB |

ATS bank bytes by folder: [file]

| Folder | Banks | Size | Archives |
|---|---|---|---|
| `sound/world` | 25 | 292.9 MB | `base.scs` 6, `base_share.scs` 19 |
| `sound/truck` | 75 | 62.5 MB | `base.scs` 32, plus 2 to 4 per truck DLC archive |
| `sound/navigation` | 34 | 51.4 MB | `base_share.scs` (one bank and one `.sii` per voice pack) |
| `sound/music` | 6 | 44.9 MB | |
| `sound/car` | 21 | 22.4 MB | `base.scs` 5, `dlc_rt_ford` 16 |
| `sound/traffic` | 8 | 7.6 MB | |
| `sound/ui` | 8 | 5.1 MB | `base_share.scs` |
| `sound/trailer` | 3 | 2.28 MB | |
| `sound/tires` | 1 | 2.06 MB | |
| `sound/collisions` | 1 | 0.44 MB | |
| `sound/mp_sounds` | 3 | 0.34 MB | |
| `sound/master` | 2 | 15.7 KB | `base_share.scs` |

ETS2 adds `sound/bus` (24 banks, `dlc_bus`) and has 193 banks under `sound/truck` (89.5 MB). [file]

Other sound files: [file]

- `.bank.guids`: a text file beside each bank. Each line is a GUID and a path: `bank:/`,
  `bus:/`, `event:/` or `parameter:/`.
- `.soundref`: a small text file that names one event. ATS has 345 under `def/` (per truck)
  and about 500 under `sound/`.
- Offline radio: `.ogg` files in `base.scs`, listed by `offline_radio.sii` and one
  `tracks.sii` per station (`offline_radio_track` with artist, name and path).
- `bin/win_x64` of the game holds `fmod.dll` and `fmodstudio.dll`.

No `.wav`, `.mp3`, `.flac`, `.opus`, `.fsb`, `.wem`, `.bnk` or `.fev` files exist in either game. [file]

## 2. How a truck sound is tied to an event

The chain, with the Kenworth W900 as the example: [file]

1. `def/vehicle/truck/kenworth.w900/engine/sound.sui` lists
   `sounds[]: "engine|/def/vehicle/truck/kenworth.w900/engine/sound_engine.soundref"`, and
   the same for `exhaust`, `start_bad`, `turbo` and the remote engine.
2. The `.soundref` holds `source="/sound/truck/kenworth_w900.bank#engine/engine"`: a bank
   path, `#`, an event path. It may also hold `position_offset=`. [web: SCS wiki, Sound]
3. `kenworth_w900.bank.guids` maps `event:/engine/engine` to a GUID, and lists the
   parameters the event reads: `engine/rpm`, `engine/load`, `engine/play`, `engine/brake`,
   `engine/turbo`, `cabin_out`, `cabin_rot`, `cabin_type`, `daytime`, `surr_type`,
   `wnd_left`, `wnd_right`.
4. `kenworth_w900.bank` (931,328 bytes) holds 13 events and 29 samples, named `loaded_1`,
   `unload_6`, `exhaust_5`, `engine_brake_2`, `turbo_v_2_1`, `start`, `blinker_stick_3`,
   `handbrake_1` and so on.

The other sounds the task names: [file]

| Sound | `.soundref` source |
|---|---|
| Tires | `/sound/tires/tires.bank#asphalt` (also `rumble`, `gravel`, `grass`) |
| Air brake | `/sound/truck/effects.bank#effects/air_brake` |
| Turn signal | `/sound/truck/interior_blinkers.bank#interior/blinker_on` |
| Horn, air horn | `sound/truck/default/horn_default.soundref`, `air_horn_default.soundref` |
| Wind, rain | `sound/truck/default/noise_aero.soundref`, `noise_rain.soundref` |
| Ambient | banks under `sound/world/ambients/`, some with 6-channel samples |

What the game sends each event, from the SCS modding wiki: [web]

| Block | Events | Parameters |
|---|---|---|
| `accessory_engine_data` | `engine/engine`, `engine/exhaust`, `engine/turbo`, `engine/start_bad` | `engine/rpm` 0 to 3000, `engine/load` 0 to 1 (under 0.05 at idle), `engine/play` 0 or 1, `engine/brake` 0 to 1, `turbo` 0 to 1 |
| `accessory_transmission_data` | `retarder`, `air_gear`, `gear_grind`, `gear_wrong` | `retarder` 0 to 1, `trans_rpm` 0 to 3000 |
| `accessory_chassis_data` | `air_brake`, `air_cutoff`, `reverse`, `lift_axle`, `hook_attach`, `hook_detach`, `trailer_cables` | `air_pressure` 0 to 1 |
| `accessory_cabin_data` | `horn`, `air_horn`, `aero_noise`, `rain_noise` | `aero_speed` 0 to 200 km/h, `aero_wnd` 0 to 2, `rain_int` 0 to 1 |
| Tires | `asphalt`, `rumble`, `gravel`, `grass` | `<event>/speed` in km/h, `skid_speed` in m/s |
| Global | | `cabin_out`, `wnd_left`, `wnd_right` |

The mixer's bus tree on the wiki: `master` splits into `cabin` (`interior`, window buses),
`outside` (`exterior` with `traffic`, `trailer`, `truck_effects`, `truck_engine`,
`truck_exhaust`, `truck_turbo`, `truck_noise`, `world`; and unprocessed `ambient`), `game`
(`music`, `navigation`, `ui`, `ui_music`, `voiceover`) and `radio`. [web]

The wiki pages for interior sounds, global parameters, collisions and traffic are marked
work in progress. [web]

## 3. Containers and codecs

### FMOD Studio bank (`.bank`)

- Container: a RIFF file with form type `FEV `. Top-level chunks: `FMT ` (format version,
  146 in the installed ATS), `LIST` of type `PROJ` (the event data) and `SND ` (the samples). [file]
- The game uses FMOD Studio from version 1.37 on; game 1.56 uses FMOD Studio 2.03.09. [web: SCS wiki, Sound]
- The installed game version was not read today.

### The `SND ` chunk: FSB5

- An FSB5 image after some padding. Layout from two open readers: python-fsb5 (MIT) and
  vgmstream's `src/meta/fsb5.c`. [web]
- Codecs found: Vorbis for every image in ATS; in ETS2 Vorbis for 293 images and 16-bit PCM
  for 2 images (8 samples, 44,100 Hz mono). [file]
- Sample shapes in ATS: 48 kHz mono 4,794, stereo 154, six channels 45. [file]
- Open decoder: yes. `lewton` (MIT or Apache-2.0, pure Rust) decodes the packets. [file]
- What was missing: FSB5 stores Vorbis packets without the Vorbis setup header, and names
  the header by a CRC32. The open readers carry a table of these headers that their own
  comments describe as extracted from FMOD's binary. That table cannot go in a clean-room repo. [web]
- What we did: FMOD's encoder is the open libvorbis. `tools/vorbis-setup` asks libvorbis
  (BSD-3-Clause) for the setup header at each channel count, rate and quality, and keeps the
  ones whose CRC32 matches. All 8 ids the two games use were found this way and are
  byte-exact by CRC32: [file]

| CRC32 | Channels | Rate | libvorbis quality |
|---|---|---|---|
| `355295ca` | 1 | 48,000 | 0.3 |
| `571c7954` | 1 | 48,000 | 0.6 |
| `56e8ad09` | 1 | 48,000 | 0.8 |
| `b62ad8df` | 1 | 48,000 | 0.9 |
| `c4c30a29` | 2 | 48,000 | 0.3 |
| `be82e3b1` | 2 | 48,000 | 0.6 |
| `69ef6302` | 2 | 48,000 | 0.8 |
| `6d39bf3e` | 2 | 48,000 | 0.9 |

- Six-channel samples use the mono header with six separate channels. `decode::fold` mixes
  them to stereo in the Vorbis 5.1 channel order.
- A mod that uses another quality or rate will name a header we do not have. The generator
  takes the missing CRC32 as an argument and finds it in about a minute.
- Other FSB5 codecs (FADPCM, IMA ADPCM, MPEG) do not appear in either game. vgmstream has
  open decoders for them if a mod needs one. [web]
- vgmstream notes that banks can be encrypted. None of ours are. [web, file]

### The `PROJ` list: events

- Sub-chunks seen in a truck bank: `BNKI`, `EVTS`/`EVNT`/`EVTB` (events), `TLNS`/`TMLN`
  (timelines), `WAIS`/`WAIT` (wave instruments), `WAVS`/`WAV`, `PRMS`/`PARM` (parameters),
  `CRVS`/`CURV` and `CTRS`/`CTRL` (curves and automation), `GBSS`/`IBSS`/`MBSS`/`RBSS`
  (buses), `BEFX` (effects), `MPGS`/`MAP`, `MUIS`, `PMLS`, `MODS`, `CMDS`, `HASH`, `SNDH`. [file]
- Only `SNDH` is described in public: a list of offset and size of each FSB5 image
  (vgmstream `fsb5_fev.c`). [web]
- No open project was found that parses the rest. The search was a few hours, not proof.
- Open decoder: none. Missing: the field layout of every chunk above.
- A clean-room reader would have to recover: the event to timeline link, each instrument's
  sample list and its parameter range, the curves that map `engine/rpm` and `engine/load`
  to volume and pitch, loop regions, random and multi-sample containers, the bus an event
  feeds, and the effects on each bus (the cabin low-pass and window opening).

### Offline radio (`.ogg`)

- Ogg Vorbis, magic `OggS`. `lewton` decodes it; a 186.5 s stereo track decoded in 381 ms. [file]
- Nothing is missing.

### Speed

`lewton` decodes 160 to 490 times faster than real time on one thread. Decoding every sound
of ATS took 8.5 s on 16 threads. [file]

## 4. What needs FMOD's own runtime, and the options

Without FMOD's runtime or our own reader of `PROJ`, we cannot play an event the way its
author built it. We can play any sample, but we do not know which samples make up
`engine/engine` at 1,400 rpm and half load, at what volume and pitch.

**A. Our own reader of the event data.** Two clean ways to learn the layout:

- Black box: build small banks in FMOD Studio (free to download), change one setting at a
  time, and diff the chunks. No FMOD code is read. This fits the clean-room rule as written,
  and the result can be published as a format note.
- Two agents: one reads the runtime's behavior and writes a spec, another implements. The
  rule in `AGENTS.md` covers the game's executables; `fmodstudio.dll` belongs to a third
  party, so the owner should say whether the same process applies to it.

Cost: weeks, in stages. Stage 1 (event to sample list, loop points) gets one-shot sounds
right. Stage 2 (parameters and curves) gets engines right. Stage 3 (buses and effects)
gets the cabin right.

**B. Load the player's installed `fmod.dll` and `fmodstudio.dll` at run time.** The game
ships them, so the player has them. Events would play exactly as authored.

- The licence question is open. FMOD's licence pages need JavaScript and could not be read
  today. Search snippets and an older copy of the EULA say use is free under a revenue or
  budget limit, and that redistribution inside an engine or tool needs a separate licence. [web, partly]
- GPLv3: FMOD is proprietary. A GPLv3 program that links it needs an added permission from
  every copyright holder of the program, and FMOD's terms would still bind each player. [memory]
- The DLLs are Windows only. Linux players would have no sound through this path.
- We would not ship the DLLs. The player's copy would be loaded from the game folder.

**C. Our own rules, no event data.** Play samples by name:

- One-shots: the event name in the `.guids` file and the sample names in the bank match
  closely (`air_brake_1` to `air_brake_9` for `effects/air_brake`). Pick one at random.
- Engine: the loops are named by load and step (`loaded_1` to `loaded_n`, `unload_1` to
  `unload_n`). Measure each loop's own engine speed by pitch detection, then crossfade
  neighbors by rpm and blend loaded against unloaded by `engine/load`.
- Tires, wind, rain: one loop each, gain and pitch from speed.

Option C sounds like the truck but not the same as the game. It fails the parity bar on
mixing detail, and it is the base the other two options build on.

## 5. Recommendation

1. Now: option C on the mixer in `wts-audio`, behind the `wts-drive` state (rpm, throttle,
   speed, brake air). It gives a truck that sounds right in days.
2. Next: option A by the black-box method, stage 1 then stage 2. Each stage replaces part
   of option C's rules with the bank's own data.
3. Option B only if the owner wants exact parity before option A is done and accepts
   Windows-only sound and the licence work.

Still needed in the mixer for any of them:

- streaming voices for long ambience and music (7.4 hours of samples would be about 5 GB as
  decoded floats; today a sound is decoded whole);
- buses with effects, first the cabin low-pass and the window opening;
- occlusion and a better stereo image than equal-power pan.

## 6. What `wts-audio` does today

- `mixer`: 256 voices; gain, pitch, pan, looping, 3D position with inverse-distance falloff
  and Doppler; mixed to stereo in blocks of 128 frames with ramps, Catmull-Rom resampling.
- Commands come from the game thread over a wait-free ring (`rtrb`). Finished sounds go
  back over a second ring, so the audio thread never frees memory.
- `limiter`: 5 ms look-ahead, 150 ms release, ceiling 0.98.
- `device`: output through `cpal` 0.18 (Apache-2.0). The device callback is the mixer thread.
- `decode`, `fsb5`, `vorbis_setup`: WAV, Ogg Vorbis and FSB5 readers.
- Dependencies: `cpal` Apache-2.0, `rtrb` MIT or Apache-2.0, `lewton` MIT or Apache-2.0. The
  generator outside the workspace uses libvorbis bindings (BSD-3-Clause).

Tests (`cargo test --release -p wts-audio`, 15 pass):

- mixer math: gain, pan law, pitch against an ideal sine, looping, clipping held under the
  ceiling, distance and Doppler;
- queue: 2,000,000 commands in 0.20 s against a running mixer, slowest send 76 µs; 300,000
  voices started and ended in 1.65 s with none lost;
- allocations: a counting allocator saw 0 heap calls in 4,000 render calls with up to 50
  voices, and 0 on the game side over 4,000 frames.

Examples:

- `tone_engine`: a Kenworth W900 from the install driven by `wts-drive` for 46.1 s (idle,
  full throttle to 72.7 mph in gear 10, coast, half throttle, brake to a stop). Three
  synthesized loops follow rpm and throttle. The WAV is 46.13 s, 48 kHz stereo 16-bit, peak
  0.384 (-8.3 dBFS), rms 0.132, limiter never engaged. Pitch follows rpm: where engine speed
  held steady the measured firing frequency is within 0.37 Hz of rpm / 20 (idle at 649 rpm:
  32.47 Hz expected, 32.50 measured). The largest error, 19.2 Hz, is inside gear shifts,
  where rpm moves during the half-second measuring window.
- `play_sound`: decodes one sound from the install and plays it. Run today on
  `sound/truck/effects.bank` sample `air_brake_7` (0.34 s, peak 0.564) and on an offline
  radio track. A 6-channel harbor ambience folded to stereo with sane levels; it was not
  judged by ear.
- `sound_survey`: the numbers in this document.

Not checked: nobody listened to the output critically, and no decoded sample was compared
with FMOD's own decode of the same sample.

## 7. Truck sound in `ots play`, and where the real events plug in

Added 2026-12-05. `docs/play.md` (section Sound) has what plays today and the measurements.

The parts, all in `crates/wts-audio/src`:

- `truck_sound.rs`: `TruckSoundState`, the small `Copy` struct the game thread fills each
  frame, and the trait `TruckSound` with `update(&mut Handle, &TruckSoundState, dt)`.
- `truck_synth.rs`: `SynthTruck`, the implementation in use. Synthesized loops, and real
  one-shots picked by sample name (`RealSamples::load`, on a loader thread).
- `session.rs`: `Session`, what `ots play` holds. It opens the device, owns the `TruckSound`,
  and handles mute, volume, the focus pause and the `--sound-wav` check.
- `measure.rs`: the checks of a rendered run.
- `device.rs`: `Output::timing` now counts callbacks, their mean and worst time, the longest
  wait between two, and underruns.

How the state maps to the parameters the game's events read (section 2):

| `TruckSoundState` | Event parameter |
|---|---|
| `rpm` | `engine/rpm` |
| `engine_load` | `engine/load` |
| `engine_on` | `engine/play` |
| `engine_brake` | `engine/brake` |
| `turbo` | `turbo` |
| `air_pressure` | `air_pressure` |
| `speed` | `aero_speed`, `<surface>/speed` (both in km/h in the game; the state is m/s) |
| `in_cab` | `cabin_out` (inverted) |
| `surface` | which tire event plays: `asphalt`, `rumble`, `gravel`, `grass` |
| `gear`, `brake`, `parking_brake`, `air_release`, `turn_signal`, `horn` | start `air_gear`, `air_brake`, the blinker and horn events |

To plug in the implementation that plays the game's own events:

1. Write a type (say `EventTruck`) that implements `TruckSound`. At start-up, off the game
   thread, it reads the truck's `.soundref` files and banks through the event reader and
   decodes the samples each event names.
2. In `update` it evaluates each event's curves at the state's values and sends `play`, `set`
   and `stop` for its voices through the `Handle`, the same way `SynthTruck` does. It keeps the
   rules: no heap call, no lock, and a full queue is skipped until the next frame.
3. In `Session::start`, the closure `make` builds the truck sound. Build `EventTruck` there
   when the truck's events were read, and keep `SynthTruck` as the fallback when they were
   not. Nothing in `ots play` changes.
4. Run `ots play --script --hidden --mute --sound-wav FILE`. The pitch check assumes the
   strongest frequency under 1.6 times the firing frequency is the firing frequency. Real
   engine samples may be strongest at another engine order; if so, give `measure::analyze`
   the order to look for.

What the mixer still lacks for the real events: a filter per voice or per bus (the cab's
low-pass is baked into loop copies for now), buses, streaming voices and 3D placement of the
truck's sounds.

## Sources

- SCS modding wiki, Sound: https://modding.scssoft.com/wiki/Documentation/Engine/Sound
  (and its pages Downloads, Modding, TruckEngine, TruckTransmission, TruckChassis,
  TruckCabin, Tires, TruckCabinFiltering, Mixer) [web]
- python-fsb5 (MIT): https://github.com/HearthSim/python-fsb5 [web]
- vgmstream: https://github.com/vgmstream/vgmstream (`src/meta/fsb5.c`, `fsb5_fev.c`) [web]
- fsbex (Rust, MIT or Apache-2.0): https://github.com/astral4/fsbex [web]
- Older FMOD EULA copy: https://github.com/GuillaumeGomez/rust-fmod/blob/master/LICENSE.TXT [web]
- FMOD licensing: https://www.fmod.com/licensing (could not be read today)
- Crate licences from crates.io: cpal 0.18.2, rtrb 0.4.1, lewton 0.10.2,
  aotuv_lancer_vorbis_sys 0.1.6 [web]

## Decisions (owner, 2026-12-05)

- The 8 generated Vorbis setup headers stay in the repo; `tools/vorbis-setup` regenerates them.
- The player's FMOD DLLs will not be loaded. Events come from our own reader (option A), on top of our own rules (option C).
- Whether the two-agent process may be applied to `fmodstudio.dll` is decided only if the black-box method stalls.
