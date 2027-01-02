//! Counts to volts and amperes, from the resistors on the board.

/// Both converters run from 5 V and count to 4095.
pub const LSB_V: f32 = 5.0 / 4096.0;
/// 20 milliohm and a gain of 20.
pub const V_PER_A: f32 = 0.020 * 20.0;
/// The divider on an output and on the battery: 39 k under two 510 k.
pub const OUT_DIVIDER: f32 = 39.0 / (510.0 + 510.0 + 39.0);
/// The battery reading: 10 k under 30.1 k.
pub const BATTERY_DIVIDER: f32 = 10.0 / (30.1 + 10.0);
/// The amplifier across a load: 470 k over 10 k.
pub const LOAD_GAIN: f32 = 47.0;
/// The threshold converters run from 3.3 V.
pub const DAC_LSB_V: f32 = 3.3 / 4096.0;
/// 100 k under 10 k in front of the mixture input.
const WIDEBAND_DIVIDER: f32 = 100.0 / 110.0;
/// The throttle bridge mirrors its current, about 1 to 7000 (ST, K2), into 1.5 k.
const BRIDGE_V_PER_A: f32 = 1500.0 / 7000.0;
/// The knock amplifiers swing round 2.5 V.
const KNOCK_REST_V: f32 = 2.5;

pub fn volts(count: u16) -> f32 {
    count as f32 * LSB_V
}
pub fn amps(count: u16) -> f32 {
    volts(count) / V_PER_A
}
pub fn battery(count: u16) -> f32 {
    volts(count) / BATTERY_DIVIDER
}
pub fn wideband(count: u16) -> f32 {
    (volts(count) / WIDEBAND_DIVIDER).min(5.0)
}
pub fn knock(count: u16) -> f32 {
    ((volts(count) - KNOCK_REST_V) * 2.0).max(0.0)
}
pub fn bridge(count: u16) -> f32 {
    volts(count) / BRIDGE_V_PER_A
}
/// The threshold that trips at a current. Zero milliamperes means: never trip.
pub fn trip_code(milliamps: u16) -> u16 {
    if milliamps == 0 {
        return 4095;
    }
    ((milliamps as f32 * 0.001 * V_PER_A / DAC_LSB_V + 0.5) as u32).min(4095) as u16
}

/// The other way round, for the tests that play the board.
pub mod back {
    use super::*;
    fn count(v: f32) -> u16 {
        (v / LSB_V + 0.5).clamp(0.0, 4095.0) as u16
    }
    pub fn volts(v: f32) -> u16 {
        count(v)
    }
    pub fn amps(i: f32) -> u16 {
        count(i * V_PER_A)
    }
    pub fn battery(v: f32) -> u16 {
        count(v * BATTERY_DIVIDER)
    }
    pub fn wideband(v: f32) -> u16 {
        count(v * WIDEBAND_DIVIDER)
    }
    pub fn knock(v: f32) -> u16 {
        count(v * 0.5 + KNOCK_REST_V)
    }
    pub fn bridge(i: f32) -> u16 {
        count(i.abs() * BRIDGE_V_PER_A)
    }
}
