//! Between the chips on the COLDREAD board and the pins the ECU believes in.
//!
//! The ECU thinks in volts, amperes and microseconds (`coldread_wire`). The board speaks in converter counts, shift
//! register bits and edges. This crate translates, for both processors. It holds no register address and no unsafe
//! code, so all of it runs in tests on a PC, where it is fed by a hidden engine through the same bits and counts that
//! the chips would give.
//!
//!   clever half (Teensy)    `collect` -> bytes in `queue` -> `restore` -> the ECU -> `drive`, `sink`, `limits`
//!   safety core (Pico)      `guard`
#![cfg_attr(not(test), no_std)]
#![forbid(unsafe_code)]

pub mod collect;
pub mod convert;
pub mod drive;
pub mod guard;
pub mod limits;
pub mod link;
pub mod pins;
pub mod queue;
pub mod sink;
