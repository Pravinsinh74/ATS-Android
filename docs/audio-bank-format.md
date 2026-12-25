# FMOD Studio bank event data, as read from the games' own files

Date: 2026-12-05. Code: `crates/wts-audio/src/fev.rs` (reader), `fev_play.rs` (player),
`examples/bank_dump.rs` (dump tool), `examples/fev_engine.rs` and `fev_oneshots.rs` (sound
checks), `tests/fev_fixture.rs` (tests on a bank built in the test).

`docs/audio.md` covers the samples (the FSB5 image in the `SND ` chunk). This document covers
everything else in a `.bank`: which sample plays when, at what pitch and volume.

## How this was worked out

Clean room. The only inputs were the bank files of the player's install (ATS 187 banks, ETS2
312), the `.bank.guids` text files beside them, and public documentation. No FMOD or game
binary was decompiled, disassembled, traced, linked or loaded.

Public sources, cited in the reader's doc comment:

- RIFF container: Microsoft/IBM "Multimedia Programming Interface and Data Specifications 1.0".
- vgmstream `fsb5_fev.c`: the bank is a `RIFF` form `FEV ` with `FMT `, `LIST` and `SND ` chunks.
- FMOD Studio user manual: the concepts (event, timeline, parameter sheet, instrument, track,
  bus, automation curve, auto-pitch, loop region, transition, command instrument).
- SCS modding wiki, "Truck engine sound": the game sets `rpm`, `load`, `play`, `brake` and `turbo`.

Method: `bank_dump` walks every chunk of every bank and prints the tree, per-type counts and
sizes (`--stats`), size histograms (`--sizes ID`), the value histogram of one field over all
banks (`--field ID OFFSET TYPE`), and annotated hex (`--hex`) that marks every 16-byte run
matching a GUID from the `.guids` file or the first 16 bytes of another chunk. Most fields were
identified by GUID cross-reference (a chunk naming another chunk) and by which values a field
takes across 2,364 ATS and 2,574 ETS2 events.

Confidence words used below:

- **high**: fits every chunk of that type in both games, and the meaning is confirmed by a second
  observation (a name, a sample name, a matching GUID, or a sound check).
- **medium**: fits every chunk, meaning inferred from the values and the FMOD manual's concepts.
- **low**: a reading that fits what was seen but has a live alternative.
- **unknown**: bytes kept and listed, no meaning claimed.

## Container

`RIFF <size> "FEV "`, then chunks of `id(4) size(u32 LE) data`, padded to an even offset.
`LIST` chunks hold a 4-byte list type and child chunks. Depth reaches 5. (high)

Top level: `FMT ` (u32 format version), `LIST:PROJ` (all event data), `SND ` (FSB5 image).
Format versions seen: ATS 141 (4 banks), 142 (3), 146 (180); ETS2 132 (3), 135 (2), 141 (46),
142 (5), 146 (256).

Encodings shared by all chunks:

| Thing | Layout | Confidence |
|---|---|---|
| GUID | 16 bytes, Microsoft layout (first three fields little-endian). Matches the `.guids` text for every named event and bus. | high |
| Array, same-size elements | u16 `count*2+1`, then u16 element size (left out when the count is 0, so an empty array is `01 00`), then the elements | high: parses every array in 499 banks |
| Array, sized elements | u16 `count*2` (even), then per element a u16 size and the bytes | high |
| Sized block | u16 byte count, then the bytes | high |
| String | u16 length, bytes, no terminator | high (parameter names) |
| Timeline position | u32, samples at 48,000 per second | medium: fade lengths and box lengths come out at sensible times (horn fade-in 923 = 19 ms; the W900 start sample's box 55,200 = 1.15 s); no bank states the rate |

## Chunks

Sizes are of the chunk data. "Rest" means bytes after the listed fields.

### BNKI: bank
GUID of the bank (high: matches `bank:/...` in `.guids`), then 16 unknown bytes.

### EVTB: event
| Field | Confidence | Evidence |
|---|---|---|
| GUID of the event | high | matches `event:/...` in `.guids` |
| 16 bytes, zero in every event | unknown | |
| GUID of its timeline (`TLNB`) | high | |
| GUID of its input bus (`IBSB`) | high | |
| GUID of its master track (`MBSB`) | high | |
| u32, always 0x7fffffff | unknown | |
| u32 flags | low | 0x80 only on events with no name in `.guids` (nested events); 0x40 on most one-shots |
| 5 bytes | unknown | |
| array of GUIDs: parameter sheets (`PMLB`) | high | |
| 16 bytes: u32 0, f32 100 or 0, u32 2, u32 0 | unknown | |
| u32 | unknown | grows with timeline length; not equal to it |
| array of GUIDs: tracks (`GBSB`) | high | instruments route to these |
| array of u64, one per track | unknown | |
| empty array | unknown | |
| f32 minimum distance, f32 maximum distance | medium | values like 8 and 300 for the engine, 1 and 20 for cabin clicks; the same two numbers sit in the event's spatializer effect. Absent in format 132 and 135 |

### TLNB: timeline (inside `LIST:TMLN`)
GUID, then arrays until the chunk ends:

- two arrays of 24-byte boxes `{instrument GUID, u32 start, u32 length}` (high: the GUIDs are
  instruments; the first array holds command instruments in the events checked, the second wave
  and multi instruments);
- an empty sized-element array (unknown);
- a sized-element array of 26-byte loop regions `{GUID, u32 start, u16 0, u32 length}` (medium);
- an empty array (unknown).

Elements of other sizes are counted and reported, not read (5 events in each game).

The same list holds `CTRO` (array of controller GUIDs driven by the timeline; high) and
`TRNB` transitions.

### TRNB: transition
GUID, GUID of a region, two u32 (equal in every chunk), a condition block, rest unknown.

Reading (medium): the u32 is the timeline position where the transition sits. When the cursor
reaches it and the conditions hold, the cursor moves to the start of the named region. In the
W900 engine event the region is 55,200..59,075, a transition sits at 59,075 with `play` in
0.1..1, and the `stop` sample's box starts at 59,075. So the cursor circles in the region
while `play` is 1 and runs on into the stop sample when `play` drops to 0. The horn has the same
shape (region 1,031..2,423, transition at 2,423 while `play` is at least 0.5, fade-out curve
after it). The sound check below fits this reading.

A second transition at position 0 in the W900 event (with `play` in 0..0.595) has no reading
yet (low). The player ignores a transition whose position equals its region's start.

### PMLB: parameter sheet (inside `LIST:PMLO`)
GUID, GUID of the parameter, array of instrument GUIDs, then `01 00` and a u32 0 (unknown). The
list's `CTRO` holds the controllers driven by this parameter. (high)

### PRMB: parameter
GUID, u32 kind, u32 flags, string name, f32 minimum, f32 maximum, f32 default, 6 unknown bytes.

- Name and range: high. W900 engine: `rpm` 350..3000 (default 350), `load` 0..1, `play` 0..1
  (default 1), `brake` 0..1, `turbo` 0..1. The SCS wiki gives the same names.
- Kind: 0 for parameters the game sets. 16 is named "Event Cone Angle" (0..180) in the file
  itself, a built-in parameter. Kinds 1, 8, 9 and 41 also occur (unknown which built-ins).
- Flags 0, 1, 2: unknown.

### WAIB, WAV: wave instrument and its sample
`WAIB`: instrument GUID, wave GUID. `WAV `: GUID, sized block of 12 bytes `{u32 0, u32 sample
index, u32 0 or 2}`. The index is the sample's position in the bank's FSB5 image. (high: the
FSB5 sample names agree with the event every time, for example the `rpm` sheet of the engine
event gets `loaded_1..5`, `unload_1..6`, `engine_brake_2..5`, the timeline gets `start` and `stop`.)

### INST: instrument settings (follows `WAIB`, `MUIB`+`PLST`, `CMDB`, `EVIB`, `SLNB`, `SPIB`)
130 bytes plus a condition block.

| Offset | Field | Confidence | Evidence |
|---|---|---|---|
| 0x00 | GUID of the timeline the instrument sits on; zero for sheet and playlist instruments | high | |
| 0x10 | f32 volume, dB | medium | values such as 0, -1, -2.5, -3, -9 |
| 0x14 | f32 pitch | low | small values (0, 5, -2); read as semitones. The turbo whistle has 5 |
| 0x18 | i32 loop count: -1 loops, 0 plays once | medium | -1 on every engine loop, 0 on one-shots; a few small positive counts |
| 0x1c | u32, 1 on looping instruments | medium | |
| 0x20 | u32 | unknown | sometimes float-like |
| 0x24 | f32 trigger chance, percent | low | 100 nearly everywhere; below 100 in 6 events per game. Read, not applied |
| 0x28 | GUID, zero except in 2 instruments | unknown | |
| 0x38 | GUID of the auto-pitch parameter, zero when off | high | is the `rpm` parameter on every engine loop |
| 0x48 | f32 auto-pitch root (1.0 when off) | medium | in the parameter's units: 620, 860, 1220, 1420, 2046 for `unload_1..6` |
| 0x4c | f32 0 | unknown | |
| 0x50 | u32 0x7fffffff | unknown | |
| 0x54 | sized block: output GUID, u32 (2, 3 or 6), i32 -1 | high for the GUID (always one of the event's tracks) | |
| 0x6e | u32 2 | unknown | |
| 0x72, 0x76 | u32, u32 or f32 | unknown | |
| 0x7a | f32 auto-pitch at the parameter's minimum | low | hand-set values (0.615, 0.68, 0.705, 0.87) only on auto-pitch instruments. See "Auto-pitch" |
| 0x7e | condition block | high | |

### Condition block
u32 byte size, then tokens. Token `0x11`: parameter GUID, u32 flags (0x5020 or 0x5220), f32
minimum, f32 maximum. The instrument sounds while the parameter is inside the range. (high for
the range: the ranges of neighboring engine samples overlap exactly where their crossfade
curves sit.)

Flag 0x200 is set on ranges whose maximum is below the parameter's maximum and clear on ranges
that end at the parameter's maximum. Read as "upper bound excluded" (medium).

Blocks with several tests (5 ETS2 events) put tokens `0x1002` and `0x30` between them. The
player requires all tests to hold; how they combine is unconfirmed (low).

### MUIB, PLST: multi instrument
`MUIB`: GUID. `PLST`: u32 mode (0..3), u32 1, array of 20-byte entries `{WAIB GUID, f32 weight}`.
Weights in one playlist sum to 100 (for example 11 entries of 9.09). (medium) The player picks
one entry at random with equal chance each time the instrument starts; weights and the meaning
of the modes are not applied (unknown).

### CMDB: command instrument
GUID, u32 kind, target GUID, u32. Kind 0 with the event's own GUID as target sits after the last
sound on timelines; read as "stop this event" (medium). Other kinds unknown.

### EVIB, SLNB, SPIB
Event instrument (plays another event), silence, and a third kind. GUID read, rest kept as raw
bytes. Events that depend on them count as not playable.

### GBSB, MBSB, IBSB, RBSB and BUS: tracks and buses
Head chunk: GUID, sized block `{output GUID, u32, i32}`. `GBSB` is an event track or a mixer
group, `MBSB` an event's master track, `IBSB` an event's input bus, `RBSB` a return bus. (high
for GUID and output: outputs chain from instrument to track to master track, and the input bus
names a `bus:/...` path in `.guids`, for example `bus:/outside/exterior/truck_engine`.)

`BUS ` body: u32, u32 (2, 3, 4 or 6), array of effect GUIDs (before the fader), array of effect
GUIDs (the chain), sized block of 8 bytes `{f32 volume dB, f32}`, rest unknown. Volume: medium.
The 46 `BUS ` chunks of the five ETS2 banks in format 132 and 135 have another layout and are
not read (their volume is taken as 0 dB and the chunk is listed as a problem).

### PROP: automatable property (inside `LIST:PRPS` under its owner)
u32 property id, u32 kind, GUID of a `MAP `, array of controller GUIDs, `01 00`.

| Id | Meaning | Confidence |
|---|---|---|
| 0 | volume, dB | medium: curves on it run -42..0 and its map is the fader table below |
| 1 | pitch | low |
| 4 | fade level of an instrument, 0..1 | high: two curves per engine sample, falling 1 to 0 and rising 0 to 1 across the overlap with the neighbor |
| 11 | unknown | |
| 1000 to 1011 | parameters of an effect | medium |

### CTRL, CURV: automation
`CTRL` (52 bytes): GUID, target GUID (instrument, track, bus or effect), curve GUID, u32 property
id. `CURV`: GUID, owner GUID, array of 16-byte points `{x, f32 y, f32 shape, u32 kind}`. (high)

- x is an f32 in the parameter's units under a parameter sheet and a u32 sample position under
  a timeline (high: the values are only sensible that way).
- shape (values such as 0.2547, 0.3162, 0.5, negative ones too) and kind (0, 1, 3) describe the
  bend of the segment after the point. The formula is unknown. The player draws straight lines.

### MAP: value mapping
GUID, array of `(f32 x, f32 y)`. Three kinds seen: the fader table (-42 to -80, -39 to -60,
-36 to -50, -32 to -40, -27 to -30, -20 to -20, -10 to -10, 0 to 0, 10 to 10), identity 0..1,
and 0..1 to 350..3000. The player passes a volume curve's value through the map its property
names (low: whether the curve value or the mapped value is in dB was not settled; the two
differ only below -20).

### BEFB, SEFB, PMEF, EFFB: effects
`BEFB`/`SEFB`: GUID, u32 kind. Kind 27 holds the event's two distances and 360 in its
parameter chunk, so it is read as the spatializer (medium). Kind 28 holds 400 and 4000 and
its properties 1000 to 1002 are automated by "Event Cone Angle" with curves that fall to -4 and
-9 past 40 and 60 degrees, so it is read as a three-band EQ that dulls the sound from behind
(medium). The parameter chunks (`PMEF`, `EFFB`) are not decoded. No effect is applied.

### Not read
`MODB` (modulators: random and envelope), `HASH`, `STDT`, `SNDH`, `PLAT`, `TRTL`, `STBL`,
`REFI`, `MUTE`, `DEL `, snapshot data. Their bytes are counted by `bank_dump --coverage`.

## Auto-pitch

Stored per instrument: the parameter, a root (0x48) and a second number (0x7a). Two readings
were tested:

- proportional: factor = value / root;
- line: factor is the 0x7a number at the parameter's minimum and 1 at the root, straight between
  and beyond. This is how the FMOD manual describes auto-pitch with its "at minimum" setting.

Test (`bank_dump --pitchcheck`): for each pair of neighboring W900 engine loops, measure each
sample's strongest frequency near root/20 and compare the two sounding frequencies in the middle
of their overlap under both readings. Result: the mean mismatch is about 10 % under both
(proportional 9.7 %, line 10.1 %), with different pairs agreeing under each. The samples do not
decide it. A spectrum-shift comparison of the same pairs gave 11.3 % and 7.9 %, with correlations
of 0.36 to 0.68, also not decisive.

The player uses the line, because the 0x7a number is hand-set per instrument, only present with
auto-pitch, and has no use under the proportional reading. Confidence: low. The two readings
differ in how fast pitch rises with rev/min: for `loaded_4` (root 1480.67, at-minimum 0.615)
going from 1,279 to 1,487 rev/min raises pitch 7.6 % under the line and 16.3 % under the
proportional reading. A recording of the real game at two held engine speeds would settle it.

## How the player turns the data into sound

`fev_play::EventInstance`, on top of the crate's mixer:

1. The timeline cursor advances in real time at 48,000 per second. Boxes start their
   instruments. A transition whose conditions hold moves the cursor to its region's start. A
   command instrument that targets the event ends it.
2. Instruments on parameter sheets sound while their conditions hold. Looping ones loop the
   whole sample. One-shots play once and play again only after their conditions stopped holding.
3. Gain = instrument volume, plus volume automation (in dB, summed), times fade automation
   (property 4, multiplied), times the track's and the master track's volume and volume
   automation. A summed level of -80 dB or less is silence.
4. Pitch = 2^(semitones/12) times the auto-pitch factor.

Assumed, not shown by the data: automations on one property add in dB and fades multiply.

Not applied: buses above the event (the mixer in `master.bank`), every effect, distance
attenuation and the cone EQ, modulators, playlist weights, trigger chance, curve bends.

## Sound checks

Both examples read the banks from the install and write only mixed WAV files outside the repo.

### Kenworth W900 engine (`fev_engine`)
Event `event:/engine/engine` of `sound/truck/kenworth_w900.bank`. `rpm` and the pedal come from
the scripted `wts-drive` run of `tone_engine` (idle, 30 s full throttle through the gears, coast,
half throttle, brake to a stop); `load` is the pedal with a 0.15 s lag; `play` is 1.

- File: 46.20 s, peak -8.5 dBFS, rms -22.7 dBFS. The start sample plays first, then the loops.
- Which sample carries the sound (loudest instrument per half-second window): `unload_1` at idle,
  `loaded_3` and `loaded_4` under full throttle between 1,200 and 1,600 rev/min, `unload_5` when
  coasting at 1,500, `unload_2` then `unload_1` while slowing. This matches the sample names.
- Pitch: for each window the pitch predicted from the data (the loudest sample's own strongest
  frequency times its pitch factor) was compared with the strongest frequency in the WAV near
  it. Of 92 windows, 59 were steady (rev/min within 25 and one loudest sample). In 54 of the 59
  the two agree within 1 %; the largest difference is 2.2 %. So the mixer plays what the reader
  decoded.
- Does pitch follow rev/min: within one sample, yes, by the auto-pitch factor (for `loaded_4`,
  79.8 Hz at 1,279 rev/min and 85.9 Hz at 1,487). Across the whole run the strongest frequency
  between 20 and 400 Hz has a rank correlation of only 0.30 with rev/min, because each sample
  has a different strongest partial (`loaded_3` peaks near 220 Hz, `loaded_4` near 85 Hz).
  Whether the pitch rises as steeply as in the game depends on the open auto-pitch question.
- Gaps: no tick after the first second had nothing sounding.

Crossfades alone, 40 s sweeps of `rpm` from 350 to 3,000 at fixed load:

| | load 1 | load 0 |
|---|---|---|
| Handovers | 4 (`loaded_1` to `2`, `3`, `4`, `5`) | 4 (`unload_1` to `2`, `4`, `5`, `6`) |
| Ticks with nothing sounding | 0 | 0 |
| Largest tick-to-tick change of the summed gain | 0.07 dB | 0.08 dB |
| Largest change between 250 ms blocks of the WAV | 1.35 dB | 1.74 dB |
| Largest change between 50 ms blocks of the WAV | 4.01 dB | 3.55 dB |
| Level range over the sweep (50 ms blocks) | -27.8 to -16.7 dBFS | -38.2 to -22.6 dBFS |

The gains the data produces are continuous. The 50 ms figure includes the samples' own
unevenness (at 600 rev/min a block holds one and a half firings).

Not checked: a side-by-side with the game's own output. No game was launched for this work.

### Three one-shots (`fev_oneshots`)
| Sound | Event | Result | Not applied |
|---|---|---|---|
| Horn | `sound/truck/horn_default.bank` `event:/horn/default` | `play` held 1.00 s: audible 0.00 to 1.05 s, peak -5.3 dBFS; loops in its region, fades out after release and ends | cone EQ |
| Air brake | `sound/truck/effects.bank` `event:/effects/air_brake` | one of four hiss samples, 0.62 s, peak -7.8 dBFS | random pitch or volume modulators, cone EQ |
| Turn signal | `sound/truck/interior_blinkers.bank` `event:/interior/blinker_on` | click of 0.06 s, peak -12.0 dBFS | nothing |

## Coverage

`bank_dump --coverage` on every bank. "Fully" means every chunk the event uses is decoded and
applied by the player, apart from effects that only matter with a listener position (spatializer).
"Partly" means it plays with something left out. Every bank of both games parses.

| | ATS | ETS2 |
|---|---|---|
| Banks | 187 | 312 |
| Events | 2,364 | 2,574 |
| Fully | 1,664 (70.4 %) | 1,755 (68.2 %) |
| Partly | 650 (27.5 %) | 765 (29.7 %) |
| Not at all | 50 (2.1 %) | 54 (2.1 %) |

What "partly" leaves out (events can have several):

| Reason | ATS | ETS2 |
|---|---|---|
| Timeline transitions (followed with the reading above, not confirmed for every use) | 444 | 528 |
| Three-band EQ on the event (cone dulling) | 439 | 556 |
| Modulators | 256 | 271 |
| Automation of an instrument property other than volume, pitch or fade | 190 | 184 |
| Other effect kinds on the event's tracks (11 kinds) | 143 | 125 |
| Playlist mode, trigger chance, unknown timeline entries, unknown instrument fields, several conditions | 18 | 23 |

What blocks an event:

| Reason | ATS | ETS2 |
|---|---|---|
| `SPIB` instrument | 34 | 30 |
| No instruments (snapshots, empty events) | 12 | 16 |
| Event instrument (plays another event) | 3 | 5 |
| Wave instrument without a sample entry | 1 | 5 |

## Open questions, in the order they matter for parity

1. Auto-pitch formula (above). Sets how engine pitch rises with rev/min for every truck.
2. Curve bend: the shape and kind of each point. Sets the shape of crossfades and of
   load-to-volume curves; straight lines are used now.
3. Whether volume curve values pass through the property's `MAP `.
4. Mixer buses in `master.bank` (group volumes, cabin versus outside routing, sends). The chunks
   are read; nothing above the event is applied, and old-format `BUS ` chunks are not read.
5. Modulators (`MODB`): random pitch and volume on one-shots, envelopes (attack and release).
6. Effect parameters (`PMEF`, `EFFB`): the cone EQ's gains, low-pass and other filters.
7. `SPIB` and event instruments; snapshots.
8. Transition at position 0, condition tokens `0x1002` and `0x30`, playlist modes, the unknown
   fields listed per chunk.
9. FSB5 loop points: the engine loops carry none and loop whole; samples that do carry them are
   passed through by the decoder, not checked here.
