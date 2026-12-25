# Open Truck Sim brand

This folder holds the project's logo, icon and the rules for using them. The owner set this as
the direction on 2026-12-05. Everything here is drawn by our own code (`ots logo --out DIR`,
`crates/wts-app/src/logo.rs`); nothing comes from the games.

## The mark

A map pin with a road running to the horizon inside its head. The pin says "a place on the map",
the road says "drive there".

| File | Use |
|---|---|
| `ots_icon.svg`, `ots_icon_1024.png`, `ots_icon_256.png`, `ots_icon_64.png` | App icon: the mark on a rounded near-black tile |
| `ots_icon_48.png`, `ots_icon_32.png`, `ots_icon_16.png` | The icon redrawn for small sizes: larger pin, wider road, one heavy center line |
| `ots.ico` | Windows icon with 16, 24, 32, 48, 64 and 256 px. A copy in `crates/wts-app/assets/` is built into `ots.exe`; the game window uses the same drawing |
| `ots_social_1280x640.png` | Link-preview card: mark, name and claim |
| `ots_mark.svg`, `ots_mark_1024.png` | The bare mark with a clear background |
| `ots_logo_dark.png` | Mark and name on a dark background |
| `ots_logo_light.png` | Mark and name on a light background |

Run `ots logo --out docs/brand` after changing the shapes in `logo.rs` so the files and the code agree.

## Colors

| Name | Hex | Use |
|---|---|---|
| Amber | `#FFB81C` | The mark, the claim line, tags |
| Night | `#0E131A` | Icon tile, dark backgrounds |
| Chalk | `#F0EEE6` | The name and body text on dark |
| Dark amber | `#C87800` | Amber text on a light background |

## Typeface

Barlow Condensed Bold for the name, Barlow Condensed SemiBold for the claim and for map names,
Barlow Medium for small text. Barlow is by The Barlow Project Authors under the SIL Open Font
License 1.1; the files and the license are in `crates/wts-app/assets/fonts/`. The name is always
set in capitals: OPEN TRUCK SIM.

## The message

1. OPEN TRUCK SIM
2. ETS2 and ATS together in one world, on a new engine
3. Better performance. More features.
4. Tag: IN PROGRESS NOW

Keep it to these lines. Counts of roads, cities and miles stay in reports.

## The map picture

`docs/media/worldmap-both-games.jpg` is the reference picture: both games' road maps side by
side, amber highways on a dark ground, the band with icon, name and claim underneath. Draw it again with

```
ots worldmap --design close --out <file.png>
```

`--design night` and `--design paper` are the same layout in other colors. Known faults in the
picture are listed in `docs/ui.md` under "Logo, icon and typeface".

## Rules

- Do not stretch, recolor or outline the mark. Leave clear space of half the pin's width around it.
- Amber on Night or Night on Chalk. No other pairings for the mark.
- Do not put the mark next to SCS Software's logos or game logos. The project is not affiliated
  with SCS Software.

## Link preview

GitHub's social preview (repository Settings, Social preview) takes a 1280 x 640 picture. Two are
ready: `docs/media/social-preview-map.jpg` (the map picture with its side margins extended to fit
2:1) and `docs/brand/ots_social_1280x640.png` (name and claim only).
