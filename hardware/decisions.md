# Hardware decisions

Newest at the bottom. The boards were designed from nothing on 1 January 2027; earlier notes were not in the repo.

## H1. Pinouts and footprints come from KiCad's library, not from memory

`hardware/tools/from_kicad.py` copies them out of a KiCad 9.0.8 install. Makers' websites were blocked where this was done, so most parts are marked *library*: right as far as KiCad is right. `hardware/PARTS.md` lists what is left to confirm, with links. One error was found that way: KiCad names the pins of the BAV99 K, A, K, while its own drawing shows anode, cathode, middle. The drawing is followed.

## H2. Every output is a 400 V ignition IGBT

The simulator clamps an open output at 60 V, but only for injectors and solenoids; its coils fly as high as their spark needs. A real 60 V clamp would stop a coil from ever sparking, and any load can be on any output. So all eighteen are the same self-clamped ignition IGBT. What this costs: about a volt is lost across a closed switch where the simulator assumes 0.25 V, so injectors open a little later and the measured inductance reads a little low. The ECU is frozen and does not know this. It must be measured before the first real start.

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

A design rule check knows distances, not amperes. `board.power` lists the paths that carry current and how narrow they may get, and the checker finds the narrowest point. The throttle bridge, the logic supply and the relay are laid by hand. The widths are this project's choice. Heat was not calculated.

## H12. One 20 mA sink for eighteen outputs

The simulator gives every output its own. On the board one precise sink is shared through eighteen small 400 V transistors, and the firmware must walk through the outputs one at a time inside the 10 ms the ECU allows. One good sink beats eighteen poor ones.

## H13. The mixture sensor has an outside controller

The sensor needs a special chip whose documents were not available. The board takes the 0 to 5 V and the ready line that such controllers give.

## H14. Divider resistors see about 215 V each

Two 510 k resistors of size 1206 share the flyback. A usual 1206 is rated near 200 V for steady voltage and more for short peaks. Flyback lasts well under a millisecond. To be confirmed when a maker is chosen.

## H15. What KiCad still says

One warning on each board: its copy of the Pico footprint differs from the library. The writer leaves out the drawing's groups. The pads are compared one by one when the file is read back.
