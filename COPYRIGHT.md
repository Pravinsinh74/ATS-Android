# Copyright and license

Open Truck Sim. Copyright (C) 2026 finalpantasy.
Original project: https://github.com/finalpantasy/open-truck-sim

This program is free software: you can redistribute it and/or modify it under the terms of the
GNU General Public License as published by the Free Software Foundation, version 3 of the
License. This program is distributed in the hope that it will be useful, but WITHOUT ANY
WARRANTY; without even the implied warranty of MERCHANTABILITY or FITNESS FOR A PARTICULAR
PURPOSE. See the GNU General Public License in the `LICENSE` file for details.

## Additional permission for mods (GNU GPL version 3, section 7)

A mod that works with Open Truck Sim only through its documented mod API, data bus, scripting
interface or data files, and that contains no code copied from Open Truck Sim, is not treated
as a work based on the Program merely because Open Truck Sim loads or runs it. You may
distribute such a mod under terms of your choice.

## Extra permission for the performance code (granted 2026-12-06)

The copyright holder wants the performance work here to be usable by anyone, SCS Software
included, in open or closed software. For the code listed below you may choose either the GNU
GPL version 3 or these terms:

> Permission is granted, free of charge, to any person obtaining a copy of the listed code to
> use, copy, modify, merge, publish, distribute, sublicense and sell copies of it, in source or
> compiled form, with or without releasing their own source code, provided that the copyright
> line "Open Truck Sim. Copyright (C) 2026 finalpantasy." is kept in copies of the source. The
> code is provided "as is", without warranty of any kind.

Listed code:

- `crates/wts-render/` (renderer: GPU culling, indirect draws, meshlets, sparse buffers)
- `crates/wts-stream/` (sector streaming)
- `crates/wts-cook/` (asset cooker: meshlets, automatic LODs, texture compression)
- `crates/wts-trace/` and `crates/wts-bench/` (frame-time recording and benchmark runs)

Not included, because they were written from SCS Blender Tools (GPL-2.0-or-later) and stay under
the GPL only: `crates/wts-render/shaders/draw.frag`, `crates/wts-render/shaders/sky.frag`,
`crates/wts-render/shaders/sky.vert` and `crates/wts-render/src/sky.rs`.

Everything else in this repository stays under the GNU GPL version 3 with the mod permission
above. The measurements and ideas in `docs/` are free for anyone to use.

## Not affiliated with SCS Software

Unofficial. Not affiliated with or endorsed by SCS Software s.r.o. "American Truck Simulator"
and "Euro Truck Simulator 2" are trademarks of SCS Software. Open Truck Sim contains no SCS
code or game files; you need your own legal copy of the games.

## Fonts

`crates/wts-app/assets/fonts/` holds Barlow and Barlow Condensed, copyright The Barlow Project
Authors, under the SIL Open Font License 1.1 (`OFL.txt` in that folder). They are not covered by
the GPL terms above.
