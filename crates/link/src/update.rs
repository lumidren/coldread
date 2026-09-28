//! Signed updates with rollback protection.
//!
//! An update is a header and an image. The signature covers the header, the header holds the
//! hash and length of the image, and the version must be higher than the counter kept in the
//! chip. Nothing is accepted while the engine turns.

use ed25519_dalek::{Signature, VerifyingKey};
use sha2::{Digest, Sha256};

pub const MAGIC: [u8; 4] = *b"CRUP";
/// Magic, board, version, length, SHA-256.
pub const HEADER: usize = 4 + 1 + 4 + 4 + 32;
pub const SIGNATURE: usize = 64;

/// TEST KEY ONLY. Its private half is the 32 bytes 0x42 and is known to everybody. A real board
/// must be built with another key, and `is_test_key` lets it refuse to start with this one.
pub const TEST_SECRET: [u8; 32] = [0x42; 32];

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
#[repr(u8)]
pub enum Board {
    Planner = 1,
    Safety = 2,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Refused {
    TooShort,
    NotAnUpdate,
    WrongBoard,
    WrongLength,
    BadSignature,
    BadImage,
    /// Properly signed, but not newer than what is installed.
    Rollback,
    EngineTurning,
}

/// The bytes that get signed.
pub fn header(board: Board, version: u32, image: &[u8]) -> [u8; HEADER] {
    let mut h = [0u8; HEADER];
    h[..4].copy_from_slice(&MAGIC);
    h[4] = board as u8;
    h[5..9].copy_from_slice(&version.to_le_bytes());
    h[9..13].copy_from_slice(&(image.len() as u32).to_le_bytes());
    h[13..].copy_from_slice(&Sha256::digest(image));
    h
}

/// Check `header | signature | image`. Returns the version to store as the new counter.
pub fn verify(update: &[u8], key: &VerifyingKey, board: Board, counter: u32, engine_turning: bool) -> Result<u32, Refused> {
    if engine_turning {
        return Err(Refused::EngineTurning);
    }
    if update.len() < HEADER + SIGNATURE {
        return Err(Refused::TooShort);
    }
    let (h, rest) = update.split_at(HEADER);
    let (sig, image) = rest.split_at(SIGNATURE);
    if h[..4] != MAGIC {
        return Err(Refused::NotAnUpdate);
    }
    let mut s = [0u8; SIGNATURE];
    s.copy_from_slice(sig);
    // Signature before anything else in the header is believed.
    key.verify_strict(h, &Signature::from_bytes(&s)).map_err(|_| Refused::BadSignature)?;
    if h[4] != board as u8 {
        return Err(Refused::WrongBoard);
    }
    let word = |i: usize| u32::from_le_bytes([h[i], h[i + 1], h[i + 2], h[i + 3]]);
    if word(9) as usize != image.len() {
        return Err(Refused::WrongLength);
    }
    if h[13..] != Sha256::digest(image)[..] {
        return Err(Refused::BadImage);
    }
    let version = word(5);
    if version <= counter {
        return Err(Refused::Rollback);
    }
    Ok(version)
}

pub fn is_test_key(key: &VerifyingKey) -> bool {
    ed25519_dalek::SigningKey::from_bytes(&TEST_SECRET).verifying_key() == *key
}

#[cfg(test)]
mod tests {
    use super::*;
    use ed25519_dalek::{Signer, SigningKey};

    fn pack(sk: &SigningKey, board: Board, version: u32, image: &[u8]) -> Vec<u8> {
        let h = header(board, version, image);
        let mut v = h.to_vec();
        v.extend_from_slice(&sk.sign(&h).to_bytes());
        v.extend_from_slice(image);
        v
    }

    #[test]
    fn good_accepted_old_wrong_and_foreign_refused() {
        let sk = SigningKey::from_bytes(&TEST_SECRET);
        let key = sk.verifying_key();
        assert!(is_test_key(&key));
        let image = [7u8; 300];
        let u = pack(&sk, Board::Planner, 5, &image);
        assert_eq!(verify(&u, &key, Board::Planner, 4, false), Ok(5));
        assert_eq!(verify(&u, &key, Board::Planner, 5, false), Err(Refused::Rollback));
        assert_eq!(verify(&u, &key, Board::Planner, 9, false), Err(Refused::Rollback));
        assert_eq!(verify(&u, &key, Board::Safety, 4, false), Err(Refused::WrongBoard));
        assert_eq!(verify(&u, &key, Board::Planner, 4, true), Err(Refused::EngineTurning));
        let other = SigningKey::from_bytes(&[9; 32]);
        assert_eq!(verify(&pack(&other, Board::Planner, 5, &image), &key, Board::Planner, 4, false), Err(Refused::BadSignature));
        assert_eq!(verify(&u[..40], &key, Board::Planner, 4, false), Err(Refused::TooShort));
    }

    #[test]
    fn every_single_flipped_bit_is_caught() {
        let sk = SigningKey::from_bytes(&TEST_SECRET);
        let key = sk.verifying_key();
        let u = pack(&sk, Board::Safety, 2, &[1, 2, 3, 4, 5, 6, 7, 8]);
        assert!(verify(&u, &key, Board::Safety, 1, false).is_ok());
        for i in 0..u.len() * 8 {
            let mut bad = u.clone();
            bad[i / 8] ^= 1 << (i % 8);
            assert!(verify(&bad, &key, Board::Safety, 1, false).is_err(), "bit {i}");
        }
        for n in 0..u.len() {
            assert!(verify(&u[..n], &key, Board::Safety, 1, false).is_err(), "cut to {n}");
        }
    }
}
