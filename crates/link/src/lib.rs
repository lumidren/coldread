//! Everything that reaches COLDREAD from outside the engine bay.
//!
//! CAN is treated as hostile. A frame can ask a question; there is no frame that can give an
//! order. That is a property of the types, not of a filter: the only thing a frame can turn
//! into is an [`can::Ask`], and an `Ask` has no variant that names fuel, spark or a limit.
//!
//! Updates are signed, and an older one is refused even when its signature is good.
#![cfg_attr(not(test), no_std)]
#![forbid(unsafe_code)]

pub mod can;
pub mod update;
