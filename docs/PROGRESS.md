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
| The demo | `cargo run --offline --release -p coldread-app`, then `http://127.0.0.1:4747` |
| README captures | `node scripts/capture.mjs` (needs the app built) |
| Any result | `cargo run --offline --release -p coldread-bench -- <name>` with `budget`, `identify`, `level1`, `level2`, `level3`, `loss`, `doctor`, `compare`, `ablate` |
| Look inside one run | `CR_TRACE=from,to,step coldread-bench one --n <engine>`; `CR_SEEDS=0,3,7` picks engines; `CR_FAULT=clogged` one doctor fault; `CR_VARIANTS=all,futures` ablations |
| Desk rig, two processes | `cargo run --offline --release -p coldread-desk --bin desk -- <engine> <seconds>` |
| The sealed run | `coldread-bench sealed`. ONCE. Refuses if `docs/results/sealed/sealed.json` exists; resumes if interrupted. |
| Failure gallery | `py -3.12 scripts/failures.py` |
| Fill numbers into pages | `py -3.12 scripts/readme_sync.py` |

Traps: `cargo build --example x` builds only that example, not the bench. Commands that change files and then measure must be chained with `set -e`. Do not rebuild `coldread-app` while it runs.

## Status

| Part | State |
|---|---|
| ECU, safety core, link (CAN, updates), hidden engine, both generators | done. ECU frozen at tag `ecu-frozen`; do not change it after the sealed run |
| Demo | done |
| Level 1, Level 2 | done and published |
| Level 3: turbo, desk rig, comparison, ablation | code done, final development results being produced from the frozen build |
| Sealed run | NOT RUN YET. Run it only after the development results have been read and committed |
| Boards | a parallel agent is working in `hardware/`; see `hardware/PROGRESS.md` |

## Known weaknesses (found on development engines, left as they are)

- The futures engine adds a steadier mixture but no torque over plain loops at full throttle.
- Coarse wheels on close-firing engines are refused (fewer than 8 teeth between compressions).
- Coil saturation is not found. Fuel type other than plain petrol is not detected.
- The doctor needs a warm engine and about a minute of idling, and can blame the wrong cylinder.
- The black box does not survive power-off. Real chip timing is unknown.

## Next steps, in order

1. Read the development results, `readme_sync.py`, commit.
2. The sealed run. `failures.py`, `readme_sync.py`, commit, push. Change nothing in the ECU.
3. Boards: review the agent's work, add the hardware section and renders to the README.
4. `bash scripts/check.sh` from a fresh clone. Read the README on github.com in light, dark and phone width.
