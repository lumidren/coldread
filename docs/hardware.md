# The two boards

> Designed, routed and checked. **Never built.** No part of them has carried current. Bench research only, never for road use.

![COLDREAD, the engine computer](img/coldread-hero.jpg)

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

Every line comes from [hardware.json](results/hardware.json), which `python3 hardware/tools/build.py` writes. Details, board by board: [hardware/REPORT.md](../hardware/REPORT.md).

## COLDREAD: two processors and a wall

![Front](img/coldread-front.jpg)

| | The clever half | The safety core |
|---|---|---|
| Processor | Teensy 4.1, on sockets | Raspberry Pi Pico 2, soldered down |
| Supply | step-down regulator, 5 V | its own linear regulator, straight from the battery |
| Sees the crank through | its own comparator | its own comparator |
| Measures the currents with | five converters | four converters |
| Holds | nothing that can fire alone | the gate supply, one key of every output, the main relay |

Between them: a serial pair and a heartbeat, each through 330 ohm, and the command wires the safety core listens to. Nothing else.

**Two keys.** Each output's gate is an AND of a command from the Teensy and a permission from the Pico. Both lines are pulled low. A dead processor means off.

**Three locks on the gate supply.** The AND chips run from a supply that comes from the safety core's regulator, through a red link that a person must fit, then through a transistor that only the Pico can turn on. Pull the link and no gate can rise, whatever the software does.

These are not promises in a document. Each is a test on the netlist, and the copper check then shows that the board is the netlist.

## One output, eighteen times

![The outputs](img/coldread-close.jpg)

Any injector, coil or relay may be plugged into any output, so all eighteen are one circuit:

| Piece | What it is for |
|---|---|
| Ignition IGBT, clamps itself at about 400 V | lets a coil fly to spark voltage, closes an injector fast |
| 20 milliohm and a gain of 20 | 0.4 V per ampere, to a comparator and to both processors |
| Comparator with its own 12-bit threshold | the 100 mA cut in the wire test, the current target of a coil |
| 1 megohm divider and a second comparator | how long the flyback lasts: that is how it tells which coil fired into compression |
| Small 500 V transistor | puts one shared 20 mA on the wire, to measure its resistance |

High-voltage copper keeps 1.0 mm from everything else. Router, checker and KiCad all hold that rule.

## The layers

![Exploded](img/coldread-exploded.jpg)

Eight: four for tracks, four planes (ground, 3.3 V, 5 V, ground). Six were tried first, and the router could not finish them.

![Back](img/coldread-back.jpg)

## DOUBLE: it pretends to be the engine

![DOUBLE](img/double-hero.jpg)

| | |
|---|---|
| ![Front](img/double-front.jpg) | ![Close](img/double-close.jpg) |
| ![Back](img/double-back.jpg) | ![Exploded](img/double-exploded.jpg) |

Twelve sensor cells. Each can be a live sensor, a potentiometer, a cold or warm thermistor, the 5 V wire, a battery wire, an open wire, or a short to ground. So the loom can be shuffled, and broken, from software. Crank, cam, knock and mixture signals come from the Pico. Eighteen comparators watch what COLDREAD does to its outputs, through a megohm each. Real injectors and coils are plugged into COLDREAD.

The sensor plugs of the two boards carry the same wires in the same order. The build checks it.

## Where the board is not what the simulator assumes

The ECU was frozen before the boards were drawn. These differences are real and must be measured before a first start:

| | Simulator | Board |
|---|---|---|
| Voltage lost across a closed switch | 0.25 V | 1.35 V typical at 10 A, 1.7 V at most, an IGBT |
| Clamp of an injector | 60 V | 360 to 420 V. It closes faster |
| Highest current threshold | 12 A | 8.25 A, where the converter ends. The ECU asks for 6 A |
| Test current | 20 mA on all outputs at once | 20 mA on one output at a time, shared |
| Flyback and trip times | 1 microsecond | one scan of the forty-line chain, about the same |
| Mixture sensor | on the board | an outside controller that gives 0 to 5 V |

## How it was checked

1. **Netlist.** <!--n:hardware:coldread.claims:d-->12<!--/n--> guarantees on COLDREAD, <!--n:hardware:double.claims:d-->6<!--/n--> on DOUBLE.
2. **Copper.** A checker that does not trust the router rebuilds every layer from the stored route: shorts, gaps, opens, planes, high voltage, and the narrowest point of every power path.
3. **KiCad.** ERC, DRC and board against schematic, in KiCad <!--n:hardware:coldread.kicad.kicad:s-->9.0.8<!--/n-->, with every message stored in `hardware/kicad/`.
4. **Sabotage.** `hardware/tools/selftest.py` breaks a good board in every one of these ways. Each break must be noticed.

What that found, and what would have been built without it:

- KiCad's Pico footprint has wider ground pads than the repo's reader thought. Tracks ran into them.
- The router took a via and a track that only nearly met for joined. The checker did not.
- The pin optimiser moved a gate's pull-down to a resistor whose other end was open.
- The feed to the throttle bridge was as thin as a signal. Every rule check passed it. It is laid by hand now, and its width is [in the report](../hardware/REPORT.md).
- The knock rectifier's diodes were drawn backwards.
- The makers' documents showed that the small test transistor stood 400 V where the IGBT beside it may reach 420 V, that the chosen diode comes in a case too big for its pads, and that the surge suppressors let 45 V through to parts that stand 35. All were replaced.

```
python3 hardware/tools/check_all.py            # everything above except KiCad
python3 hardware/tools/check_all.py --deep     # and breaks COLDREAD too
python3 hardware/tools/kicad_check.py          # needs KiCad 9
```

## How warm it gets

![Calculated temperature](img/heat.svg)

Calculated from simulated currents and the makers' ratings. No board was measured.

- The hottest four-cylinder engine, full power, still air: the hottest switch reaches <!--n:heat:coldread.runs.four_still.hottest_switch.chip_c:d-->123<!--/n--> C and the board <!--n:heat:coldread.runs.four_still.board_max_c:d-->90<!--/n--> C. That fits.
- The hottest V8, full power, still air: <!--n:heat:coldread.runs.engine_still.hottest_switch.chip_c:d-->157<!--/n--> C and <!--n:heat:coldread.runs.engine_still.board_max_c:d-->124<!--/n--> C. **Too hot.** With a fan: <!--n:heat:coldread.runs.engine_fan.hottest_switch.chip_c:d-->129<!--/n--> C and <!--n:heat:coldread.runs.engine_fan.board_max_c:d-->96<!--/n--> C, which fits.
- Coils side by side are the worst wiring. Put injectors between them.
- **Never run a coil without its plug.** All its energy would end in the switch, and the sum gives <!--n:heat:coldread.runs.plug_off_plate.hottest_switch.chip_c:d-->277<!--/n--> C where <!--n:heat:coldread.runs.plug_off_plate.hottest_switch.most_c:d-->175<!--/n--> C is allowed. The firmware must catch this, and it does not exist yet.

Order the boards with 35 micrometres of copper outside, at least 17.5 inside, and 0.2 mm between the top layer and the first plane. The sum assumes that. All of it, with its checks and assumptions: [hardware/HEAT.md](../hardware/HEAT.md).

## Before anyone orders one

- [hardware/PARTS.md](../hardware/PARTS.md): <!--n:hardware:parts_status.confirmed:d-->46<!--/n--> kinds of part were checked against a maker's document. <!--n:hardware:parts_status.library:d-->1<!--/n--> was not: the push button of DOUBLE, which may no longer be made.
- **12 V supply only.** The surge suppressors start to conduct at 20 V.
- Firmware for either processor does not exist yet. The ARM build is pending.
- Press B in KiCad to fill the zones. The files are written without them.

The pictures are path-traced from the routed layout files. They are not photographs. Pinouts for the firmware: [hardware/PINOUT.md](../hardware/PINOUT.md). Choices and reasons: [hardware/decisions.md](../hardware/decisions.md).
