//! The opponent.
//!
//! A petrol engine simulator that the ECU can only reach through pins
//! (`coldread_wire::EcuOut` in, `coldread_wire::EcuIn` out). The ECU crate does
//! not depend on this crate and a test in the workspace enforces that.
//!
//! Everything in here is simulation. No number that comes out of it is a
//! measurement of a real engine.

pub mod engine;
pub mod rng;
pub mod spec;

pub use engine::{Counters, CylTruth, Engine, Gas, Human, Truth};
pub use rng::Rng;
pub use spec::*;
