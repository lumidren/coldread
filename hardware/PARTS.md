# Parts

Written by `hardware/tools/build.py` from `hardware/tools/design.py`. Do not edit by hand.

- **confirmed**: the pinout was read from the maker's own document.
- **library**: pinout and footprint are those of the KiCad 9 library. The maker's document named here has not been read.
- **generic**: any part of this value, size and rating.
- **UNCONFIRMED**: something must be checked before anything is ordered. The note says what.

Every footprint is a KiCad 9 library file, copied unchanged into `hardware/coldread.pretty`.

| Part | What | On | Status | Note |
|---|---|---|---|---|
| generic | Electrolytic capacitor, 100 uF, 50 V, 10 x 10.5 mm | DOUBLE 1, COLDREAD 4 | generic |  |
| [B340A-13-F](https://www.diodes.com/assets/Datasheets/ds30891.pdf) | Schottky diode, 40 V, 3 A | DOUBLE 2, COLDREAD 5 | confirmed | Read DS30891: SMA case, 40 V, 3 A, 0.5 V at most. An SS34 was planned; Vishay makes it in the larger SMC case, which does not fit these pads. |
| [SMBJ28A](https://www.littelfuse.com/assetdocs/tvs-diodes-smbj-series-datasheet) | Transient suppressor, 28 V stand-off, 600 W | DOUBLE 1 | generic |  |
| generic | LED, green, 0805 | DOUBLE 1, COLDREAD 3 | generic |  |
| generic | LED, amber, 0805 | DOUBLE 1, COLDREAD 1 | generic |  |
| generic | LED, red, 0805 | DOUBLE 1, COLDREAD 2 | generic |  |
| [MF-MSMF110/33X](https://www.bourns.com/docs/Product-Datasheets/mfmsmf.pdf) | Resettable fuse, 1.1 A hold, 33 V, 1812 | DOUBLE 1, COLDREAD 1 | confirmed | Read the Bourns MF-MSMF table: 1.10 A hold, 2.20 A trip, 33 V. The 2 A parts of this size stop at 16 V. |
| [MKDS 1,5/ 2-5,08](https://www.phoenixcontact.com/en-us/products/pcb-terminal-block-mkds-15-2-508-1715721) | Screw terminal, 2 way, 5.08 mm | DOUBLE 2, COLDREAD 3 | library |  |
| [MKDS 1,5/ 6-5,08](https://www.phoenixcontact.com/en-us/products/pcb-terminal-block-mkds-15-2-508-1715721) | Screw terminal, 6 way, 5.08 mm | DOUBLE 5, COLDREAD 8 | library |  |
| generic | Pin header 1 x 2, 2.54 mm | DOUBLE 1, COLDREAD 3 | generic |  |
| [MKDS 1,5/ 3-5,08](https://www.phoenixcontact.com/en-us/products/pcb-terminal-block-mkds-15-2-508-1715721) | Screw terminal, 3 way, 5.08 mm | DOUBLE 1, COLDREAD 1 | library |  |
| [MKDS 1,5/ 8-5,08](https://www.phoenixcontact.com/en-us/products/pcb-terminal-block-mkds-15-2-508-1715721) | Screw terminal, 8 way, 5.08 mm | DOUBLE 2, COLDREAD 2 | library |  |
| [BSS138](https://www.diodes.com/assets/Datasheets/ds30144.pdf) | N-channel MOSFET, 50 V, on at 3.3 V | DOUBLE 2 | confirmed | Pinout read from DS30144 Rev. 25. |
| [2N7002](https://www.diodes.com/assets/Datasheets/ds11303.pdf) | N-channel MOSFET, 60 V | DOUBLE 4, COLDREAD 2 | confirmed | Pinout read from DS11303 Rev. 33. |
| [CAY16 series](https://www.bourns.com/docs/Product-Datasheets/CAY16.pdf) | Four resistors, convex ends | DOUBLE 14, COLDREAD 19 | generic |  |
| [TL3342F160QG](https://www.e-switch.com/product-catalog/tact/product-lines/tl3342-series-tact-switch) | Push button | DOUBLE 1 | library |  |
| [L78M05CDT-TR](https://www.st.com/resource/en/datasheet/l78m.pdf) | Linear regulator, 5 V, 0.5 A, 35 V input | DOUBLE 1, COLDREAD 1 | confirmed | Read DS0425 Rev 24: DPAK input, ground tab, output; 35 V at most. |
| [SC1631](https://datasheets.raspberrypi.com/pico/pico-2-datasheet.pdf) | Raspberry Pi Pico 2, soldered flat by its castellated edges | DOUBLE 1, COLDREAD 1 | confirmed | Pinout read from the maker's data sheet (docs/research/processor-facts.md). The footprint is the KiCad one for the first Pico. |
| [DAC7578SPWR](https://www.ti.com/lit/ds/symlink/dac7578.pdf) | Eight 12-bit converters, voltage output, I2C | DOUBLE 2, COLDREAD 3 | confirmed | Read SBAS496B: three-state address pin; the bus needs 0.7 of the supply, so these run from 3.3 V on COLDREAD and through level shifters on DOUBLE. |
| [CD74HCT4051PWR](https://www.ti.com/lit/ds/symlink/cd74hct4051.pdf) | Eight-to-one analogue switch | DOUBLE 12, COLDREAD 3 | confirmed | Pinout read from SCHS122O. |
| [SN74AHC595PWR](https://www.ti.com/lit/ds/symlink/sn74ahc595.pdf) | Shift register with output latch | DOUBLE 5, COLDREAD 6 | confirmed | Pinout read from SCLS373N. |
| [LM2901BIPWR](https://www.ti.com/lit/ds/symlink/lm2901.pdf) | Four comparators, open collector, 3.5 mV offset | DOUBLE 5, COLDREAD 10 | confirmed | Read SLCS006Z. The B version: 3.5 mV at most at 25 C, 5.5 mV over temperature. The plain LM2901 allows 15 mV, more than a third of the 40 mV that 100 mA makes. |
| [SN74LV165APWR](https://www.ti.com/lit/ds/symlink/sn74lv165a.pdf) | Parallel-in shift register | DOUBLE 3, COLDREAD 8 | confirmed | Read SCLS402R: inputs take 5.5 V, and the chip may be unpowered while they are driven. |
| [SN74AHCT1G125DBVR](https://www.ti.com/lit/ds/symlink/sn74ahct1g125.pdf) | One buffer, 5 V out from 3.3 V in | DOUBLE 1 | confirmed | Pinout read from SCLS378P. |
| [TJA1051T/3](https://www.nxp.com/docs/en/data-sheet/TJA1051.pdf) | CAN transceiver with a 3.3 V logic supply | DOUBLE 1, COLDREAD 1 | library |  |
| generic | Electrolytic capacitor, 330 uF, 16 V, low ESR, 10 x 10.5 mm | COLDREAD 1 | generic |  |
| [SMCJ28A](https://www.littelfuse.com/assetdocs/tvs-diodes-smcj-series-datasheet) | Transient suppressor, 28 V stand-off, 1500 W | COLDREAD 2 | generic |  |
| [BAV99](https://diodes.com/datasheet/download/BAV99.pdf) | Two switching diodes in series | COLDREAD 9 | confirmed | Read the Diodes drawing: anode 1, cathode 2, middle 3. KiCad 9 names the pins K, A, K; its own drawing is right and its names are not. |
| [MF-MSMF050/30X](https://www.bourns.com/docs/Product-Datasheets/mfmsmf.pdf) | Resettable fuse, 0.5 A hold, 30 V, 1812 | COLDREAD 1 | confirmed | Read the Bourns MF-MSMF table: 0.50 A hold, 1.00 A trip, 30 V. |
| [MKDS 1,5/ 4-5,08](https://www.phoenixcontact.com/en-us/products/pcb-terminal-block-mkds-15-2-508-1715721) | Screw terminal, 4 way, 5.08 mm | COLDREAD 3 | library |  |
| [PPTC241LFBN-RC](https://www.pjrc.com/teensy/card11a_rev4_web.pdf) | Socket strip 1 x 24, 2.54 mm: one side of the Teensy 4.1 | COLDREAD 2 | confirmed | Pin order read from PJRC's card (docs/research/processor-facts.md). Row spacing 15.24 mm from PJRC's drawing. |
| generic 12 x 12 mm | Shielded inductor, 33 uH, 3 A or more | COLDREAD 1 | generic | 33 uH and 3.5 A is the data sheet's choice for most LM2596 designs. No maker is chosen. |
| [AO3401A](https://www.aosmd.com/res/datasheets/AO3401A.pdf) | P-channel MOSFET, 30 V, 4 A | COLDREAD 1 | confirmed | Pinout read from Rev 3.1: 12 V at most on the gate, on at 2.5 V. |
| [STGD18N40LZT4](https://www.st.com/resource/en/datasheet/stgd18n40lzt4.pdf) | Ignition IGBT, clamps itself at 360 to 420 V, logic-level gate, DPAK | COLDREAD 18 | confirmed | Read DS13627 Rev 1: gate 1, collector 2 and tab, emitter 3; clamp 360 to 420 V; 1.35 V typical at 10 A and a 4.5 V gate; 180 mJ at 150 C; 1.6 k and 16 k inside the gate. |
| [FMMT459TA](https://www.diodes.com/assets/Datasheets/FMMT459.pdf) | High-voltage NPN, 500 V with the base held low | COLDREAD 18 | confirmed | Read DS33089 Rev. 7: 500 V collector to base and with the base held low, so it stays above the IGBT clamp of 420 V. An MMBTA44 was planned and would not have: 400 V (Diotec, 2026-01-08). |
| [BSS84](https://diodes.com/datasheet/download/BSS84.pdf) | P-channel MOSFET, 50 V | COLDREAD 12 | confirmed | Pinout read from the Diodes data sheet, May 2026. |
| [AO3400A](https://www.aosmd.com/res/datasheets/AO3400A.pdf) | N-channel MOSFET, 30 V, 5.7 A | COLDREAD 1 | confirmed | Pinout read from Rev 3.1: 12 V at most on the gate, on at 2.5 V. |
| [LM2596S-5.0/NOPB](https://www.ti.com/lit/ds/symlink/lm2596.pdf) | Step-down regulator, 5 V, 3 A, 40 V input | COLDREAD 1 | confirmed | Read SNVS124G: pinout; 33 uH and a 3.5 A coil for most designs; 82 to 820 uF of low-ESR electrolytic at the output. |
| [AMS1117-3.3](http://www.advanced-monolithic.com/pdf/ds1117.pdf) | Linear regulator, 3.3 V, 1 A | COLDREAD 1 | library |  |
| [INA180A1IDBVR](https://www.ti.com/lit/ds/symlink/ina180.pdf) | Current sense amplifier, 20 V/V | COLDREAD 18 | confirmed | Read SBOS741H: pinout A, 20 V/V, 350 kHz, 150 uV of offset at most with the input at ground. |
| [SN74AHCT08PWR](https://www.ti.com/lit/ds/symlink/sn74ahct08.pdf) | Four AND gates, 5 V supply, 3.3 V inputs | COLDREAD 5 | confirmed | Read SCLS237P: "The inputs are high impedance when VCC = 0 V", up to 7 V. The gate lock depends on that. |
| [ADC128S102CIMT/NOPB](https://www.ti.com/lit/ds/symlink/adc128s102.pdf) | Eight-input 12-bit converter, 1 MSPS, SPI | COLDREAD 9 | confirmed | Read SNAS298G: pinout as the KiCad symbol of the ST ADC1283 says; the output lets go while its select is high; the analogue supply wants 1 uF and 0.1 uF. |
| [SN74HC138PWR](https://www.ti.com/lit/ds/symlink/sn74hc138.pdf) | Three-to-eight decoder | COLDREAD 1 | confirmed | Pinout read from SCLS107G. |
| [TLV9064IPWR](https://www.ti.com/lit/ds/symlink/tlv9064.pdf) | Four rail-to-rail amplifiers, 10 MHz | COLDREAD 3 | confirmed | Pinout read from SBOS839N. |
| [SN74AHCT595PWR](https://www.ti.com/lit/ds/symlink/sn74ahct595.pdf) | Shift register with output latch, 3.3 V inputs on a 5 V supply | COLDREAD 2 | confirmed | Pinout read from SCLS374Q. |
| [LM2903DR](https://www.ti.com/lit/ds/symlink/lm2903.pdf) | Two comparators, open collector | COLDREAD 1 | confirmed | Pinout read from SLCS005AH. |
| [VNH5019A-E](https://www.st.com/resource/en/datasheet/vnh5019a-e.pdf) | Full bridge for the throttle motor, 41 V | COLDREAD 1 | confirmed | Read DocID15701 Rev 11: pinout, 2.1 V input threshold, sense ratio about 7000. |
