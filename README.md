# COLDREAD

**It has never met your engine.**

![The demo: a hidden four-cylinder with shuffled wires, identified and running](docs/img/hero.jpg)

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
| 2 | 1 to 8 cylinders, odd firing, shuffled wires, sensor loss, cold start, transients, doctor mode. | `DONE` |
| 3 | Board pair, desk rig as two processes, turbo engines, sealed final test on 1,000+ hidden engines. | `PLANNED`. Seed unopened, hash in [docs/sealed-seed.sha256](docs/sealed-seed.sha256) |

## Level 1, measured

<!--n:level1:engines:d-->40<!--/n--> simulated development engines. Four cylinders, 250 to 650 cc each, six kinds of trigger wheel, with and without a cam sensor, half started at 20 C and half at 85 C. Command: `cargo run --offline --release -p coldread-bench -- level1`. Files: [level1.json](docs/results/level1.json), [level1.jsonl](docs/results/level1.jsonl).

| | |
|---|---|
| Identified wrongly, and confident | **<!--n:level1:identified_wrong.count:d-->0<!--/n-->** of <!--n:level1:identified_wrong.of:d-->40<!--/n--> (95 % interval up to <!--n:level1:identified_wrong.ci95_hi:pct1-->8.8 %<!--/n-->) |
| Identified correctly: wheel, cylinder count, firing angles, every coil and injector on its cylinder | <!--n:level1:identified_correct.count:d-->40<!--/n--> of <!--n:level1:identified_correct.of:d-->40<!--/n--> |
| Refused | <!--n:level1:refused.count:d-->0<!--/n--> |
| Not finished when the run ended | <!--n:level1:unfinished.count:d-->0<!--/n--> |
| Started | <!--n:level1:started.count:d-->40<!--/n--> of <!--n:level1:started.of:d-->40<!--/n--> |
| Wires identified correctly / wrongly / left unknown | <!--n:level1:wires_correct.count:d-->1,360<!--/n--> / <!--n:level1:wires_wrong.count:d-->0<!--/n--> / <!--n:level1:wires_unknown.count:d-->0<!--/n--> |
| Cranking until it runs, cold, median (10th to 90th percentile) | <!--n:level1:crank_to_running_cold_s.median:1-->8.3<!--/n--> s (<!--n:level1:crank_to_running_cold_s.p10:1-->7.4<!--/n--> to <!--n:level1:crank_to_running_cold_s.p90:1-->9.1<!--/n-->) |
| Cranking until it runs, warm | <!--n:level1:crank_to_running_warm_s.median:1-->6.8<!--/n--> s (<!--n:level1:crank_to_running_warm_s.p10:1-->6.3<!--/n--> to <!--n:level1:crank_to_running_warm_s.p90:1-->7.6<!--/n-->) |
| Key-on until every output is confirmed on its cylinder | <!--n:level1:key_to_confirmed_s.median:1-->20.8<!--/n--> s |
| Key-on until the futures engine has the controls | <!--n:level1:key_to_futures_s.median:1-->25.3<!--/n--> s |
| Top dead centre error, median / 90th percentile | <!--n:level1:tdc_abs_error_deg.median:1-->2.3<!--/n--> / <!--n:level1:tdc_abs_error_deg.p90:1-->6.6<!--/n--> degrees |
| Top dead centre inside the ECU's own three-sigma claim | <!--n:level1:tdc_inside_own_claim.count:d-->38<!--/n--> of <!--n:level1:tdc_inside_own_claim.of:d-->40<!--/n--> |
| Idle speed scatter, median standard deviation | <!--n:level1:idle_rpm_sd.median:1-->11.1<!--/n--> rpm |
| Misfires per 1000 firings | <!--n:level1:misfires_per_1000_burns:1-->1.8<!--/n--> |
| Knocks per 1000 firings (heavy knocks in total) | <!--n:level1:knock_per_1000_burns:2-->1.15<!--/n--> (<!--n:level1:knock_heavy:d-->14<!--/n-->) |
| Sparks before 60 degrees BTDC / into an open intake valve / crank kicked backwards | <!--n:level1:early_fires:d-->0<!--/n--> / <!--n:level1:backfires:d-->0<!--/n--> / <!--n:level1:kickbacks:d-->0<!--/n--> |
| Test pulses that made a spark | <!--n:level1:probe_sparks:d-->0<!--/n--> |
| Missed deadlines in <!--n:level1:decisions:d-->91,139<!--/n--> spark decisions | <!--n:level1:missed_deadlines:d-->0<!--/n--> |
| Times the safety core had to cut an output | <!--n:level1:safety_cuts:d-->0<!--/n--> |

A conventional ECU starts in under a second, because a person typed in what COLDREAD spends seven seconds finding out. That is the trade.

The numbers that are not flattering are in the table on purpose: heavy knocks happened, and coils were over-charged for <!--n:level1:coil_over_ticks:d-->488<!--/n--> ticks of 50 microseconds in total, because the ECU does not find a coil's saturation current.

## Level 2, measured

<!--n:level2:engines:d-->120<!--/n--> simulated engines. One to eight cylinders, even and odd firing, every wire shuffled, extra wires that mean nothing. Command: `coldread-bench level2`. File: [level2.json](docs/results/level2.json).

| | |
|---|---|
| Identified wrongly, and confident | **<!--n:level2:identified_wrong.count:d-->0<!--/n-->** of <!--n:level2:identified_wrong.of:d-->120<!--/n--> (95 % interval up to <!--n:level2:identified_wrong.ci95_hi:pct1-->3.1 %<!--/n-->) |
| Identified correctly, down to every coil and injector | <!--n:level2:identified_correct.count:d-->107<!--/n--> of <!--n:level2:identified_correct.of:d-->120<!--/n--> |
| Refused, in plain words | <!--n:level2:refused.count:d-->10<!--/n--> |
| Never got going | <!--n:level2:unfinished.count:d-->3<!--/n--> |
| Wires right / wrong / left unknown | <!--n:level2:wires_correct.count:d-->4,013<!--/n--> / <!--n:level2:wires_wrong.count:d-->3<!--/n--> / <!--n:level2:wires_unknown.count:d-->64<!--/n--> |
| Cranking until it runs, cold / warm, median | <!--n:level2:crank_to_running_cold_s.median:1-->7.5<!--/n--> s / <!--n:level2:crank_to_running_warm_s.median:1-->6.8<!--/n--> s |
| Kick-backs / sparks into an open intake / test pulses that sparked | <!--n:level2:kickbacks:d-->0<!--/n--> / <!--n:level2:backfires:d-->0<!--/n--> / <!--n:level2:probe_sparks:d-->0<!--/n--> |
| Missed deadlines in <!--n:level2:decisions:d-->210,949<!--/n--> spark decisions | <!--n:level2:missed_deadlines:d-->0<!--/n--> |

Every refusal here has the same reason: a coarse trigger wheel on a close-firing engine leaves too few teeth to place top dead centre. The engines that never got going are small ones that catch and die.

### Pull a sensor while it runs

Each engine is copied at one instant, one plug is pulled in each copy, and it is compared with the copy where nothing was pulled. Torque is relative to that copy. Command: `coldread-bench loss`.

| Pulled | Still running | Torque, part throttle | Torque, more throttle |
|---|---|---|---|
| Manifold pressure | <!--n:loss:cases.pressure.still_running:d-->18<!--/n--> of <!--n:loss:cases.pressure.engines:d-->19<!--/n--> | <!--n:loss:cases.pressure.part_torque_ratio.median:pct-->100 %<!--/n--> | <!--n:loss:cases.pressure.more_torque_ratio.median:pct-->101 %<!--/n--> |
| One throttle track | <!--n:loss:cases.throttle1.still_running:d-->19<!--/n--> of <!--n:loss:cases.throttle1.engines:d-->19<!--/n--> | <!--n:loss:cases.throttle1.part_torque_ratio.median:pct-->100 %<!--/n--> | <!--n:loss:cases.throttle1.more_torque_ratio.median:pct-->100 %<!--/n--> |
| Both throttle tracks | <!--n:loss:cases.throttle_all.still_running:d-->19<!--/n--> of <!--n:loss:cases.throttle_all.engines:d-->19<!--/n--> | <!--n:loss:cases.throttle_all.part_torque_ratio.median:pct-->60 %<!--/n--> | <!--n:loss:cases.throttle_all.more_torque_ratio.median:pct-->36 %<!--/n--> |
| One pedal track | <!--n:loss:cases.pedal1.still_running:d-->19<!--/n--> of <!--n:loss:cases.pedal1.engines:d-->19<!--/n--> | <!--n:loss:cases.pedal1.part_torque_ratio.median:pct-->100 %<!--/n--> | <!--n:loss:cases.pedal1.more_torque_ratio.median:pct-->100 %<!--/n--> |
| Both pedal tracks | <!--n:loss:cases.pedal_all.still_running:d-->19<!--/n--> of <!--n:loss:cases.pedal_all.engines:d-->19<!--/n--> | <!--n:loss:cases.pedal_all.part_torque_ratio.median:pct-->30 %<!--/n--> | <!--n:loss:cases.pedal_all.more_torque_ratio.median:pct-->14 %<!--/n--> |
| Coolant temperature | <!--n:loss:cases.temperature.still_running:d-->19<!--/n--> of <!--n:loss:cases.temperature.engines:d-->19<!--/n--> | <!--n:loss:cases.temperature.part_torque_ratio.median:pct-->100 %<!--/n--> | <!--n:loss:cases.temperature.more_torque_ratio.median:pct-->100 %<!--/n--> |
| Wideband | <!--n:loss:cases.mixture.still_running:d-->19<!--/n--> of <!--n:loss:cases.mixture.engines:d-->19<!--/n--> | <!--n:loss:cases.mixture.part_torque_ratio.median:pct-->100 %<!--/n--> | <!--n:loss:cases.mixture.more_torque_ratio.median:pct-->99 %<!--/n--> |
| All knock sensors | <!--n:loss:cases.knock.still_running:d-->19<!--/n--> of <!--n:loss:cases.knock.engines:d-->19<!--/n--> | <!--n:loss:cases.knock.part_torque_ratio.median:pct-->98 %<!--/n--> | <!--n:loss:cases.knock.more_torque_ratio.median:pct-->98 %<!--/n--> |
| Cam sensor | <!--n:loss:cases.cam.still_running:d-->13<!--/n--> of <!--n:loss:cases.cam.engines:d-->13<!--/n--> | <!--n:loss:cases.cam.part_torque_ratio.median:pct-->100 %<!--/n--> | <!--n:loss:cases.cam.more_torque_ratio.median:pct-->100 %<!--/n--> |
| Crank sensor | <!--n:loss:cases.crank.still_running:d-->0<!--/n--> of <!--n:loss:cases.crank.engines:d-->19<!--/n-->: engine off, on purpose | silent within <!--n:loss:cases.crank.off_ms_worst:1-->6.7<!--/n--> ms | |

Without the pressure sensor it runs on the pressure inside its own simulated engine. Without either throttle track it lets go of the throttle and holds the speed with spark and fuel. Without the crank sensor nothing can stand in, so it stops.

### Doctor mode

One part is worn from nothing to full size in a minute of idling. Real wear takes months. Command: `coldread-bench doctor`.

| Fault | Full size | Noticed | Right part and cylinder | Size when noticed, median |
|---|---|---|---|---|
| Clogged injector | <!--n:doctor:faults.clogged.full_size:s-->40 % less flow<!--/n--> | <!--n:doctor:faults.clogged.noticed.count:d-->10<!--/n--> of <!--n:doctor:faults.clogged.noticed.of:d-->11<!--/n--> | <!--n:doctor:faults.clogged.right.count:d-->8<!--/n--> | <!--n:doctor:faults.clogged.size_when_noticed.median:pct-->38 %<!--/n--> |
| Leaking injector | <!--n:doctor:faults.leaking.full_size:s-->0.8 % of its open flow when shut<!--/n--> | <!--n:doctor:faults.leaking.noticed.count:d-->10<!--/n--> of <!--n:doctor:faults.leaking.noticed.of:d-->11<!--/n--> | <!--n:doctor:faults.leaking.right.count:d-->8<!--/n--> | <!--n:doctor:faults.leaking.size_when_noticed.median:pct-->48 %<!--/n--> |
| Falling compression | <!--n:doctor:faults.compression.full_size:s-->blow-by ten times normal<!--/n--> | <!--n:doctor:faults.compression.noticed.count:d-->9<!--/n--> of <!--n:doctor:faults.compression.noticed.of:d-->11<!--/n--> | <!--n:doctor:faults.compression.right.count:d-->6<!--/n--> | <!--n:doctor:faults.compression.size_when_noticed.median:pct-->100 %<!--/n--> |
| Weak ignition | <!--n:doctor:faults.ignition.full_size:s-->60 % less spark energy<!--/n--> | <!--n:doctor:faults.ignition.noticed.count:d-->11<!--/n--> of <!--n:doctor:faults.ignition.noticed.of:d-->11<!--/n--> | <!--n:doctor:faults.ignition.right.count:d-->11<!--/n--> | <!--n:doctor:faults.ignition.size_when_noticed.median:pct-->23 %<!--/n--> |
| Air leak | <!--n:doctor:faults.air_leak.full_size:s-->leak twice the shut-throttle flow<!--/n--> | <!--n:doctor:faults.air_leak.noticed.count:d-->11<!--/n--> of <!--n:doctor:faults.air_leak.noticed.of:d-->11<!--/n--> | <!--n:doctor:faults.air_leak.right.count:d-->10<!--/n--> | <!--n:doctor:faults.air_leak.size_when_noticed.median:pct-->27 %<!--/n--> |
| Drifting pressure sensor | <!--n:doctor:faults.pressure.full_size:s-->reads 20 % high<!--/n--> | <!--n:doctor:faults.pressure.noticed.count:d-->11<!--/n--> of <!--n:doctor:faults.pressure.noticed.of:d-->11<!--/n--> | <!--n:doctor:faults.pressure.right.count:d-->10<!--/n--> | <!--n:doctor:faults.pressure.size_when_noticed.median:pct-->44 %<!--/n--> |
| Drifting throttle sensor | <!--n:doctor:faults.throttle.full_size:s-->one track 0.3 V high<!--/n--> | <!--n:doctor:faults.throttle.noticed.count:d-->10<!--/n--> of <!--n:doctor:faults.throttle.noticed.of:d-->11<!--/n--> | <!--n:doctor:faults.throttle.right.count:d-->9<!--/n--> | <!--n:doctor:faults.throttle.size_when_noticed.median:pct-->35 %<!--/n--> |

False alarms: <!--n:doctor:false_alarms:d-->1<!--/n--> in <!--n:doctor:healthy_hours:1-->0.4<!--/n--> hours of healthy running.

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
