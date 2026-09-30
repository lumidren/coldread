# What can be learned, and what cannot

Before any algorithm: for every property of an engine, can COLDREAD learn it from pins alone, from which signals, how well, and what stays ambiguous? Where two different engines fit the evidence, the rule is to act in a way that is safe for both.

All numbers on this page are from simulated development engines (`engines-dev`), produced by `coldread-bench identify` and `coldread-bench level1`, and filled in by `scripts/readme_sync.py`. They are not measurements of real engines.

How this page was made, honestly: the analysis below was written before the algorithms, the experiments were run as the simulator became able to run them, and two of them changed the design. Those two are told in full, because the first answer was wrong both times.

## The short version

| Property | Learnable? | From what | How well (simulated) | What stays ambiguous, and what is done about it |
|---|---|---|---|---|
| What hangs on each output (injector, coil, relay, solenoid, nothing) | Yes | DC resistance at 20 mA, then time for the current to reach 100 mA | <!--n:level1:wires_correct.share:pct1-->100.0 %<!--/n--> of all wires right, <!--n:level1:wires_wrong.count:d-->0<!--/n--> wrong, Level 1 | A coil with its own igniter has no path to battery and looks like an open wire. A low-resistance injector is not the supplied part. Both are refused. |
| Trigger wheel: slot count and missing teeth | Yes | Tooth periods; three turns must agree | Right on every development engine that was read | A gap that sits beside top dead centre looks one tooth longer than it is. Tie broken by "slot counts divide by 4 or 6". A wheel with no gap is refused. |
| Cylinder count | Yes | Compressions per 720 degrees in the cranking speed | Right on <!--n:identify:all.count_right:d-->216<!--/n--> of <!--n:identify:all.read:d-->216<!--/n--> engines read | A cylinder with no compression at all would not be counted. Then injectors, coils and compressions disagree, which is refused. |
| Firing top dead centre of each cylinder | Yes, roughly | A physical fit to the cranking speed and the battery sag | RMS error <!--n:identify:all.rms_deg:1-->3.9<!--/n--> degrees, 90 % under <!--n:identify:all.abs_p90_deg:1-->6.0<!--/n-->, worst <!--n:identify:all.abs_max_deg:1-->9.2<!--/n--> | See "Top dead centre" below. First sparks are held after TDC by three sigma. |
| Which turn is compression (the 360-degree problem) | Not from the crank, on a symmetric engine | See "The 360-degree problem" below | | No fuel is given until it is settled. |
| Which cylinder each coil and injector belongs to | Yes | Coils: spark duration in air. Injectors: first fire, then cutting each one and watching which firing answers | Level 1: <!--n:level1:identified_correct.count:d-->40<!--/n--> of <!--n:level1:identified_correct.of:d-->40<!--/n--> engines fully right, <!--n:level1:identified_wrong.count:d-->0<!--/n--> wrong | An engine that cannot idle on one cylinder fewer cannot be confirmed this way. |
| Manifold pressure input | Yes | The powered input that falls when the engine begins to breathe | | Its scale in kPa is **not** identifiable, and is not needed: see below. |
| Throttle position tracks | Yes | Move the throttle motor, see which inputs follow | | A cable throttle cannot be moved. Refused. |
| Pedal tracks | Only once pressed | Potentiometer-like inputs that follow neither throttle nor battery | | Full travel is unknown until the pedal is floored once. 3.5 V of travel is assumed until then, so demand is under-read, never over-read. |
| A wire that only carries battery voltage | Yes | Its mean and its ripple keep the battery's proportions while the starter works | | |
| Coolant or intake air, which thermistor is which | Not at a cold soak | Both read the same | | The hotter one is taken as the engine. Both orderings are safe. |
| Thermistor calibration | No | There is no reference temperature | | The common 2.2 kOhm family is assumed. Error of several degrees. Nothing safety-critical hangs on it: the safety core's overheat rule works on raw voltage. |
| Injector flow, fuel, rev ceiling | Told | | | These are the four things COLDREAD may be told. |
| Injector dead time | Not separately | It adds to the air model's offset; only their sum reaches the mixture | | A typical value is assumed and the air model absorbs the rest. |
| Coil dwell | Yes | Time for the primary current to reach 6 A, every firing | | The coil's saturation current is **not** found. A coil that saturates below 6 A is over-driven: <!--n:level1:coil_over_ticks:d-->488<!--/n--> ticks counted across Level 1. |
| Air per cylinder, as a function of sensor volts and speed | Yes | Mixture sensor times fuel injected, at steady points | Model's wide-open air over a cylinder of outside air: median <!--n:level1:air_wot_ratio.median:2-->0.86<!--/n--> | Only visited conditions are known. Elsewhere the model says how unsure it is. |
| Displacement | No | Only displacement times breathing efficiency divided by sensor scale appears anywhere | | Not needed. |
| Compression ratio | No, in practice | Width of the compression dip | Median error <!--n:identify:all.cr_abs_error_median:1-->8.7<!--/n-->, 90 % under <!--n:identify:all.cr_abs_error_p90:1-->10.5<!--/n--> | Not used for control. Shown as "about". |
| Inertia, and torque in N m | No | The crank shows only torque divided by inertia | | Everything is kept as work per unit inertia. See "Torque" below. |
| Friction, and what a cylinder's fuel is worth | Yes, in those units | Cut one injector and compare that firing with and without fuel | | Valid only with nothing but the engine on the crank. |
| Best-torque spark timing | Weakly | Dither the spark, regress work on advance | <!--n:level1:mbt_windows_used:d-->274<!--/n--> windows usable, <!--n:level1:mbt_windows_dropped:d-->332<!--/n--> dropped as noise, Level 1 | Held within 12 degrees of a reference. See "Best torque" below. |
| Knock limit | Only by approaching it | Knock sensor, firing by firing | <!--n:level1:knock_per_1000_burns:2-->1.15<!--/n--> knocks per 1000 firings, Level 1 | The belief starts by assuming the engine knocks easily and relaxes with every quiet firing. |
| Wall-film fuel behaviour | Not yet | | | Priors are used. A known weakness in transients. |

## Top dead centre: the first answer was wrong

The plan was simple. With no fuel and no spark, each compression slows the crank and each expansion gives the energy back, so kinetic energy dips and the bottom of the dip is top dead centre.

The experiment said otherwise. The bottom of the dip was **7 to 21 degrees early**, by an amount that depended on the cylinder count. The reason is the starter: it pushes hardest when the crank is slowest, so the crank stops losing speed before the piston reaches the top.

So the estimator became a fit of a small physical model to the averaged speed profile:

- a starter whose torque follows its current, read from battery sag at the ECU's own supply pin (the idea behind cranking-current compression testers such as US 6,055,852);
- one adiabatic compression bump per cylinder, symmetric about its TDC;
- a share of that work that does not come back (heat, blow-by).

Two physical constraints turned out to matter more than the model's form: a starter cannot pull backwards, and gas cannot return more work than it took. Without them the fit explained single-cylinder engines with the wrong terms and was 20 degrees out. With them it is within a few degrees.

Measured on <!--n:identify:all.engines:d-->240<!--/n--> development engines of every layout, wires shuffled, cold and warm:

| Cylinders | Engines | Read | Refused | Mean error, deg | RMS error, deg | 90 % under, deg | Worst, deg | Sigma claimed, deg | Inside 3 sigma |
|---|---|---|---|---|---|---|---|---|---|
| 1 | <!--n:identify:by_cylinders.1.engines:d-->14<!--/n--> | <!--n:identify:by_cylinders.1.read:d-->14<!--/n--> | <!--n:identify:by_cylinders.1.refused:d-->0<!--/n--> | <!--n:identify:by_cylinders.1.signed_mean_deg:1-->-1.1<!--/n--> | <!--n:identify:by_cylinders.1.rms_deg:1-->1.6<!--/n--> | <!--n:identify:by_cylinders.1.abs_p90_deg:1-->2.4<!--/n--> | <!--n:identify:by_cylinders.1.abs_max_deg:1-->2.9<!--/n--> | <!--n:identify:by_cylinders.1.claimed_sigma_deg:1-->2.7<!--/n--> | <!--n:identify:by_cylinders.1.inside_three_sigma:d-->14<!--/n--> |
| 2 | <!--n:identify:by_cylinders.2.engines:d-->85<!--/n--> | <!--n:identify:by_cylinders.2.read:d-->85<!--/n--> | <!--n:identify:by_cylinders.2.refused:d-->0<!--/n--> | <!--n:identify:by_cylinders.2.signed_mean_deg:1-->-1.2<!--/n--> | <!--n:identify:by_cylinders.2.rms_deg:1-->3.9<!--/n--> | <!--n:identify:by_cylinders.2.abs_p90_deg:1-->5.3<!--/n--> | <!--n:identify:by_cylinders.2.abs_max_deg:1-->8.0<!--/n--> | <!--n:identify:by_cylinders.2.claimed_sigma_deg:1-->2.7<!--/n--> | <!--n:identify:by_cylinders.2.inside_three_sigma:d-->84<!--/n--> |
| 3 | <!--n:identify:by_cylinders.3.engines:d-->13<!--/n--> | <!--n:identify:by_cylinders.3.read:d-->13<!--/n--> | <!--n:identify:by_cylinders.3.refused:d-->0<!--/n--> | <!--n:identify:by_cylinders.3.signed_mean_deg:1-->-1.8<!--/n--> | <!--n:identify:by_cylinders.3.rms_deg:1-->2.7<!--/n--> | <!--n:identify:by_cylinders.3.abs_p90_deg:1-->3.1<!--/n--> | <!--n:identify:by_cylinders.3.abs_max_deg:1-->4.2<!--/n--> | <!--n:identify:by_cylinders.3.claimed_sigma_deg:1-->2.3<!--/n--> | <!--n:identify:by_cylinders.3.inside_three_sigma:d-->13<!--/n--> |
| 4 | <!--n:identify:by_cylinders.4.engines:d-->46<!--/n--> | <!--n:identify:by_cylinders.4.read:d-->39<!--/n--> | <!--n:identify:by_cylinders.4.refused:d-->7<!--/n--> | <!--n:identify:by_cylinders.4.signed_mean_deg:1-->1.9<!--/n--> | <!--n:identify:by_cylinders.4.rms_deg:1-->3.4<!--/n--> | <!--n:identify:by_cylinders.4.abs_p90_deg:1-->5.0<!--/n--> | <!--n:identify:by_cylinders.4.abs_max_deg:1-->9.2<!--/n--> | <!--n:identify:by_cylinders.4.claimed_sigma_deg:1-->3.2<!--/n--> | <!--n:identify:by_cylinders.4.inside_three_sigma:d-->36<!--/n--> |
| 5 | <!--n:identify:by_cylinders.5.engines:d-->21<!--/n--> | <!--n:identify:by_cylinders.5.read:d-->21<!--/n--> | <!--n:identify:by_cylinders.5.refused:d-->0<!--/n--> | <!--n:identify:by_cylinders.5.signed_mean_deg:1-->1.6<!--/n--> | <!--n:identify:by_cylinders.5.rms_deg:1-->2.9<!--/n--> | <!--n:identify:by_cylinders.5.abs_p90_deg:1-->4.2<!--/n--> | <!--n:identify:by_cylinders.5.abs_max_deg:1-->6.2<!--/n--> | <!--n:identify:by_cylinders.5.claimed_sigma_deg:1-->2.5<!--/n--> | <!--n:identify:by_cylinders.5.inside_three_sigma:d-->21<!--/n--> |
| 6 | <!--n:identify:by_cylinders.6.engines:d-->42<!--/n--> | <!--n:identify:by_cylinders.6.read:d-->32<!--/n--> | <!--n:identify:by_cylinders.6.refused:d-->10<!--/n--> | <!--n:identify:by_cylinders.6.signed_mean_deg:1-->3.5<!--/n--> | <!--n:identify:by_cylinders.6.rms_deg:1-->5.2<!--/n--> | <!--n:identify:by_cylinders.6.abs_p90_deg:1-->7.8<!--/n--> | <!--n:identify:by_cylinders.6.abs_max_deg:1-->9.0<!--/n--> | <!--n:identify:by_cylinders.6.claimed_sigma_deg:1-->4.0<!--/n--> | <!--n:identify:by_cylinders.6.inside_three_sigma:d-->32<!--/n--> |
| 8 | <!--n:identify:by_cylinders.8.engines:d-->19<!--/n--> | <!--n:identify:by_cylinders.8.read:d-->12<!--/n--> | <!--n:identify:by_cylinders.8.refused:d-->7<!--/n--> | <!--n:identify:by_cylinders.8.signed_mean_deg:1-->5.2<!--/n--> | <!--n:identify:by_cylinders.8.rms_deg:1-->5.4<!--/n--> | <!--n:identify:by_cylinders.8.abs_p90_deg:1-->7.5<!--/n--> | <!--n:identify:by_cylinders.8.abs_max_deg:1-->8.2<!--/n--> | <!--n:identify:by_cylinders.8.claimed_sigma_deg:1-->4.8<!--/n--> | <!--n:identify:by_cylinders.8.inside_three_sigma:d-->12<!--/n--> |
| all | <!--n:identify:all.engines:d-->240<!--/n--> | <!--n:identify:all.read:d-->216<!--/n--> | <!--n:identify:all.refused:d-->24<!--/n--> | <!--n:identify:all.signed_mean_deg:1-->0.7<!--/n--> | <!--n:identify:all.rms_deg:1-->3.9<!--/n--> | <!--n:identify:all.abs_p90_deg:1-->6.0<!--/n--> | <!--n:identify:all.abs_max_deg:1-->9.2<!--/n--> | <!--n:identify:all.claimed_sigma_deg:1-->3.1<!--/n--> | <!--n:identify:all.inside_three_sigma:d-->212<!--/n--> |

What this shows, and what it does not:

- The leftover error changes sign with the cylinder count: early for twins, late for eights. No single correction is honest, so none is applied.
- The fit's own statistical error is about one degree, which understates the truth. So a floor of 2.0 degrees is added, plus up to 2.5 more when compressions overlap. Those constants were set from these same engines, which is why "inside 3 sigma" here is not an independent test. The sealed engines are.
- Engines are refused when there are fewer than 8 teeth between one compression and the next. A coarse wheel on a close-firing engine cannot place TDC, and saying so is better than guessing.
- Median cranking time until this step is done: <!--n:identify:all.crank_seconds_median:1-->2.9<!--/n--> s. A conventional ECU does not need this step at all, because a person typed the answer in.

What the error is allowed to cost: the first sparks are placed after TDC by three sigma plus two degrees, so that a spark before TDC, the one that can kick an engine backwards, is outside the stated uncertainty. After that, timing is found by its effect on torque, not from this number.

## The 360-degree problem

Crank speed cannot tell the compression stroke from the exhaust stroke. More exactly: if the firing pattern repeats every 360 degrees (a four, a six, an eight, a 360-degree twin), **nothing** measured on the crank can tell the two turns apart, by symmetry. Four ways out were built and compared.

| Method | What it gives | Where it fails |
|---|---|---|
| Compression rhythm itself | The 720-degree frame, on engines whose pattern does not repeat every 360 degrees (singles, triples, fives, odd-firing twins and sixes) | Symmetric engines |
| Cam signal | A stable 720-degree frame | It does not say which cylinder is which. An ordinary ECU is told the cam angle; COLDREAD is not. |
| Manifold pressure pulses | The frame, when cylinders breathe one at a time | With a shared plenum on a symmetric engine the pulses are symmetric too |
| Spark-gap pressure sensing | For each coil, which dead centre is its compression | Needs a spark that arcs in air, and a flyback comparator on every output |
| Test firing with fuel | Confirms a cylinder | Not safe as a search: see below |

The second wrong first answer was here. "Safe test firing" sounds safe: fuel one cylinder, fire one coil at a candidate dead centre, see if it catches. It is safe if the choice is only between compression TDC and exhaust TDC, which is what wasted-spark engines do every turn. But with the coils shuffled, the candidates for a coil include its cylinder's bottom dead centres. One of those is the end of the intake stroke, with the valve still open and mixture in the cylinder. A spark there lights the intake.

So the order was changed. Before any fuel, every coil is fired in air at every dead centre and the time its spark lasts is measured from the low side. Denser gas raises the breakdown voltage and the burn voltage, so the spark that dies soonest is the one fired into compression. With no fuel present, no slot is dangerous. Only when every coil has its stroke does one injector get fuel.

The physics is prior art (US 5,410,253, SAE 1999-01-1115; see [prior-art.md](prior-art.md)). Which method could settle the question, counted on the Level 2 development engines that got that far:

| | Engines | Crank rhythm | Cam gives a frame | Manifold pulses differ | Spark-gap sensing | Test firing agreed |
|---|---|---|---|---|---|---|
| Pattern repeats every 360 degrees | <!--n:level2:m360.symmetric.engines:d-->pending<!--/n--> | <!--n:level2:m360.symmetric.crank_rhythm:d-->pending<!--/n--> | <!--n:level2:m360.symmetric.cam:d-->pending<!--/n--> | <!--n:level2:m360.symmetric.map_pulses:d-->pending<!--/n--> | <!--n:level2:m360.symmetric.spark_gap:d-->pending<!--/n--> | <!--n:level2:m360.symmetric.test_fire:d-->pending<!--/n--> |
| Pattern does not | <!--n:level2:m360.asymmetric.engines:d-->pending<!--/n--> | <!--n:level2:m360.asymmetric.crank_rhythm:d-->pending<!--/n--> | <!--n:level2:m360.asymmetric.cam:d-->pending<!--/n--> | <!--n:level2:m360.asymmetric.map_pulses:d-->pending<!--/n--> | <!--n:level2:m360.asymmetric.spark_gap:d-->pending<!--/n--> | <!--n:level2:m360.asymmetric.test_fire:d-->pending<!--/n--> |

## Manifold pressure in kPa is not identifiable, and that is fine

Only one pressure is ever known: ambient, at key-on, and its value is not known either. The sensor's slope is free. But fuel needs air mass, not pressure, and air mass is found from the mixture sensor and the injected fuel. So the model goes straight from sensor volts and speed to milligrams of air, and the sensor's scale never enters. The page never shows kPa as something the ECU believes.

## Torque: only a ratio

Crank speed shows angular acceleration, which is torque divided by inertia. Neither is knowable alone without a load cell. Everything inside the ECU is therefore kept as work per unit inertia.

The consequence is real: put the engine in gear and the inertia on the crank changes several-fold, so the same torque moves the crank less. The model's worth-of-fuel and friction are weighed once, by the fuel-cut tests, with the engine alone, and are not relearned while running. Whatever they cannot explain is carried as an outside load.

## Best torque: weak evidence, used cautiously

The only handle is the slope of work against spark advance, found by dithering the spark one cycle early, one cycle late. At speed the crank's kinetic energy is large and one firing changes it little, so the timer's jitter is larger than the signal. Each window's estimate carries its own error bar; windows that say nothing are dropped. The belief is then held within 12 degrees of a fixed reference, because a belief that wanders costs torque one way and risks knock the other. This is the weakest part of the model, and the README's torque numbers show what it costs.
