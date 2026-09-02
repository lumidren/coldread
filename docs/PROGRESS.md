# Progress

Exact state, so another session can resume. Updated at every milestone.

Repo: `C:\Users\mgoma\Desktop\Security Assignments\coldread` (the brief said `stranger`; renamed, see `docs/decisions.md` D1).

## Rules that bind every session

- Commit only as lumidren, small real commits, no co-author trailer.
- No installs. `cargo --offline -j 2`, Node, git, `py -3.12`. No gh, KiCad, ARM toolchain, WASM, Docker.
- One heavy job at a time: run cargo builds, benches, routing and rendering through `bash scripts/heavy.sh <cmd>`.
- Under 2 GB RAM. Long jobs must be resumable.
- Every README number comes from a file in `docs/results` and is filled in by `scripts/readme_sync.py`.
- Never run the sealed engines during development. One run, at the end. See D7.

## Status

| Part | State |
|---|---|
| Scaffold, README plan, decisions, sealed seed hash | done |
| Prior art | in progress |
| Identifiability study | not started |
| Hidden engine (the opponent) | not started |
| ECU: wake-up, futures engine | not started |
| Safety core | not started |
| App | not started |
| Level 1 | not started |
| Level 2 | not started |
| Level 3 | not started |
| Boards | not started |
| Sealed run | not started, seed unopened |

## Next step

Write `crates/wire`, then `crates/hidden-engine`, then crank it with no ECU and look at the speed trace.
