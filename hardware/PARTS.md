# Parts

Written by `hardware/tools/build.py` from `hardware/tools/design.py`. Do not edit by hand.

- **confirmed**: the pinout was read from the maker's own document.
- **library**: pinout and footprint are those of the KiCad 9 library. The maker's document has not been opened, because its website is blocked where this was built.
- **generic**: any part of this value, size and rating.
- **UNCONFIRMED**: something must be checked before anything is ordered. The note says what.

Every footprint is a KiCad 9 library file, copied unchanged into `hardware/coldread.pretty`.

| Part | What | On | Status | Note |
|---|---|---|---|---|
| generic | Electrolytic capacitor, 100 uF, 50 V, 10 x 10.5 mm | DOUBLE 1 | generic |  |
| [SS34](https://www.vishay.com/docs/88751/ss32.pdf) | Schottky diode, 40 V, 3 A | DOUBLE 2 | library |  |
| [SMBJ28A](https://www.littelfuse.com/assetdocs/tvs-diodes-smbj-series-datasheet) | Transient suppressor, 28 V stand-off, 600 W | DOUBLE 1 | generic |  |
| generic | LED, green, 0805 | DOUBLE 1 | generic |  |
| generic | LED, amber, 0805 | DOUBLE 1 | generic |  |
| generic | LED, red, 0805 | DOUBLE 1 | generic |  |
| 1812L200/24 | Resettable fuse, 2 A hold, 24 V, 1812 | DOUBLE 1 | **UNCONFIRMED** | Rating chosen from the part name; the curve at cold and hot has not been read. |
| [MKDS 1,5/ 2-5,08](https://www.phoenixcontact.com/en-us/products/pcb-terminal-block-mkds-15-2-508-1715721) | Screw terminal, 2 way, 5.08 mm | DOUBLE 2 | library |  |
| [MKDS 1,5/ 6-5,08](https://www.phoenixcontact.com/en-us/products/pcb-terminal-block-mkds-15-2-508-1715721) | Screw terminal, 6 way, 5.08 mm | DOUBLE 5 | library |  |
| generic | Pin header 1 x 2, 2.54 mm | DOUBLE 1 | generic |  |
| [MKDS 1,5/ 3-5,08](https://www.phoenixcontact.com/en-us/products/pcb-terminal-block-mkds-15-2-508-1715721) | Screw terminal, 3 way, 5.08 mm | DOUBLE 1 | library |  |
| [MKDS 1,5/ 8-5,08](https://www.phoenixcontact.com/en-us/products/pcb-terminal-block-mkds-15-2-508-1715721) | Screw terminal, 8 way, 5.08 mm | DOUBLE 2 | library |  |
| [BSS138](https://www.onsemi.com/pub/Collateral/BSS138-D.PDF) | N-channel MOSFET, 50 V, on at 3.3 V | DOUBLE 2 | library |  |
| [2N7002](https://www.onsemi.com/pub/Collateral/NDS7002A-D.PDF) | N-channel MOSFET, 60 V | DOUBLE 4 | library |  |
| [CAY16 series](https://www.bourns.com/docs/Product-Datasheets/CAY16.pdf) | Four resistors, convex ends | DOUBLE 14 | generic |  |
| [TL3342F160QG](https://www.e-switch.com/product-catalog/tact/product-lines/tl3342-series-tact-switch) | Push button | DOUBLE 1 | library |  |
| [L78M05CDT-TR](https://www.st.com/resource/en/datasheet/l78m.pdf) | Linear regulator, 5 V, 0.5 A, 35 V input | DOUBLE 1 | library |  |
| [SC1631](https://datasheets.raspberrypi.com/pico/pico-2-datasheet.pdf) | Raspberry Pi Pico 2, soldered flat by its castellated edges | DOUBLE 1 | confirmed | Pinout read from the maker's data sheet (docs/research/processor-facts.md). The footprint is the KiCad one for the first Pico. |
| [DAC7578SPWR](https://www.ti.com/lit/ds/symlink/dac7578.pdf) | Eight 12-bit converters, voltage output, I2C | DOUBLE 2 | library |  |
| [CD74HCT4051PWR](https://www.ti.com/lit/ds/symlink/cd74hct4051.pdf) | Eight-to-one analogue switch | DOUBLE 12 | library |  |
| [SN74AHC595PWR](https://www.ti.com/lit/ds/symlink/sn74ahc595.pdf) | Shift register with output latch | DOUBLE 5 | library |  |
| [LM2901PWR](https://www.ti.com/lit/ds/symlink/lm2901.pdf) | Four comparators, open collector | DOUBLE 5 | library |  |
| [SN74LV165APWR](https://www.ti.com/lit/ds/symlink/sn74lv165a.pdf) | Parallel-in shift register | DOUBLE 3 | library | Pinout of the 74HC165 in the KiCad library. |
| [SN74AHCT1G125DBVR](https://www.ti.com/lit/ds/symlink/sn74ahct1g125.pdf) | One buffer, 5 V out from 3.3 V in | DOUBLE 1 | library |  |
| [TJA1051T/3](https://www.nxp.com/docs/en/data-sheet/TJA1051.pdf) | CAN transceiver with a 3.3 V logic supply | DOUBLE 1 | library |  |
