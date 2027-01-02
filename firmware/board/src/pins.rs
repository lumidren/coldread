//! Written by `hardware/tools/firmware_pins.py` from the netlist of COLDREAD. Do not edit by hand.

// The clever half: numbers printed on the Teensy.
pub const CMD: [u8; 18] = [4, 28, 5, 9, 24, 0, 6, 3, 21, 26, 10, 16, 31, 1, 14, 30, 2, 41];
pub const CMD_E: u8 = 36;
pub const ETB_A: u8 = 7;
pub const ETB_B: u8 = 17;
pub const ETB_DIAG: u8 = 20;
pub const CRANK_T: u8 = 15;
pub const WB_RDYT: u8 = 37;
pub const HB_T: u8 = 32;
pub const LED_T: u8 = 33;
pub const SCAN_LD: u8 = 29;
pub const SCAN_CK: u8 = 27;
pub const SCAN_Q: u8 = 39;
pub const CSA0: u8 = 25;
pub const CSA1: u8 = 8;
pub const CSA2: u8 = 40;
pub const CS_EN: u8 = 38;
pub const MOSI: u8 = 11;
pub const MISO: u8 = 12;
pub const SCK: u8 = 13;
pub const SDA: u8 = 18;
pub const SCL: u8 = 19;
pub const T_TX: u8 = 35;
pub const T_RX: u8 = 34;
pub const CAN_TX: u8 = 22;
pub const CAN_RX: u8 = 23;

// Scan chain of the clever half: place in the forty bits, in the order they arrive.
pub const SCAN_TRIP: [u8; 18] = [37, 36, 33, 39, 31, 34, 29, 23, 17, 21, 14, 11, 9, 4, 3, 1, 6, 0];
pub const SCAN_FLY: [u8; 18] = [35, 38, 32, 28, 30, 22, 16, 18, 20, 10, 19, 8, 13, 12, 7, 5, 15, 2];
pub const SCAN_DIN: [u8; 4] = [27, 26, 25, 24];

// Slow lines: place in the forty bits, in the order they are sent.
pub const REG_SINK: [u8; 18] = [37, 38, 39, 35, 36, 34, 32, 26, 31, 27, 24, 22, 21, 17, 23, 19, 16, 20];
pub const REG_MUX_ADDRESS: [u8; 3] = [29, 25, 28];
pub const REG_MUX_OFF: [u8; 3] = [33, 30, 18];
pub const REG_PULLUP_OFF: [u8; 12] = [14, 13, 11, 8, 10, 9, 5, 4, 3, 2, 6, 1];

// Converters of the clever half: chip times eight plus input.
pub const ADC_I: [u8; 18] = [7, 0, 5, 6, 10, 9, 12, 13, 23, 21, 31, 30, 29, 33, 32, 39, 37, 38];
pub const ADC_AN: [u8; 12] = [26, 24, 28, 27, 25, 34, 19, 16, 18, 17, 20, 22];
pub const ADC_KNOCK: [u8; 2] = [1, 4];
pub const ADC_VDIF: u8 = 15;
pub const ADC_VMB: u8 = 8;
pub const ADC_VBATS: u8 = 14;
pub const ADC_WBF: u8 = 2;
pub const ADC_ETB_I: u8 = 35;
pub const ADC_V5H: u8 = 11;

// Thresholds: converter times eight plus channel.
pub const DAC_TRIP: [u8; 18] = [7, 1, 3, 8, 9, 5, 11, 15, 13, 14, 16, 17, 19, 21, 22, 18, 23, 20];

// The divider of each output on the three analogue switches: switch times eight plus address.
pub const MUX_V: [u8; 18] = [2, 4, 1, 3, 0, 5, 10, 12, 9, 13, 8, 11, 20, 18, 17, 21, 16, 19];
pub const MUX_BATTERY: u8 = 7;

// The safety core: GPIO numbers of the Pico.
pub const SCS: [u8; 4] = [20, 21, 12, 16];
pub const CRANK_S: u8 = 7;
pub const HB_S: u8 = 18;
pub const BENCH: u8 = 0;
pub const GATE_ON: u8 = 3;
pub const RLY_ON: u8 = 1;
pub const S_TX: u8 = 2;
pub const S_RX: u8 = 14;
pub const SEE_CK: u8 = 22;
pub const SEE_LD: u8 = 11;
pub const SEE_Q: u8 = 15;
pub const SF_CK: u8 = 19;
pub const SF_D: u8 = 5;
pub const SF_LAT: u8 = 10;
pub const SF_OE: u8 = 4;
pub const SSCK: u8 = 8;
pub const SMOSI: u8 = 6;
pub const SMISO: u8 = 17;
pub const LED_S1: u8 = 9;
pub const LED_S2: u8 = 13;
pub const VGATE_MON: u8 = 26;
pub const V5S_MON: u8 = 27;

// Permissions: place in the twenty-four bits, in the order they are sent.
pub const SAFE: [u8; 18] = [23, 16, 18, 17, 13, 10, 15, 12, 11, 6, 9, 8, 2, 4, 0, 1, 7, 3];
pub const SAFE_E: u8 = 5;

// Commands read back: place in the twenty-four bits, in the order they arrive.
pub const SEE_CMD: [u8; 18] = [20, 21, 22, 23, 12, 10, 8, 14, 13, 15, 9, 4, 5, 0, 3, 2, 7, 1];
pub const SEE_CMD_E: u8 = 6;

// Converters of the safety core: chip times eight plus input.
pub const SADC_I: [u8; 18] = [7, 1, 2, 4, 6, 5, 8, 15, 22, 14, 23, 21, 13, 31, 30, 28, 29, 27];
pub const SADC_AN: [u8; 12] = [18, 11, 16, 24, 25, 26, 10, 9, 12, 19, 20, 17];
pub const SADC_KNOCK: [u8; 2] = [3, 0];

// Bus addresses of the three threshold converters, by the strap on pin 2 (TI SBAS496B, table 4).
pub const DAC_ADDRESS: [u8; 3] = [0x48, 0x4A, 0x4C];
