# Processor facts

Facts for the compute budget and the board layout. Checked on 2026-12-25. Every row names its source. UNVERIFIED marks anything not confirmed in a primary source. "Derived" marks arithmetic done here from sourced numbers.

Nothing here has been measured on hardware.

## Sources

| Key | Document | URL | How it was read |
|---|---|---|---|
| N1 | NXP, "i.MX RT1060 Crossover Processors for Consumer Products", data sheet IMXRT1060CEC, Rev. 4, 04/2024 | https://www.nxp.com/docs/en/nxp/data-sheets/IMXRT1060CEC.pdf | text of the PDF |
| N2 | NXP product page, i.MX RT1060 | https://www.nxp.com/products/i.MX-RT1060 | page text |
| P1 | PJRC, Teensy 4.1 Development Board page | https://www.pjrc.com/store/teensy41.html | page text |
| P2 | PJRC pinout card, front, rev 4 | https://www.pjrc.com/teensy/card11a_rev4_web.pdf | PDF text, checked by eye against the rev 3 card image shown on P1 |
| P3 | PJRC pinout card, back, rev 4 | https://www.pjrc.com/teensy/card11b_rev4_web.pdf | PDF text |
| P4 | PJRC dimension drawing | https://www.pjrc.com/teensy/dimensions_teensy41.png | image, read by eye |
| P5 | PJRC CoreMark chart on P1 | https://www.pjrc.com/store/coremark_barchart_t41_small.png | image, read by eye |
| P6 | PJRC CoreMark repository README | https://github.com/PaulStoffregen/CoreMark | page text |
| P7 | Teensy core source, `teensy4/pwm.c` | https://github.com/PaulStoffregen/cores/blob/master/teensy4/pwm.c | source text |
| P8 | PJRC, hardware serial page | https://www.pjrc.com/teensy/td_uart.html | page text |
| P9 | FlexCAN_T4 README | https://github.com/tonton81/FlexCAN_T4 | page text |
| A1 | Arm, "Cortex-M7 Processor Technical Reference Manual", r1p2, DDI 0489F | https://www.pjrc.com/teensy/DDI0489F_cortex_m7_trm.pdf (copy linked from P1). Arm's own address: https://developer.arm.com/documentation/ddi0489/f/ | text of the PDF |
| L1 | LLVM, Cortex-M7 scheduling model `ARMScheduleM7.td` | https://github.com/llvm/llvm-project/blob/main/llvm/lib/Target/ARM/ARMScheduleM7.td | source text |
| G1 | GCC, Cortex-M7 pipeline description `cortex-m7.md` | https://github.com/gcc-mirror/gcc/blob/master/gcc/config/arm/cortex-m7.md | source text |
| R1 | Raspberry Pi, "Raspberry Pi Pico 2 Datasheet", release 5, build date 03/07/2026 | https://datasheets.raspberrypi.com/pico/pico-2-datasheet.pdf (redirects to pip-assets.raspberrypi.com) | PDF text, figures read by eye |
| R2 | Raspberry Pi, Pico 2 pinout diagram | https://www.raspberrypi.com/documentation/microcontrollers/images/pico-2-r4-pinout.svg | image, read by eye |

## 1. The chip: NXP i.MX RT1062

| Fact | Value | Source |
|---|---|---|
| Core | one Arm Cortex-M7 | N1 section 1.1 |
| Maximum core frequency | 600 MHz ("operates at speeds up to 600 MHz") | N1 page 1 and section 1.1 |
| Core supply | VDD_SOC_IN 1.25 to 1.3 V in run mode "Overdrive". 1.15 to 1.3 V with the core at 528 MHz. PJRC runs 600 MHz at 1.25 V. | N1 Table 10, P1 |
| FPU | "Full featured Floating Point Unit (FPU) with support of the VFPv5 architecture" | N1 section 1.1 |
| FPU precision | 32-bit and 64-bit in hardware, as stated by PJRC ("Float point math unit, 64 & 32 bits"). The NXP data sheet text does not use the words single or double. The Arm manual says a Cortex-M7 FPU is built either single-only (FPv5-SP-D16-M) or single plus double (FPv5-DP-D16-M). | P1, A1 Table 8-1 |
| L1 cache | 32 KB instruction, 32 KB data | N1 section 1.1 |
| On-chip RAM | 1 MB. 512 KB can be configured as tightly coupled memory. | N1 page 1 |
| MPU | up to 16 regions | N1 section 1.1 |
| Part number on the Teensy 4.1 | MIMXRT1062DVJ6B on boards made after July 2021. Earlier boards have the part ending in A. | P1, "Design Changes" |
| What the part number means | DVJ6: consumer grade, junction 0 to +95 C; 196-pin MAPBGA, 12 x 12 mm, 0.8 mm pitch; 600 MHz. Last letter is silicon revision (A = A0, B = A1). | N1 Table 1 and Figure 1 |
| NXP's CoreMark figure for the chip | "3020 CoreMark/1284 DMIPS @ 600 MHz" | N2 |
| I/O supply | 3.0 to 3.6 V (NVCC_GPIO) | N1 Table 10 |

## 2. The board: Teensy 4.1

| Fact | Value | Source |
|---|---|---|
| Processor line | "ARM Cortex-M7 at 600 MHz" | P1 |
| PJRC's speed remarks | "32 bit float speed is approximately the same speed as integer math. 64 bit double precision runs at half the speed of 32 bit float." Two instructions per cycle "about 40% to 50% of the time" in integer and pointer work. These are remarks, not benchmarks. | P1, "Processor" |
| Published CoreMark | 2314 for Teensy 4.1 (bar chart). The repository lists Teensy 4.0, same chip, at 2313.57. | P5, P6 |
| Memory | 7936K flash, 1024K RAM (512K tightly coupled), 4K emulated EEPROM | P1 |
| Tightly coupled memory | "fast single cycle access to memory". "By default, allocation tries to use the ultra-fast DTCM & ITCM memory." | P1, "Processor" and "Memory" |
| Caches | "Two 32K caches, one for instructions and one for data, are used to speed up repetitive access to non-TCM memory." | P1, "Processor" |
| Cycle counter | 32-bit, counts every CPU clock at 600 MHz (`ARM_DWT_CYCCNT`) | P1, "Timing" |
| Outer rows | two rows of 24 through-holes, 48 in total. 42 are I/O (pins 0 to 41). The other 6 are VIN, three GND and two 3.3V. | P2, P4 |
| All I/O | 55 signal pins: 42 on the outer rows, 6 SD card signals, 7 bottom pads | P1, "Specifications" |
| Counts | 35 PWM, 18 analogue inputs, 8 serial, 3 SPI, 3 I2C, 3 CAN (1 with CAN FD) | P1 |
| Logic level | 3.3 V. "The pins are not 5V tolerant. Do not drive any digital pin higher than 3.3V." | P1 |
| Same warning on the card | "Do not apply more than 3.3V to any pin, except VIN & VUSB." | P3 |
| Analogue range | fixed 0 to 3.3 V. Not 5 V tolerant. Default 10 bits, hardware 12 bits, "in practice only up to 10 bits are normally usable due to noise". | P1 |
| Output drive | "recommended maximum output current is 4mA" | P1 |
| VIN | "Vin (3.6 to 5.5 volts)" on the card. The page says 5 V. VIN is joined to VUSB unless two pads on the bottom are cut. | P2, P1 |
| 3.3V pin | an output. "3.3V (250 mA max)". Not meant to receive power. | P2, P1 |
| GND | three on the outer rows | P2 |
| Current draw | about 100 mA at 600 MHz (the page words this for Teensy 4.0) | P1, "Power" |
| Core voltage | 1.25 V at 600 MHz, 1.15 V at 528 MHz and lower, 0.95 V at 24 MHz | P1, "Power" |
| Reset | "Teensy 4.1 does not have a hardware reset signal available." There is a Program pin and an On/Off pin. | P1, P3 |
| LED | pin 13 | P1 |
| Board size | 60.96 x 17.78 mm (width tolerance +/- 0.6). PCB 1.57 mm thick. USB connector overhangs the end by 0.7 mm. | P4 |
| In inches | 2.4 x 0.7 | Derived from P4 |
| Hole pitch | 2.54 mm | P4 |
| Row spacing | 15.24 mm between row centres | P4 |
| Row to long edge | 1.27 mm from the board edge to the row centre | P4 |
| Hole to short edge | 1.27 mm, if the rows are centred along the length | Derived: (60.96 - 23 x 2.54) / 2. Not dimensioned on P4. |
| Hole diameter | 0.965 mm (59 places) and 0.762 mm (6 places), finished | P1, "Dimensions" |

## 3. Cortex-M7 floating-point timing

Arm publishes no cycle counts for Cortex-M7 FPU instructions in the manual (A1). The PDF text was searched for VDIV, VSQRT, "cycles" and "latency". What A1 does say:

- "an in-order super-scalar pipeline that means many instructions can be dual-issued" (section 1.1).
- The FPU "fully supports single-precision and double-precision add, subtract, multiply, divide, multiply and accumulate, and square root operations" (section 8.2).
- Integer multiply-accumulate: "two cycle result latency and one MAC per cycle throughput" (section 1.2.1).
- Integer divide: "Single divider unit with support for operand-dependent early termination" (section 1.2.1). So divide time depends on the operands.

The best public numbers found are in the two compilers' models of this core. They are result latencies in clock cycles, written so the compiler can order instructions. They are not a guarantee from Arm.

| Operation | LLVM (L1) | GCC (G1) |
|---|---|---|
| VADD, VSUB single | 3 | 3 |
| VMUL single | 3 | 3 |
| VMLA single (multiply then add) | 6 | 6 |
| VFMA single (fused) | "latency 5 with advance of 2" | 6 |
| VDIV single | 16 | 16 |
| VSQRT single | 16 | 16 |
| VADD double | 4 | 3 |
| VMUL double | 7 | 6 |
| VMLA, VFMA double | 11 | 10 |
| VDIV, VSQRT double | 30 | 31 |
| Integer multiply | 2 | 2 |
| Integer divide | 7, issued alone | 4 |
| Load | 1, and the model sets `LoadLatency = 2` with the comment "Best case for load-use case." | 2 |
| Single-precision FP load | 1 | 2 |
| Issue width | 2 ("Dual issue for most instructions") | modelled as dual issue |
| Branch mispredict | "Mispredict cost for forward branches is 6, but 4 works better" | not stated |

Notes on the table:

- L1 comments: "The FP pipeline has a latency of 3 cycles." and "Effective scheduling latency is really 3 for nearly all FP operations, even if their true latency is higher."
- L1 models one FP unit (`M7UnitVFP`, a single resource). So at most one FP operation starts per cycle in that model.
- Neither model gives the repeat rate of VDIV or VSQRT. Whether a second divide can start before the previous one ends is UNVERIFIED.
- The two models disagree on integer divide (7 against 4) and on double precision by one cycle. Use the larger value.
- Memory access time on the real board is UNVERIFIED. P1 says code and data go to tightly coupled memory by default and that the caches serve the other memory (section 2). Code or data placed outside tightly coupled memory can miss the cache, and no figure for that cost was found.

For the budget. A cautious reading charges every FP operation its full latency and takes no credit for dual issue: 3 for add and multiply, 6 for multiply-accumulate, 16 for divide and square root, 2 for a load. Replace these with measurements from `ARM_DWT_CYCCNT` as soon as code runs on a Teensy.

## 4. Teensy 4.1 outer rows in physical order

View: component side up, USB connector at the top. Position 1 is at the USB end. Position 24 is at the SD card end. L1 faces R1 across the board, L2 faces R2, and so on.

Geometry: 2.54 mm pitch along each row, 15.24 mm between the rows (P4). Hole n is (n - 1) x 2.54 mm from hole 1.

Going round the edge anticlockwise from the USB end: GND, 0 to 12, 3.3V, 24 to 32 down the left row, then 33 to 41, GND, 13 to 23, 3.3V, GND, VIN back up the right row.

Labels are as printed on the card (P2). "PWM timer" is from the core source (P7); the card only prints "PWM". Serial pins agree with P8.

### Left row

| Pos | Pin | Analogue | PWM timer | Serial | SPI | I2C | CAN | Other on card |
|---|---|---|---|---|---|---|---|---|
| L1 | GND | | | | | | | |
| L2 | 0 | | FlexPWM1_1_X | RX1 | CS1 | | CRX2 | |
| L3 | 1 | | FlexPWM1_0_X | TX1 | MISO1 | | CTX2 | |
| L4 | 2 | | FlexPWM4_2_A | | | | | OUT2 |
| L5 | 3 | | FlexPWM4_2_B | | | | | LRCLK2 |
| L6 | 4 | | FlexPWM2_0_A | | | | | BCLK2 |
| L7 | 5 | | FlexPWM2_1_A | | | | | IN2 |
| L8 | 6 | | FlexPWM2_2_A | | | | | OUT1D |
| L9 | 7 | | FlexPWM1_3_B | RX2 | | | | OUT1A |
| L10 | 8 | | FlexPWM1_3_A | TX2 | | | | IN1 |
| L11 | 9 | | FlexPWM2_2_B | | | | | OUT1C |
| L12 | 10 | | QuadTimer1_0 | | CS | | | MQSR |
| L13 | 11 | | QuadTimer1_2 | | MOSI | | CTX1 (second position) | |
| L14 | 12 | | QuadTimer1_1 | | MISO | | | MQSL |
| L15 | 3.3V | | | | | | | |
| L16 | 24 | A10 | FlexPWM1_2_X | TX6 | | SCL2 | | |
| L17 | 25 | A11 | FlexPWM1_3_X | RX6 | | SDA2 | | |
| L18 | 26 | A12 | | | MOSI1 | | | |
| L19 | 27 | A13 | | | SCK1 | | | |
| L20 | 28 | | FlexPWM3_1_B | RX7 | | | | |
| L21 | 29 | | FlexPWM3_1_A | TX7 | | | | |
| L22 | 30 | | | | | | CRX3 | |
| L23 | 31 | | | | | | CTX3 | |
| L24 | 32 | | | | | | | OUT1B |

### Right row

| Pos | Pin | Analogue | PWM timer | Serial | SPI | I2C | CAN | Other on card |
|---|---|---|---|---|---|---|---|---|
| R1 | VIN | | | | | | | 3.6 to 5.5 V |
| R2 | GND | | | | | | | |
| R3 | 3.3V | | | | | | | 250 mA max |
| R4 | 23 | A9 | FlexPWM4_1_A | | | | CRX1 | MCLK1 |
| R5 | 22 | A8 | FlexPWM4_0_A | | | | CTX1 | |
| R6 | 21 | A7 | | RX5 | | | | BCLK1 |
| R7 | 20 | A6 | | TX5 | | | | LRCLK1 |
| R8 | 19 | A5 | QuadTimer3_0 | | | SCL | | |
| R9 | 18 | A4 | QuadTimer3_1 | | | SDA | | |
| R10 | 17 | A3 | | TX4 | | SDA1 | | |
| R11 | 16 | A2 | | RX4 | | SCL1 | | |
| R12 | 15 | A1 | QuadTimer3_3 | RX3 | | | | S/PDIF IN |
| R13 | 14 | A0 | QuadTimer3_2 | TX3 | | | | S/PDIF OUT |
| R14 | 13 | | QuadTimer2_0 | | SCK | | | LED |
| R15 | GND | | | | | | | |
| R16 | 41 | A17 | | | | | | |
| R17 | 40 | A16 | | | | | | |
| R18 | 39 | A15 | | | MISO1 (second position) | | | OUT1A |
| R19 | 38 | A14 | | | CS1 (second position) | | | IN1 |
| R20 | 37 | | FlexPWM2_3_B | | CS | | | |
| R21 | 36 | | FlexPWM2_3_A | | CS | | | |
| R22 | 35 | | | TX8 | | | | |
| R23 | 34 | | | RX8 | | | | |
| R24 | 33 | | FlexPWM2_0_B | | | | | MCLK2 |

### Summary by function

| Function | Pins on the outer rows | Source |
|---|---|---|
| Analogue inputs (18) | A0 to A9 on pins 14 to 23. A10 to A13 on pins 24 to 27. A14 to A17 on pins 38 to 41. | P2 |
| FlexPWM outputs (19) | 0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 22, 23, 24, 25, 28, 29, 33, 36, 37 | P7 |
| QuadTimer PWM outputs (8) | 10, 11, 12, 13, 14, 15, 18, 19 | P7 |
| No PWM | 16, 17, 20, 21, 26, 27, 30, 31, 32, 34, 35, 38, 39, 40, 41 | P7, P2 |
| FlexPWM pins that share a submodule, so share a frequency | (7, 8, 25), (4, 33), (6, 9), (36, 37), (28, 29), (2, 3). Pins 0, 1, 5, 22, 23 and 24 each have their own on the outer rows. | P7 |
| CAN1 | CRX1 on 23, CTX1 on 22. CTX1 is also printed on 11. | P2 |
| CAN2 | CRX2 on 0, CTX2 on 1 | P2 |
| CAN3 | CRX3 on 30, CTX3 on 31 | P2 |
| CAN FD | one of the three buses (P1). P9 says "on Teensy 4.0, only CAN3 supports FD". Not stated for 4.1 by name: UNVERIFIED, same chip. | P1, P9 |
| SPI | CS 10, MOSI 11, MISO 12, SCK 13. CS is also printed on 36 and 37. | P2 |
| SPI1 | MOSI1 26, SCK1 27, MISO1 on 1 and 39, CS1 on 0 and 38 | P2 |
| Serial1 to Serial8 (RX, TX) | (0, 1), (7, 8), (15, 14), (16, 17), (21, 20), (25, 24), (28, 29), (34, 35) | P2, P8 |
| I2C | SCL 19, SDA 18. SCL1 16, SDA1 17. SCL2 24, SDA2 25. | P2 |
| CAN transceiver | not on the board. "A CAN transceiver chip must be added". | P1 |

Not on the outer rows (P3): pins 42 to 47 are the SD card socket, pins 48 to 54 are bottom pads for memory chips, and there are inner pins for VUSB, On/Off, Program, GND, 3.3V, VBAT, USB host (5 pins) and Ethernet (6 pins).

One mismatch inside PJRC's material. The "PWM Timers" list on P1 names pins 53 and 41 as PWM. The card (P2, P3) and the core source (P7) give PWM to 51 and 54 instead, and none to 41. P1 itself notes that cards printed before September 2021 wrongly showed PWM on pin 53. The tables above follow P7.

## 5. Raspberry Pi Pico 2

| Fact | Value | Source |
|---|---|---|
| Chip | RP2350A with 4 MB flash on the board | R1 section 1 |
| Cores | "Dual Cortex-M33 or Hazard3 processors at up to 150 MHz" | R1 section 1 |
| RAM | 520 kB SRAM | R1 section 1 |
| Board size | 51 x 21 mm, 1 mm thick | R1 section 3 |
| Pins | 40, on a 2.54 mm (0.1 inch) grid, 1 mm holes, also castellated | R1 section 3 |
| Castellation pitch | 2.54 mm. The castellations are the same 40 pins. | R1 sections 1 and 3 |
| Row spacing | 17.78 mm between the two pin rows | R1 Figure 3 |
| Pin 1 to pin 20 along a row, centre to centre | 48.26 mm | R1 Figure 3. Agrees with 19 x 2.54. |
| Mounting holes | four, 2.1 mm (+/- 0.05), 11.4 mm apart across the board | R1 section 3 and Figure 3 |
| I/O voltage | fixed at 3.3 V | R1 section 5.2 |
| GPIO on the pins | 26: GPIO0 to GPIO22 digital only, GPIO26 to GPIO28 digital or ADC | R1 section 5.2 |
| ADC | 12-bit, 500 ksps. Three inputs on the pins. A fourth channel (GPIO29, ADC3) measures VSYS/3 on the board. | R1 sections 1 and 3.1 |
| ADC input limit | must not exceed the 3.3 V rail by more than about 300 mV. These pins leak into the rail if the chip is unpowered. | R1 section 5.2 |
| Used on the board, not on pins | GPIO23 power-save control, GPIO24 VBUS sense, GPIO25 LED, GPIO29 VSYS/3 | R1 section 3.1 |
| Operating temperature | -20 to 85 C including self-heating. Recommended ambient maximum 70 C. | R1 section 3.3 |
| Debug | 3-pin SWD header: SWCLK, GND, SWDIO | R1 section 5.8, R2 |

### Power and control pins

| Pin | Name | What the data sheet says | Source |
|---|---|---|---|
| 40 | VBUS | micro-USB input, nominally 5 V (5 V +/- 10 %) | R1 sections 3.1, 3.3 |
| 39 | VSYS | main system input, 1.8 V to 5.5 V. Fed from VBUS through a Schottky diode. | R1 sections 3.1, 5.4 |
| 37 | 3V3_EN | regulator enable, pulled up to VSYS by 100 kilohm. Short low to turn the 3.3 V off, which also unpowers the chip. | R1 section 3.1 |
| 36 | 3V3 | 3.3 V from the on-board regulator. May power external circuits; keep the load under 300 mA. | R1 section 3.1 |
| 35 | ADC_VREF | ADC supply and reference, the 3.3 V rail through a filter (201 ohm into 2.2 uF). An external reference may be connected. | R1 sections 3.1, 5.3 |
| 33 | AGND | ground reference for GPIO26 to GPIO29. May be tied to digital ground if ADC accuracy does not matter. | R1 section 3.1 |
| 30 | RUN | chip enable with an on-chip pull-up of about 50 kilohm. Short low to reset the RP2350. | R1 section 3.1 |

### Pins 1 to 40

Pin 1 is at the top left with the USB connector up. Pins 1 to 20 run down the left edge. Pins 21 to 40 run up the right edge, so pin 40 is at the top right (R2).

| Pin | Name | Functions on the diagram | Pin | Name | Functions on the diagram |
|---|---|---|---|---|---|
| 1 | GP0 | UART0 TX, I2C0 SDA, SPI0 RX | 40 | VBUS | power |
| 2 | GP1 | UART0 RX, I2C0 SCL, SPI0 CSn | 39 | VSYS | power |
| 3 | GND | | 38 | GND | |
| 4 | GP2 | I2C1 SDA, SPI0 SCK | 37 | 3V3_EN | system control |
| 5 | GP3 | I2C1 SCL, SPI0 TX | 36 | 3V3(OUT) | power |
| 6 | GP4 | UART1 TX, I2C0 SDA, SPI0 RX | 35 | ADC_VREF | ADC |
| 7 | GP5 | UART1 RX, I2C0 SCL, SPI0 CSn | 34 | GP28 | ADC2 |
| 8 | GND | | 33 | AGND | ground |
| 9 | GP6 | I2C1 SDA, SPI0 SCK | 32 | GP27 | ADC1, I2C1 SCL |
| 10 | GP7 | I2C1 SCL, SPI0 TX | 31 | GP26 | ADC0, I2C1 SDA |
| 11 | GP8 | UART1 TX, I2C0 SDA, SPI1 RX | 30 | RUN | system control |
| 12 | GP9 | UART1 RX, I2C0 SCL, SPI1 CSn | 29 | GP22 | |
| 13 | GND | | 28 | GND | |
| 14 | GP10 | I2C1 SDA, SPI1 SCK | 27 | GP21 | I2C0 SCL |
| 15 | GP11 | I2C1 SCL, SPI1 TX | 26 | GP20 | I2C0 SDA |
| 16 | GP12 | UART0 TX, I2C0 SDA, SPI1 RX | 25 | GP19 | SPI0 TX, I2C1 SCL |
| 17 | GP13 | UART0 RX, I2C0 SCL, SPI1 CSn | 24 | GP18 | SPI0 SCK, I2C1 SDA |
| 18 | GND | | 23 | GND | |
| 19 | GP14 | I2C1 SDA, SPI1 SCK | 22 | GP17 | SPI0 CSn, I2C0 SCL, UART0 RX |
| 20 | GP15 | I2C1 SCL, SPI1 TX | 21 | GP16 | SPI0 RX, I2C0 SDA, UART0 TX |

Each row of this table is one pair of pins that face each other across the board. All GP pins are also GPIO, PIO and PWM (R2 legend). Ground pins: 3, 8, 13, 18, 23, 28, 38, plus AGND on 33.

### Surface-mount footprint, as printed in R1 Figure 5

Read by eye from the figure. Use the official footprint file for layout and treat these as a cross-check.

| Dimension | Value (mm) | Note |
|---|---|---|
| Across the outer ends of the two pad rows | 22.58 | printed |
| Across the inner ends of the two pad rows | 16.18 | printed |
| Pad overhang past the 21 mm board edge | 0.79 | printed. Agrees with (22.58 - 21) / 2. |
| Pad length | 3.2 | Derived: (22.58 - 16.18) / 2 |
| Along a row, over the pads | 49.86 | printed |
| Pad end radius | 0.8 | printed as R0.8 |
| Pad width | 1.6 | Derived: 49.86 - 48.26. UNVERIFIED against the footprint file. |
| Test points | 1.5 x 1.5 mm, 0.3 mm corner radius | printed note |

## 6. Open points

- Double precision on the RT1062 FPU rests on PJRC's page, not on a sentence in the NXP data sheet.
- No official cycle counts for Cortex-M7 FPU instructions were found. Section 3 uses compiler models.
- The repeat rate of VDIV and VSQRT is UNVERIFIED.
- Which CAN bus has CAN FD on the Teensy 4.1 is UNVERIFIED by name.
- The 1.27 mm end margin of the Teensy rows is derived, not dimensioned.
- The Pico 2 pad sizes are derived from a figure.
- The RP2350 data sheet itself was not opened. Its FPU, and the Cortex-M33 timing, are not covered here.
- Real timing on a Teensy is pending.
