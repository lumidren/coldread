# Parts

Written by `hardware/tools/build.py` from `hardware/tools/design.py`. Do not edit by hand.

- **confirmed**: the pinout was read from the maker's own document.
- **library**: pinout and footprint are those of the KiCad 9 library. The maker's document named here could not be reached from where this was built, and has not been read.
- **generic**: any part of this value, size and rating.
- **UNCONFIRMED**: something must be checked before anything is ordered. The note says what.

Every footprint is a KiCad 9 library file, copied unchanged into `hardware/coldread.pretty`.

| Part | What | On | Status | Note |
|---|---|---|---|---|
| generic | Electrolytic capacitor, 100 uF, 50 V, 10 x 10.5 mm | DOUBLE 1, COLDREAD 4 | generic |  |
| [SS34](https://www.vishay.com/docs/88751/ss32.pdf) | Schottky diode, 40 V, 3 A | DOUBLE 2, COLDREAD 5 | library |  |
| [SMBJ28A](https://www.littelfuse.com/assetdocs/tvs-diodes-smbj-series-datasheet) | Transient suppressor, 28 V stand-off, 600 W | DOUBLE 1 | generic |  |
| generic | LED, green, 0805 | DOUBLE 1, COLDREAD 3 | generic |  |
| generic | LED, amber, 0805 | DOUBLE 1, COLDREAD 1 | generic |  |
| generic | LED, red, 0805 | DOUBLE 1, COLDREAD 2 | generic |  |
| 1812L200/24 | Resettable fuse, 2 A hold, 24 V, 1812 | DOUBLE 1, COLDREAD 1 | **UNCONFIRMED** | Rating chosen from the part name; the curve at cold and hot has not been read. |
| [MKDS 1,5/ 2-5,08](https://www.phoenixcontact.com/en-us/products/pcb-terminal-block-mkds-15-2-508-1715721) | Screw terminal, 2 way, 5.08 mm | DOUBLE 2, COLDREAD 3 | library |  |
| [MKDS 1,5/ 6-5,08](https://www.phoenixcontact.com/en-us/products/pcb-terminal-block-mkds-15-2-508-1715721) | Screw terminal, 6 way, 5.08 mm | DOUBLE 5, COLDREAD 8 | library |  |
| generic | Pin header 1 x 2, 2.54 mm | DOUBLE 1, COLDREAD 3 | generic |  |
| [MKDS 1,5/ 3-5,08](https://www.phoenixcontact.com/en-us/products/pcb-terminal-block-mkds-15-2-508-1715721) | Screw terminal, 3 way, 5.08 mm | DOUBLE 1, COLDREAD 1 | library |  |
| [MKDS 1,5/ 8-5,08](https://www.phoenixcontact.com/en-us/products/pcb-terminal-block-mkds-15-2-508-1715721) | Screw terminal, 8 way, 5.08 mm | DOUBLE 2, COLDREAD 2 | library |  |
| [BSS138](https://www.onsemi.com/pub/Collateral/BSS138-D.PDF) | N-channel MOSFET, 50 V, on at 3.3 V | DOUBLE 2 | library |  |
| [2N7002](https://www.onsemi.com/pub/Collateral/NDS7002A-D.PDF) | N-channel MOSFET, 60 V | DOUBLE 4, COLDREAD 2 | library |  |
| [CAY16 series](https://www.bourns.com/docs/Product-Datasheets/CAY16.pdf) | Four resistors, convex ends | DOUBLE 14, COLDREAD 19 | generic |  |
| [TL3342F160QG](https://www.e-switch.com/product-catalog/tact/product-lines/tl3342-series-tact-switch) | Push button | DOUBLE 1 | library |  |
| [L78M05CDT-TR](https://www.st.com/resource/en/datasheet/l78m.pdf) | Linear regulator, 5 V, 0.5 A, 35 V input | DOUBLE 1, COLDREAD 1 | library |  |
| [SC1631](https://datasheets.raspberrypi.com/pico/pico-2-datasheet.pdf) | Raspberry Pi Pico 2, soldered flat by its castellated edges | DOUBLE 1, COLDREAD 1 | confirmed | Pinout read from the maker's data sheet (docs/research/processor-facts.md). The footprint is the KiCad one for the first Pico. |
| [DAC7578SPWR](https://www.ti.com/lit/ds/symlink/dac7578.pdf) | Eight 12-bit converters, voltage output, I2C | DOUBLE 2, COLDREAD 3 | library |  |
| [CD74HCT4051PWR](https://www.ti.com/lit/ds/symlink/cd74hct4051.pdf) | Eight-to-one analogue switch | DOUBLE 12, COLDREAD 3 | library |  |
| [SN74AHC595PWR](https://www.ti.com/lit/ds/symlink/sn74ahc595.pdf) | Shift register with output latch | DOUBLE 5, COLDREAD 6 | library |  |
| [LM2901PWR](https://www.ti.com/lit/ds/symlink/lm2901.pdf) | Four comparators, open collector | DOUBLE 5, COLDREAD 10 | library |  |
| [SN74LV165APWR](https://www.ti.com/lit/ds/symlink/sn74lv165a.pdf) | Parallel-in shift register | DOUBLE 3, COLDREAD 8 | library | Pinout of the 74HC165 in the KiCad library. |
| [SN74AHCT1G125DBVR](https://www.ti.com/lit/ds/symlink/sn74ahct1g125.pdf) | One buffer, 5 V out from 3.3 V in | DOUBLE 1 | library |  |
| [TJA1051T/3](https://www.nxp.com/docs/en/data-sheet/TJA1051.pdf) | CAN transceiver with a 3.3 V logic supply | DOUBLE 1, COLDREAD 1 | library |  |
| generic | Electrolytic capacitor, 330 uF, 16 V, low ESR, 10 x 10.5 mm | COLDREAD 1 | generic |  |
| [SMCJ28A](https://www.littelfuse.com/assetdocs/tvs-diodes-smcj-series-datasheet) | Transient suppressor, 28 V stand-off, 1500 W | COLDREAD 2 | generic |  |
| [BAV99](https://assets.nexperia.com/documents/data-sheet/BAV99_SER.pdf) | Two switching diodes in series | COLDREAD 9 | library | KiCad 9 names its pins K, A, K; its own drawing shows anode 1, cathode 2, middle 3, as the BAV99S and BAT54S do. The drawing is followed. |
| 1812L050/30 | Resettable fuse, 0.5 A hold, 30 V, 1812 | COLDREAD 1 | **UNCONFIRMED** | Rating chosen from the part name; the curve at cold and hot has not been read. |
| [MKDS 1,5/ 4-5,08](https://www.phoenixcontact.com/en-us/products/pcb-terminal-block-mkds-15-2-508-1715721) | Screw terminal, 4 way, 5.08 mm | COLDREAD 3 | library |  |
| [PPTC241LFBN-RC](https://www.pjrc.com/teensy/card11a_rev4_web.pdf) | Socket strip 1 x 24, 2.54 mm: one side of the Teensy 4.1 | COLDREAD 2 | confirmed | Pin order read from PJRC's card (docs/research/processor-facts.md). Row spacing 15.24 mm from PJRC's drawing. |
| generic 12 x 12 mm | Shielded inductor, 33 uH, 3 A or more | COLDREAD 1 | **UNCONFIRMED** | Value from the usual LM2596-5.0 circuit. The data sheet's selection chart has not been opened, and no maker is chosen. |
| [AO3401A](http://www.aosmd.com/pdfs/datasheet/AO3401A.pdf) | P-channel MOSFET, 30 V, 4 A | COLDREAD 1 | library |  |
| [FGD3040G2-F085](https://www.onsemi.com/pdf/datasheet/fgd3040g2-f085-d.pdf) | Ignition IGBT, 400 V self-clamped, logic-level gate, DPAK | COLDREAD 18 | **UNCONFIRMED** | Gate 1, collector tab, emitter 3 is the usual DPAK order; clamp voltage, energy and gate threshold still to be read from the data sheet. |
| [MMBTA44](https://diotec.com/request/datasheet/mmbta42.pdf) | High-voltage NPN, 400 V | COLDREAD 18 | **UNCONFIRMED** | The ignition IGBT may clamp a little above 400 V. With the base held low this part usually takes more than its 400 V open-base rating; confirm that figure. |
| [BSS84](http://assets.nexperia.com/documents/data-sheet/BSS84.pdf) | P-channel MOSFET, 50 V | COLDREAD 12 | library |  |
| [AO3400A](http://www.aosmd.com/pdfs/datasheet/AO3400A.pdf) | N-channel MOSFET, 30 V, 5.7 A | COLDREAD 1 | library |  |
| [LM2596S-5.0/NOPB](https://www.ti.com/lit/ds/symlink/lm2596.pdf) | Step-down regulator, 5 V, 3 A, 40 V input | COLDREAD 1 | library |  |
| [AMS1117-3.3](http://www.advanced-monolithic.com/pdf/ds1117.pdf) | Linear regulator, 3.3 V, 1 A | COLDREAD 1 | library |  |
| [INA180A1IDBVR](https://www.ti.com/lit/ds/symlink/ina180.pdf) | Current sense amplifier, 20 V/V | COLDREAD 18 | library |  |
| [SN74AHCT08PWR](https://www.ti.com/lit/ds/symlink/sn74ahct08.pdf) | Four AND gates, 5 V supply, 3.3 V inputs | COLDREAD 5 | **UNCONFIRMED** | The gate lock depends on this part: with its supply off, 3.3 V on an input must not feed the chip. Read that from the data sheet before anything is built. Pinout of the 7408 in the KiCad library. |
| [ADC128S102CIMT/NOPB](https://www.ti.com/lit/ds/symlink/adc128s102.pdf) | Eight-input 12-bit converter, 1 MSPS, SPI | COLDREAD 9 | **UNCONFIRMED** | Pinout taken from the KiCad symbol of the ST ADC1283, which is sold as pin-compatible. Check against the TI data sheet. |
| [SN74HC138PWR](https://www.ti.com/lit/ds/symlink/sn74hc138.pdf) | Three-to-eight decoder | COLDREAD 1 | library |  |
| [TLV9064IPWR](https://www.ti.com/lit/ds/symlink/tlv9064.pdf) | Four rail-to-rail amplifiers, 10 MHz | COLDREAD 3 | library |  |
| [SN74AHCT595PWR](https://www.ti.com/lit/ds/symlink/sn74ahct595.pdf) | Shift register with output latch, 3.3 V inputs on a 5 V supply | COLDREAD 2 | library |  |
| [LM2903DR](https://www.ti.com/lit/ds/symlink/lm2903.pdf) | Two comparators, open collector | COLDREAD 1 | library |  |
| [VNH5019A-E](https://www.st.com/resource/en/datasheet/vnh5019a-e.pdf) | Full bridge for the throttle motor, 41 V | COLDREAD 1 | library |  |
