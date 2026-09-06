//! COLDREAD, the engine computer.
//!
//! It may be told four things (`Told`). Everything else it reads from its pins.
//! This crate does not depend on the engine simulator and must never do so.
#![cfg_attr(not(test), no_std)]
#![forbid(unsafe_code)]

pub mod crank;
pub mod math;
pub mod told;
pub mod rhythm;
