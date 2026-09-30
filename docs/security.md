# Security and the black box

Code: `crates/link` (CAN and updates), `crates/safety` (limits), `crates/ecu/src/blackbox.rs`.

## CAN is hostile

A frame can ask a question. No frame can give an order. That is a property of the types, not of a filter: the only thing a frame can turn into is `can::Ask`, whose four variants are status, black box, doctor and identify. None names fuel, spark or a limit. The bus side is handed a copy of a few numbers and never the ECU.

A test walks every standard identifier, every length and every command byte with right and wrong marks. Exactly four shapes ask anything. A flood gets 50 answers a second and cannot silence it for good.

## Updates

An update is a header, an Ed25519 signature and an image. The header holds the board, the version, the length and the SHA-256 of the image. Accepted only if all of these hold:

- the engine is not turning;
- the signature is good, checked before anything else in the header is believed;
- it is for this board;
- the image matches its hash and length;
- the version is higher than the counter kept in the chip. A properly signed old version is refused.

Tests flip every single bit of an update and cut it at every length. All are refused.

**The key in this repo is a test key and its private half is public** (32 bytes of 0x42). `is_test_key` exists so that a real board can refuse to start with it. Where the counter and the real key live on the chip is not designed yet.

## Limits

The rev ceiling is set once, when the safety core is built. There is no function that changes a limit, and the safety core has no input from the bus.

## The black box

For every spark the planner decides, one record: what it believed (speed, pressure, air and how unsure it is of it, best-torque timing, knock ceiling, mixture, pedal), the futures it tried with cost and knock risk, the one it chose, the cycles that took, what was sent, and, one firing later, what happened against what was predicted. The last 256 are held in a fixed ring. The demo scrubs through them and puts each one into words.

It is held in memory only. It does not survive power-off yet.
