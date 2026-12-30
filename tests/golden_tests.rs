//! The pinned goldens.
//!
//! The goldens are committed, so that a change in the reader is caught and
//! a change in the corpus upstream is caught too. They are pinned by digest
//! and by the hash of the fixture bytes; the digest covers the whole
//! canonical form, so the tree is pinned with it.
//!
//! A fixture that is not on disk is skipped, not failed: the corpus is
//! fetched, not vendored, and a reader without the corpus still gets a
//! clean test run.

use std::fs;
use std::path::{Path, PathBuf};

/// Pull a string field out of a golden file.
fn field(text: &str, key: &str) -> Option<String> {
    let needle = format!("\"{key}\":");
    let at = text.find(&needle)? + needle.len();
    let rest = text[at..].trim_start();
    let rest = rest.strip_prefix('"')?;
    let mut out = String::new();
    let mut chars = rest.chars();
    while let Some(ch) = chars.next() {
        match ch {
            '"' => return Some(out),
            '\\' => out.push(chars.next()?),
            other => out.push(other),
        }
    }
    None
}

fn lane_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).to_path_buf()
}

fn fixture_path(name: &str) -> Option<PathBuf> {
    let root = lane_root();
    [
        root.join("fixtures").join(name),
        root.join("fixtures").join("synthetic").join(name),
    ]
    .into_iter()
    .find(|candidate| candidate.exists())
}

#[test]
fn the_pinned_goldens_hold() {
    let golden_dir = lane_root().join("tests").join("golden");
    if !golden_dir.exists() {
        eprintln!("no goldens on disk; run tools/conformance.py --pin");
        return;
    }
    let mut checked = 0usize;
    let mut skipped = 0usize;
    for entry in fs::read_dir(&golden_dir).expect("the golden directory reads") {
        let entry = entry.expect("a golden entry");
        let path = entry.path();
        if path.extension().and_then(|e| e.to_str()) != Some("json") {
            continue;
        }
        let text = fs::read_to_string(&path).expect("a golden reads");
        let name = field(&text, "fixture").expect("a golden names its fixture");
        let expected_digest = field(&text, "digest").expect("a golden pins a digest");
        let expected_sha = field(&text, "sha256").expect("a golden pins a hash");

        let fixture = match fixture_path(&name) {
            Some(path) => path,
            None => {
                skipped += 1;
                eprintln!("fixture {name} is not on disk; skipped");
                continue;
            }
        };
        let bytes = fs::read(&fixture).expect("a fixture reads");

        // the corpus has not moved under the golden
        let digest = {
            let mut hasher = bvh_canon::Sha256::new();
            hasher.update(&bytes);
            let hex = bvh_canon::sha256::hex(&hasher.finalize());
            String::from_utf8(hex.to_vec()).expect("hex is ASCII")
        };
        assert_eq!(digest, expected_sha, "the bytes of {name} changed");

        let file = bvh_canon::parse(&bytes).expect("the fixture is valid");
        assert_eq!(
            file.digest_hex(),
            expected_digest,
            "the digest of {name} changed"
        );
        checked += 1;
    }
    assert!(checked + skipped > 0, "there are goldens to check");
    eprintln!("{checked} goldens checked, {skipped} skipped");
}
