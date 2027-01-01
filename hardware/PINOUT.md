# Pinout

Written by `hardware/tools/build.py` from the netlist, after the layout has chosen which equal pin carries which signal. Do not edit by hand.
The firmware tables must be made from this page.

## DOUBLE: the engine, on a desk

Screw terminals, pin 1 first:

| Block | What | Wires |
|---|---|---|
| J1 | Power, 12 V | 12V `VIN`, GND `GND` |
| J2 | Outputs 1 to 6 | OUT1 `OUT1`, OUT2 `OUT2`, OUT3 `OUT3`, OUT4 `OUT4`, OUT5 `OUT5`, OUT6 `OUT6` |
| J3 | Outputs 7 to 12 | OUT7 `OUT7`, OUT8 `OUT8`, OUT9 `OUT9`, OUT10 `OUT10`, OUT11 `OUT11`, OUT12 `OUT12` |
| J4 | Outputs 13 to 18 | OUT13 `OUT13`, OUT14 `OUT14`, OUT15 `OUT15`, OUT16 `OUT16`, OUT17 `OUT17`, OUT18 `OUT18` |
| J5 | Throttle motor wires | MOT+ `ETB_A`, MOT- `ETB_B` |
| J7 | CAN | CANH `CANH`, CANL `CANL`, GND `GND` |
| J8 | Sensors 1 to 6 | AN1 `AN1`, AN2 `AN2`, AN3 `AN3`, AN4 `AN4`, AN5 `AN5`, AN6 `AN6`, 5V `V5E`, GND `GND` |
| J9 | Sensors 7 to 12 | AN7 `AN7`, AN8 `AN8`, AN9 `AN9`, AN10 `AN10`, AN11 `AN11`, AN12 `AN12`, 5V `V5E`, GND `GND` |
| J10 | Crank, cam, switches | CRK+ `CRANKP`, CRK- `CRANKN`, DIN1 `DIN1`, DIN2 `DIN2`, DIN3 `DIN3`, DIN4 `DIN4` |
| J11 | Wideband and knock | WB `WB`, RDY `WB_RDY`, KN1 `KNOCK1`, GND `GND`, KN2 `KNOCK2`, GND `GND` |

U2, Raspberry Pi Pico 2:

| Pin | Name | Net |
|---|---|---|
| 1 | GPIO0 | open |
| 2 | GPIO1 | open |
| 4 | GPIO2 | `SDA` |
| 5 | GPIO3 | `SEL_D` |
| 6 | GPIO4 | `SCL` |
| 7 | GPIO5 | `CRANK_L` |
| 9 | GPIO6 | `KN_T2` |
| 10 | GPIO7 | `SEL_OE` |
| 11 | GPIO8 | `SCK` |
| 12 | GPIO9 | `DIN_G4` |
| 14 | GPIO10 | `DIN_G3` |
| 15 | GPIO11 | `WB_RDY_L` |
| 16 | GPIO12 | `KN_T1` |
| 17 | GPIO13 | `DIN_G1` |
| 19 | GPIO14 | `SEL_LAT` |
| 20 | GPIO15 | `DIN_G2` |
| 21 | GPIO16 | `CAN_RX` |
| 22 | GPIO17 | `LED_B` |
| 24 | GPIO18 | `LED_A` |
| 25 | GPIO19 | `EYE_Q` |
| 26 | GPIO20 | `EYE_LD` |
| 27 | GPIO21 | `CAN_TX` |
| 29 | GPIO22 | `BTN` |
| 31 | GPIO26_ADC0 | `V5E_MON` |
| 32 | GPIO27_ADC1 | `VBAT_MON` |
| 34 | GPIO28_ADC2 | open |

Chips whose pins were shared out by the layout:

| Chip | Type | Signals |
|---|---|---|
| U3 | DAC7578 | 4 `DA3`, 5 `DA5`, 6 `DA2`, 7 `DA6`, 10 `DA1`, 11 `DA4`, 12 `DA8`, 13 `DA7`, 15 `SDA5`, 16 `SCL5` |
| U4 | DAC7578 | 6 `DA10`, 7 `DA9`, 10 `WB_D`, 11 `DA11`, 12 `DA12`, 15 `SDA5`, 16 `SCL5` |
| U5 | HCT4051 | 3 `AN1`, 5 `WARM1`, 9 `S0_1`, 10 `S2_1`, 11 `S1_1`, 12 `COLD1`, 13 `BWIRE`, 14 `LIVE1`, 15 `POT1` |
| U6 | HCT4051 | 1 `BWIRE`, 3 `AN2`, 9 `S2_2`, 10 `S1_2`, 11 `S0_2`, 12 `WARM2`, 13 `LIVE2`, 14 `POT2`, 15 `COLD2` |
| U7 | HCT4051 | 1 `COLD3`, 3 `AN3`, 9 `S2_3`, 10 `S1_3`, 11 `S0_3`, 12 `BWIRE`, 13 `WARM3`, 14 `LIVE3`, 15 `POT3` |
| U8 | HCT4051 | 1 `COLD4`, 3 `AN4`, 9 `S0_4`, 10 `S1_4`, 11 `S2_4`, 12 `WARM4`, 13 `LIVE4`, 14 `POT4`, 15 `BWIRE` |
| U9 | HCT4051 | 3 `AN5`, 5 `WARM5`, 9 `S2_5`, 10 `S0_5`, 11 `S1_5`, 12 `BWIRE`, 13 `COLD5`, 14 `LIVE5`, 15 `POT5` |
| U10 | HCT4051 | 1 `COLD6`, 3 `AN6`, 9 `S1_6`, 10 `S0_6`, 11 `S2_6`, 12 `WARM6`, 13 `LIVE6`, 14 `BWIRE`, 15 `POT6` |
| U11 | HCT4051 | 3 `AN7`, 5 `BWIRE`, 9 `S1_7`, 10 `S2_7`, 11 `S0_7`, 12 `WARM7`, 13 `LIVE7`, 14 `POT7`, 15 `COLD7` |
| U12 | HCT4051 | 1 `BWIRE`, 2 `COLD8`, 3 `AN8`, 9 `S1_8`, 10 `S0_8`, 11 `S2_8`, 12 `WARM8`, 13 `LIVE8`, 15 `POT8` |
| U13 | HCT4051 | 3 `AN9`, 5 `BWIRE`, 9 `S2_9`, 10 `S1_9`, 11 `S0_9`, 12 `COLD9`, 13 `WARM9`, 14 `LIVE9`, 15 `POT9` |
| U14 | HCT4051 | 1 `BWIRE`, 2 `COLD10`, 3 `AN10`, 9 `S2_10`, 10 `S1_10`, 11 `S0_10`, 12 `WARM10`, 13 `LIVE10`, 15 `POT10` |
| U15 | HCT4051 | 3 `AN11`, 5 `BWIRE`, 9 `S0_11`, 10 `S2_11`, 11 `S1_11`, 12 `WARM11`, 13 `LIVE11`, 14 `POT11`, 15 `COLD11` |
| U16 | HCT4051 | 1 `COLD12`, 2 `BWIRE`, 3 `AN12`, 9 `S2_12`, 10 `S1_12`, 11 `S0_12`, 12 `WARM12`, 13 `LIVE12`, 15 `POT12` |
| U17 | AHC595 | 1 `S0_2`, 2 `S1_2`, 3 `S1_1`, 5 `S2_2`, 6 `S2_1`, 7 `S0_1`, 9 `SEL_Q1`, 11 `SCK`, 12 `SEL_LAT`, 13 `SEL_OE`, 14 `SEL_D` |
| U18 | AHC595 | 1 `S2_3`, 2 `S0_4`, 3 `S2_4`, 4 `S0_3`, 5 `S1_4`, 6 `S2_6`, 7 `S0_6`, 9 `SEL_Q2`, 11 `SCK`, 12 `SEL_LAT`, 13 `SEL_OE`, 14 `SEL_Q1`, 15 `S1_3` |
| U19 | AHC595 | 1 `S2_5`, 2 `S0_5`, 3 `S1_5`, 4 `S1_8`, 5 `S1_7`, 6 `S0_7`, 7 `S2_7`, 9 `SEL_Q3`, 11 `SCK`, 12 `SEL_LAT`, 13 `SEL_OE`, 14 `SEL_Q2`, 15 `S1_6` |
| U20 | AHC595 | 1 `S0_8`, 2 `S2_8`, 3 `S2_9`, 4 `S1_10`, 5 `S0_10`, 6 `S0_9`, 7 `S1_9`, 9 `SEL_Q4`, 11 `SCK`, 12 `SEL_LAT`, 13 `SEL_OE`, 14 `SEL_Q3` |
| U21 | AHC595 | 1 `S2_10`, 2 `S2_12`, 3 `S0_11`, 4 `S1_11`, 5 `S2_11`, 6 `S1_12`, 7 `S0_12`, 11 `SCK`, 12 `SEL_LAT`, 13 `SEL_OE`, 14 `SEL_Q4` |
| U22 | LM2901 | 1 `EYE1`, 2 `EYE2`, 4 `VTH`, 5 `V2`, 6 `VTH`, 7 `V1`, 8 `VTH`, 9 `VE_B`, 10 `VTH`, 11 `VE_A`, 13 `EYE_A`, 14 `EYE_B` |
| U23 | LM2901 | 1 `EYE4`, 2 `EYE5`, 4 `VTH`, 5 `V5`, 6 `VTH`, 7 `V4`, 8 `VTH`, 9 `V3`, 10 `VTH`, 11 `V6`, 13 `EYE6`, 14 `EYE3` |
| U24 | LM2901 | 1 `EYE8`, 2 `EYE9`, 4 `VTH`, 5 `V9`, 6 `VTH`, 7 `V8`, 8 `VTH`, 9 `V7`, 10 `VTH`, 11 `V10`, 13 `EYE10`, 14 `EYE7` |
| U25 | LM2901 | 1 `EYE12`, 2 `EYE14`, 4 `VTH`, 5 `V14`, 6 `VTH`, 7 `V12`, 8 `VTH`, 9 `V11`, 10 `VTH`, 11 `V13`, 13 `EYE13`, 14 `EYE11` |
| U26 | LM2901 | 1 `EYE16`, 2 `EYE18`, 4 `VTH`, 5 `V18`, 6 `VTH`, 7 `V16`, 8 `VTH`, 9 `V15`, 10 `VTH`, 11 `V17`, 13 `EYE17`, 14 `EYE15` |
| U27 | LV165 | 1 `EYE_LD`, 2 `SCK`, 3 `EYE3`, 4 `EYE4`, 5 `EYE1`, 6 `EYE_B`, 9 `EYE_S1`, 11 `EYE_A`, 12 `EYE2`, 13 `EYE5`, 14 `EYE6` |
| U28 | LV165 | 1 `EYE_LD`, 2 `SCK`, 9 `EYE_S2`, 10 `EYE_S1`, 11 `EYE8`, 12 `EYE9`, 13 `EYE7`, 14 `EYE10` |
| U29 | LV165 | 1 `EYE_LD`, 2 `SCK`, 3 `EYE14`, 4 `EYE17`, 5 `EYE13`, 6 `EYE18`, 9 `EYE_Q`, 10 `EYE_S2`, 11 `EYE11`, 12 `EYE12`, 13 `EYE15`, 14 `EYE16` |
