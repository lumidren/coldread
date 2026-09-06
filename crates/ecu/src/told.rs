//! The four things COLDREAD may be told.

/// Everything the ECU is given about the engine it is bolted to. There is nothing else:
/// no cylinder count, no firing order, no trigger pattern, no pin map, no table.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Told {
    /// Fuel type, as its stoichiometric air-fuel ratio and heating value (J/kg).
    pub afr_stoich: f32,
    pub lhv: f32,
    /// A safe rev ceiling, rpm.
    pub rev_ceiling: f32,
    /// Static flow of the injectors COLDREAD ships with, kg/s.
    pub inj_flow: f32,
}

impl Told {
    pub const PETROL_AFR: f32 = 14.7;
    pub const PETROL_LHV: f32 = 43.5e6;
    pub fn petrol(rev_ceiling: f32, inj_flow: f32) -> Told {
        Told { afr_stoich: Told::PETROL_AFR, lhv: Told::PETROL_LHV, rev_ceiling, inj_flow }
    }
}

/// Limits of the ECU's own pins. These describe the board, not the engine.
pub mod pins {
    /// Longest an output may stay closed in one go, microseconds, for a load that looks like a coil.
    pub const COIL_MAX_ON_US: u32 = 8_000;
    /// Coil primary current to charge to, amps.
    pub const COIL_TARGET_A: f32 = 6.0;
    /// Longest single injector pulse, microseconds.
    pub const INJ_MAX_ON_US: u32 = 30_000;
    /// Probe window when measuring inductance, microseconds.
    pub const PROBE_WINDOW_US: u64 = 3_000;
}
