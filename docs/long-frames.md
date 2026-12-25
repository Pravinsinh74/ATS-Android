# Long frames in the Barstow drive check (2026-12-06)

Question: `just drive-check "--vsync"` gave worst frames of 4,497 ms, 877 ms and 273 ms on a busy GPU, against
33 ms earlier the same day. Which of that time is ours?

Answer: in four runs, no frame over 50 ms was CPU work of ours on the frame thread. Every one was the frame
thread blocked in a Vulkan call or waiting for the GPU, with 0.7 to 3 ms of its own CPU time in the frame. One
frame (659 ms) is not fully explained: it was blocked while recording draw commands and the driver used 64 ms
of CPU inside it.

## How it was measured

- `ots play` now lists every frame over 50 ms after the run (`frames over 50 ms:` in the output, code in
  `crates/wts-app/src/spikes.rs`). Each line has the frame's steps with wall time and, in brackets, the CPU time
  the frame thread ran in that step (thread cycle counter). CPU near wall means the step worked. CPU far below
  wall means it was blocked or waiting, and the step's name says on what.
- `OTS_LONG_MS=20` in the environment lowers the limit for a closer look. The list holds 512 frames.
- Each line also has the GPU's own clock for the frame's passes (timestamp queries). That clock keeps running
  while the GPU serves other programs, so it rises with other jobs' load and does not prove the work was ours.
- Runs: `ots play --spot barstow --script --hidden --mute --deadline 200 --vsync --thread-report`, through the
  GPU queue, not exclusive. `nvidia-smi` logged the whole GPU's use twice a second beside each run.
- The display runs at 141 Hz, so a vsync frame is 7.1 ms.

## Every frame over 50 ms, three runs

| Run | Frame | At | Length | Step that held it (wall, CPU) | GPU clock | Where the time is |
|---|---|---|---|---|---|---|
| 1 | 4179 | 31.67 s | 95.1 ms | present 88.1 ms, 0.4 ms | 3.8 ms | Blocked in the present call. |
| 2 | 145 | 1.15 s | 659.3 ms | render: record commands 654.6 ms, 64.2 ms | 4.1 ms | Blocked inside Vulkan calls that record the frame; 64 ms of that is CPU in the driver. |
| 3 | 5 | 0.08 s | 62.5 ms | present 57.5 ms, 0.4 ms | 4.7 ms | Blocked in the present call. |
| 3 | 1488 | 15.40 s | 64.9 ms | wait for the GPU 62.7 ms, 0.1 ms | 5.4 ms | Waiting on the GPU. Its clock for our passes read 5.4 ms, so the frame sat 57 ms before the GPU started it. |

| Run | Frames | Mean | 99th | Worst | Whole-GPU use (mean, share of samples at 90% or more) |
|---|---|---|---|---|---|
| 1 | 8,010 | 7.49 ms | 18.28 ms | 95.12 ms | 92%, 77% |
| 2 | 7,356 | 8.16 ms | 12.95 ms | 659.26 ms | 94%, 88% |
| 3 | 5,837 | 10.28 ms | 16.77 ms | 64.91 ms | 93%, 85% |
| 4 (20 ms limit) | 4,527 | 13.24 ms | 53.31 ms | 154.16 ms | 94%, 86% |

All four runs printed PLAY PASS. The 4,497 ms and 877 ms frames did not come back.

## Run 4, a busier stretch

788 frames were over 20 ms (512 kept). Of the kept ones, 465 were waiting on the GPU and 47 were blocked in
present. 74 of the kept frames were over 50 ms. All but frame 0 were GPU waits from 30.6 s of play until the list filled at 48.3 s, the longest
154.2 ms. In that stretch the GPU clock for our passes read 17 to 147 ms, against 3.7 ms for the same passes in
run 1 at the same point of the same scripted drive. The scene did not change between runs, so that time is
other jobs' work on the GPU. Frame 0 took 60.4 ms: 49.3 ms in render with 9.6 ms of CPU, the first use of
every pipeline.

## What is ours, what is not

| Kind | Ours? | Evidence |
|---|---|---|
| Waiting on the GPU (`gpu wait`) | No. Other jobs hold the GPU. | Frame thread CPU 0.1 ms in the step; the same passes take 3.7 ms on a quieter run. |
| Blocked in present | Not our CPU. | 0.3 to 1.2 ms of CPU in the call. With vsync the call waits for a free image; a late GPU or compositor makes that wait longer. |
| Blocked while recording commands (run 2, frame 145) | Not settled. | 64 ms of CPU and 590 ms off the core inside `Renderer::record`. It happened once in four runs and not at the same time in the others, so it is not a fixed first-use cost of the drive. |
| First frame (40 to 50 ms in `record`) | Ours, small. | Every run; the thread report's worst `render: record commands` call is 38 to 49 ms. |

## Fixes written for the owners of the files

1. `crates/wts-render/src/lib.rs`, `record`: put a `wts_trace::threads::section` at each pass (cull dispatch,
   shadow cascades, mirrors, opaque, blended, overlay) and around `begin_command_buffer`. The long-frame list
   then names the pass that blocked. Cost: one clock read and one cycle-counter read per section.
2. Same file, start-up: draw one frame with every pipeline bound before the first shown frame, so the 40 to
   50 ms first-use cost lands in loading and not in frame 0.
3. A timing of the drive check is only valid from a quiet window (coordinator, exclusive GPU). On a shared GPU
   read the `frames over 50 ms` list: a frame whose long step has CPU near zero is not ours.

## Not checked

- Why present blocked 88 ms in run 1: the list shows the call, not what the compositor did.
- The 4,497 ms case: not seen, so its step is unknown. The list will name it the next time it happens.
- Runs without `--vsync`, and other spots.
