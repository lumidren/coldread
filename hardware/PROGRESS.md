# Hardware progress

| Board | State |
|---|---|
| DOUBLE, the rig that plays the engine | routed, checked, KiCad run. Renders to do |
| COLDREAD, the engine computer | to design |

## Commands, in order

```
python3 hardware/tools/pcb_route.py double      route: about half a minute. Needed after any change to a part, a net or a place
python3 hardware/tools/pcb_check.py double      the repo's own copper checker
python3 hardware/tools/build.py                 KiCad files, lists, PARTS.md, PINOUT.md, REPORT.md, docs/results/hardware.json
python3 hardware/tools/kicad_check.py double    KiCad's ERC and DRC. Needs KiCad 9
python3 hardware/tools/build.py                 again, to put KiCad's verdict in the report
python3 hardware/tools/selftest.py double       breaks the board on purpose
```

Change a board only in `hardware/tools/boards_*.py`, never in KiCad.
