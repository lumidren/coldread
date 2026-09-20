# Progress

Exact state, so another session can resume. Updated at every milestone.

Repo: `C:\Users\mgoma\Desktop\Security Assignments\coldread`, private on GitHub as `lumidren/coldread` (branch `main`). The brief called the project STRANGER; the owner asked for a rename mid-run (see `docs/decisions.md` D1).

## Rules that bind every session

- Commit only as lumidren, small real commits, no co-author trailer. Push with `GIT_TERMINAL_PROMPT=0 git push`.
- No installs. `cargo --offline -j 2`, Node, git, `py -3.12`. No gh, KiCad, ARM toolchain, WASM, Docker.
- One heavy job at a time: run cargo builds, benches, routing and rendering through `bash scripts/heavy.sh <cmd>`.
- Under 2 GB RAM. Long jobs must be resumable (the bench is: it skips engines already in its `.jsonl.part` file).
- Every number on a page is a token `<!--n:FILE:PATH:FORMAT-->`, filled from `docs/results/FILE.json` by `py -3.12 scripts/readme_sync.py`. Never type a number by hand.
- Never run the sealed engines during development. One run, at the end. See D7. The seed is in `.sealed/seed.txt` (git-ignored); only its hash is in the repo.
- Do not rebuild `coldread-app` while an instance of it is running: Windows locks the exe.

## Commands

| What | Command |
|---|---|
| Everything | `bash scripts/check.sh` (`--fast` for tests, walls and number sync only) |
| The demo | `cargo run --offline --release -p coldread-app` then `http://127.0.0.1:4747` |
| Level 1 results | `cargo run --offline --release -p coldread-bench -- level1` |
| Level 2 results | `cargo run --offline --release -p coldread-bench -- level2` |
| TDC identifiability | `cargo run --offline --release -p coldread-bench -- identify` |
| Budget table | `cargo run --offline --release -p coldread-bench -- budget` |
| Fill numbers into pages | `py -3.12 scripts/readme_sync.py` |
| Narrate one engine | `cargo run --offline --release -p coldread-rig --example start -- inline4 500 60 45` (layout, cc, seconds, pedal-from). `dev <seed> <seconds> 1e9 4e-4 <level> <start_c>` runs a development engine. |
| TDC fit on plain engines | `cargo run --offline --release -p coldread-rig --example rhythm` |

## Status

| Part | State |
|---|---|
| Scaffold, decisions, sealed seed hash | done |
| Prior art (`docs/prior-art.md`), processor facts | done (research agent, sources opened 2026-12-25) |
| Identifiability study (`docs/identifiability.md`) | done for Level 1; 360-degree method counts wait for Level 2 results |
| Hidden engine (`crates/hidden-engine`) | done for Levels 1 to 2; turbo is modelled but untested; no series-wound starter yet |
| ECU wake-up, model, futures engine (`crates/ecu`) | done for Level 1 |
| Safety core (`crates/safety`) | done, 9 rules, in the loop |
| Walls tests (`crates/rig/tests/walls.rs`) | done |
| Demo server (`crates/app`), API notes (`app/API.md`) | done |
| Demo front end (`app/`) | being built by a parallel agent; hero capture script `scripts/capture.mjs` comes with it |
| Level 1 | **done**: results in `docs/results/level1.json`, README filled |
| Level 2 | in progress, see below |
| Level 3 | not started |
| Boards | not started |
| Sealed run | not started, seed unopened |

## Level 2: what the trial run showed (40 mixed engines, shuffled wires)

31 correct, 0 wrong, 5 refused (all `WheelTooCoarse`, which is honest), 4 unfinished. Known causes still open:

1. Some engines catch and then stall, needing two or three turns of the key (the rig turns it again, up to three times). Starting fuel is still a guess scaled from the first-fire pulse.
2. Twins: the futures engine often never takes over within the run (`key_to_futures` missing). Cause not yet found; suspect the `steady` gate at their high, lumpy idle.
3. Warm five, six and eight cylinder engines misfire at idle (30 to 60 per run) until the idle speed is raised by the stumble rule.
4. Stall on return to idle after a full-throttle pull on some fives and eights.

Not yet built for Level 2: sensor-loss handling (flags exist in the plant and the API, the ECU only handles a lost throttle track and a lost pedal track), doctor mode, cold start below 20 C, transient fuel (wall film is a prior), black-box export, CAN and signed updates.

## Next steps, in order

1. Commit the front end when the agent reports; run `node scripts/capture.mjs`; put the hero in the README.
2. Level 2 hardening (list above), then sensor loss, then doctor mode. Bench commands `sensor-loss`, `doctor`, `ablation`.
3. Level 3: two-process rig (`firmware/`), turbo, table ECU and perfect-tune baselines, sealed generator crate, the one sealed run.
4. Boards: copy tools from `..\holdfast\hardware\tools` or `..\knockwise\hardware\tools` (tools only), design COLDREAD and DOUBLE, route, check, render.
5. Final README with all results, checked on github.com in light, dark and phone width.
