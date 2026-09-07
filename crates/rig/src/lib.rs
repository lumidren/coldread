//! The desk rig. The only place where the ECU and a hidden engine meet, and they
//! meet through `coldread_wire` frames that pass through `Harness` (delay and noise).

pub mod harness;
pub use harness::Harness;
