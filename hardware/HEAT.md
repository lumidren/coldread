# Heat

Written by `hardware/tools/heat.py`. **Calculated, not measured.** No board exists, and the currents come from simulated engines: full throttle, near the speed limit, for as long as it takes to get hot.

![Calculated temperature of COLDREAD](../docs/img/heat.svg)

## What this found

- **In still air COLDREAD gets too hot with a big engine held at full power**: 157 C in the hottest switch and 124 C in the board. A fan brings that to 129 C and 96 C. The hottest four-cylinder engine fits without a fan: 123 C and 90 C.
- **Do not put the coils side by side.** With a fan, eight of the hottest coils in a row give 169 C in the switch and 128 C in the board. With an injector between each two it is 154 C and 114 C, still over this project's limits but better. A metal plate under the switches covers even the row: 132 C and 92 C. The plate needs an insulating pad, and it must be earthed.
- **A plug wire that falls off would burn its switch**, whatever the cooling. The coil's whole energy then ends in the switch, 8.6 W instead of 2.5 W, and the sum gives 277 C. The maker allows 175 C.
- **One pulse can be too much as well.** The largest charge of a coil was 226 mJ. The switch is rated for 180 mJ when hot and 300 mJ when cold. 5 of 634 coils passed the hot rating, on 2 engines: they saturate near 6 A, which the ECU does not notice. With its plug in place a coil leaves only a part of that in the switch.
- The ECU is frozen, so the cure for the last two belongs in the firmware of the board: a coil that passes 7 A is opened, and a full charge followed by almost no flyback, six times running, rests that output. Both are written and tested in simulation (firmware/board/src/drive.rs), and neither has met a real coil. Until one has, never run a coil without its plug.

## COLDREAD

| Case | Cooling | Heat | Hottest switch | Hottest spot of the board | Warmest room it allows |
|---|---|---|---|---|---|
| The hottest four-cylinder engine: inline4 268 cc/cyl at 7129 rpm | Still air | 18.5 W | 123 C, 2.0 W | 90 C | 40 C |
| The hottest engine of the 178 that ran: v8 498 cc/cyl at 6106 rpm | Still air | 30.6 W | 157 C, 2.0 W | 124 C | **too hot** |
| The hottest engine of the 178 that ran: v8 498 cc/cyl at 6106 rpm | A fan, 2 metres a second along the board | 30.6 W | 129 C, 2.0 W | 96 C | 34 C |
| The hottest engine of the 178 that ran: v8 498 cc/cyl at 6106 rpm | The same 2 metres a second, and inner copper of 35 micrometres | 30.6 W | 119 C, 2.0 W | 86 C | 44 C |
| The hottest engine of the 178 that ran: v8 498 cc/cyl at 6106 rpm | Still air, and a finned plate of 1 K/W under the switches | 30.6 W | 105 C, 2.0 W | 72 C | 57 C |
| Eight of the hottest coil side by side, then eight of the hottest injector | A fan, 2 metres a second along the board | 37.8 W | 169 C, 2.5 W | 128 C | **too hot** |
| The same sixteen, coil and injector in turn | A fan, 2 metres a second along the board | 37.8 W | 154 C, 2.5 W | 114 C | **too hot** |
| Eight of the hottest coil side by side, then eight of the hottest injector | Still air, and a finned plate of 1 K/W under the switches | 37.8 W | 132 C, 2.5 W | 92 C | 38 C |
| Side by side again, and the plug wire of coil 4 has fallen off | Still air, and a finned plate of 1 K/W under the switches | 43.9 W | 277 C, 8.6 W | 133 C | **too hot** |

The warmest room is the one in which every chip still stays 25 degrees under its maker's limit (175 C for the switches) and the board under 105 C.

The parts, with the hottest engine and a fan:

| Part | Heat | Board under it | Chip | Maker's limit |
|---|---|---|---|---|
| Hottest coil switch | 2.00 W | 96 C | 129 C | 175 C |
| Hottest injector switch | 0.98 W | 93 C | 109 C | 175 C |
| 5 V regulator | 0.59 W | 39 C | 43 C | 125 C |
| Safety regulator | 0.95 W | 41 C | 61 C | 125 C |
| Throttle bridge, motor held at the stop | 0.99 W | 52 C | 65 C | 150 C |
| Input diode | 0.23 W | 39 C | 72 C | 150 C |
| Regulator diode | 0.27 W | 38 C | 76 C | 150 C |
| Test transistor, if its 20 mA never stopped | 0.29 W | 48 C | 105 C | 150 C |

The 12 V fuse of the logic carries 0.47 A here. Its maker allows 0.63 A at 70 C and 1.10 A at 23 C.

## The way in and the way back

The worst wiring, everything fed through one plug, the left one. The board has two; use both.

| | Current | Heat | Voltage lost |
|---|---|---|---|
| 12 V strip along the outputs | 14.0 A | 1.28 W | 126 mV |
| Ground planes | 14.0 A | 0.09 W | 8 mV |

The ground planes carry at most 1.24 A per millimetre of width. One coil at 6 A moves the ground between a shunt and its amplifier by 1.39 mV, which reads as 70 mA.

## DOUBLE

Its only warm part is the 5 V regulator: 1.72 W, 97 C in still air, maker's limit 125 C. Warmest room: 28 C.

## Can the sum be trusted

Problems with known answers are solved first:

| Problem | Solver | Known |
|---|---|---|
| A strip heated at one end | 766.0 K | 766.0 K, from the formula |
| TI's case 7 for the 5 V regulator, a whole sheet of copper below | 19.4 K/W | 20.0 K/W |
| ST's test board for the throttle bridge, 8 cm2 of copper: chip A | 48.4 K/W | 29.5 K/W, read off ST's curve |
| The same: how much chip A warms chip B | 31.1 K/W | 21.5 K/W, read off ST's curve |
| ST's test board for the throttle bridge, 16 cm2 of copper: chip A | 44.0 K/W | 26.3 K/W, read off ST's curve |
| The same: how much chip A warms chip B | 28.3 K/W | 18.8 K/W, read off ST's curve |

TI's case is the one that resembles these boards, which have whole copper planes, and there the two agree. On ST's board, one layer of copper cut into plates and tracks, the solver comes out about half too hot. That error is on the safe side. It was not tuned away, and the allowed band of 10 % too cool to 75 % too warm was set after seeing it.

## Assumed

- Still air at 25 C round a board that lies flat and open. Air and radiation follow the usual textbook rules for a warm plate.
- Copper of 35 micrometres outside and 17.5 inside, and 0.2 mm of glass fibre under the top layer. Order the boards that way.
- A fifth of a coil's energy ends in the switch even when the plug fires. Nobody has measured this.
- The switch loses 0.95 V plus 0.07 V per ampere. That is ST's typical curve at 100 C, raised by the ratio between its limit and its typical value (1.7 to 1.35 V).
- Teensy 150 mA, each Pico 50 mA, CAN 70 mA, sensors as much as their 0.5 A fuse lets through. The Pico figure is about four times what its maker lists for small programs. The Teensy and CAN figures were not read from a document.
- Parts do not warm each other through the air. Terminals, sockets and the battery wires are left out.
