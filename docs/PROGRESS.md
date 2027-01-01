# Progress

Exact state, so another session can resume. Updated at every milestone.

Repo: `lumidren/coldread` on GitHub, branch `main`. Older notes may say STRANGER, the first name of the project (`docs/decisions.md` D1).

## Rules that bind every session

- Small commits, one change each, straight to `main`. `scripts/check.sh --fast` before every push.
- Everything needed to run or check the repo is Rust, Node 24, Python 3.12 (`py -3.12` on Windows, `python3` elsewhere) and git. Run `cargo fetch` once; after that the checks are offline.
- One heavy job at a time: run cargo builds, benches, routing and rendering through `bash scripts/heavy.sh <cmd>`.
- Under 2 GB RAM. Long jobs must be resumable (the bench is: it skips engines already in its `.jsonl.part` file).
- Every number on a page is a token `<!--n:FILE:PATH:FORMAT-->`, filled from `docs/results/FILE.json` by `py -3.12 scripts/readme_sync.py`. Never type a number by hand.
- The sealed run is over. Never run it again, never delete `docs/results/sealed/OPENED`, never change `crates/ecu`, `crates/safety` or the two generators. A bug found there is written down as a known weakness.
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
| Sealed results to pages | `py -3.12 scripts/figure.py`, `scripts/failures.py`, `scripts/readme_sync.py` |
| Was the opened seed the promised one | `py -3.12 scripts/seed_check.py` |
| Every hardware check but KiCad's | `py -3.12 hardware/tools/check_all.py` (`--deep` breaks both boards on purpose) |
| Fill numbers into pages | `py -3.12 scripts/readme_sync.py` |

Traps: `cargo build --example x` builds only that example, not the bench. Commands that change files and then measure must be chained with `set -e`. Do not rebuild `coldread-app` while it runs.

## Status

| Part | State |
|---|---|
| ECU, safety core, link (CAN, updates), hidden engine, both generators | done. ECU frozen at tag `ecu-frozen`; do not change it after the sealed run |
| Demo | done |
| Level 1, Level 2 | done and published |
| Level 3: turbo, desk rig, comparison, ablation | done, final development results published |
| Sealed run | DONE, once. 1,200 engines: 859 correct, 0 wrong, 274 refused, 67 never finished. Published in the README and `docs/failures.md` |
| Boards: DOUBLE and COLDREAD | designed, routed, checked with the repo's checker and with KiCad, rendered. Never built. See `hardware/PROGRESS.md` |

## Known weaknesses (found on development engines, left as they are)

- The futures engine adds a steadier mixture but no torque over plain loops at full throttle.
- Coarse wheels on close-firing engines are refused (fewer than 8 teeth between compressions).
- Coil saturation is not found. Fuel type other than plain petrol is not detected.
- The doctor needs a warm engine and about a minute of idling, and can blame the wrong cylinder.
- The black box does not survive power-off. Real chip timing is unknown.
- Sealed run: 62 healthy engines never finished and the cause is not known. The safety core had cut an output in all of them.
- Sealed run: the top dead centre error bar is a little too tight, and coils were over-charged.

## Next steps, in order

1. Hardware: read the makers' documents for the few parts still marked library (`hardware/PARTS.md`), and choose makers for the generic ones. Nothing may be ordered before that.
2. Firmware: an ARM build of `crates/ecu` for the Teensy and `crates/safety` for the Pico. Needs a toolchain that is not on the development machine. Pin tables: `hardware/PINOUT.md`. It must stop a coil whose flyback stays at the clamp voltage or whose current passes 7 A (`hardware/HEAT.md`).
3. Build DOUBLE, then COLDREAD, and run the desk rig on real wires.

Pending, and not claimed anywhere: a real board, a real engine, real chip timing.
