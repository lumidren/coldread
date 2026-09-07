# Prior art

Our contribution is the combination in one open project, in simulation so far.

Every idea on this page is older than COLDREAD and belongs to the people named. COLDREAD has not run a real engine.

## How to read this page

- All sources were opened on 2026-12-25.
- **Read** says how much was read: the whole text, or only the abstract when the paper is behind a paywall.
- **Shows** is what the source itself says. Nothing is described from memory.
- **COLDREAD** is how the design in `README.md` and `docs/decisions.md` relates. Most of that design is still planned.
- Patent status lines repeat what Google Patents displays. They are not legal advice.
- COLDREAD copies no code and no data tables from any project listed here.

## 1. A "practically mapless" diesel controller, DEER 2009

- **Title:** Demonstrating and Validating a Next Generation Model-Based Controller for Fuel Efficient, Low Emissions Diesel Engines
- **By:** Marc Allain, Alexander Kropp, Yury Kalish and Houshun Zhang (Detroit Diesel, Daimler Trucks North America), and Chris Atkinson (Atkinson LLC)
- **Where:** DEER 2009, the US Department of Energy conference "Directions in Engine-Efficiency and Emissions Research", 3 to 6 August 2009, Dearborn, Michigan
- **Link:** https://www.energy.gov/sites/prod/files/2014/03/f8/deer09_allain.pdf
- **Read:** all 13 slides. It is a slide deck, not a paper.

**Shows.** The talk says map-based diesel control is getting too hard to calibrate. Its chart has the actuator count growing from 1 in 1998 to 7 or 8 in 2010. It proposes "a practically-mapless control system": predictive engine models (physical models plus neural networks trained on transient engine data) and an optimiser that minimises emissions and fuel use in real time. The full controller ran on a 2010 Detroit Diesel DD15 in a test cell over the third quarter of the U.S. FTP cycle, in real time, stable, with torque held. A normalised chart, read by eye, puts it at about 0.97 of the baseline controller's CO2 and about 0.6 to 0.65 of its NOx; no figure is printed. The stated limits are a large amount of transient engine data, vehicle-to-vehicle variability, and more ECU computing power.

**COLDREAD.** It borrows the core idea: a predictive model and an online optimiser in place of set-point maps. It differs in targeting petrol engines, in learning the model on the engine itself with no test-cell data, and in having to work out its own wiring.

Notes. The title slide carries the "DEER 2009 Dearborn" conference logo and the Department of Energy mark. The slides carry no date and do not say who spoke. The file name is `deer09_allain.pdf`. The closing slide thanks the Department of Energy and the National Energy Technology Laboratory. The conference dates come from DieselNet's report: https://dieselnet.com/news/2009/08deer.php. The energy.gov index pages for DEER returned 404 on 2026-12-25. The PDF itself opens. The same group's paper is SAE 2009-01-0727, "Model-Based Control of Diesel Engines for Fuel Efficiency Optimization" (Christopher M. Atkinson, Marc Allain, Yury Kalish, Houshun Zhang, 2009), https://doi.org/10.4271/2009-01-0727. Only its abstract was read.

## 2. Cylinder pressure from crankshaft speed, SAE 940145

- **Title:** Estimation of the Cylinder Pressure in a SI Engine Using the Variation of Crankshaft Speed
- **By:** Byeongjin Lim, Inkeon Lim, Jongbum Park, Youngjin Son and Eungseo Kim (Seoul National University)
- **Where:** SAE Technical Paper 940145, International Congress & Exposition, Detroit, published 1 March 1994
- **Link:** https://saemobilus.sae.org/papers/estimation-cylinder-pressure-a-si-engine-using-variation-crankshaft-speed-940145 (DOI https://doi.org/10.4271/940145)
- **Read:** abstract only. The paper is behind a paywall. Title, authors and date were checked against the Crossref record.

**Shows.** The paper estimates the pressure in each cylinder of a spark-ignition engine from how crankshaft speed varies. It treats the engine as a single-degree-of-freedom system and derives an energy equation. Pressure is then estimated from the pressure torque, under stated assumptions. The abstract reports good agreement with measured values at low to medium engine speeds. It says better accuracy needs crank-angle-based models of friction and vibration.

**COLDREAD.** It reads the same signal for a different question: while the starter turns the engine, the compression rhythm in crank speed is used to find top dead centre. It does not use this paper's equations, which we have not read.

Note. This paper is sometimes cited as a torque paper. Its title and abstract are about cylinder pressure, reached through the pressure torque.

## 3. Relative compression from cranking speed, US 6,055,852

- **Title:** Method and apparatus for estimation of relative cylinder compression balance by cranking speed analysis
- **By:** Yue Yun Wang, Paul R. Miller, George G. Zhu. Assignee: Cummins Engine Company, Inc.
- **When:** filed 6 November 1998, granted 2 May 2000
- **Link:** https://patents.google.com/patent/US6055852A/en
- **Status on Google Patents:** Expired - Lifetime, anticipated expiration 6 November 2018
- **Read:** abstract and claims.

**Shows.** The engine is cranked with no fuel and no combustion. Engine speed is measured over n cycles. For cylinders that fire one after another, the speed pulses are stored as vectors, and a "metric distance" between neighbouring vectors is computed. Claim 1 flags a cylinder as leaking when its distances to both neighbours pass a threshold. The other independent claims cover the same method without the "no combustion" wording (claim 4), a version with one distance between two pistons (claim 7), and versions that compare a correlation coefficient with 1.0 (claims 10 and 13). The abstract adds an estimate of the percentage of compression lost, and says the test could run at start-up as an early warning.

**COLDREAD.** Its wake-up reads the same raw signal, one speed pulse per compression while cranking, and the check fits its planned doctor mode. The patent assumes a known engine; COLDREAD must find top dead centre, the cylinder count and the firing spacing from the pulses before it can compare cylinders.

## 4. Injector type from its current waveform, US 11,268,471

- **Title:** Method and system for identification of fuel injector type
- **By:** Adam C. Hill, Manjunath B. Nagaraja, Stephen R. Lewis. Assignee: Caterpillar Inc.
- **When:** filed 24 November 2020, granted 8 March 2022
- **Link:** https://patents.google.com/patent/US11268471B1/en
- **Status:** granted in 2022. We did not check its legal status. Assume it is in force.
- **Read:** abstract, claims and the description of the method.

**Shows.** The controller energises the injector solenoid and watches the electrical energy it supplies. Claim 1 identifies the injector type from a pattern in that energy: the frequency of local maxima, local minima, or both. In the description a matching injector draws a smooth pull-in current once battery voltage follows the boosted phase, while a mismatched one, with different resistance or inductance, shows repeated rises and drops (a chopped current). The chopping frequency is compared with stored ranges, one per injector type. The controller then reports an incorrect injector type or derates the engine. Claims 7 and 12 cover the chopped pull-in current with a corrective action, and the system with a current sensor.

**COLDREAD.** It borrows the principle that the driver's own current waveform says what the load is. It has no expected type to check against: each of 16 identical outputs may hold an injector, a coil, a relay, a solenoid or nothing, and must be classified from current rise and flyback time.

Note. A companion patent from the same applicant and filing date is closer to "current rise": US 11,415,070, "Method and system for identification of fuel injector" (Daniel R. Puckett, Michael E. Sattler, Dustin K. Fee, Gregory L. Armstrong, granted 16 August 2022), https://patents.google.com/patent/US11415070B2/en. Its claim 1 decides the type from the rise time of a test current to a threshold. A later rise means the higher-inductance type. Both patents are recent. Their claim scope has not been reviewed against COLDREAD. That review is needed before hardware is built.

## 5. A cloned predictive engine controller on small hardware, arXiv 2609.33795

- **Title:** Deep Behaviour Cloning of Model Predictive Control for Real-Time Operation of a Hydrogen-Diesel Dual-Fuel Engine
- **By:** Alexander Winkler and Neeraj Naduvath Mana (RWTH Aachen University), David Gordon (University of Alberta), Jakob Andert (RWTH Aachen University)
- **When:** arXiv v1 on 27 September 2026, v2 on 27 October 2026. The listing says "Submitted to Control Engineering Practice".
- **Link:** https://arxiv.org/abs/2609.33795
- **Read:** the whole v2 PDF.

The ID exists and the paper is about engine control. A short description such as "learned predictive control on a small microcontroller" needs two corrections. The learned part is a neural network that imitates a model predictive controller; the predictive controller itself does not run on the microcontroller. And the microcontroller result is a timing test only.

**Shows.** A feedforward network with 21,460 parameters is trained to copy an MPC expert, using 86,000 engine cycles recorded at 1500 rpm on a modified Cummins QSB 4.5 litre hydrogen-diesel engine. The expert is a nonlinear MPC with a recurrent (GRU) engine model and a horizon of 3 cycles. In closed loop the network ran on a Raspberry Pi 400, not a microcontroller: 2 ms or less per step including 1 ms of communication delay, against up to 7 ms for the expert. On an ESP32 at 180 MHz the network took at most 4.30 ms per inference, inside an 18 ms window. That ESP32 test was open loop: the engine was never run from it, and the full MPC did not fit in its memory. Outside the trained load range the copy exceeded the pressure-rise-rate limit, and the authors suggest a supervisory safety filter.

**COLDREAD.** It shares the constraint that the controller must finish inside a fixed time window on small hardware, and the suggested safety filter is the role of COLDREAD's separate safety core. It differs because there is no expert and no recorded data to copy before an engine has ever been started, so COLDREAD plans online with a model learned on that engine.

Note on numbers. The v2 PDF gives load-tracking errors (NRMSE) of 8.97 % with feedback, 10.39 % without, and 9.21 % for the expert. The abstract on the arXiv listing page gives 7.80 %, 9.03 % and 8.01 %. The two do not agree. We quote the PDF.

### 5b. Also read: MPC on the same board COLDREAD plans to use

This is not a substitute. The paper above exists. It is added because it measures on a Teensy 4.1.

- **Title:** TinyMPC: Model-Predictive Control on Resource-Constrained Microcontrollers
- **By:** Anoushka Alavilli, Khai Nguyen, Sam Schoedel, Brian Plancher, Zachary Manchester
- **When:** arXiv v1 on 25 October 2023, v4 on 12 August 2025. The listing says "Accepted at ICRA 2024".
- **Link:** https://arxiv.org/abs/2310.16985
- **Read:** the whole v4 PDF.

**Shows.** TinyMPC is a solver for linear MPC problems written as quadratic programs. It uses ADMM and caches the infinite-horizon Riccati matrices, so nothing is factorised online. On a Teensy 4.1 its largest measured speed-up over the OSQP solver was 8.85 times. With 4 inputs and a horizon of 10, OSQP passed the board's 512 kB of RAM at 16 states, while TinyMPC used about 400 kB at 32 states. On a 27 gram Crazyflie 2.1 (STM32F405, 168 MHz, 192 kB RAM) it ran at 500 Hz with a horizon of 15. The quadrotor model was linearised about hover.

**COLDREAD.** It is the same board, so it is a useful yardstick for what fits. TinyMPC solves a convex problem with linear dynamics, while COLDREAD's design rolls candidate futures through its engine model inside a fixed cycle budget; no TinyMPC code is used.

## 6. Ardu-Stim, a crank and cam signal simulator

- **Title:** Ardu-Stim (the Speeduino fork of ardustim)
- **By:** original by David J. Andruczyk, 2014, https://gitlab.com/libreems-suite/ardu-stim. Fork kept by the Speeduino project.
- **Link:** https://github.com/speeduino/Ardu-Stim
- **Read:** README, `ardustim/ardustim/wheel_defs.h`, the header and structure of `ardustim.ino`, and the file tree.

**Licence.** The source headers say GNU General Public License "either version 3 of the License, or (at your option) any later version", copyright 2014 David J. Andruczyk. The README shows a GPLv3 badge. On 2026-12-25 the fork had no LICENSE file (the badge link returns 404) and the GitHub API reported no licence. So the GPL v3 or later statement rests on the source headers.

**Shows.** It is firmware for an Arduino Nano, and it also works on Uno and Mega boards. It outputs a crank signal, a cam signal and a second cam signal on three pins (8, 9, 10 on a Nano or Uno). A timer interrupt steps through a stored table of pin states at a rate set by the requested RPM. RPM comes from a potentiometer, a fixed value or a sweep, and a desktop GUI can flash the firmware to a Nano. `wheel_defs.h` held 64 patterns on 2026-12-25. They include distributor signals for 4, 6 and 8 cylinders; missing-tooth wheels 60-2, 36-1, 36-2, 24-1, 12-1, 8-1, 6-1, 4-1 and 40-1; the 36-2-2-2 family; GM LS1, 58x, 7X and OptiSpark; Chrysler NGC for 4, 6 and 8 cylinders; Nissan 360; Mitsubishi 4G63 and 6G72; Honda D17; Miata 99-05; Subaru 6/7; Ford ST170; BMW N20; and a 1996 to 2002 Dodge Viper V10.

**COLDREAD.** Its simulator has to make its own trigger signals, because tooth timing must follow the simulated crank speed, including the slowing at each compression; Ardu-Stim plays a pattern at a commanded speed. The pattern list is a good checklist of wheels that trigger learning should cope with, and no code or pattern tables are copied.

## 7. rusEFI and Speeduino, today's open ECUs

COLDREAD copies no code from either project. Both are GPL. COLDREAD is MIT and is written separately. Both run real engines. COLDREAD does not yet.

### rusEFI

- **Link:** https://github.com/rusefi/rusefi and https://wiki.rusefi.com/
- **Read:** README, `license.txt`, and the wiki pages Home, Hardware, Get Running With a Universal ECU, Trigger Configuration Guide, Triggers and Fueling.
- **Licence:** `license.txt` says "rusEFI software is distributed under the terms of GNU version 3 license with the following additional terms", then three terms (intended for off-road land and water vehicles; not compliant with automotive environmental regulations; not approved for manned aircraft), then the text of the GNU General Public License version 3.

**Shows.** The firmware is for STM32 chips; the wiki says it runs on boards with stm32f4 and stm32f7 microcontrollers and some OEM hardware. Boards listed on 2026-12-25 were nano, uaEFI, uaEFI 121, super uaEFI, uaBrain, rusEFI Huge and Power4GDI, with Proteus and microRusEFI as legacy. It is set up with the project's own rusEFI tuner or with TunerStudio. The getting-started page tells the user to identify the ECU, sensors, outputs and trigger pattern, and to draw a wiring diagram. The trigger pattern is chosen from a supported list ("20+ OEM Triggers Supported"), and pins are assigned by the user. Fuel comes from table lookup or from speed-density and air-mass models with tuned tables, plus closed-loop correction.

### Speeduino

- **Link:** https://github.com/speeduino/speeduino and https://wiki.speeduino.com/
- **Read:** README, `LICENSE`, the header of `speeduino/speeduino.ino`, `platformio.ini`, and the manual pages Hardware Requirements, Trigger Setup, Trigger Patterns and Decoders, Engine Constants and Fuel (VE) table.
- **Licence:** GNU General Public License. The `LICENSE` file is version 2 (June 1991). The source header says "either version 2 of the License, or (at your option) any later version". The README badge says GPLv3. The three do not fully agree. GitHub labels the repository GPL-2.0.

**Shows.** The manual says most designs use the Arduino Mega 2560 as the controller. `platformio.ini` also has builds for Teensy 3.5, 3.6 and 4.1 and for several STM32F4 boards. Setup is done in TunerStudio. Under Engine Constants the user enters cylinder count, injector flow and displacement, and picks a Board Layout, which sets the default pin mapping. Under Trigger Setup the user selects the trigger pattern (27 decoders were listed on 2026-12-25), the tooth count, the missing teeth and the trigger angle. The VE table sets the base fuel multiplier at each speed and load.

**COLDREAD.** Both projects ask a person for the wiring, the trigger pattern, the engine constants and the tables, and COLDREAD's design tries to find these by itself. That is the whole difference, and it is unproven outside simulation.

## 8. Six more works

### 8.1 Which cylinder is on compression, from spark timing: US 5,410,253

- **Title:** Method of indicating combustion in an internal combustion engine
- **By:** Rodger B. Evans, Robert W. Mince, Carlton T. Davis, Daniel H. Hopper, Joel F. Downey, Mark A. Laubenstein. Assignee: Delco Electronics.
- **When:** filed 8 April 1993, granted 25 April 1995
- **Link:** https://patents.google.com/patent/US5410253A/en
- **Status on Google Patents:** Expired - Lifetime
- **Read:** abstract, claim 1 and the relevant description.

**Shows.** Two spark plugs share one coil and fire together with opposite polarity. One cylinder is on compression and the other is on exhaust. The description says breakdown voltage is directly proportional to cylinder pressure, so the plug in the high-pressure cylinder takes more time to reach breakdown. A sensor near the coil picks up the time and polarity of the two discharges. Claim 1 indicates the compression event when one spark comes at least a set time after the other, and takes absolute engine position from that. The background presents this as the job a camshaft position sensor normally does.

**COLDREAD.** Decision D5 uses the same physics. COLDREAD fires one coil at each candidate slot with no fuel present, compares the same plug across slots, and measures flyback time on the low-voltage side of the coil.

### 8.2 Engine phase from intake pressure pulses: US 6,804,997

- **Title:** Engine timing control with intake air pressure sensor
- **By:** Kyle Earl Edward Schwulst. Google Patents lists the original assignee as "Individual" and the current assignee as Electrojet Technologies Inc.
- **When:** filed 14 August 2003, granted 19 October 2004
- **Link:** https://patents.google.com/patent/US6804997B1/en
- **Status on Google Patents:** Expired, anticipated expiration 14 August 2023
- **Read:** abstract and claims.

**Shows.** The intake valve is mechanically tied to crank position. Each time it opens it makes a pressure fluctuation in the intake. The controller detects these events and takes crank speed and position from their timing. On a four-stroke the intake event comes once per two crank revolutions, which gives the engine phase. A crank sensor can be added for finer resolution.

**COLDREAD.** Intake pressure pulses are one of its planned answers to the 360-degree question, compared against the others. It has an extra step: it must work out which analogue input is the manifold pressure sensor.

### 8.3 Engine phase from test injection and crank acceleration: US 5,860,406

- **Title:** Engine timing apparatus and method of operating same
- **By:** Lawrence E. Schmidt, Wendell D. Stahl, Paul M. Young. Assignee: Caterpillar Inc.
- **When:** filed 10 April 1996, granted 19 January 1999
- **Link:** https://patents.google.com/patent/US5860406A/en
- **Status on Google Patents:** Expired - Lifetime
- **Read:** abstract, claim 1 and the start-up passage of the description.

**Shows.** This is a diesel engine with crank and cam sensors. When the cam signal is not usable at start, the crank signal alone cannot say which half of the cycle the engine is in. The control then asks half of the cylinders to fire as if the engine were a two-stroke. At each injection it measures crank speed and computes acceleration. Acceleration means that cylinder burned; deceleration means it did not. After three cylinders in a row fire, or fail to fire, on a six-cylinder engine, the half-cycle is known and normal operation resumes.

**COLDREAD.** Its "test firing" method is the same idea for petrol. With shuffled coil wires a test spark at the wrong slot can land with the intake valve open, so COLDREAD runs the fuel-free spark test of 8.1 before any fuel and keeps test firing as a cross-check.

### 8.4 Spark timing found by extremum seeking: Popović et al. 2006

- **Title:** Extremum Seeking Methods for Optimization of Variable Cam Timing Engine Operation
- **By:** Dobrivoje Popović and Andrew R. Teel (University of California, Santa Barbara), Mrdjan Janković and Steve Magner (Ford Research and Advanced Engineering)
- **Where:** IEEE Transactions on Control Systems Technology, vol. 14, no. 3, May 2006, pages 398 to 407, DOI 10.1109/TCST.2005.863660
- **Link:** https://www.jhuapl.edu/SPSA/PDF-SPSA/Popovic_etal_IEEECST06.pdf
- **Read:** the whole paper.

**Shows.** With no map and no engine model, an algorithm adjusts intake cam timing, exhaust cam timing and spark timing on a running engine to minimise brake specific fuel consumption. The engine is held at fixed speed and torque on a dynamometer. Several search methods were tried, among them SPSA, persistently exciting finite differences, and a modified Box and Wilson steepest descent. Results repeated from run to run and agreed with conventional mapping. A local minimum was found in about 15 minutes on average. High torques were avoided because the algorithms had no knock handling, and at low torque the search could wander into unstable combustion.

**COLDREAD.** The goal is shared: good spark timing with no map. COLDREAD's design gets there by model prediction corrected by measurement, so extremum seeking is the model-free baseline to compare against, and the paper's warnings about knock and unstable combustion apply to it too.

### 8.5 Missing-tooth wheel decoding: Freescale AN3769

- **Title:** Using the Engine Position (CRANK and CAM) eTPU Functions
- **By:** Geoff Emerson, Freescale Semiconductor (now NXP), East Kilbride. Application note AN3769, Rev. 0, June 2009.
- **Link:** https://www.nxp.com/docs/en/application-note/AN3769.pdf
- **Read:** sections 1 to 3 and the status definitions.

**Shows.** The CRANK function finds the gap in a missing-tooth wheel by timing successive teeth. It uses an "ABa" test: the gap is accepted when tooth period B times a user-set Gap_Ratio is greater than the period before it and the period after it. Before searching it ignores edges for a set blank time and a set number of teeth. Later edges are accepted only inside a time window sized from recent teeth. Up to 255 teeth and 1 to 3 missing teeth are supported. A single-lobe cam signal tells the two 360-degree halves of the 720-degree cycle apart, and the status moves through half-sync and full-sync states.

**COLDREAD.** It has to reach the same result with none of the settings: the tooth count, the number of missing teeth and a workable gap ratio must be estimated from the signal, not typed in by a user. It also cannot count on a cam signal being present.

### 8.6 Misfire from crankshaft acceleration: US 5,044,195

- **Title:** Misfire detection in an internal combustion engine
- **By:** John V. James, James M. Dosdall, Kenneth A. Marko. Assignee: Ford Motor Company.
- **When:** filed 24 August 1990, granted 3 September 1991
- **Link:** https://patents.google.com/patent/US5044195A/en
- **Status on Google Patents:** Expired
- **Read:** abstract and claim 1.

**Shows.** Engine acceleration is measured for each cylinder firing from the crank position pulses. An average over a series of firings centred on the one being judged is subtracted, which removes slow changes. The remaining deviation is normalised to an expected torque value to give a power loss. A power loss beyond a threshold is a misfire. The abstract says it uses existing sensors and processors and runs on board in real time.

**COLDREAD.** It can read the same per-firing acceleration to tell whether a cylinder made torque. It has no calibrated torque value to normalise by, so it would have to compare against its own model's prediction instead.

## 9. Other sources opened

One line each. They were opened and read at least as far as stated.

| Source | What it adds | Read |
|---|---|---|
| US 5,668,311, "Cylinder compression detection", General Motors, 1997. https://patents.google.com/patent/US5668311A/en | A capacitive probe on both ends of the coil secondary. Polarity and magnitude of the spark signal tell which cylinder of a pair is on compression. | abstract, claim 1 |
| US 6,359,439, "Compression sense ignition system with fault mode detection and having improved capacitive sensing", Delphi Technologies, 2002. https://patents.google.com/patent/US6359439B1/en | Says known compression-sense systems removed the need for a cam sensor, and adds handling of fault modes. | abstract, background |
| SAE 1999-01-1115, "A Study on the Possibility of Estimation of In-Cylinder Pressure by Means of Measurement of Spark Gap Breakdown Voltage", A.A. Martychenko, J.K. Park, Y.S. Ko, A.A. Balin, J.W. Hwang, J.O. Chae (Inha University), 1999. https://doi.org/10.4271/1999-01-1115 | Reports a strong correlation between spark-gap breakdown voltage and in-cylinder pressure. | abstract only |
| SAE 970854, "Closed Loop Ignition Control by Ionization Current Interpretation", Lars Eriksson, Lars Nielsen (Linköping University), Mikael Glavenius, 1997. https://doi.org/10.4271/970854 | Closed-loop spark advance control on a SAAB 2.3 litre engine. The only feedback is the ionisation current, measured through the spark plug. | abstract only |
| California Code of Regulations, title 13, section 1968.2, part (e)(3), "Misfire Monitoring". https://www.law.cornell.edu/regulations/california/13-CCR-1968.2 | The OBD II rule. The system must monitor for misfire and identify the misfiring cylinder. Misfire rate is judged in 200 and 1000 revolution blocks. The rule names no detection method. | part (e)(3.1) to (3.2) |
| US 6,640,271, "Engine ECM multi-input/output configuration", Caterpillar, 2003. https://patents.google.com/patent/US6640271 | Pin functions are not fixed, but a service tool assigns them. Nothing is detected. | abstract, claim 1 |
| US 8,149,102, "Reconfigurable interface operable with multiple types of sensors and actuators", Memsic Transducer Systems, 2012. https://patents.google.com/patent/US8149102 | The module configures itself from an ID memory chip in the sensor's connector. It does not probe an unknown device. | abstract, description |

## 10. What we did not find

Each item gives the query used. All queries were run once on 2026-12-25 through one web search tool with US results. "Not opened" means it appeared in the results and was not read, so it is not described above.

1. **An open-source ECU with no fuel and spark tables, or one that uses model predictive control.** Query: `open source engine control unit model predictive control petrol engine no fuel table no ignition table "open source" ECU MPC GitHub`. Found rusEFI (tables), research papers on engine MPC, and a 2008 SAE paper arguing for open-source engine control (not opened). Found no such project.
2. **An ECU that works out what is wired to each pin by electrical probing.** Query: `engine control unit automatically identifies which sensor or actuator is connected to each pin "auto-detect" wiring self-configuring ECU patent`. Found pins assigned by a tool (US 6,640,271), an ID chip in the connector (US 8,149,102), and sensors that send an identifier on a shared bus (US 10,814,805, not opened).
3. **A controller that tells an injector from an ignition coil on interchangeable outputs.** Query: `distinguish fuel injector from ignition coil by current rise time inductance measurement automatic load identification output driver ECU`. Found only the injector-type checks in section 4.
4. **An ECU that learns an unknown trigger wheel with no pattern selected.** Queries: `aftermarket ECU automatic trigger wheel pattern detection "auto detect" crank trigger pattern learn without configuration` and `automatic detection of unknown crankshaft trigger wheel tooth pattern learning algorithm "unknown" tooth count missing teeth identification engine controller`. Found pattern lists chosen by the user, trigger loggers for a person to inspect, learning of tooth-spacing errors on a known wheel (US 11,268,464, not opened), and matching against stored patterns (US 7,076,361 and US 8,371,157, not opened).
5. **An ECU that finds the cylinder count or firing order of an unknown engine from cranking speed.** Query: `"self-learning" OR "self-tuning" engine management unknown engine automatic identification cylinder count firing order from crankshaft speed during cranking`. Found phase detection only (section 8.3).
6. **Cycle-by-cycle MPC for a petrol engine on production-class ECU hardware without maps.** Query: `model predictive control spark ignition gasoline engine cycle-by-cycle real-time embedded ECU "no lookup tables" OR "map-less" OR "mapless"`. Found research NMPC papers and several MPC patents (none opened). None was summarised as map-free.
7. **Finding the compression stroke from spark flyback time on the low-voltage side of the coil, with no fuel present.** Queries: `Delphi "compression sense ignition" patent wasted spark capacitive sensing cylinder on compression stroke without cam sensor` and `spark plug breakdown voltage as in-cylinder pressure sensor measurement ignition coil secondary "breakdown voltage" pressure estimation paper`. Found high-voltage-side sensing in paired cylinders (section 8.1 and two rows of section 9) and the breakdown-voltage paper in section 9. US 10,519,879, "Determining in-cylinder pressure by analyzing current of a spark plug", appeared and was not opened. So we cannot say whether the low-side variant is new.
8. **The full text of four SAE papers:** 940145, 970854, 1999-01-1115 and 2009-01-0727. All are behind a paywall. Only abstracts were read.
9. **Extremum-seeking spark timing on a vehicle.** Query: `"extremum seeking" spark timing on-board calibration flex-fuel engines Hellström Stefanopoulou pdf`. Found the record for Hellström, Lee, Jiang, Stefanopoulou and Yilmaz, "On-Board Calibration of Spark Timing by Extremum Seeking for Flex-Fuel Engines", IEEE Transactions on Control Systems Technology 21(6), 2013. No open copy was found, so it is not described. Section 8.4 is the paper we could read.
10. **Ion-current papers from Linköping University.** Query: `Eriksson Nielsen "Ionization current interpretation for ignition control in internal combustion engines" pdf`. The university's publication pages redirected and then returned 404, for the 1997 journal paper and for Lars Eriksson's 1999 thesis. Only the SAE 970854 abstract in section 9 was read.
11. **A text version of the OBD II misfire method.** Query: `California Code of Regulations title 13 section 1968.2 OBD II misfire monitoring crankshaft "misfire" regulation text pdf arb.ca.gov`. The rule sets the requirement and names no method. For the method we read a patent instead (section 8.6).

Other things that failed on the day:

- The energy.gov index pages for the DEER conference returned 404. The slide PDF in section 1 opens.
- `wiki.rusefi.com` refused an automated fetch (403). It opened in a normal browser.
- The Speeduino fork of Ardu-Stim has no LICENSE file at the address its README badge points to (404).

Limits of this search. One search tool. English only. Each query once. No search inside IEEE Xplore, SAE Mobilus, Espacenet or the USPTO full-text database. A patent professional would find more, and should be asked before hardware is built.

Other queries used to locate the sources above:

- `DEER 2009 conference presentation "mapless" diesel engine control model-based energy.gov`
- `"Demonstrating and Validating a Next Generation Model-Based Controller for Fuel Efficient, Low Emissions Diesel Engines" energy.gov DEER 2009`
- `"2009 DEER Conference" "Directions in Engine-Efficiency and Emissions Research" Dearborn Michigan August 3-6 2009 presentations energy.gov`
- `SAE 940145 cylinder pressure torque crankshaft speed`
- `"2609.33795" arXiv` (the search engine did not know the ID; the arXiv page itself opens)
- `patent engine phase detection without camshaft sensor intake manifold pressure signal four-stroke determine stroke crankshaft`
- `application note missing tooth crank wheel decoding gap detection ratio eTPU "CRANK" engine position NXP AN3769`
