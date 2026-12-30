//! SHA-256 against the published vectors.

use bvh_canon::sha256::{hex, Sha256};

fn digest(data: &[u8]) -> String {
    let mut hasher = Sha256::new();
    hasher.update(data);
    let out = hex(&hasher.finalize());
    core::str::from_utf8(&out).unwrap().to_string()
}

#[test]
fn the_fips_180_4_vectors_hold() {
    assert_eq!(
        digest(b""),
        "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855"
    );
    assert_eq!(
        digest(b"abc"),
        "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
    );
    assert_eq!(
        digest(b"abcdbcdecdefdefgefghfghighijhijkijkljklmklmnlmnomnopnopq"),
        "248d6a61d20638b8e5c026930c3e6039a33ce45964ff2167f6ecedd419db06c1"
    );
    assert_eq!(
        digest(b"abcdefghbcdefghicdefghijdefghijkefghijklfghijklmghijklmnhijklmnoijklmnopjklmnopqklmnopqrlmnopqrsmnopqrstnopqrstu"),
        "cf5b16a778af8380036ce59e7b0492370b249b11e8f07a51afac45037afee9d1"
    );
}

#[test]
fn the_nist_one_million_a_vector_holds() {
    let data = vec![b'a'; 1_000_000];
    assert_eq!(
        digest(&data),
        "cdc76e5c9914fb9281a1c7e284d73e67f1809a48a497200e046d39ccc7112cd0"
    );
}

#[test]
fn the_stream_is_the_same_as_the_whole() {
    let data: Vec<u8> = (0..1000u32).map(|i| (i % 251) as u8).collect();
    let whole = digest(&data);
    let mut hasher = Sha256::new();
    for chunk in data.chunks(7) {
        hasher.update(chunk);
    }
    let streamed = core::str::from_utf8(&hex(&hasher.finalize()))
        .unwrap()
        .to_string();
    assert_eq!(whole, streamed);
}
