# COLDREAD

**It has never met your engine.**

An engine computer with no maps, no setup and no wiring diagram.

> **Simulated engines only.** Nothing here has run a real engine. Every number below comes from a simulator in this repo and is labelled. This is a bench research design: not for road use, not emissions certified.

## The idea

A normal ECU needs a human three times. To wire every pin correctly. To describe the engine. To fill in the fuel and spark tables.

COLDREAD needs none of that. Connect it to a petrol engine it knows nothing about and it:

1. **Feels** its wires and works out what is on each one.
2. **Meets** the engine while the starter turns it.
3. **Builds** a live simulation of that exact engine inside itself.
4. **Runs** it by simulating many possible futures before every spark, and choosing the best safe one.
5. **Survives** lost sensors by using its simulated engine in their place.
6. **Diagnoses** wear by noticing how the engine drifts from its own past.

There is no fuel table, no spark table and no engine preset anywhere in the ECU. [A test enforces that.](crates/rig/tests/walls.rs)

## Try it

```
cargo run --offline --release -p coldread-app
```

Open `http://127.0.0.1:4747`. Invent an engine. Shuffle its wires. Press HIDE. From then on the ECU gets pins and nothing else. Press CRANK.

```
bash scripts/check.sh          # everything
bash scripts/check.sh --fast   # tests, the walls, and that every number here matches its file
```

## What it may be told

Four things. The fuel type. A safe rev ceiling. The flow rate of the injectors it ships with. Its own pin limits.

Battery, ground, crank sensor, wideband, knock and the throttle motor use keyed plugs. Everything else can be plugged in anywhere inside its group: 18 outputs, 12 analogue inputs, 4 digital inputs.

## Where it stands

| Level | What | State |
|---|---|---|
| 1 | Four cylinders, port injection, naturally aspirated, correct wiring. Identify, start, run. App end to end. | `DONE` |
| 2 | 1 to 8 cylinders, odd firing, shuffled wires, sensor loss, cold start, transients, doctor mode. | `IN PROGRESS` |
| 3 | Board pair, desk rig as two processes, turbo engines, sealed final test on 1,000+ hidden engines. | `PLANNED`. Seed unopened, hash in [docs/sealed-seed.sha256](docs/sealed-seed.sha256) |

## Level 1, measured

<!--n:level1:engines:d-->40<!--/n--> simulated development engines. Four cylinders, 250 to 650 cc each, six kinds of trigger wheel, with and without a cam sensor, half started at 20 C and half at 85 C. Command: `cargo run --offline --release -p coldread-bench -- level1`. Files: [level1.json](docs/results/level1.json), [level1.jsonl](docs/results/level1.jsonl).

| | |
|---|---|
| Identified wrongly, and confident | **<!--n:level1:identified_wrong.count:d-->0<!--/n-->** of <!--n:level1:identified_wrong.of:d-->40<!--/n--> (95 % interval up to <!--n:level1:identified_wrong.ci95_hi:pct1-->8.8 %<!--/n-->) |
| Identified correctly: wheel, cylinder count, firing angles, every coil and injector on its cylinder | <!--n:level1:identified_correct.count:d-->37<!--/n--> of <!--n:level1:identified_correct.of:d-->40<!--/n--> |
| Refused | <!--n:level1:refused.count:d-->0<!--/n--> |
| Not finished when the run ended | <!--n:level1:unfinished.count:d-->3<!--/n--> |
| Started | <!--n:level1:started.count:d-->40<!--/n--> of <!--n:level1:started.of:d-->40<!--/n--> |
| Wires identified correctly / wrongly / left unknown | <!--n:level1:wires_correct.count:d-->1,353<!--/n--> / <!--n:level1:wires_wrong.count:d-->0<!--/n--> / <!--n:level1:wires_unknown.count:d-->7<!--/n--> |
| Cranking until it runs, cold, median (10th to 90th percentile) | <!--n:level1:crank_to_running_cold_s.median:1-->8.2<!--/n--> s (<!--n:level1:crank_to_running_cold_s.p10:1-->7.7<!--/n--> to <!--n:level1:crank_to_running_cold_s.p90:1-->9.1<!--/n-->) |
| Cranking until it runs, warm | <!--n:level1:crank_to_running_warm_s.median:1-->6.8<!--/n--> s (<!--n:level1:crank_to_running_warm_s.p10:1-->6.2<!--/n--> to <!--n:level1:crank_to_running_warm_s.p90:1-->7.6<!--/n-->) |
| Key-on until every output is confirmed on its cylinder | <!--n:level1:key_to_confirmed_s.median:1-->20.6<!--/n--> s |
| Key-on until the futures engine has the controls | <!--n:level1:key_to_futures_s.median:1-->25.2<!--/n--> s |
| Top dead centre error, median / 90th percentile | <!--n:level1:tdc_abs_error_deg.median:1-->2.2<!--/n--> / <!--n:level1:tdc_abs_error_deg.p90:1-->5.6<!--/n--> degrees |
| Top dead centre inside the ECU's own three-sigma claim | <!--n:level1:tdc_inside_own_claim.count:d-->37<!--/n--> of <!--n:level1:tdc_inside_own_claim.of:d-->39<!--/n--> |
| Idle speed scatter, median standard deviation | <!--n:level1:idle_rpm_sd.median:1-->9.3<!--/n--> rpm |
| Misfires per 1000 firings | <!--n:level1:misfires_per_1000_burns:1-->3.0<!--/n--> |
| Knocks per 1000 firings (heavy knocks in total) | <!--n:level1:knock_per_1000_burns:2-->1.14<!--/n--> (<!--n:level1:knock_heavy:d-->13<!--/n-->) |
| Sparks before 60 degrees BTDC / into an open intake valve / crank pushed backwards | <!--n:level1:early_fires:d-->0<!--/n--> / <!--n:level1:backfires:d-->0<!--/n--> / <!--n:level1:reversals:d-->0<!--/n--> |
| Test pulses that made a spark | <!--n:level1:probe_sparks:d-->0<!--/n--> |
| Missed deadlines in <!--n:level1:decisions:d-->88,224<!--/n--> spark decisions | <!--n:level1:missed_deadlines:d-->0<!--/n--> |
| Times the safety core had to cut an output | <!--n:level1:safety_cuts:d-->5<!--/n--> |

A conventional ECU starts in under a second, because a person typed in what COLDREAD spends seven seconds finding out. That is the trade.

The numbers that are not flattering are in the table on purpose: heavy knocks happened, three engines stalled before the run ended, and coils were over-charged for <!--n:level1:coil_over_ticks:d-->509<!--/n--> ticks in total because the ECU does not yet find a coil's saturation current.

## How it wakes up

Never skipping a step, and able to refuse at each one, in plain words:

1. **Electrical.** Engine still. Each analogue pin is read with its pull-up off, then on: the source resistance sorts it. Each output gets a 20 mA test current, then one pulse that the hardware cuts at 100 mA. Resistance and inductance tell a coil from an injector. 100 mA cannot make any coil arc. The throttle motor is swept to find its position sensors.
2. **Turn, no fuel, no spark.** Learn the trigger wheel from tooth periods. Then cylinder count and top dead centre from the compression rhythm.
3. **The 360-degree problem.** Every coil is fired in air at every dead centre. The spark that dies soonest was fired into compression.
4. **First fuel and spark.** One injector. A pulse that grows each turn. Sparks held after TDC by more than the stated uncertainty, so a backwards kick is outside it.
5. **Confirm.** Each injector is cut for a few cycles, each coil held late for a few. The firing that answers is its cylinder.
6. **Idle, then outward.**

Two of those steps were wrong in their first version, and the experiments that showed it are written up in [docs/identifiability.md](docs/identifiability.md): the bottom of the cranking speed dip is 7 to 21 degrees before top dead centre, not at it; and "safe test firing" is not safe once coils are shuffled.

## The futures engine

Before each spark: take the model's estimate of the engine, lay out a fan of actions (throttle move, spark move, mixture), run each one forward two cycles, throw out any that break a limit, take the cheapest of the rest.

Time is counted, not measured. One model step costs <!--n:budget:step_cycles:d-->1,004<!--/n--> estimated Cortex-M7 cycles. The budget is one eighth of the shortest firing interval at <!--n:budget:clock_mhz:d-->600<!--/n--> MHz: <!--n:budget:c4.budget_cycles:d-->346,153<!--/n--> cycles for a four-cylinder, <!--n:budget:c8.budget_cycles:d-->173,076<!--/n--> for an eight. A fast laptop cannot hide a missed deadline, because the count is the same on any host. Derivation and sources: [docs/budget.md](docs/budget.md). Real chip timing is pending.

The model it runs on is not a table. Each relation is a short formula with a handful of coefficients, learned on the engine it is bolted to, each with a covariance, so the model knows where it is guessing.

## The safety core

A separate crate that depends on nothing but the pin definitions. On the board it is a separate microcontroller with its own supply and its own cut-off transistors. Every frame the clever part sends to the pins goes through it, and it can only take away. Nine rules: bench link, watchdog, not armed until it has counted the wheel itself, lost crank means engine off, rev limit, coil on-time, injector on-time, overheat, heavy knock. [Tested exhaustively where the state is small enough.](crates/safety/src/lib.rs)

## The opponent

The hidden engines are a different simulator with different equations: crank-angle resolved gas exchange, a two-zone burn for the end gas, Woschni heat loss, knock by autoignition integral, wall-film fuel, cycle-to-cycle variation, a flexible crank, a real starter on a real battery, real loads on the pins. The ECU's model is event-based and closed-form. The ECU crate cannot see the engine crate. Development engines and sealed engines come from different generators.

## Limits

- Simulated engines only, until hardware exists.
- A bench research design. Not for road use. Not emissions certified.
- Physical outputs are disabled by default and need a bench-enable link.
- Electronic throttle only. Low-resistance injectors and coils with their own igniter are refused.
- Next real steps: the DOUBLE desk rig, then an engine on a professional test stand.

## Map

| Where | What |
|---|---|
| `crates/wire` | The pins. The only thing both sides share. |
| `crates/ecu` | COLDREAD. `no_std`, no heap, told four numbers. |
| `crates/safety` | The safety core. |
| `crates/hidden-engine` | The opponent. |
| `crates/engines-dev` | Development engines. |
| `crates/rig` | Simulated wires with delay and noise, the judge, the walls. |
| `crates/bench` | Every number on this page. |
| `crates/app`, `app/` | The demo. |
| `docs/` | [Decisions](docs/decisions.md), [identifiability](docs/identifiability.md), [budget](docs/budget.md), [prior art](docs/prior-art.md), [progress](docs/PROGRESS.md). |

## Credits

Prior art is read and credited in [docs/prior-art.md](docs/prior-art.md). Every idea there is older than this project. The contribution here is the combination in one open project, in simulation so far.

MIT. Built by lumidren.
