# COLDREAD

**It has never met your engine.**

An engine computer with no maps, no setup and no wiring diagram.

> **Status: under construction.** This README was written first. Parts marked `PLANNED` do not exist yet. Parts marked `DONE` have a test or a result file behind them. Nothing here has run on a real engine. All data is simulated and labelled.

## The idea

A normal ECU needs a human three times. To wire every pin correctly. To describe the engine. To fill in the fuel and spark tables.

COLDREAD needs none of that. Connect it to a petrol engine it knows nothing about and it:

1. **Feels** its wires and works out what is on each one.
2. **Meets** the engine while the starter turns it.
3. **Builds** a live simulation of that exact engine inside itself.
4. **Runs** it by simulating many possible futures before every spark, and choosing the best safe one.
5. **Survives** lost sensors by using its simulated engine in their place.
6. **Diagnoses** wear by noticing how the engine drifts from its own past.

There is no fuel table, no spark table and no engine preset anywhere in the ECU. A test enforces that.

## What it may be told

Four things. The fuel type. A safe rev ceiling. The flow rate of the injectors it ships with. Its own pin limits.

Battery, ground, crank sensor, wideband, knock and the throttle motor use keyed plugs. Everything else can be plugged in anywhere inside its group: 16 outputs, 12 analogue inputs, 4 digital inputs.

## Plan

| Level | What | State |
|---|---|---|
| 1 | Four cylinders, port injection, naturally aspirated, correct wiring. Identify, start, run. App end to end. | `PLANNED` |
| 2 | 1 to 8 cylinders, odd firing, shuffled wires, sensor loss, cold start, transients, doctor mode. | `PLANNED` |
| 3 | Board pair, desk rig as two processes, turbo engines, sealed final test on 1,000+ hidden engines. | `PLANNED` |

| Part | State |
|---|---|
| Identifiability study: what can be learned at all, and from what | `PLANNED` |
| The hidden engines: a separate simulator with different equations | `PLANNED` |
| Wake-up order: electrical, turn, 360-degree problem, first fire, confirm, idle | `PLANNED` |
| The futures engine, with a fixed cycle budget from the processor datasheet | `PLANNED` |
| Safety core the clever part cannot override | `PLANNED` |
| Doctor mode | `PLANNED` |
| Black box, untrusted CAN, signed updates | `PLANNED` |
| The app: a 3D engine that starts as fog | `PLANNED` |
| COLDREAD board and DOUBLE board | `PLANNED` |
| Sealed results | `PLANNED`, seed unopened, hash in [docs/sealed-seed.sha256](docs/sealed-seed.sha256) |

## Limits

- Simulated engines only, until hardware exists.
- A bench research design. Not for road use. Not emissions certified.
- Physical outputs are disabled by default and need a bench-enable link.
- Next real steps: the DOUBLE desk rig, then an engine on a professional test stand.

## Credits

Prior art is read and credited in [docs/prior-art.md](docs/prior-art.md) (`PLANNED`). The contribution here is the combination in one open project.

MIT. Built by lumidren.
