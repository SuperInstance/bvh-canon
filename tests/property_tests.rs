//! Fixed-seed properties of the reader and the canonical form.
//!
//! Every generator here is seeded, so a failure is reproducible: the seed
//! is in the test, not in the machine.

mod common;

use bvh_canon::{decode_canonical, parse};
use common::{Joint, Rng, CHANNELS};

const SEED: u64 = 0x05EE_DB17_CA11;

fn skeleton(rng: &mut Rng, joints: usize) -> Vec<Joint> {
    let mut out = Vec::new();
    for index in 0..joints {
        let count = (rng.below(4) as usize).min(CHANNELS.len());
        let mut channels = Vec::new();
        for slot in 0..count {
            channels.push(
                CHANNELS[(rng.below(CHANNELS.len() as u64) as usize + slot) % CHANNELS.len()],
            );
        }
        out.push(Joint {
            name: format!("Joint{}", index),
            channels,
            end_site: rng.below(2) == 0,
        });
    }
    out
}

#[test]
fn arbitrary_bytes_are_read_or_refused_but_never_panic() {
    let mut rng = Rng::new(SEED);
    for _ in 0..20_000 {
        let length = rng.below(512) as usize;
        let bytes = rng.bytes(length);
        let _ = parse(&bytes);
    }
}

#[test]
fn mutated_files_are_read_or_refused_but_never_panic() {
    let mut rng = Rng::new(SEED ^ 0xABCD);
    let joints = skeleton(&mut rng, 4);
    let base = common::build_file(&mut rng, &joints, 2);
    for _ in 0..20_000 {
        let mut bytes = base.clone();
        for _ in 0..3 {
            if bytes.is_empty() {
                break;
            }
            let at = rng.below(bytes.len() as u64) as usize;
            match rng.below(4) {
                0 => {
                    bytes[at] = bytes[at].wrapping_add(1);
                }
                1 => {
                    bytes[at] = rng.bytes(1)[0];
                }
                2 => {
                    bytes.remove(at);
                }
                _ => {
                    bytes.insert(at, rng.bytes(1)[0]);
                }
            }
        }
        let _ = parse(&bytes);
    }
}

#[test]
fn an_accepted_file_round_trips_to_the_same_digest() {
    let mut rng = Rng::new(SEED ^ 0x1234);
    for _ in 0..500 {
        let joints = skeleton(&mut rng, 5);
        let bytes = common::build_file(&mut rng, &joints, 3);
        let file = match parse(&bytes) {
            Ok(file) => file,
            Err(_) => continue,
        };
        let canonical = file.canonical_json();
        // the canonical form is a fixed point
        let decoded = decode_canonical(&canonical).expect("the canonical form reads back");
        assert_eq!(decoded.canonical_json(), canonical);
        // and the digest survives the round trip
        assert_eq!(decoded.digest(), file.digest());
    }
}

#[test]
fn whitespace_is_not_semantic() {
    let mut rng = Rng::new(SEED ^ 0x5678);
    for _ in 0..500 {
        let joints = skeleton(&mut rng, 4);
        let bytes = common::build_file(&mut rng, &joints, 2);
        let file = match parse(&bytes) {
            Ok(file) => file,
            Err(_) => continue,
        };
        let text = String::from_utf8(bytes).expect("the generator writes text");
        let mut spaced = String::new();
        for token in text.split_whitespace() {
            spaced.push_str(token);
            spaced.push(if rng.below(2) == 0 { ' ' } else { '\n' });
            if rng.below(4) == 0 {
                spaced.push('\t');
            }
        }
        let other = parse(spaced.as_bytes()).expect("the spaced file is still valid");
        assert_eq!(other.digest(), file.digest());
    }
}

#[test]
fn how_a_number_is_spelled_is_not_semantic() {
    let mut rng = Rng::new(SEED ^ 0x9ABC);
    for _ in 0..500 {
        let joints = skeleton(&mut rng, 3);
        let bytes = common::build_file(&mut rng, &joints, 2);
        let file = match parse(&bytes) {
            Ok(file) => file,
            Err(_) => continue,
        };
        let text = String::from_utf8(bytes).expect("the generator writes text");
        let mut respelled = String::new();
        for token in text.split_whitespace() {
            respelled.push_str(&respell(token));
            respelled.push(' ');
        }
        let other = parse(respelled.as_bytes()).expect("the respelled file is still valid");
        assert_eq!(other.digest(), file.digest());
    }
}

/// Rewrite a number token into a different spelling of the same value.
///
/// Only tokens that already hold a fraction are rewritten: the frame count
/// is an integer by the contract, and a frame count of "1.0" is not a frame
/// count at all.
fn respell(token: &str) -> String {
    let is_number = !token.is_empty()
        && token.bytes().all(|b| {
            b.is_ascii_digit() || b == b'.' || b == b'-' || b == b'+' || b == b'e' || b == b'E'
        });
    if !is_number || !token.contains('.') {
        return token.to_string();
    }
    format!("{token}0")
}
