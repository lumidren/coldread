# Decisions

Choices made without asking, with the reason. Newest at the bottom. Nobody was awake to ask, so each one is written down.

## D1. The name is COLDREAD

The brief called the project STRANGER. A few minutes into the run the owner wrote "change the name" and gave no replacement. Picked COLDREAD: a cold read is working out a stranger from their tells, which is what the ECU does to an engine, and it echoes cold start. The tagline stays: "It has never met your engine." The second board keeps the name DOUBLE. Folder and GitHub repo are `coldread`, not `stranger`.

## D2. What is keyed and what may be shuffled

Keyed (fixed, cannot be plugged wrong): battery and ground, the crank sensor, the wideband oxygen sensor (it has its own six-way plug and its own interface chip), the knock sensor pair (shielded two-way plugs) and the throttle motor (H-bridge pair).

Shuffled freely inside a group:

- OUT: 18 identical protected low-side outputs. Any injector, coil, relay or solenoid on any of them.
- AN: 12 analogue inputs, each with a pull-up the ECU can switch. MAP, throttle tracks, pedal tracks, coolant, intake air, oil pressure, or nothing.
- DIN: 4 digital inputs. Cam sensor, switches, or nothing.

Reason: the brief names power, ground and crank as keyed and says outputs, switches and analogue sensors may be shuffled. The wideband and knock plugs are physically different connectors on any real loom, so keying them costs nothing and removes a hazard.

## D3. All 18 outputs are the same circuit

The brief wants injectors told from coils by their current rise. That only makes sense if a coil can land on any output, so every output is the same clamp-protected driver with current sense and a flyback-time comparator. Eight are labelled INJ, eight IGN and two AUX on the board for people who do want to wire it the usual way.

## D4. Electronic throttle only

COLDREAD moves the throttle itself. That is how it finds the throttle sensor pins, and throttle is one of the three things the futures engine plans. A cable throttle engine is out of scope and is refused at wake-up with that reason.

## D5. A fourth answer to the 360-degree problem: spark-gap pressure sensing

With shuffled coils, "safe test firing" is not safe on its own. A coil fired at the wrong one of its cylinder's dead-centre slots can land at the end of the intake stroke with the valve open. So before any fuel, each coil is fired in air at each slot and the flyback time is measured. Breakdown voltage rises with gas density, so the slot with the shortest spark is that coil's compression stroke. No fuel is present, so no slot is dangerous. Cam signal, intake pressure pulses and test firing are still implemented and compared. This needs the flyback comparator from D3.

The physics is not ours. US 5,410,253 (Delco, 1995, expired) finds the compression cylinder of a wasted-spark pair from spark behaviour, and SAE 1999-01-1115 reports breakdown voltage following cylinder pressure. What is done here is the no-fuel, low-side, flyback-time variant, used to map shuffled coils. Whether that variant is new is unknown; see `docs/prior-art.md` 8.1.

## D6. Processors and the operation budget

- Futures engine: Teensy 4.1 plug-in module (NXP i.MX RT1062, Cortex-M7, 600 MHz, double-precision FPU).
- Safety core: Raspberry Pi Pico 2 (RP2350), castellated, on its own regulator, with its own fuel and spark cut-off transistors.

The budget is counted in estimated Cortex-M7 cycles, not laptop time. Every model function has a fixed worst-case cycle cost. The fixed budget is the shortest firing interval COLDREAD supports (8 cylinders at the 8000 rpm design ceiling, 1.875 ms) times the clock, divided by a safety factor of 8. Derivation with datasheet sources: `docs/budget.md`. Real chip timing is pending until it runs on a Teensy.

## D7. The sealed engines

A 32-byte seed was drawn from the operating system before any ECU code existed. Only its SHA-256 is in the repo (`docs/sealed-seed.sha256`, first commit). The seed file is git-ignored. The sealed generator is a different crate from the development generator. `coldread-bench sealed` refuses to run without the seed, checks the hash, and refuses to run a second time once `docs/results/sealed/OPENED` exists. After the one run, the seed is published next to the results so anyone can check the hash and repeat it.

## D8. No heap, no std in the ECU and the safety core

`coldread-ecu` and `coldread-safety` are `no_std`, fixed-size, and use `libm` for maths, so the same source is ready for the real chips. They cannot be compiled for ARM on this machine (no ARM toolchain), so that build is pending.

## D9. Who cranks

The human does, with the key. COLDREAD does not own the starter. It watches the crank sensor and meets the engine while the starter turns it.

## D10. Idle speed is chosen, not told

There is no setup, so COLDREAD picks its own idle target from the cylinder count it found, then lowers it while the speed stays smooth.

## D11. Dependencies

Std-only HTTP server and JSON, as in the sibling repos. `libm` for `no_std` maths. `ed25519-dalek` and `sha2` (already in the cargo cache) for signed updates. Nothing is installed or downloaded.

## D12. Patents to review before any hardware is sold or shipped

US 11,268,471 and US 11,415,070 (Caterpillar, both granted 2022) cover telling injector types apart from the current waveform and rise time. COLDREAD's wire probing measures resistance and inductance to tell a coil from an injector, which is nearby. This is a research design and nothing is being sold, but a lawyer must read both before that changes. Recorded here so it is not forgotten.

## D13. The starter in the hidden engines is a permanent-magnet DC motor on a battery with internal resistance

The first version used an invented torque curve with a lagged battery voltage. It was replaced by the textbook motor: current falls in a straight line from stall to free speed, torque follows current, terminals sag by current times internal resistance. This matters because COLDREAD reads the starter's torque from battery sag when it looks for top dead centre. A series-wound starter (torque rising faster than current) would break that proportionality. It is listed as a limit and the sealed engines may contain one.

## D14. Top dead centre is found by a physical fit, with the uncertainty set from data

The bottom of the cranking speed dip is 7 to 21 degrees before top dead centre (measured, `docs/identifiability.md`), because the starter pushes hardest when the crank is slowest. The fit in `crates/ecu/src/rhythm.rs` removes the starter using battery sag and fits one adiabatic compression bump per cylinder. Its own statistical error (about 1 degree) understates the real one, so a floor of 2.0 degrees, plus up to 2.5 more when compressions overlap, is added. Those constants come from development engines only.

## D15. A lost throttle sensor means letting go of the throttle

With no position feedback the ECU could guess where the plate is. It lets go instead: the spring holds a rest position that was measured during wake-up, so the position stays known, and speed is held with spark and fuel. The driver loses most of the power and keeps the engine. The same happens when two live tracks disagree by more than a tenth of the travel, because nothing says which one lies.

## D16. The doctor compares an engine only with itself

There is no picture of a healthy engine in the ECU. It writes down what this one does when warm and idling, asks each cylinder two questions (a little more fuel, a little less) and keeps the answers. Later answers are compared with those. The price: it cannot see a fault that was there from the start, and says nothing about an engine it met worn.

## D17. A misfire needs fuel that was injected for that cycle

The simulator first counted fuel film drifting in during a deliberate fuel cut as misfires. That made the ECU look worse than it is, and it was changed because it was wrong, not because of the number. Kick-backs are counted apart from a stalling engine rocking back, for the same reason.

## D18. The wall-film correction is off during a start

The ablation showed that it made starts worse. It now works only once the model has the controls.

## D19. What the rivals in the dyno comparison may do

The perfect tune tries spark timings on the hidden engine itself and keeps the best that does not knock, at the same speed, throttle and mixture target. The table ECU gets spark and air measured at the four cells around the point, three degrees taken off the spark, and closed-loop mixture at part throttle. Both know every sensor, wire and dimension exactly. Neither had to start the engine.

## D20. The sealed run is one command, once

`coldread-bench sealed` checks nothing about the ECU. The ECU was frozen first (tag `ecu-frozen`). `rehearse` runs the same code on a made-up seed and prints only that it worked, so nothing could be tuned on it.

## D21. What the sealed run does and does not prove

The seed published in `docs/results/sealed/OPENED` hashes to the value in the first commit. `scripts/seed_check.py` shows it and `scripts/check.sh` runs it every time. One correction to D7: `coldread-bench sealed` itself never compared the hash, although its comment says it does. The comparison is done by the script, after the fact, and it holds. The bench code is left as it was on the day of the run, so that `git diff ecu-frozen HEAD -- crates` stays empty.

## D22. Failures get the same weight as the zero

The first version of the results table had only the zero in bold, and the figure drew "never finished" in green. Both now read as what they are. Counts that `sealed.json` does not hold (refusals by reason on healthy engines, which engines carried the wrongly read wires) come from the raw lines through `scripts/failures.py` into `docs/results/sealed_notes.json`.

## D23. The long step is queued, not changed

One step in every start takes up to a hundred million instructions. Splitting it would mean changing the frozen ECU, and the sealed result would no longer be about this ECU. So the firmware queues the pins and lets it catch up. Tried in simulation up to three cycles per instruction (`docs/results/late.json`). A rule that skips coil charges which arrive too late was tried as well. It changed no outcome and caused misfires, so it was left out.

## D24. Permissions are standing, not answers

On the board the safety core does not look at a command and then allow it. That would be late by a tick. It asks itself all the time what it would allow if everything were commanded, and sets that. The frozen rules are used as they are.

## D25. An emulated chip in the full check

`scripts/arm_check.py --quick` runs in the full check where QEMU and the ARM target are installed. Elsewhere it says that it was skipped. D8 left the ARM build pending because its machine had no ARM toolchain.
