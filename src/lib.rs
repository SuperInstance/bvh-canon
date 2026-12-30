//! Canonical Biovision Hierarchy: a strict reader, a byte-canonical form,
//! and a digest.
//!
//! A motion file is not a canonical thing. The same motion can be written
//! with different whitespace, different spellings of the same number,
//! different indentation, and it still is the same motion. Two tools that
//! read the same file and then disagree about what it says have no way to
//! notice. This crate fixes that by defining one canonical form of a file
//! and a digest over it, so that agreement is checkable rather than
//! assumed.
//!
//! The crate reads a file into a model, renders the model into its
//! canonical form, and hashes that form. It uses no floating point at any
//! stage: numbers are exact decimals carried as a mantissa and an exponent,
//! so that two spellings of the same value cannot produce two digests. It
//! has no dependencies, and it refuses rather than guesses: a malformed
//! file is an error value, never a panic.
//!
//! # What is canonical and what is not
//!
//! Canonical: the joint names, the channel names and their order, the
//! offsets, the frame count, the frame time, and every value.
//!
//! Not canonical: whitespace, comments that do not exist, how a number was
//! spelled (`0.500` and `0.5` are one number), and the indentation of
//! the tree. A file that differs from another only in those ways has the
//! same digest.
//!
//! # What this crate does not claim
//!
//! It does not claim that two engines will play the same motion. It says
//! nothing about units, frames per second, or what a rotation means. It
//! identifies a *file*, not a performance.
//!
//! # Example
//!
//! ```no_run
//! use bvh_canon::{digest_hex, parse};
//!
//! let bytes = std::fs::read("motion.bvh").unwrap();
//! let file = parse(&bytes).unwrap();
//! let canonical = file.canonical_json();
//! assert_eq!(canonical.len(), canonical.len());
//! println!("{}", digest_hex(&file));
//! ```

#![no_std]
#![forbid(unsafe_code)]

extern crate alloc;

#[cfg(feature = "std")]
extern crate std;

pub mod canonical;
pub mod decimal;
pub mod error;
pub mod json;
pub mod model;
pub mod parser;
pub mod sha256;

pub use crate::canonical::{
    canonical_bytes, canonical_json, canonical_tree_json, decode_canonical, digest, digest_hex,
};
pub use crate::decimal::{Decimal, DecimalError};
pub use crate::error::BvhError;
pub use crate::model::{Bvh, Channel, Motion, Node, NodeKind};
pub use crate::parser::parse;
pub use crate::sha256::{Digest, Sha256};

use alloc::string::String;

impl Bvh {
    /// Read a file from its bytes.
    pub fn parse(bytes: &[u8]) -> Result<Bvh, BvhError> {
        parser::parse(bytes)
    }

    /// The canonical form of this file.
    pub fn canonical_json(&self) -> String {
        canonical::canonical_json(self)
    }

    /// The canonical form of the hierarchy alone.
    pub fn canonical_tree_json(&self) -> String {
        canonical::canonical_tree_json(self)
    }

    /// The canonical bytes of this file.
    pub fn canonical_bytes(&self) -> alloc::vec::Vec<u8> {
        canonical::canonical_bytes(self)
    }

    /// The digest of the canonical form of this file.
    pub fn digest(&self) -> [u8; 32] {
        canonical::digest(self)
    }

    /// The digest of the canonical form of this file, as lower-case hex.
    pub fn digest_hex(&self) -> String {
        canonical::digest_hex(self)
    }
}

/// Read a file from its bytes and return the digest of its canonical form.
pub fn digest_bytes(bytes: &[u8]) -> Result<[u8; 32], BvhError> {
    Ok(canonical::digest(&parser::parse(bytes)?))
}
