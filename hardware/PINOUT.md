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

## COLDREAD: the engine computer

Screw terminals, pin 1 first:

| Block | What | Wires |
|---|---|---|
| J1 | Logic supply, 12 V | 12V `VIN`, GND `GND` |
| J2 | Load supply, left end | BATT `BATT`, BATT `BATT`, GND `GND`, GND `GND` |
| J3 | Load supply, right end | BATT `BATT`, BATT `BATT`, GND `GND`, GND `GND` |
| J7 | Outputs 1 to 3, each with its battery wire | BATT `BATT`, OUT3 `OUT3`, BATT `BATT`, OUT2 `OUT2`, BATT `BATT`, OUT1 `OUT1` |
| J8 | Outputs 4 to 6, each with its battery wire | BATT `BATT`, OUT6 `OUT6`, BATT `BATT`, OUT5 `OUT5`, BATT `BATT`, OUT4 `OUT4` |
| J9 | Outputs 7 to 9, each with its battery wire | BATT `BATT`, OUT9 `OUT9`, BATT `BATT`, OUT8 `OUT8`, BATT `BATT`, OUT7 `OUT7` |
| J10 | Outputs 10 to 12, each with its battery wire | BATT `BATT`, OUT12 `OUT12`, BATT `BATT`, OUT11 `OUT11`, BATT `BATT`, OUT10 `OUT10` |
| J11 | Outputs 13 to 15, each with its battery wire | BATT `BATT`, OUT15 `OUT15`, BATT `BATT`, OUT14 `OUT14`, BATT `BATT`, OUT13 `OUT13` |
| J12 | Outputs 16 to 18, each with its battery wire | BATT `BATT`, OUT18 `OUT18`, BATT `BATT`, OUT17 `OUT17`, BATT `BATT`, OUT16 `OUT16` |
| J14 | Throttle motor | MOT+ `MOTP`, MOT- `MOTN` |
| J15 | Main relay coil | 12V `VBAT`, RLY `RLY` |
| J17 | CAN | CANH `CANH`, CANL `CANL`, GND `GND` |
| J18 | Sensors 1 to 6 | AN1 `AN1`, AN2 `AN2`, AN3 `AN3`, AN4 `AN4`, AN5 `AN5`, AN6 `AN6`, 5V `+5VA`, GND `GND` |
| J19 | Sensors 7 to 12 | AN7 `AN7`, AN8 `AN8`, AN9 `AN9`, AN10 `AN10`, AN11 `AN11`, AN12 `AN12`, 5V `+5VA`, GND `GND` |
| J20 | Crank, cam, switches | CRK+ `CRANKP`, CRK- `CRANKN`, DIN1 `DIN1`, DIN2 `DIN2`, DIN3 `DIN3`, DIN4 `DIN4` |
| J21 | Wideband and knock | WB `WB`, RDY `WB_RDY`, KN1 `KNOCK1`, GND `GND`, KN2 `KNOCK2`, GND `GND` |
| J22 | Supply for sensors | 5V `+5VA`, GND `GND`, 12V `VBAT`, GND `GND` |

J4, Teensy 4.1, left row from the USB end:

| Pin | Name | Net |
|---|---|---|
| 1 | Teensy GND | `GND` |
| 2 | Teensy 0 | `CMD6` |
| 3 | Teensy 1 | `CMD14` |
| 4 | Teensy 2 | `CMD17` |
| 5 | Teensy 3 | `CMD8` |
| 6 | Teensy 4 | `CMD1` |
| 7 | Teensy 5 | `CMD3` |
| 8 | Teensy 6 | `CMD7` |
| 9 | Teensy 7 | `ETB_A` |
| 10 | Teensy 8 | `CSA1` |
| 11 | Teensy 9 | `CMD4` |
| 12 | Teensy 10 | `CMD11` |
| 13 | Teensy 11 | `MOSI` |
| 14 | Teensy 12 | `MISO` |
| 15 | Teensy 3V3 | open |
| 16 | Teensy 24 | `CMD5` |
| 17 | Teensy 25 | `CSA0` |
| 18 | Teensy 26 | `CMD10` |
| 19 | Teensy 27 | `SCAN_CK` |
| 20 | Teensy 28 | `CMD2` |
| 21 | Teensy 29 | `SCAN_LD` |
| 22 | Teensy 30 | `CMD16` |
| 23 | Teensy 31 | `CMD13` |
| 24 | Teensy 32 | `HB_T` |

J5, Teensy 4.1, right row from the USB end:

| Pin | Name | Net |
|---|---|---|
| 1 | Teensy VIN | `VTEENSY` |
| 2 | Teensy GND | `GND` |
| 3 | Teensy 3V3 | open |
| 4 | Teensy 23 | `CAN_RX` |
| 5 | Teensy 22 | `CAN_TX` |
| 6 | Teensy 21 | `CMD9` |
| 7 | Teensy 20 | `ETB_DIAG` |
| 8 | Teensy 19 | `SCL` |
| 9 | Teensy 18 | `SDA` |
| 10 | Teensy 17 | `ETB_B` |
| 11 | Teensy 16 | `CMD12` |
| 12 | Teensy 15 | `CRANK_T` |
| 13 | Teensy 14 | `CMD15` |
| 14 | Teensy 13 | `SCK` |
| 15 | Teensy GND | `GND` |
| 16 | Teensy 41 | `CMD18` |
| 17 | Teensy 40 | `CSA2` |
| 18 | Teensy 39 | `SCAN_Q` |
| 19 | Teensy 38 | `CS_EN` |
| 20 | Teensy 37 | `WB_RDYT` |
| 21 | Teensy 36 | `CMD_E` |
| 22 | Teensy 35 | `T_TX` |
| 23 | Teensy 34 | `T_RX` |
| 24 | Teensy 33 | `LED_T` |

U4, Raspberry Pi Pico 2:

| Pin | Name | Net |
|---|---|---|
| 1 | GPIO0 | `BENCH` |
| 2 | GPIO1 | `RLY_ON` |
| 4 | GPIO2 | `S_TX` |
| 5 | GPIO3 | `GATE_ON` |
| 6 | GPIO4 | `SF_OE` |
| 7 | GPIO5 | `SF_D` |
| 9 | GPIO6 | `SMOSI` |
| 10 | GPIO7 | `CRANK_S` |
| 11 | GPIO8 | `SSCK` |
| 12 | GPIO9 | `LED_S1` |
| 14 | GPIO10 | `SF_LAT` |
| 15 | GPIO11 | `SEE_LD` |
| 16 | GPIO12 | `SCS3` |
| 17 | GPIO13 | `LED_S2` |
| 19 | GPIO14 | `S_RX` |
| 20 | GPIO15 | `SEE_Q` |
| 21 | GPIO16 | `SCS4` |
| 22 | GPIO17 | `SMISO` |
| 24 | GPIO18 | `HB_S` |
| 25 | GPIO19 | `SF_CK` |
| 26 | GPIO20 | `SCS1` |
| 27 | GPIO21 | `SCS2` |
| 29 | GPIO22 | `SEE_CK` |
| 31 | GPIO26_ADC0 | `VGATE_MON` |
| 32 | GPIO27_ADC1 | `V5S_MON` |
| 34 | GPIO28_ADC2 | open |

Chips whose pins were shared out by the layout:

| Chip | Type | Signals |
|---|---|---|
| U23 | AHCT08 | 1 `SAFE2`, 2 `CMD2`, 3 `G2`, 4 `SAFE4`, 5 `CMD4`, 6 `G4`, 8 `G3`, 9 `CMD3`, 10 `SAFE3`, 11 `G1`, 12 `CMD1`, 13 `SAFE1` |
| U24 | AHCT08 | 1 `SAFE5`, 2 `CMD5`, 3 `G5`, 4 `SAFE6`, 5 `CMD6`, 6 `G6`, 8 `G7`, 9 `CMD7`, 10 `SAFE7` |
| U25 | AHCT08 | 1 `SAFE8`, 2 `CMD8`, 3 `G8`, 4 `SAFE11`, 5 `CMD11`, 6 `G11`, 8 `G9`, 9 `CMD9`, 10 `SAFE9`, 11 `G10`, 12 `CMD10`, 13 `SAFE10` |
| U26 | AHCT08 | 1 `SAFE12`, 2 `CMD12`, 3 `G12`, 4 `SAFE15`, 5 `CMD15`, 6 `G15`, 8 `G16`, 9 `CMD16`, 10 `SAFE16`, 11 `G13`, 12 `CMD13`, 13 `SAFE13` |
| U27 | AHCT08 | 1 `SAFE14`, 2 `CMD14`, 3 `G14`, 4 `SAFE_E`, 5 `CMD_E`, 6 `G_E`, 8 `G18`, 9 `CMD18`, 10 `SAFE18`, 11 `G17`, 12 `CMD17`, 13 `SAFE17` |
| U28 | AHC595 | 5 `SAFE3`, 6 `SAFE4`, 7 `SAFE2`, 9 `SF_Q1`, 11 `SF_CK`, 12 `SF_LAT`, 13 `SF_OE`, 14 `SF_D`, 15 `SAFE1` |
| U29 | AHC595 | 2 `SAFE5`, 3 `SAFE8`, 4 `SAFE9`, 5 `SAFE6`, 6 `SAFE11`, 7 `SAFE12`, 9 `SF_Q2`, 11 `SF_CK`, 12 `SF_LAT`, 13 `SF_OE`, 14 `SF_Q1`, 15 `SAFE7` |
| U30 | AHC595 | 1 `SAFE10`, 2 `SAFE_E`, 3 `SAFE14`, 4 `SAFE18`, 5 `SAFE13`, 6 `SAFE16`, 7 `SAFE15`, 11 `SF_CK`, 12 `SF_LAT`, 13 `SF_OE`, 14 `SF_Q2`, 15 `SAFE17` |
| U31 | LV165 | 1 `SEE_LD`, 2 `SEE_CK`, 9 `SEE_Q1`, 11 `CMD4`, 12 `CMD3`, 13 `CMD2`, 14 `CMD1` |
| U32 | LV165 | 1 `SEE_LD`, 2 `SEE_CK`, 4 `CMD6`, 5 `CMD11`, 6 `CMD7`, 9 `SEE_Q2`, 10 `SEE_Q1`, 11 `CMD10`, 12 `CMD8`, 13 `CMD9`, 14 `CMD5` |
| U33 | LV165 | 1 `SEE_LD`, 2 `SEE_CK`, 3 `CMD15`, 4 `CMD16`, 5 `CMD18`, 6 `CMD14`, 9 `SEE_Q`, 10 `SEE_Q2`, 11 `CMD17`, 12 `CMD_E`, 13 `CMD13`, 14 `CMD12` |
| U34 | DAC7578 | 10 `TH1`, 11 `TH6`, 12 `TH3`, 13 `TH2`, 15 `SDA`, 16 `SCL` |
| U35 | DAC7578 | 4 `TH4`, 7 `TH10`, 10 `TH8`, 11 `TH9`, 12 `TH7`, 13 `TH5`, 15 `SDA`, 16 `SCL` |
| U36 | DAC7578 | 4 `TH11`, 5 `TH16`, 6 `TH18`, 7 `TH15`, 10 `TH17`, 11 `TH14`, 12 `TH13`, 13 `TH12`, 15 `SDA`, 16 `SCL` |
| U37 | LM2901 | 1 `TRIP2`, 2 `TRIP1`, 4 `TH1`, 5 `I1`, 6 `TH2`, 7 `I2` |
| U38 | LM2901 | 1 `TRIP4`, 6 `TH4`, 7 `I4`, 8 `FLYREF`, 9 `V3`, 14 `FLY3` |
| U39 | LM2901 | 1 `TRIP9`, 2 `TRIP8`, 4 `TH8`, 5 `I8`, 6 `TH9`, 7 `I9`, 8 `FLYREF`, 9 `V7`, 10 `FLYREF`, 11 `V6`, 13 `FLY6`, 14 `FLY7` |
| U40 | LM2901 | 1 `TRIP11`, 2 `FLY12`, 4 `FLYREF`, 5 `V12`, 6 `TH11`, 7 `I11`, 8 `FLYREF`, 9 `V13`, 10 `FLYREF`, 11 `V10`, 13 `FLY10`, 14 `FLY13` |
| U41 | LM2901 | 1 `TRIP15`, 2 `TRIP14`, 4 `TH14`, 5 `I14`, 6 `TH15`, 7 `I15`, 8 `FLYREF`, 9 `V18`, 10 `FLYREF`, 11 `V16`, 13 `FLY16`, 14 `FLY18` |
| U42 | LM2901 | 1 `TRIP6`, 2 `TRIP3`, 4 `TH3`, 5 `I3`, 6 `TH6`, 7 `I6`, 8 `FLYREF`, 9 `V1`, 10 `FLYREF`, 11 `V2`, 13 `FLY2`, 14 `FLY1` |
| U43 | LM2901 | 1 `TRIP7`, 2 `TRIP5`, 4 `TH5`, 5 `I5`, 6 `TH7`, 7 `I7`, 8 `FLYREF`, 9 `V5`, 10 `FLYREF`, 11 `V4`, 13 `FLY4`, 14 `FLY5` |
| U44 | LM2901 | 1 `FLY11`, 2 `TRIP10`, 4 `TH10`, 5 `I10`, 6 `FLYREF`, 7 `V11`, 8 `FLYREF`, 9 `V9`, 10 `FLYREF`, 11 `V8`, 13 `FLY8`, 14 `FLY9` |
| U45 | LM2901 | 1 `TRIP13`, 2 `TRIP12`, 4 `TH12`, 5 `I12`, 6 `TH13`, 7 `I13`, 8 `FLYREF`, 9 `V14`, 10 `FLYREF`, 11 `V17`, 13 `FLY17`, 14 `FLY14` |
| U46 | LM2901 | 1 `TRIP18`, 2 `TRIP17`, 4 `TH17`, 5 `I17`, 6 `TH18`, 7 `I18`, 8 `TH16`, 9 `I16`, 10 `FLYREF`, 11 `V15`, 13 `FLY15`, 14 `TRIP16` |
| U47 | LV165 | 1 `SCAN_LD`, 2 `SCAN_CK`, 3 `FLY1`, 4 `TRIP6`, 5 `TRIP3`, 6 `FLY3`, 9 `SCAN_Q1`, 11 `TRIP4`, 12 `FLY2`, 13 `TRIP1`, 14 `TRIP2` |
| U48 | LV165 | 1 `SCAN_LD`, 2 `SCAN_CK`, 3 `DIN1F`, 4 `DIN2F`, 5 `DIN3F`, 6 `DIN4F`, 9 `SCAN_Q2`, 10 `SCAN_Q1`, 11 `TRIP5`, 12 `FLY5`, 13 `TRIP7`, 14 `FLY4` |
| U49 | LV165 | 1 `SCAN_LD`, 2 `SCAN_CK`, 3 `FLY11`, 4 `FLY8`, 5 `TRIP9`, 6 `FLY7`, 9 `SCAN_Q3`, 10 `SCAN_Q2`, 11 `TRIP8`, 12 `FLY6`, 13 `TRIP10`, 14 `FLY9` |
| U50 | LV165 | 1 `SCAN_LD`, 2 `SCAN_CK`, 3 `TRIP12`, 4 `FLY10`, 5 `TRIP13`, 6 `FLY12`, 9 `SCAN_Q4`, 10 `SCAN_Q3`, 11 `FLY17`, 12 `TRIP11`, 13 `FLY13`, 14 `FLY14` |
| U51 | LV165 | 1 `SCAN_LD`, 2 `SCAN_CK`, 3 `TRIP15`, 4 `FLY18`, 5 `TRIP16`, 6 `TRIP18`, 9 `SCAN_Q`, 10 `SCAN_Q4`, 11 `FLY15`, 12 `TRIP17`, 13 `FLY16`, 14 `TRIP14` |
| U52 | ADC128S102 | 1 `CS1`, 4 `I2`, 5 `KN1`, 6 `WBF`, 8 `KN2`, 9 `I3`, 10 `I4`, 11 `I1`, 14 `MOSI`, 15 `MISO`, 16 `SCK` |
| U53 | ADC128S102 | 1 `CS2`, 4 `VMB`, 5 `I6`, 6 `I5`, 7 `V5H`, 8 `I7`, 9 `I8`, 10 `VBATS`, 11 `VDIF`, 14 `MOSI`, 15 `MISO`, 16 `SCK` |
| U54 | ADC128S102 | 1 `CS3`, 4 `ANF8`, 5 `ANF10`, 6 `ANF9`, 7 `ANF7`, 8 `ANF11`, 9 `I10`, 10 `ANF12`, 11 `I9`, 14 `MOSI`, 15 `MISO`, 16 `SCK` |
| U55 | ADC128S102 | 1 `CS4`, 4 `ANF2`, 5 `ANF5`, 6 `ANF1`, 7 `ANF4`, 8 `ANF3`, 9 `I13`, 10 `I12`, 11 `I11`, 14 `MOSI`, 15 `MISO`, 16 `SCK` |
| U56 | ADC128S102 | 1 `CS5`, 4 `I15`, 5 `I14`, 6 `ANF6`, 7 `ETB_I`, 9 `I17`, 10 `I18`, 11 `I16`, 14 `MOSI`, 15 `MISO`, 16 `SCK` |
| U57 | ADC128S102 | 1 `SCS1`, 4 `KN2`, 5 `I2`, 6 `I3`, 7 `KN1`, 8 `I4`, 9 `I6`, 10 `I5`, 11 `I1`, 14 `SMOSI`, 15 `SMISO`, 16 `SSCK` |
| U58 | ADC128S102 | 1 `SCS2`, 4 `I7`, 5 `ANF8`, 6 `ANF7`, 7 `ANF2`, 8 `ANF9`, 9 `I13`, 10 `I10`, 11 `I8`, 14 `SMOSI`, 15 `SMISO`, 16 `SSCK` |
| U59 | ADC128S102 | 1 `SCS3`, 4 `ANF3`, 5 `ANF12`, 6 `ANF1`, 7 `ANF10`, 8 `ANF11`, 9 `I12`, 10 `I9`, 11 `I11`, 14 `SMOSI`, 15 `SMISO`, 16 `SSCK` |
| U60 | ADC128S102 | 1 `SCS4`, 4 `ANF4`, 5 `ANF5`, 6 `ANF6`, 7 `I18`, 8 `I16`, 9 `I17`, 10 `I15`, 11 `I14`, 14 `SMOSI`, 15 `SMISO`, 16 `SSCK` |
| U61 | HC138 | 1 `CSA0`, 2 `CSA1`, 3 `CSA2`, 4 `CS_EN`, 10 `LAT`, 11 `CS5`, 12 `CS4`, 13 `CS3`, 14 `CS2`, 15 `CS1` |
| U62 | HCT4051 | 1 `V2`, 3 `VMUX`, 4 `VBD`, 5 `V6`, 6 `MUXE1`, 9 `MUXA2`, 10 `MUXA1`, 11 `MUXA0`, 12 `V4`, 13 `V5`, 14 `V3`, 15 `V1` |
| U63 | HCT4051 | 1 `V8`, 3 `VMUX`, 5 `V10`, 6 `MUXE2`, 9 `MUXA2`, 10 `MUXA1`, 11 `MUXA0`, 12 `V12`, 13 `V11`, 14 `V9`, 15 `V7` |
| U64 | HCT4051 | 1 `V13`, 3 `VMUX`, 5 `V16`, 6 `MUXE3`, 9 `MUXA2`, 10 `MUXA1`, 11 `MUXA0`, 12 `V18`, 13 `V17`, 14 `V15`, 15 `V14` |
| U66 | AHC595 | 1 `SK2`, 2 `SK1`, 3 `SK5`, 4 `SK4`, 5 `SK6`, 6 `MUXE1`, 7 `SK7`, 9 `RQ1`, 11 `SCK`, 12 `LAT`, 14 `MOSI`, 15 `SK3` |
| U67 | AHC595 | 1 `MUXE2`, 2 `MUXA0`, 3 `MUXA2`, 4 `SK10`, 5 `SK8`, 6 `MUXA1`, 7 `SK11`, 9 `RQ2`, 11 `SCK`, 12 `LAT`, 14 `RQ1`, 15 `SK9` |
| U68 | AHC595 | 1 `SK12`, 2 `SK13`, 3 `SK18`, 4 `SK16`, 5 `MUXE3`, 6 `SK14`, 7 `SK17`, 9 `RQ3`, 11 `SCK`, 12 `LAT`, 14 `RQ2`, 15 `SK15` |
| U69 | AHCT595 | 1 `PU1`, 2 `PU2`, 4 `PU3`, 5 `PU5`, 6 `PU6`, 7 `PU4`, 9 `RQ4`, 11 `SCK`, 12 `LAT`, 14 `RQ3` |
| U70 | AHCT595 | 1 `PU11`, 2 `PU7`, 3 `PU8`, 4 `PU9`, 5 `PU10`, 6 `PU12`, 11 `SCK`, 12 `LAT`, 14 `RQ4` |
