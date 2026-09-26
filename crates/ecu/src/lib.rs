//! COLDREAD, the engine computer.
//!
//! It may be told four things (`Told`). Everything else it reads from its pins.
//! This crate does not depend on the engine simulator and must never do so.
#![cfg_attr(not(test), no_std)]
#![forbid(unsafe_code)]

pub mod blackbox;
pub mod crank;
pub mod doctor;
pub mod ecu;
pub mod futures;
pub mod math;
pub mod model;
pub mod probe;
pub mod rhythm;
pub mod told;

pub use ecu::{ControlMode, Ecu, Features, Lost, Phase, Refusal, StopReason};
pub use told::Told;
