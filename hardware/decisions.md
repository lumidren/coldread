# Hardware decisions

Newest at the bottom. The boards were designed from nothing on 1 January 2027; earlier notes were not in the repo.

## H1. Pinouts and footprints come from KiCad's library, not from memory

`hardware/tools/from_kicad.py` copies them out of a KiCad 9.0.8 install. Makers' websites were blocked at first. Most have been read since (H16). A part still marked *library* is right as far as KiCad is right. `hardware/PARTS.md` lists what is left to confirm, with links. One error was found that way: KiCad names the pins of the BAV99 K, A, K, while its own drawing shows anode, cathode, middle. The drawing is followed.

## H2. Every output is a 400 V ignition IGBT

The simulator clamps an open output at 60 V, but only for injectors and solenoids; its coils fly as high as their spark needs. A real 60 V clamp would stop a coil from ever sparking, and any load can be on any output. So all eighteen are the same self-clamped ignition IGBT. What this costs: 1.35 V (typical, at 10 A) is lost across a closed switch where the simulator assumes 0.25 V, so injectors open a little later and the measured inductance reads a little low. The ECU is frozen and does not know this. It must be measured before the first real start.

## H3. High-voltage copper keeps 1.0 mm from everything

Output wires see ignition flyback. 1.0 mm is this project's own rule for coated copper, not a quoted standard: the standard (IPC-2221) is sold, and was not opened. The router keeps it, the repo's checker measures it, and KiCad has it as a design rule.

## H4. The tools are checked by breaking the board

`hardware/tools/selftest.py` removes a track, shorts two nets, crowds a pad, puts ground near a high-voltage track, cuts a plane, and moves one pin for every netlist guarantee. Each must be noticed.

## H5. KiCad is the judge, the repo's checker is the gate

KiCad is not needed to check the repo. `kicad_check.py` runs its ERC and DRC and stores every message with the version and a hash of the files. `build.py` fails if the stored result belongs to other files. The KiCad files are written without filled zones: press B in KiCad to fill them.

## H6. Equal pins are shared out by the layout

Shift-register bits, comparators, switch channels and module pins are equal to each other. After placement, `swap.py` exchanges them to shorten the wiring, always the same way. `hardware/PINOUT.md` is the result, and the firmware tables must be made from it.

## H7. DOUBLE has no loads of its own

Real injectors, coils and relays are plugged into the engine computer. DOUBLE only watches those wires. Dummy loads would have been big, hot, and a worse test.

## H8. Eight layers for COLDREAD

Six layers, two of them for tracks, never finished: first the board grew by 16 mm, then the chips were re-seated to shorten the wiring (`seats.py`), and dozens of nets still fought for the same gaps. Two inner track layers ended it at once. Board area came first, layers second, and no rule was loosened.

## H9. The router takes back one connection, not a whole net

It used to tear up every track of a net that was in the way. A clock that visits nine chips was relaid again and again. Now only the connection in the way goes, and the net is mended.

## H10. The checker measures real contact

Two pieces of copper on neighbouring grid cells are not always touching. A via and the end of a track were counted as joined with a hair of a gap between them. Signals are now checked on exact outlines.

## H11. Power paths have a width

A design rule check knows distances, not amperes. `board.power` lists the paths that carry current and how narrow they may get, and the checker finds the narrowest point. The throttle bridge, the logic supply and the relay are laid by hand. The widths are this project's choice. Heat: see H17.

## H12. One 20 mA sink for eighteen outputs

The simulator gives every output its own. On the board one precise sink is shared through eighteen small 500 V transistors, and the firmware must walk through the outputs one at a time inside the 10 ms the ECU allows. One good sink beats eighteen poor ones.

## H13. The mixture sensor has an outside controller

The sensor needs a special chip whose documents were not available. The board takes the 0 to 5 V and the ready line that such controllers give.

## H14. Divider resistors see about 215 V each

Two 510 k resistors of size 1206 share the flyback. A usual 1206 is rated near 200 V for steady voltage and more for short peaks. Flyback lasts well under a millisecond. To be confirmed when a maker is chosen.

## H15. What KiCad still says

One warning on each board: its copy of the Pico footprint differs from the library. The writer leaves out the drawing's groups. The pads are compared one by one when the file is read back.

## H16. What the makers' documents changed

They could be opened after the boards were first finished. Changed because of them:

- Test transistor: MMBTA44 (400 V) to FMMT459 (500 V). The IGBT's clamp can reach 420 V.
- IGBT: FGD3040G2, whose document could not be opened, to STGD18N40LZT4, whose document could. Same pins. It has 1.6 k and 16 k inside its gate, so the resistors outside became 330 ohm and 100 k.
- Diode: SS34 (SMC case) to B340A (SMA case, as the pads are).
- Main fuse: 2 A at 24 V to 1.1 A at 33 V. Bourns' 2 A part of this size stops at 16 V. It feeds the board's logic, the relay coil and the 12 V sensor terminal, not the outputs.
- Comparators: LM2901 to LM2901B, for an offset of 3.5 mV instead of 15 mV.
- 1 uF added beside the analogue supply of each converter, as its maker asks.

Confirmed unchanged: the AND chips take 3.3 V on their inputs with no supply and do not feed on it. The gate lock depends on that.

The suppressor on the 12 V input was not settled here. See H18.

## H17. A fan instead of a new layout

`hardware/tools/heat.py` finds that still air is not enough for a V8 held at full power. A fan is, with the board as it is. Heat sinks or more copper round the switches would mean a new layout, and every tab is at flyback voltage, so its copper must keep 1.0 mm from everything. The worst wiring, eight coils in a row, needs an earthed plate under the board instead.

The board's own limit is set at 105 C, and every chip stays 25 degrees under its maker's limit. Both are this project's choice.

The solver is checked against a formula and against figures from TI and ST. On ST's board it comes out about half too hot. It was left that way, because the error is on the safe side.

## H18. The last parts, and 18 V suppressors

The makers' documents for the rest were read. Changed because of them, all on the same pads:

- Suppressors: 28 V types to 18 V types. The old ones let a spike of 45.4 V through. Behind them stand parts rated for 35, 41 and 45 V. The new ones hold it at 29.2 V. They start to conduct at 20 V, so **the boards take a 12 V supply only, never 24 V**.
- 3.3 V regulator: AMS1117 to AZ1117C. Its maker says it works with ceramic capacitors, which is what stands beside it.
- CAN chip: TJA1051T/3 to TCAN1051HGV, pin for pin the same. NXP's document could not be opened.
- Big capacitors: 220 uF and 50 V, and 330 uF and 35 V. The values planned first come in a smaller can that does not fit the pads.
- Coil, LEDs, headers, resistors and resistor arrays now have makers. So have the terminals.

Left open: the push button, whose sheet could not be opened. One dealer lists it as no longer made. Nothing depends on it. The ceramic capacitors may come from any maker, in the size, voltage and material that the parts list gives.

Two 510 k resistors share the flyback (H14). Each sees 202 V at the most the IGBT allows; Vishay rates this size for 200 V that stays. A flyback lasts well under a millisecond, so this is accepted.

## H19. Two faults found by writing the firmware

- The amplifier across a load (gain 47) rested at ground. Two dividers of one percent differ by more than a coil does, and when they differ the wrong way its output would have to go below ground. It rests at 1 V now: one end of R 470 k moved from ground to the reference of the 20 mA sink. The firmware reads each output without current first and takes that as its zero. `firmware/board/tests/engines.rs` shows wires misread without the change and none with it.
- The flyback reference was 200 k over 10 k: the comparator saw a flyback only above 1.29 times the battery. A burning spark holds the wire only 3 to 12 V above it. With 240 k it is 1.09 times.

Every rule check and both netlists had passed. Only code that had to use the circuit noticed.
