# Hardware report

Written by `hardware/tools/build.py`. Every line is the output of a check that ran.

Nobody has built these boards. No part of them has carried current. They are a bench research design and never for road use.

## DOUBLE: the engine, on a desk

| Check | Result |
|---|---|
| Parts, nets, pins | 262, 253, 1059 |
| Board | 166 x 124 mm, 4 layers |
| Connections routed | 774 of 774 |
| Vias, track | 880, 8.01 m |
| Own copper checker: shorts, clearance, high voltage, opens | 0, 0, 0, 0 |
| Own copper checker: planes, overlaps, mechanics | 0, 0, 0 |
| Smallest gap, track to pad | 0.20 mm |
| Smallest gap round high-voltage copper | 1.00 mm, rule 1.0 |
| Plane +5V | 69 barrels land on it, in 1 piece |
| Plane GND | 240 barrels land on it, in 1 piece |
| KiCad 9.0.8 ERC | 0 errors, 0 warnings |
| KiCad 9.0.8 DRC | 0 errors, 1 warnings, 0 unconnected |
| KiCad: board against schematic | 0 mismatches |
| KiCad was run on exactly these files | yes |

KiCad warnings that are left:

- 1 x Footprint 'RaspberryPi_Pico_SMD' does not match copy in library 'coldread'.

What the netlist must keep true. Each is a test that can fail:

- PASS The eighteen eyes are the same circuit, part for part.
- PASS The twelve sensor cells are the same circuit, part for part.
- PASS An output wire of the engine computer reaches nothing here but a terminal and two 510 k resistors in series.
- PASS No part that runs from 5 V drives a pin of the Pico.
- PASS Every sensor pin can be open, shorted to ground, on 5 V or on the battery wire.
- PASS Until the Pico has loaded them, the select registers are switched off and every select line is pulled low.

## COLDREAD: the engine computer

| Check | Result |
|---|---|
| Parts, nets, pins | 617, 484, 2300 |
| Board | 214 x 168 mm, 8 layers |
| Connections routed | 1757 of 1757 |
| Vias, track | 2423, 26.25 m |
| Own copper checker: shorts, clearance, high voltage, opens | 0, 0, 0, 0 |
| Own copper checker: planes, overlaps, mechanics | 0, 0, 0 |
| Smallest gap, track to pad | 0.20 mm |
| Smallest gap round high-voltage copper | 1.00 mm, rule 1.0 |
| Plane +3V3 | 102 barrels land on it, in 1 piece |
| Plane +5V | 98 barrels land on it, in 1 piece |
| Plane GND | 546 barrels land on it, in 1 piece |
| KiCad 9.0.8 ERC | 0 errors, 0 warnings |
| KiCad 9.0.8 DRC | 0 errors, 1 warnings, 0 unconnected |
| KiCad: board against schematic | 0 mismatches |
| KiCad was run on exactly these files | yes |

KiCad warnings that are left:

- 1 x Footprint 'RaspberryPi_Pico_SMD' does not match copy in library 'coldread'.

What the netlist must keep true. Each is a test that can fail:

- PASS Every diode pair points the right way: clamps from ground to a supply, rectifiers from the amplifier to the output.
- PASS A 5 V ready line from the wideband controller reaches the processor below 3.3 V.
- PASS The eighteen outputs are the same circuit, part for part.
- PASS Every gate, and the throttle bridge, is an AND of one command and one permission.
- PASS The gate supply comes only through the bench link and then the switch that the safety core alone controls.
- PASS The two processors share no wire: between them are three 330 ohm resistors and inputs that only listen.
- PASS Every command and every permission is pulled low, and the permission latches start switched off.
- PASS The safety core, its chips and the crank comparators run from their own regulator, and nothing of the clever half does.
- PASS Each processor measures all eighteen currents, twelve sensor pins and two microphones with its own converters.
- PASS A 400 V wire meets only its terminal, its IGBT, its test transistor and the top of a 1 megohm divider.
- PASS Nothing can drive a pin of either processor above 3.3 V.
- PASS The main relay answers to the safety core alone.
