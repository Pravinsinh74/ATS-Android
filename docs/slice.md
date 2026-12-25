# The first playable slice (owner 2026-12-06)

The owner's finish line for "playable": **do the starter job by hand with minimal bugs.** Start `ots`, pick a
job from a list on screen, drive to the trailer, couple, drive to the destination, back in, uncouple, see it
delivered. Daylight, American Truck Simulator, yards around Barstow (where the job code is tested).

A defect on this path outranks every defect off it. Work off the path (rain look, night cost, Europe beyond
"it drives", timing runs) waits until the checklist below passes.

## Checklist

| Step | State on 2026-12-06 |
|---|---|
| Start without typing a command line | yes: `ots play` starts at Barstow with no trailer (the scripted check still passes `--spot barstow`) |
| Job list on screen, pick one | yes in the scripted key run (`--menu-script 9 --seed 1`): J, arrows, Enter; `docs/jobs.md` "The list on screen". Cargo names are the game's English texts; sorted nearest first, short runs marked |
| Trailer stands at the pick-up, couples | yes: a job from the list puts its trailer uncoupled in the pick-up place; the scripted run backs under it and couples with T (0.12 m). The way from the start to the yard was not driven, by script or by hand |
| Route shown on the GPS and map | yes |
| Drive by hand to the destination | never tested by a person |
| Back in and deliver at every Barstow yard | 10 of 70 driven offers deliver in the CPU run (seeds 1 to 3): every in-town job into Bitumen and Coastline Mining. Failures by place and owner in [slice-matrix.md](slice-matrix.md) |
| "Delivered" shown, next job can be picked | yes in the scripted key run: panel with distance and pay, the parking notice goes, J opens the list again. A second job (`--menu-script 9,1`) was taken, coupled and on the road when the 10-minute run ended; a delivered offer is not listed again |
| Looks like stock on the way (`barstow`, `yard` spots) | fence across the lane, green placeholder ground, missing yard objects, no cargo on the deck |
| No hitch over 50 ms, nothing missing from the store | drive check passes; a 4.5 s frame was seen once on a shared GPU, not explained |

## How it is checked

The owner drives it. Before that: a scripted run of each Barstow yard pair must end Delivered with PLAY PASS,
and the side-by-side pictures at `barstow` and `yard` must have an empty defect list.
