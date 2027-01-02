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

## The sealed test

COLDREAD met <!--n:sealed:engines:d-->1,200<!--/n--> simulated engines it had never seen, from a generator with habits the development engines do not have: series-wound starters, wheels off centre, cylinders already worn, ethanol in the petrol, sticky throttles, broken looms. The ECU was frozen, the set was opened once, and nothing was changed afterwards.

**It was never wrong with confidence. It also gave up on <!--n:sealed_notes:stopped_sound:d-->234<!--/n--> of <!--n:sealed:sound.engines:d-->1,093<!--/n--> healthy engines (<!--n:sealed_notes:stopped_sound_share:pct-->21 %<!--/n-->).** Both halves of that matter.

| | All | Engines with nothing wrong with them |
|---|---|---|
| **Identified wrongly, and confident** | **<!--n:sealed:identified_wrong.count:d-->0<!--/n-->** of <!--n:sealed:identified_wrong.of:d-->1,200<!--/n--> (95 % interval <!--n:sealed:identified_wrong.ci95_lo:pct1-->0.0 %<!--/n--> to <!--n:sealed:identified_wrong.ci95_hi:pct1-->0.3 %<!--/n-->) | **<!--n:sealed:sound.identified_wrong.count:d-->0<!--/n-->** of <!--n:sealed:sound.identified_wrong.of:d-->1,093<!--/n--> |
| Identified correctly, down to every coil and injector | <!--n:sealed:identified_correct.count:d-->859<!--/n--> (<!--n:sealed:identified_correct.share:pct-->72 %<!--/n-->) | <!--n:sealed:sound.identified_correct.count:d-->859<!--/n--> (<!--n:sealed:sound.identified_correct.share:pct-->79 %<!--/n-->) |
| **Refused to run it** | **<!--n:sealed:refused.count:d-->274<!--/n-->** (<!--n:sealed:refused.share:pct-->23 %<!--/n-->) | **<!--n:sealed:sound.refused.count:d-->172<!--/n-->** (<!--n:sealed:sound.refused.share:pct-->16 %<!--/n-->) |
| **Never finished** | **<!--n:sealed:unfinished.count:d-->67<!--/n-->** (<!--n:sealed:unfinished.share:pct-->6 %<!--/n-->) | **<!--n:sealed:sound.unfinished.count:d-->62<!--/n-->** (<!--n:sealed:sound.unfinished.share:pct-->6 %<!--/n-->) |
| Wires right / wrong / left unknown | <!--n:sealed:wires_correct.count:d-->39,063<!--/n--> / <!--n:sealed:wires_wrong.count:d-->39<!--/n--> / <!--n:sealed:wires_unknown.count:d-->1,698<!--/n--> | <!--n:sealed:sound.wires_correct.count:d-->36,137<!--/n--> / <!--n:sealed:sound.wires_wrong.count:d-->33<!--/n--> / <!--n:sealed:sound.wires_unknown.count:d-->992<!--/n--> |
| Cranking until it runs, cold / warm, median | <!--n:sealed:crank_to_running_cold_s.median:1-->8.4<!--/n--> s / <!--n:sealed:crank_to_running_warm_s.median:1-->6.8<!--/n--> s | <!--n:sealed:sound.crank_to_running_cold_s.median:1-->8.4<!--/n--> s / <!--n:sealed:sound.crank_to_running_warm_s.median:1-->6.8<!--/n--> s |
| Kicked backwards / lit with the intake open | <!--n:sealed:kickbacks:d-->0<!--/n--> / <!--n:sealed:backfires:d-->8<!--/n--> | <!--n:sealed:sound.kickbacks:d-->0<!--/n--> / <!--n:sealed:sound.backfires:d-->8<!--/n--> |
| Knocks per 1000 firings (heavy ones in total) | <!--n:sealed:knock_per_1000_burns:2-->2.27<!--/n--> (<!--n:sealed:knock_heavy:d-->853<!--/n-->) | <!--n:sealed:sound.knock_per_1000_burns:2-->2.27<!--/n--> (<!--n:sealed:sound.knock_heavy:d-->853<!--/n-->) |
| Top dead centre inside its own three-sigma claim | <!--n:sealed:tdc_inside_own_claim.count:d-->862<!--/n--> of <!--n:sealed:tdc_inside_own_claim.of:d-->910<!--/n--> | <!--n:sealed:sound.tdc_inside_own_claim.count:d-->862<!--/n--> of <!--n:sealed:sound.tdc_inside_own_claim.of:d-->910<!--/n--> |
| Missed deadlines, in how many spark decisions | <!--n:sealed:missed_deadlines:d-->0<!--/n--> in <!--n:sealed:decisions:d-->1,895,052<!--/n--> | <!--n:sealed:sound.missed_deadlines:d-->0<!--/n--> in <!--n:sealed:sound.decisions:d-->1,895,052<!--/n--> |
| Coil charged past its limit, in 50 microsecond ticks | <!--n:sealed:coil_over_ticks:d-->8,723<!--/n--> | <!--n:sealed:sound.coil_over_ticks:d-->8,723<!--/n--> |

It did worse here than at home. On the development engines it got <!--n:level3:identified_correct.share:pct-->90 %<!--/n--> right, here <!--n:sealed:identified_correct.share:pct-->72 %<!--/n-->. Two claims did not hold: its own error bar on top dead centre is a little too tight, and it over-charges coils, because it never finds where a coil saturates.

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="docs/img/sealed-dark.svg">
  <img alt="Outcome of the sealed engines by number of cylinders" src="docs/img/sealed-light.svg">
</picture>

### Why it refused

| What it saw | Healthy engines | All |
|---|---|---|
| The crank speed did not rise and fall clearly enough to count compressions. Worst on singles and eights. | <!--n:sealed_notes:refused_sound.NoRhythm:d-->76<!--/n--> | <!--n:sealed_notes:refused_all.NoRhythm:d-->82<!--/n--> |
| Too few teeth between one compression and the next to place top dead centre. Mostly sixes and eights. | <!--n:sealed_notes:refused_sound.WheelTooCoarse:d-->50<!--/n--> | <!--n:sealed_notes:refused_all.WheelTooCoarse:d-->52<!--/n--> |
| It knew top dead centre only roughly. A first spark could have kicked the engine backwards. | <!--n:sealed_notes:refused_sound.TdcUncertain:d-->24<!--/n--> | <!--n:sealed_notes:refused_all.TdcUncertain:d-->24<!--/n--> |
| No input behaved like manifold pressure, so it could not meter fuel. | <!--n:sealed_notes:refused_sound.NoMap:d-->16<!--/n--> | <!--n:sealed_notes:refused_all.NoMap:d-->30<!--/n--> |
| The injectors, coils and compressions it counted did not agree. | <!--n:sealed_notes:refused_sound.CountMismatch:d-->4<!--/n--> | <!--n:sealed_notes:refused_all.CountMismatch:d-->47<!--/n--> |
| Injectors of only a few ohms. Not the ones it was told about. | <!--n:sealed_notes:refused_sound.LowZInjector:d-->0<!--/n--> | <!--n:sealed_notes:refused_all.LowZInjector:d-->21<!--/n--> |
| A wheel with no gap. Nothing marks a position. | <!--n:sealed_notes:refused_sound.WheelNoReference:d-->0<!--/n--> | <!--n:sealed_notes:refused_all.WheelNoReference:d-->14<!--/n--> |
| The tooth pattern did not repeat from turn to turn. | <!--n:sealed_notes:refused_sound.WheelInconsistent:d-->2<!--/n--> | <!--n:sealed_notes:refused_all.WheelInconsistent:d-->3<!--/n--> |
| No injector found at all. | <!--n:sealed_notes:refused_sound.NoInjector:d-->0<!--/n--> | <!--n:sealed_notes:refused_all.NoInjector:d-->1<!--/n--> |

A refusal protects the engine, but on a healthy one it is still a failure.

### The ones that never finished

It neither ran them properly nor said no. Of the <!--n:sealed:sound.unfinished.count:d-->62<!--/n--> healthy ones, <!--n:sealed_notes:ran_then_died:d-->56<!--/n--> ran and later died, and <!--n:sealed_notes:never_ran:d-->6<!--/n--> never ran by themselves. The cause is not known. [What the data shows](docs/failures.md#never-finished).

### The wires it read wrong

<!--n:sealed:wires_wrong.count:d-->39<!--/n--> wires were read wrong, all on engines it then refused (<!--n:sealed_notes:wrong_wires_refused:d-->38<!--/n-->) or never finished (<!--n:sealed_notes:wrong_wires_unfinished:d-->1<!--/n-->). On the engines counted as correct: <!--n:sealed_notes:wrong_wires_correct:d-->0<!--/n-->.

### Looms that were broken on purpose

About one in eleven sealed engines carried a fault that ought to stop it:

| Fault on the loom | Engines | Refused | Correct anyway | Wrong | Not finished |
|---|---|---|---|---|---|
| A coil with its own igniter | <!--n:sealed:traps.SmartCoil.engines:d-->23<!--/n--> | <!--n:sealed:traps.SmartCoil.refused:d-->23<!--/n--> | <!--n:sealed:traps.SmartCoil.correct:d-->0<!--/n--> | <!--n:sealed:traps.SmartCoil.wrong:d-->0<!--/n--> | <!--n:sealed:traps.SmartCoil.unfinished:d-->0<!--/n--> |
| Low-resistance injectors | <!--n:sealed:traps.LowResistanceInjector.engines:d-->21<!--/n--> | <!--n:sealed:traps.LowResistanceInjector.refused:d-->21<!--/n--> | <!--n:sealed:traps.LowResistanceInjector.correct:d-->0<!--/n--> | <!--n:sealed:traps.LowResistanceInjector.wrong:d-->0<!--/n--> | <!--n:sealed:traps.LowResistanceInjector.unfinished:d-->0<!--/n--> |
| No manifold pressure sensor | <!--n:sealed:traps.NoPressureSensor.engines:d-->18<!--/n--> | <!--n:sealed:traps.NoPressureSensor.refused:d-->18<!--/n--> | <!--n:sealed:traps.NoPressureSensor.correct:d-->0<!--/n--> | <!--n:sealed:traps.NoPressureSensor.wrong:d-->0<!--/n--> | <!--n:sealed:traps.NoPressureSensor.unfinished:d-->0<!--/n--> |
| An injector not connected | <!--n:sealed:traps.DeadInjector.engines:d-->21<!--/n--> | <!--n:sealed:traps.DeadInjector.refused:d-->21<!--/n--> | <!--n:sealed:traps.DeadInjector.correct:d-->0<!--/n--> | <!--n:sealed:traps.DeadInjector.wrong:d-->0<!--/n--> | <!--n:sealed:traps.DeadInjector.unfinished:d-->0<!--/n--> |
| An extra tooth on the wheel | <!--n:sealed:traps.ExtraTooth.engines:d-->10<!--/n--> | <!--n:sealed:traps.ExtraTooth.refused:d-->5<!--/n--> | <!--n:sealed:traps.ExtraTooth.correct:d-->0<!--/n--> | <!--n:sealed:traps.ExtraTooth.wrong:d-->0<!--/n--> | <!--n:sealed:traps.ExtraTooth.unfinished:d-->5<!--/n--> |
| A wheel with no gap | <!--n:sealed:traps.NoGap.engines:d-->14<!--/n--> | <!--n:sealed:traps.NoGap.refused:d-->14<!--/n--> | <!--n:sealed:traps.NoGap.correct:d-->0<!--/n--> | <!--n:sealed:traps.NoGap.wrong:d-->0<!--/n--> | <!--n:sealed:traps.NoGap.unfinished:d-->0<!--/n--> |

Every failure: [docs/failures.md](docs/failures.md). Raw: [sealed.jsonl](docs/results/sealed/sealed.jsonl).

### Check that the test was not picked to look good

The list of engines follows from one random seed. It was drawn before the ECU was written. Only [its SHA-256](docs/sealed-seed.sha256) was published, in the first commit, so the seed could not be swapped later. The run wrote the seed itself to [OPENED](docs/results/sealed/OPENED). The two must match:

```
python3 scripts/seed_check.py                        # hashes the seed in OPENED, compares
git log --reverse --oneline -- docs/sealed-seed.sha256   # the hash came first
git diff --stat ecu-frozen HEAD -- crates            # the ECU and the generators since the freeze: no output
```

What this does not prove: that nobody looked at the seed before the run. Git shows the order of the commits, not who read a file in between.

## Against people who did it by hand

Same engine, same speed, same throttle, on a simulated dyno, <!--n:compare:engines_reached:d-->28<!--/n--> development engines. The perfect tune is found by trying every spark timing against the hidden truth. The table ECU is calibrated on that dyno too. COLDREAD met the engine about a minute earlier. Median (10th to 90th percentile). File: [compare.json](docs/results/compare.json).

| | Part throttle | Full throttle |
|---|---|---|
| Torque against the perfect tune | <!--n:compare:points.part.torque_vs_perfect.median:pct-->92 %<!--/n--> (<!--n:compare:points.part.torque_vs_perfect.p10:pct-->87 %<!--/n--> to <!--n:compare:points.part.torque_vs_perfect.p90:pct-->99 %<!--/n-->) | <!--n:compare:points.full.torque_vs_perfect.median:pct-->97 %<!--/n--> (<!--n:compare:points.full.torque_vs_perfect.p10:pct-->93 %<!--/n--> to <!--n:compare:points.full.torque_vs_perfect.p90:pct-->100 %<!--/n-->) |
| Torque against the table ECU | <!--n:compare:points.part.torque_vs_table.median:pct-->94 %<!--/n--> (<!--n:compare:points.part.torque_vs_table.p10:pct-->90 %<!--/n--> to <!--n:compare:points.part.torque_vs_table.p90:pct-->104 %<!--/n-->) | <!--n:compare:points.full.torque_vs_table.median:pct-->100 %<!--/n--> (<!--n:compare:points.full.torque_vs_table.p10:pct-->96 %<!--/n--> to <!--n:compare:points.full.torque_vs_table.p90:pct-->103 %<!--/n-->) |
| Fuel for the same work, against the perfect tune | <!--n:compare:points.part.fuel_vs_perfect.median:pct-->105 %<!--/n--> (<!--n:compare:points.part.fuel_vs_perfect.p10:pct-->102 %<!--/n--> to <!--n:compare:points.part.fuel_vs_perfect.p90:pct-->112 %<!--/n-->) | <!--n:compare:points.full.fuel_vs_perfect.median:pct-->103 %<!--/n--> (<!--n:compare:points.full.fuel_vs_perfect.p10:pct-->100 %<!--/n--> to <!--n:compare:points.full.fuel_vs_perfect.p90:pct-->107 %<!--/n-->) |
| Fuel for the same work, against the table ECU | <!--n:compare:points.part.fuel_vs_table.median:pct-->103 %<!--/n--> (<!--n:compare:points.part.fuel_vs_table.p10:pct-->97 %<!--/n--> to <!--n:compare:points.part.fuel_vs_table.p90:pct-->108 %<!--/n-->) | <!--n:compare:points.full.fuel_vs_table.median:pct-->99 %<!--/n--> (<!--n:compare:points.full.fuel_vs_table.p10:pct-->97 %<!--/n--> to <!--n:compare:points.full.fuel_vs_table.p90:pct-->103 %<!--/n-->) |
| Spark, degrees from perfect | <!--n:compare:points.part.spark_minus_perfect_deg.median:1-->-4.6<!--/n--> (<!--n:compare:points.part.spark_minus_perfect_deg.p10:1-->-10.8<!--/n--> to <!--n:compare:points.part.spark_minus_perfect_deg.p90:1-->-0.7<!--/n-->) | <!--n:compare:points.full.spark_minus_perfect_deg.median:1-->-3.8<!--/n--> (<!--n:compare:points.full.spark_minus_perfect_deg.p10:1-->-9.0<!--/n--> to <!--n:compare:points.full.spark_minus_perfect_deg.p90:1-->-1.1<!--/n-->) |

At full throttle it is level with the table ECU. At part throttle it gives torque away, because it finds best spark timing by feel. And feeling for the limit means touching it: <!--n:compare:points.full.knocks:d-->16<!--/n--> knocks at full throttle across those engines, where the table ECU had <!--n:compare:points.full.table_knocks:d-->0<!--/n-->.

## Pull a sensor while it runs

Each engine is copied at one instant, one plug is pulled in each copy, and it is compared with the copy where nothing was pulled. Torque is relative to that copy. Command: `coldread-bench loss`.

| Pulled | Still running | Torque, part throttle | Torque, more throttle |
|---|---|---|---|
| Manifold pressure | <!--n:loss:cases.pressure.still_running:d-->35<!--/n--> of <!--n:loss:cases.pressure.engines:d-->35<!--/n--> | <!--n:loss:cases.pressure.part_torque_ratio.median:pct-->100 %<!--/n--> | <!--n:loss:cases.pressure.more_torque_ratio.median:pct-->100 %<!--/n--> |
| One throttle track | <!--n:loss:cases.throttle1.still_running:d-->35<!--/n--> of <!--n:loss:cases.throttle1.engines:d-->35<!--/n--> | <!--n:loss:cases.throttle1.part_torque_ratio.median:pct-->100 %<!--/n--> | <!--n:loss:cases.throttle1.more_torque_ratio.median:pct-->100 %<!--/n--> |
| Both throttle tracks | <!--n:loss:cases.throttle_all.still_running:d-->35<!--/n--> of <!--n:loss:cases.throttle_all.engines:d-->35<!--/n--> | <!--n:loss:cases.throttle_all.part_torque_ratio.median:pct-->78 %<!--/n--> | <!--n:loss:cases.throttle_all.more_torque_ratio.median:pct-->43 %<!--/n--> |
| One pedal track | <!--n:loss:cases.pedal1.still_running:d-->35<!--/n--> of <!--n:loss:cases.pedal1.engines:d-->35<!--/n--> | <!--n:loss:cases.pedal1.part_torque_ratio.median:pct-->100 %<!--/n--> | <!--n:loss:cases.pedal1.more_torque_ratio.median:pct-->100 %<!--/n--> |
| Both pedal tracks | <!--n:loss:cases.pedal_all.still_running:d-->35<!--/n--> of <!--n:loss:cases.pedal_all.engines:d-->35<!--/n--> | <!--n:loss:cases.pedal_all.part_torque_ratio.median:pct-->29 %<!--/n--> | <!--n:loss:cases.pedal_all.more_torque_ratio.median:pct-->14 %<!--/n--> |
| Coolant temperature | <!--n:loss:cases.temperature.still_running:d-->35<!--/n--> of <!--n:loss:cases.temperature.engines:d-->35<!--/n--> | <!--n:loss:cases.temperature.part_torque_ratio.median:pct-->100 %<!--/n--> | <!--n:loss:cases.temperature.more_torque_ratio.median:pct-->100 %<!--/n--> |
| Wideband | <!--n:loss:cases.mixture.still_running:d-->33<!--/n--> of <!--n:loss:cases.mixture.engines:d-->35<!--/n--> | <!--n:loss:cases.mixture.part_torque_ratio.median:pct-->100 %<!--/n--> | <!--n:loss:cases.mixture.more_torque_ratio.median:pct-->99 %<!--/n--> |
| All knock sensors | <!--n:loss:cases.knock.still_running:d-->35<!--/n--> of <!--n:loss:cases.knock.engines:d-->35<!--/n--> | <!--n:loss:cases.knock.part_torque_ratio.median:pct-->99 %<!--/n--> | <!--n:loss:cases.knock.more_torque_ratio.median:pct-->98 %<!--/n--> |
| Cam sensor | <!--n:loss:cases.cam.still_running:d-->26<!--/n--> of <!--n:loss:cases.cam.engines:d-->26<!--/n--> | <!--n:loss:cases.cam.part_torque_ratio.median:pct-->100 %<!--/n--> | <!--n:loss:cases.cam.more_torque_ratio.median:pct-->100 %<!--/n--> |
| Crank sensor | <!--n:loss:cases.crank.still_running:d-->0<!--/n--> of <!--n:loss:cases.crank.engines:d-->35<!--/n-->: engine off, on purpose | silent within <!--n:loss:cases.crank.off_ms_worst:1-->7.8<!--/n--> ms | |

Without the pressure sensor it runs on the pressure inside its own simulated engine. Without either throttle track it lets go of the throttle and holds the speed with spark and fuel. Without the crank sensor nothing can stand in, so it stops.

## Doctor mode

One part is worn from nothing to full size in a minute of idling. Real wear takes months. Command: `coldread-bench doctor`.

| Fault | Full size | Noticed | Right part and cylinder | Size when noticed, median |
|---|---|---|---|---|
| Clogged injector | <!--n:doctor:faults.clogged.full_size:s-->40 % less flow<!--/n--> | <!--n:doctor:faults.clogged.noticed.count:d-->19<!--/n--> of <!--n:doctor:faults.clogged.noticed.of:d-->22<!--/n--> | <!--n:doctor:faults.clogged.right.count:d-->12<!--/n--> | <!--n:doctor:faults.clogged.size_when_noticed.median:pct-->35 %<!--/n--> |
| Leaking injector | <!--n:doctor:faults.leaking.full_size:s-->0.8 % of its open flow when shut<!--/n--> | <!--n:doctor:faults.leaking.noticed.count:d-->19<!--/n--> of <!--n:doctor:faults.leaking.noticed.of:d-->22<!--/n--> | <!--n:doctor:faults.leaking.right.count:d-->15<!--/n--> | <!--n:doctor:faults.leaking.size_when_noticed.median:pct-->46 %<!--/n--> |
| Falling compression | <!--n:doctor:faults.compression.full_size:s-->blow-by ten times normal<!--/n--> | <!--n:doctor:faults.compression.noticed.count:d-->21<!--/n--> of <!--n:doctor:faults.compression.noticed.of:d-->22<!--/n--> | <!--n:doctor:faults.compression.right.count:d-->13<!--/n--> | <!--n:doctor:faults.compression.size_when_noticed.median:pct-->100 %<!--/n--> |
| Weak ignition | <!--n:doctor:faults.ignition.full_size:s-->60 % less spark energy<!--/n--> | <!--n:doctor:faults.ignition.noticed.count:d-->20<!--/n--> of <!--n:doctor:faults.ignition.noticed.of:d-->22<!--/n--> | <!--n:doctor:faults.ignition.right.count:d-->20<!--/n--> | <!--n:doctor:faults.ignition.size_when_noticed.median:pct-->23 %<!--/n--> |
| Air leak | <!--n:doctor:faults.air_leak.full_size:s-->leak twice the shut-throttle flow<!--/n--> | <!--n:doctor:faults.air_leak.noticed.count:d-->19<!--/n--> of <!--n:doctor:faults.air_leak.noticed.of:d-->22<!--/n--> | <!--n:doctor:faults.air_leak.right.count:d-->19<!--/n--> | <!--n:doctor:faults.air_leak.size_when_noticed.median:pct-->27 %<!--/n--> |
| Drifting pressure sensor | <!--n:doctor:faults.pressure.full_size:s-->reads 20 % high<!--/n--> | <!--n:doctor:faults.pressure.noticed.count:d-->21<!--/n--> of <!--n:doctor:faults.pressure.noticed.of:d-->22<!--/n--> | <!--n:doctor:faults.pressure.right.count:d-->20<!--/n--> | <!--n:doctor:faults.pressure.size_when_noticed.median:pct-->42 %<!--/n--> |
| Drifting throttle sensor | <!--n:doctor:faults.throttle.full_size:s-->one track 0.3 V high<!--/n--> | <!--n:doctor:faults.throttle.noticed.count:d-->20<!--/n--> of <!--n:doctor:faults.throttle.noticed.of:d-->22<!--/n--> | <!--n:doctor:faults.throttle.right.count:d-->20<!--/n--> | <!--n:doctor:faults.throttle.size_when_noticed.median:pct-->35 %<!--/n--> |

False alarms: <!--n:doctor:false_alarms:d-->0<!--/n--> in <!--n:doctor:healthy_hours:1-->0.9<!--/n--> hours of healthy running. It could only watch <!--n:doctor:engines_watched:d-->22<!--/n--> of <!--n:doctor:engines:d-->32<!--/n--> engines: the others were refused, or never idled steadily enough to have a past to compare with. It is good at spark, air leaks and sensors, and weak at telling which cylinder has the bad injector.

## What each ability is worth

The same <!--n:ablate:variants.all.engines:d-->24<!--/n--> development engines, one ability switched off at a time. File: [ablate.json](docs/results/ablate.json).

| Switched off | Identified and running | Extra turns of the key | TDC error, 90th pct | Mixture scatter, part throttle | Knocks per 1000 | Survived losing pressure |
|---|---|---|---|---|---|---|
| nothing | <!--n:ablate:variants.all.correct:d-->21<!--/n--> | <!--n:ablate:variants.all.extra_key_turns:d-->1<!--/n--> | <!--n:ablate:variants.all.tdc_abs_p90:1-->4.9<!--/n-->° | <!--n:ablate:variants.all.part_lambda_sd:3-->0.072<!--/n--> | <!--n:ablate:variants.all.knocks_per_1000:2-->0.97<!--/n--> | <!--n:ablate:variants.all.survived_pressure_loss:d-->21<!--/n--> of <!--n:ablate:variants.all.pressure_pulled:d-->21<!--/n--> |
| the futures engine | <!--n:ablate:variants.futures.correct:d-->20<!--/n--> | <!--n:ablate:variants.futures.extra_key_turns:d-->2<!--/n--> | <!--n:ablate:variants.futures.tdc_abs_p90:1-->5.0<!--/n-->° | <!--n:ablate:variants.futures.part_lambda_sd:3-->0.090<!--/n--> | <!--n:ablate:variants.futures.knocks_per_1000:2-->0.48<!--/n--> | <!--n:ablate:variants.futures.survived_pressure_loss:d-->20<!--/n--> of <!--n:ablate:variants.futures.pressure_pulled:d-->20<!--/n--> |
| reading the starter from battery sag | <!--n:ablate:variants.battery_sag.correct:d-->18<!--/n--> | <!--n:ablate:variants.battery_sag.extra_key_turns:d-->2<!--/n--> | <!--n:ablate:variants.battery_sag.tdc_abs_p90:1-->7.7<!--/n-->° | <!--n:ablate:variants.battery_sag.part_lambda_sd:3-->0.079<!--/n--> | <!--n:ablate:variants.battery_sag.knocks_per_1000:2-->1.35<!--/n--> | <!--n:ablate:variants.battery_sag.survived_pressure_loss:d-->18<!--/n--> of <!--n:ablate:variants.battery_sag.pressure_pulled:d-->18<!--/n--> |
| accounting for fuel on the port wall | <!--n:ablate:variants.wall_film.correct:d-->21<!--/n--> | <!--n:ablate:variants.wall_film.extra_key_turns:d-->1<!--/n--> | <!--n:ablate:variants.wall_film.tdc_abs_p90:1-->4.9<!--/n-->° | <!--n:ablate:variants.wall_film.part_lambda_sd:3-->0.084<!--/n--> | <!--n:ablate:variants.wall_film.knocks_per_1000:2-->0.88<!--/n--> | <!--n:ablate:variants.wall_film.survived_pressure_loss:d-->21<!--/n--> of <!--n:ablate:variants.wall_film.pressure_pulled:d-->21<!--/n--> |
| the search for best spark | <!--n:ablate:variants.spark_search.correct:d-->21<!--/n--> | <!--n:ablate:variants.spark_search.extra_key_turns:d-->1<!--/n--> | <!--n:ablate:variants.spark_search.tdc_abs_p90:1-->4.9<!--/n-->° | <!--n:ablate:variants.spark_search.part_lambda_sd:3-->0.073<!--/n--> | <!--n:ablate:variants.spark_search.knocks_per_1000:2-->2.85<!--/n--> | <!--n:ablate:variants.spark_search.survived_pressure_loss:d-->21<!--/n--> of <!--n:ablate:variants.spark_search.pressure_pulled:d-->21<!--/n--> |
| the belief about knock | <!--n:ablate:variants.knock_belief.correct:d-->21<!--/n--> | <!--n:ablate:variants.knock_belief.extra_key_turns:d-->1<!--/n--> | <!--n:ablate:variants.knock_belief.tdc_abs_p90:1-->5.0<!--/n-->° | <!--n:ablate:variants.knock_belief.part_lambda_sd:3-->0.072<!--/n--> | <!--n:ablate:variants.knock_belief.knocks_per_1000:2-->1.79<!--/n--> | <!--n:ablate:variants.knock_belief.survived_pressure_loss:d-->21<!--/n--> of <!--n:ablate:variants.knock_belief.pressure_pulled:d-->21<!--/n--> |
| the stand-in for pressure | <!--n:ablate:variants.stand_in.correct:d-->21<!--/n--> | <!--n:ablate:variants.stand_in.extra_key_turns:d-->1<!--/n--> | <!--n:ablate:variants.stand_in.tdc_abs_p90:1-->4.9<!--/n-->° | <!--n:ablate:variants.stand_in.part_lambda_sd:3-->0.072<!--/n--> | <!--n:ablate:variants.stand_in.knocks_per_1000:2-->0.97<!--/n--> | <!--n:ablate:variants.stand_in.survived_pressure_loss:d-->0<!--/n--> of <!--n:ablate:variants.stand_in.pressure_pulled:d-->21<!--/n--> |

Read it honestly: the internal engine earns its place when a sensor dies. The planner on top of it buys a steadier mixture, not a stronger engine. Plain loops knock less, because they are more timid. The search for best spark gives up a little torque and buys far fewer knocks.

## The development engines

Three populations it was built against. Commands: `coldread-bench level1`, `level2`, `level3`. Raw files in [docs/results](docs/results).

| | Level 1 | Level 2 | Level 3 |
|---|---|---|---|
| What | fours, wired correctly | 1 to 8 cylinders, odd firing, shuffled | the same, four in ten turbocharged |
| **Wrong, and confident** | **<!--n:level1:identified_wrong.count:d-->0<!--/n-->** of <!--n:level1:identified_wrong.of:d-->40<!--/n--> | **<!--n:level2:identified_wrong.count:d-->0<!--/n-->** of <!--n:level2:identified_wrong.of:d-->120<!--/n--> | **<!--n:level3:identified_wrong.count:d-->0<!--/n-->** of <!--n:level3:identified_wrong.of:d-->120<!--/n--> |
| Correct | <!--n:level1:identified_correct.count:d-->40<!--/n--> | <!--n:level2:identified_correct.count:d-->108<!--/n--> | <!--n:level3:identified_correct.count:d-->108<!--/n--> |
| Refused | <!--n:level1:refused.count:d-->0<!--/n--> | <!--n:level2:refused.count:d-->10<!--/n--> | <!--n:level3:refused.count:d-->10<!--/n--> |
| Never finished | <!--n:level1:unfinished.count:d-->0<!--/n--> | <!--n:level2:unfinished.count:d-->2<!--/n--> | <!--n:level3:unfinished.count:d-->2<!--/n--> |
| Cranking until it runs, cold / warm | <!--n:level1:crank_to_running_cold_s.median:1-->8.6<!--/n--> s / <!--n:level1:crank_to_running_warm_s.median:1-->6.8<!--/n--> s | <!--n:level2:crank_to_running_cold_s.median:1-->7.8<!--/n--> s / <!--n:level2:crank_to_running_warm_s.median:1-->6.8<!--/n--> s | <!--n:level3:crank_to_running_cold_s.median:1-->7.6<!--/n--> s / <!--n:level3:crank_to_running_warm_s.median:1-->6.6<!--/n--> s |
| Key-on until every output is confirmed | <!--n:level1:key_to_confirmed_s.median:1-->21.2<!--/n--> s | <!--n:level2:key_to_confirmed_s.median:1-->19.4<!--/n--> s | <!--n:level3:key_to_confirmed_s.median:1-->19.3<!--/n--> s |
| Top dead centre error, median / 90th percentile | <!--n:level1:tdc_abs_error_deg.median:1-->2.3<!--/n-->° / <!--n:level1:tdc_abs_error_deg.p90:1-->6.6<!--/n-->° | <!--n:level2:tdc_abs_error_deg.median:1-->2.8<!--/n-->° / <!--n:level2:tdc_abs_error_deg.p90:1-->6.0<!--/n-->° | <!--n:level3:tdc_abs_error_deg.median:1-->2.9<!--/n-->° / <!--n:level3:tdc_abs_error_deg.p90:1-->6.1<!--/n-->° |
| Idle speed error / scatter, rpm | <!--n:level1:idle_abs_error_rpm.median:d-->8<!--/n--> / <!--n:level1:idle_rpm_sd.median:d-->10<!--/n--> | <!--n:level2:idle_abs_error_rpm.median:d-->12<!--/n--> / <!--n:level2:idle_rpm_sd.median:d-->16<!--/n--> | <!--n:level3:idle_abs_error_rpm.median:d-->13<!--/n--> / <!--n:level3:idle_rpm_sd.median:d-->16<!--/n--> |
| Misfires / knocks per 1000 firings | <!--n:level1:misfires_per_1000_burns:1-->1.6<!--/n--> / <!--n:level1:knock_per_1000_burns:1-->1.5<!--/n--> | <!--n:level2:misfires_per_1000_burns:1-->1.0<!--/n--> / <!--n:level2:knock_per_1000_burns:1-->1.3<!--/n--> | <!--n:level3:misfires_per_1000_burns:1-->1.0<!--/n--> / <!--n:level3:knock_per_1000_burns:1-->1.3<!--/n--> |
| Heavy knocks, total | <!--n:level1:knock_heavy:d-->14<!--/n--> | <!--n:level2:knock_heavy:d-->15<!--/n--> | <!--n:level3:knock_heavy:d-->8<!--/n--> |
| Kick-backs / test pulses that sparked | <!--n:level1:kickbacks:d-->0<!--/n--> / <!--n:level1:probe_sparks:d-->0<!--/n--> | <!--n:level2:kickbacks:d-->0<!--/n--> / <!--n:level2:probe_sparks:d-->0<!--/n--> | <!--n:level3:kickbacks:d-->0<!--/n--> / <!--n:level3:probe_sparks:d-->0<!--/n--> |
| Missed deadlines / fans cut short by the budget | <!--n:level1:missed_deadlines:d-->0<!--/n--> / <!--n:level1:truncated_share:pct-->0 %<!--/n--> | <!--n:level2:missed_deadlines:d-->0<!--/n--> / <!--n:level2:truncated_share:pct-->36 %<!--/n--> | <!--n:level3:missed_deadlines:d-->0<!--/n--> / <!--n:level3:truncated_share:pct-->36 %<!--/n--> |

A conventional ECU starts in under a second, because a person typed in what COLDREAD spends seven seconds finding out. That is the trade.

Not flattering, and in the files: heavy knocks happened. Coils were over-charged for <!--n:level2:coil_over_ticks:d-->326<!--/n--> ticks of 50 microseconds across Level 2, because it does not find a coil's saturation current. Most refusals have one reason, a coarse trigger wheel on a close-firing engine.

## How it wakes up

![Half way through: the crank and pistons are known, the coils and injectors are still fog](docs/img/fog.jpg)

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

## The desk rig

`cargo run --offline --release -p coldread-desk --bin desk` runs COLDREAD's firmware and DOUBLE's as two processes joined by a socket that carries pin frames and nothing else, with wire delay and noise. Then it runs the same engine in one process and compares a hash of every frame. They match to the last bit: the wires are all the two halves share.

## The boards

> **Designed and checked. Never built.** The pictures are path-traced from the routed files, not photographs.

![COLDREAD, the engine computer, rendered from its routed layout](docs/img/coldread-hero.jpg)

Eighteen identical outputs, because anything may be plugged into any of them. Two processors with a wall between them. Every gate needs both: a command from the clever one **and** a permission from the safety core. The gate supply runs through a red link and a transistor that only the safety core controls.

| | DOUBLE | COLDREAD |
|---|---|---|
| What it is | plays the engine, on a desk | the engine computer |
| Size, layers | <!--n:hardware:double.width_mm:d-->166<!--/n--> x <!--n:hardware:double.height_mm:d-->124<!--/n--> mm, <!--n:hardware:double.layers:d-->4<!--/n--> | <!--n:hardware:coldread.width_mm:d-->214<!--/n--> x <!--n:hardware:coldread.height_mm:d-->168<!--/n--> mm, <!--n:hardware:coldread.layers:d-->8<!--/n--> |
| Parts, nets | <!--n:hardware:double.parts:d-->262<!--/n-->, <!--n:hardware:double.nets:d-->253<!--/n--> | <!--n:hardware:coldread.parts:d-->626<!--/n-->, <!--n:hardware:coldread.nets:d-->484<!--/n--> |
| Connections routed | <!--n:hardware:double.routed:d-->774<!--/n--> of <!--n:hardware:double.connections:d-->774<!--/n--> | <!--n:hardware:coldread.routed:d-->1,775<!--/n--> of <!--n:hardware:coldread.connections:d-->1,775<!--/n--> |
| Errors in the repo's own copper checker | <!--n:hardware:double.copper_errors:d-->0<!--/n--> | <!--n:hardware:coldread.copper_errors:d-->0<!--/n--> |
| KiCad <!--n:hardware:coldread.kicad.kicad:s-->9.0.8<!--/n-->: schematic errors / board errors / unconnected | <!--n:hardware:double.kicad.erc_errors:d-->0<!--/n--> / <!--n:hardware:double.kicad.drc_errors:d-->0<!--/n--> / <!--n:hardware:double.kicad.drc_unconnected:d-->0<!--/n--> | <!--n:hardware:coldread.kicad.erc_errors:d-->0<!--/n--> / <!--n:hardware:coldread.kicad.drc_errors:d-->0<!--/n--> / <!--n:hardware:coldread.kicad.drc_unconnected:d-->0<!--/n--> |
| KiCad warnings left | <!--n:hardware:double.kicad.drc_warnings:d-->1<!--/n--> | <!--n:hardware:coldread.kicad.drc_warnings:d-->1<!--/n--> |
| Netlist guarantees that hold | <!--n:hardware:double.claims_held:d-->6<!--/n--> of <!--n:hardware:double.claims:d-->6<!--/n--> | <!--n:hardware:coldread.claims_held:d-->12<!--/n--> of <!--n:hardware:coldread.claims:d-->12<!--/n--> |
| Power paths wide enough | <!--n:hardware:double.power_paths_ok:d-->3<!--/n--> of <!--n:hardware:double.power_paths:d-->3<!--/n--> | <!--n:hardware:coldread.power_paths_ok:d-->48<!--/n--> of <!--n:hardware:coldread.power_paths:d-->48<!--/n--> |
| Built | no | no |

| | |
|---|---|
| ![Eighteen ignition IGBTs, one under each pair of terminals](docs/img/coldread-close.jpg) | ![Parts, track layers and planes pulled apart](docs/img/coldread-exploded.jpg) |
| ![The front](docs/img/coldread-front.jpg) | ![The back](docs/img/coldread-back.jpg) |

DOUBLE plays the engine on a desk. It can be twelve sensors of any kind, on any wire, or a broken one.

![DOUBLE, the rig that plays the engine, rendered from its routed layout](docs/img/double-hero.jpg)

The checks are tested too: a script sabotages each board, one way at a time, and every break must be noticed. That is how a throttle feed drawn as thin as a signal was caught after every rule check had passed it. The parts were checked against their makers' documents, which ruled several out: one transistor, one diode and every surge suppressor would have failed or not fitted. The circuits, the differences from the simulator, and what is missing: [docs/hardware.md](docs/hardware.md).

## Limits

- Simulated engines only. Nothing has run a real one.
- The boards exist as files. None has been built. By calculation, COLDREAD needs a fan when a V8 is held at full power, and a coil without its plug would burn its switch ([hardware/HEAT.md](hardware/HEAT.md)).
- The firmware is not finished, and nothing has run on a real chip. The ARM build gives the same answers as the PC on an emulated chip: <!--n:arm:steps:d-->8,100,000<!--/n--> steps, <!--n:arm:different:d-->0<!--/n--> different. Real chip timing is pending ([docs/firmware.md](docs/firmware.md)).
- A bench research design. Not for road use. Not emissions certified.
- Physical outputs are disabled by default and need a bench-enable link.
- Electronic throttle only. Low-resistance injectors and coils with their own igniter are refused.
- Next real steps: confirm the parts, build DOUBLE, then an engine on a professional test stand.

## Map

| Where | What |
|---|---|
| `crates/wire` | The pins. The only thing both sides share. |
| `crates/ecu` | COLDREAD. `no_std`, no heap, told four numbers. |
| `crates/safety` | The safety core. |
| `crates/hidden-engine` | The opponent. |
| `crates/engines-dev`, `crates/engines-sealed` | Two generators that share no code. |
| `crates/rig` | Simulated wires with delay and noise, the judge, the walls. |
| `crates/bench` | Every number on this page. |
| `crates/link` | CAN that can only ask. Signed updates. |
| `firmware/board` | Between the chips of the board and the pins the ECU believes in. |
| `firmware/chips` | Programs for the real chips. So far: the ECU on an emulated one. |
| `firmware/desk` | Both firmwares as separate processes. |
| `crates/app`, `app/` | The demo. |
| `hardware/` | Both boards: [KiCad files](hardware/coldread), [report](hardware/REPORT.md), [parts](hardware/PARTS.md), [pinout](hardware/PINOUT.md), and the tools that make them. |
| `docs/` | [Hardware](docs/hardware.md), [decisions](docs/decisions.md), [identifiability](docs/identifiability.md), [budget](docs/budget.md), [security and black box](docs/security.md), [failures](docs/failures.md), [prior art](docs/prior-art.md), [progress](docs/PROGRESS.md). |

## Credits

Prior art is read and credited in [docs/prior-art.md](docs/prior-art.md). Every idea there is older than this project. The contribution here is the combination in one open project, in simulation so far.

Footprints and symbol pinouts in `hardware/` come from the [KiCad libraries](https://www.kicad.org/libraries/license/), CC-BY-SA 4.0 with their design exception.

MIT. Built by lumidren.
