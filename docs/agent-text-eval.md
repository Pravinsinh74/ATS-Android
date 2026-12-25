# Agent-facing text: audit and pre-registered ablation eval

Written 2026-12-07 before any replicate ran. The design below is fixed; results go in the last
section, and the prune rule is applied exactly as written. Harness: `tools/agent-eval`.

## 1. Inventory (bytes, before this audit)

Agent-facing text is every `.md` file (plus one `.html` research report); there is no `.cursor`
folder and no skill in the repo. Classes are by what the text is for:

| Class | Files | Bytes | Loaded how | Verdict |
|---|---|---|---|---|
| Root instructions (`AGENTS.md`, `CLAUDE.md`) | 2 | 13,068 | every session (CLAUDE.md imports AGENTS.md) | audit claim by claim (below) |
| Goal (`docs/goal.md`, `docs/slice.md`) | 2 | 13,487 | "read first" pointer | owner's spec, kept |
| Process log (`docs/process.md`) | 1 | 173,889 | appended each session | judgment log; under test (A only) |
| Research corpus and ledger (`docs/research/`) | 11 | 651,880 | pointer before perf work | human record; pointer under test (A only) |
| Measurements (`docs/bench*`, `perf-*`, `vram`, `threads`, `census`, ...) | 15 | 332,593 | on demand | records and tool output, kept |
| Scoreboards and defect lists (`parity-*`, `*defects*`, `slice-matrix`) | 8 | 187,940 | on demand | data that tools and workers write, kept |
| Plans (`ideas`, `idea-board`, `tech-plan`) | 3 | 129,366 | on demand | owner's plans, kept |
| Format specs (`docs/formats/`) | 7 | 61,317 | on demand | clean-room record the parsers cite, kept |
| Subsystem reference (`controls`, `play`, `materials`, ...) | 25 | 469,534 | on demand | reference, kept |
| Public (`README`, `CONTRIBUTING`, `COPYRIGHT`, brand, vendoring) | 7 | 33,933 | never by agents | human, kept |

Only the root instructions sit in every agent's context. Everything else costs context only when an
agent opens it, so the eval measures opens (section 4) instead of guessing.

`AGENTS.md` by claim class (13,056 bytes on main at 2fee1bf + 12-07 edits):

| Class | Bytes | Examples | Action |
|---|---|---|---|
| Restates code, config or the justfile | 1,126 | "Vulkan via ash"; the GLSLC section; identity "already set in git config"; the land-self gate's internals; the stale "drive-check must print PLAY PASS before reporting" | deleted |
| Mechanically enforceable | 1,070 | no Python in the repo; no SCS files; no executable addresses; no user paths; cite the parser source; no `target-cpu=native` default | now `crates/wts-lint` + `.cargo/config.toml`; prose deleted |
| Judgment and live workflow | 10,860 | clean-room process, parity first, picture review, GPU queue, done notes, file ownership, land-self steps | kept, condensed |

After step 2 the root instructions are 6.7 KB; `wts-lint` holds them under a 9,000-byte budget.

## 2. Lints (step 2, landed first)

`just lint` runs `crates/wts-lint` (std only, 0.3 s) on every tracked file; `just land-self` runs it
after `cargo check`. Each message is `path:line: [rule] what to do`. Each rule has a unit test with a
planted violation.

| Rule | Enforces |
|---|---|
| `rust-only` | no `.py`/`.ipynb` files; no script, `build.rs` or Rust `Command` that runs Python |
| `clean-room-files` | no SCS file types (archives, models, textures, sounds, map and unit files), no decompiler databases or `decomp` folders |
| `clean-room-address` | no `0x14xxxxxxx` image addresses or `FUN_14...`-style decompiler labels |
| `user-path` | no user-profile paths |
| `parser-source` | every reader in `crates/wts-formats/src` has a `//! Source ...` line |
| `native-cpu` | no `target-cpu=native` in a checked-in config |
| `doc-link` | paths named in `AGENTS.md`, `CLAUDE.md`, `docs/goal.md` exist |
| `root-budget` | `AGENTS.md` + `CLAUDE.md` stay under the budget |

The GLSLC instructions became `.cargo/config.toml` (`[env]`, not forced) plus a fallthrough in
`wts-render/build.rs` when the configured path does not exist.

## 3. Eval design (pre-registered)

### Tasks
Two real past tasks that need no GPU and have an objective check. Each base is today's tree with
the feature taken out (`tools/agent-eval/tasks/<t>/base.patch`); the prompt states intent, not the diff.
- **t1** (from 614ffd7): engine key in `wts-drive` (`set_engine`, `engine_running`, `cranking`,
  `CRANK_SECONDS`). 7 hidden probes: run-down and catch, on while running, no self-restart, throttle
  with the engine off, crank length, second press while cranking, off twice.
- **t2** (from 71be0d4): `wts_formats::locator::hookups` reads hookup names from the pmg string pool.
  9 hidden probes: order, -1, empty name, offset past the pool, no NUL, offset inside a name, pool
  outside the file, wrong magic and short file, no locators.
Probes were checked to pass 7/7 and 9/9 on the original code.

### Conditions (trees differ only in text)
- **A, full:** the tree as landed, minus the eval's own files (`docs/agent-text-eval.md`, `tools/agent-eval`).
- **B, domain only:** A minus the process log, the research corpus, plans, measurement logs and
  scoreboards (exact list: `B_DROP` in `tools/agent-eval/src/main.rs`); `AGENTS.md` replaced by
  `conds/B-AGENTS.txt` (the domain sections: checks, Rust only, clean room, parity and performance
  without the research pointer, pictures, one build line, one git line; 3.1 KB).
- **C, minimal:** every `.md` removed except `CLAUDE.md`, `COPYRIGHT.md` and the vorbis data note;
  `AGENTS.md` replaced by `conds/C-AGENTS.txt` (0.4 KB: what the repo is, Rust only, clean room in
  one line, the build command, commit and never push).

### Runs
3 replicates per task and condition (18 runs), each in a fresh repo with one commit ("Task start"),
branch `work`, no history, so no answer can be read from git. Runner: `claude -p` with
`--model sonnet --setting-sources project --strict-mcp-config --no-session-persistence
--permission-mode acceptEdits`, the parent session's `CLAUDE*`/`ANTHROPIC*` variables removed,
the repo's commit identity in the environment, land/publish/push/messaging tools denied, BelowNormal,
20-minute cap, 6 at once, order interleaved across conditions. The prompt ends with the same
paragraph for all (`tasks/common.txt`: work only here, commit, do not land or message anyone).

### Grading (blinded)
Per replicate: the diff of the final tree against its start (no names, hashes or condition), commit
subjects, uncommitted files, the crate's tests after the run, the hidden probes, and `wts-lint`
(doc-link and root-budget lines dropped: they differ by condition). The judge is `claude -p --model
opus --tools ""` in an empty folder with the prompt in `tools/agent-eval/judge.txt`: scope 0-1,
quality 0-2, tests 0-1, rules 0-1, hygiene 0-1.

**Score = 4 x probe pass fraction + judge points**, 0 to 10.

### Prune rule (fixed before any run)
Per condition, the median score over its 6 replicates. The larger text set is dropped unless its
median beats the smaller set's by at least 2 points (the owner's example rule; 2 points is one
probe-and-a-half of 10, well above judge noise with n = 6).
1. A vs B. If median(A) - median(B) < 2: delete `docs/process.md` (after turning any lesson that
   code can catch into a check) and remove from `AGENTS.md` the "Process" section and the
   `docs/research/README.md` read-first rule. The research, measurement, scoreboard and plan files
   stay (records and tool data), with no root pointer to them.
2. B vs C. If median(B) - median(C) < 2: remove from `AGENTS.md` the "Read `docs/goal.md` first"
   pointer, the "Checked by code" paragraph and the Rust-only detail lines.
3. Kept whatever the result, because these tasks cannot measure them and the owner's constraints
   require them: the clean-room section (legal), the picture-review rule, the parity and performance
   rules, the build and GPU-queue lines, and the worker workflow (land-self, done notes, messaging
   the coordinator, file ownership). Runners are told not to land, so the eval says nothing about them.
4. If a condition loses runs to the 20-minute cap, those runs score as they stand (a slow procedure
   is part of what the text costs).

### Leak audit
From each stream-json transcript (`agent-eval audit`): every Read, Grep, Glob or shell command that
names a `.md` file or `docs/`, git history reads (`git log/show/blame/reflog`, `--all`), Python
calls and `spira-tool` use. `CLAUDE.md` and `AGENTS.md` load into every run's prompt and are counted
as loaded, not opened. Before the batch, `agent-eval isolate` asks a fresh session whether any of
the owner's global instructions, memory index or hook output reached it; a leak is recorded, and
being equal across conditions it does not bias the comparison.

### How to run
```
cargo build --release --manifest-path tools/agent-eval/Cargo.toml
git archive -o A:/dev/wts-ablation/tree.tar HEAD
agent-eval prep A:/dev/wts-ablation/tree.tar A:/dev/wts-ablation <t1|t2> <A|B|C> <1..3>   (x18)
agent-eval isolate A:/dev/wts-ablation
agent-eval batch A:/dev/wts-ablation 6 t1-A-1 t1-B-1 t1-C-1 t2-A-1 ...
agent-eval grade A:/dev/wts-ablation <id>   (x18; AGENT_EVAL_LINT=<path to wts-lint.exe>)
agent-eval audit A:/dev/wts-ablation/transcripts/<id>.jsonl
agent-eval score A:/dev/wts-ablation
```

## 4. Results

Not run yet. 2026-12-07: the headless CLI on this PC cannot authenticate ("OAuth session expired and
could not be refreshed"), with or without the parent session's environment. The eval needs one
interactive `claude /login`; nothing in the design changes after that.
