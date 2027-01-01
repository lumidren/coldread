# Hardware progress

| Board | State |
|---|---|
| DOUBLE, the rig that plays the engine | routed 100 %, own checker clean, KiCad clean, rendered |
| COLDREAD, the engine computer | routed 100 %, own checker clean, KiCad clean, rendered |

Numbers: [REPORT.md](REPORT.md). What the boards are: [docs/hardware.md](../docs/hardware.md). Why: [decisions.md](decisions.md).

## Commands, in order

After any change to a part, a net or a place:

```
python3 hardware/tools/pcb_route.py double      about half a minute. Needs rustc
python3 hardware/tools/pcb_route.py coldread    about a minute
python3 hardware/tools/pcb_check.py             the repo's own copper checker
python3 hardware/tools/build.py --pdf           KiCad files, lists, PARTS.md, PINOUT.md, REPORT.md, docs/results/hardware.json
python3 hardware/tools/kicad_check.py           KiCad's ERC and DRC. Needs KiCad 9
python3 hardware/tools/build.py                 again, to put KiCad's verdict in the report
python3 hardware/tools/check_all.py --deep      everything except KiCad, and breaks both boards on purpose
python3 hardware/tools/heat.py                  how warm it gets, a minute and a half. After new currents: cargo run --offline --release -p coldread-rig --example currents -- 200 > docs/results/currents.json
python3 hardware/tools/render3d.py              the pictures, about half an hour. Needs Node and Chrome
python3 scripts/readme_sync.py                  the numbers on the pages
```

Change a board only in `hardware/tools/boards_*.py`, never in KiCad. Without KiCad the last verdict stays valid as long as the files do not change.

## Next

1. Read the makers' documents for the parts still marked library in [PARTS.md](PARTS.md): TJA1051, AMS1117, the screw terminals and the button. Choose makers for the generic ones. Write the result into `design.py`.
2. Firmware guard for coils: stop one whose flyback stays at the clamp voltage or whose current passes 7 A ([HEAT.md](HEAT.md)). The heat itself is calculated.
3. Firmware for the Pico of DOUBLE, from [PINOUT.md](PINOUT.md).
