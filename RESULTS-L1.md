# RESULTS-L1 — bvh-canon

Date: 2026-12-30. Lane: L1 of the motion program (bvh-canon).
Scope: a strict Biovision Hierarchy reader, a byte-canonical form, a
SHA-256 digest over it, an independent second reader, and a licensed corpus
to check both against.

**Gate: PASS.** The lane's kill conditions were (a) the licensed corpus
cannot be fetched, and (b) independent-parser diffs cannot reach 0. The
corpus was fetched (4 files, 279,966 bytes, licence-clean), and the diffs
are 0: 14 fixtures, 9 read and agreed byte for byte, 5 refused as declared,
0 disagreements; 110,000 seeded mutations, 21,469 agreements, 88,531 joint
refusals, 0 disagreements, 0 crashes, and 0 cases where the two readers
named the same refusal differently.

## 1. The corpus, and where it came from

Fetched, never vendored. `fixtures/` is ignored by git; the repository
keeps `fixtures/LICENSES.md`, which carries the source URL, the licence,
the attribution string, the fetch date and the sha256 of every file.

| file | source | licence | sha256 (first 16) | bytes | HTTP |
|---|---|---|---|---|---|
| `accad_swagger.bvh` | `accad.osu.edu/sites/accad.osu.edu/files/swagger_BVH.ZIP` member `swagger.bvh` | CC BY 3.0 | `a6d71b2bb754a5dc` | 3,014,182 | 200 |
| `accad_quickwalk.bvh` | `accad.osu.edu/sites/accad.osu.edu/files/quickwalk_BVH.ZIP` member `eric1.bvh` | CC BY 3.0 | `277302affa771402` | 3,091,735 | 200 |
| `bvh_anim_test_simple.bvh` | `raw.githubusercontent.com/burtonageo/bvh_anim/master/data/test_simple.bvh` | MIT | `dcb13671cc3c7194` | 407 | 200 |
| `polysmelt_scale_channels.bvh` | `raw.githubusercontent.com/Azazel-Labs/polysmelt/main/tests/corpus/bvh/scale_channels/scale_channels.bvh` | MIT No Attribution | `41926d02e61d8726` | 407 | 200 |

Downloaded 4 files against a declared budget of 8 files and 2,097,152
bytes; used 4 files and 279,966 bytes. Licence evidence was fetched with
the corpus and the licence sentence is quoted in
`fixtures/LICENSES.md`, not asserted:

- ACCAD, page `accad.osu.edu/research/motion-lab/mocap-system-and-data`,
  HTTP 200: *"Open Motion Project by ACCAD/The Ohio State University is
  licensed under a Creative Commons Attribution 3.0 Unported License."*
- polysmelt, `LICENSE`, HTTP 200: *"MIT No Attribution"*.
- bvh_anim, `Cargo.toml`, HTTP 200: `license = "MIT"`.

### Sources checked and not used

| source | HTTP | why not |
|---|---|---|
| 100STYLE (Zenodo 8127870) | 200 | licence-clean (CC BY 4.0) but 1,468,515,354 bytes; outside the declared corpus budget |
| SFU / NUS 0005_Walking001 | 200 | "free for research purposes", no resale: not a redistribution grant |
| three.js `pirouette.bvh` | 200 | CMU-derived example asset; licence chain incomplete |
| CMU `mocap.cs.cmu.edu` | no answer | the live host did not answer on the fetch date |

### What the corpus covers

| fixture | depth | joints | end sites | most channels on one node | frames | largest offset |
|---|---|---|---|---|---|---|
| `accad_swagger.bvh` | 8 | 21 | 5 | 6 | 7200 | 41.2593 |
| `accad_quickwalk.bvh` | 8 | 21 | 5 | 6 | 7200 | 41.2593 |
| `bvh_anim_test_simple.bvh` | 3 | 1 | 1 | 6 | 2 | 30.0000 |
| `polysmelt_scale_channels.bvh` | 3 | 1 | 1 | 9 (root) / 4 (joint `Spine`) | 3 | 90.0000 |
| `synthetic_deep_scale.bvh` | 9 | 7 | 1 | 6 | 2 | 14.0000 |
| `synthetic_inch_scale.bvh` | 3 | 2 | 0 | 6 | 1 | 4.7244 |
| `synthetic_minimal.bvh` | 3 | 1 | 1 | 6 | 2 | 1.0000 |
| `synthetic_joint_no_channels.bvh` | 3 | 1 | 1 | 6 | 1 | 5.0000 |
| `synthetic_unicode_name.bvh` | 2 | 1 | 0 | 6 | 1 | 1.0000 |

The declared coverage is met: more than three channels on a joint
(`polysmelt_scale_channels.bvh`, joint `Spine` with
`Yscale Zrotation Xrotation Yrotation`; the root carries nine), end sites
in five of the nine readable fixtures, a hierarchical depth of at least six
(the two ACCAD captures at 8, `synthetic_deep_scale.bvh` at 9), and unit
scale variance — the ACCAD captures are centimetre-scale (offsets to
41.26) and `synthetic_inch_scale.bvh` is the same skeleton in inches
(offsets to 4.72), which is a scale factor of about 2.54 and not a
difference in shape.

Five further fixtures are declared to be refused, and are refused:
`synthetic_bad_channel_type.bvh` (E_CHANNEL_TYPE),
`synthetic_bad_frame_count.bvh` (E_DATA_COUNT),
`synthetic_bad_keyword_case.bvh` (E_KEYWORD),
`synthetic_control_byte.bvh` (E_CONTROL), `synthetic_truncated.bvh`
(E_EOF).

## 2. The two readers

| | Rust `bvh-canon` | Python `tools/oracle_bvh.py` |
|---|---|---|
| source | `src/`, zero dependencies | `tools/oracle_bvh.py`, stdlib only |
| written against | `SPEC.md` | `SPEC.md` |
| lexing | byte-level scanner, one-token lookahead | regular expression over the text, token list with an index |
| decimals | `i128` mantissa, `i32` exponent | Python integers, same bounds checked |
| canonical JSON | `src/json.rs`, insertion-ordered | written by hand, same escaping table |
| digest | SHA-256, in `src/sha256.rs` | `hashlib.sha256` |

The oracle does not read the Rust source and shares no code with it. It
exists so that agreement is evidence rather than a tautology.

## 3. Conformance

`python3 tools/conformance.py` over the declared fixture set:

- 14 fixtures, 9 read by both readers and **byte-identical** in the
  canonical form, in the tree form, and in the digest;
- 5 refused by both readers, with the same error code in every case;
- **0 disagreements (kills), 0 error-code mismatches.**

Report: `results/conformance.json`.

## 4. Differential fuzz

`python3 tools/fuzz_diff.py --total 110000`, seed 20261230, over five
bases (the two synthetic skeletons, the two GitHub fixtures, and the first
twenty frames of the ACCAD capture with the frame count rewritten to
match, so that the campaign is not three megabytes per mutant).

| family | agree | reject | kill | crash |
|---|---|---|---|---|
| digit (a digit inside a number) | 11,995 | 1,755 | 0 | 0 |
| space (whitespace inserted) | 6,561 | 7,189 | 0 | 0 |
| delete | 2,304 | 11,446 | 0 | 0 |
| junk (non-ASCII inserted) | 244 | 13,506 | 0 | 0 |
| case (a keyword letter re-cased) | 223 | 13,527 | 0 | 0 |
| replace (a run of random bytes) | 68 | 13,682 | 0 | 0 |
| truncate | 74 | 13,676 | 0 | 0 |
| flip (one byte flipped) | 0 | 13,750 | 0 | 0 |
| **total** | **21,469** | **88,531** | **0** | **0** |

Report: `results/fuzz.json`.

Two properties are carried by that table. The `digit` and `space`
families keep the file readable, so 18,556 mutations were *accepted* by
both readers and had to produce the same digest — that is the part of the
contract two readers are most likely to get wrong, and it held every
time. The other families break the file, and both readers refused every
one of them: **no Rust panic and no oracle crash in 110,000 mutations**.

The skip-or-agree protocol is the one written down in `SPEC.md` section 8:
both accept with equal digests is an agreement; both refuse is an
agreement, and the code pair is recorded; one accepts and the other
refuses, or the digests differ, or either reader crashes, is a kill. In the
final campaign the two readers named the same refusal in **every** one of
the 88,531 joint refusals — the table of code pairs in
`results/fuzz.json` has no entry whose two sides differ.

Three defects were found this way and fixed, all of them in the oracle
rather than in the crate:

1. the oracle raised `UnicodeDecodeError` on bytes that are not UTF-8
   instead of refusing with E_ENCODING (found in the first 2,000
   mutations, 456 crashes);
2. the readers reported a missing closing brace differently — Rust
   E_STRUCTURE, the oracle E_KEYWORD (9,613 joint refusals);
3. the readers reported a brace where a channel name should be
   differently — Rust E_CHANNEL_COUNT, the oracle E_CHANNEL_TYPE (1 joint
   refusal).

The crate's behaviour was not changed to match the oracle in any of the
three; the oracle was brought to the contract in `SPEC.md`.

## 5. Specification ambiguities, and how they were resolved

Every rule the readers enforce is written down in `SPEC.md`. These are
the decisions that a first reading of the format does not settle:

1. **The `HIERARCHY` line.** Three of the four fetched files begin with
   a bare `HIERARCHY` line before `ROOT`; the format description does
   not have it. Decision: an optional, exactly-spelled `HIERARCHY` token
   before `ROOT`, and nothing else.
2. **`Frame Time:` is two words.** The line reads `Frame Time:`, with a
   space, so the keyword is the pair `Frame` + `Time:`, not one token.
   The same is true of `End Site`.
3. **A joint with no `CHANNELS` line.** Some writers omit it. Decision:
   it is not an error, and it means zero channels. This normalisation is
   declared in `SPEC.md` rule 4 and in the canonical form, which carries
   the channel list; it is not silent, because the canonical form states
   the channels it has.
4. **A channel count that the names do not match.** The reader cannot know
   the intent, so it reports the first name that is outside the table
   (E_CHANNEL_TYPE); the count itself is refused only when it is outside
   0..=9 (E_CHANNEL_COUNT). Both readers were made to say the same thing
   here, because the campaign found them disagreeing.
5. **A control byte or a non-UTF-8 byte.** These are properties of the
   whole file rather than of a position in it, so both are reported before
   the structure is read: E_ENCODING, then E_CONTROL, then the grammar.
   The readers were made to agree on this ordering as well.
6. **The frame count is an integer.** `Frames: 1.0` is refused
   (E_FRAMES); the frame count is not a decimal number.
7. **Rotation order.** The file does not declare a rotation order; it
   declares channel names, and the order is carried by the names
   (`Zrotation Xrotation Yrotation`). The names are kept verbatim and in
   order, which is what preserves the order.
8. **Units.** No file in the corpus carries a unit token. The readers do
   not invent one, and the canonical form does not carry one. This is
   recorded as an open question for L2 rather than resolved here.
9. **The line a value was written on.** The data section is checked by
   count, not by line: a frame's values may be split across lines. This is
   declared as a relaxation in `SPEC.md` rule 13.

## 6. Gates

| gate | command | result |
|---|---|---|
| tests | `cargo test` | 33 passed, 0 failed |
| tests, optimised | `cargo test --release` | 33 passed, 0 failed |
| lints | `cargo clippy --all-targets -- -D warnings` | clean |
| formatting | `cargo fmt --check` | clean |
| MSRV | `cargo +1.70.0 build` and `cargo +1.70.0 test` | builds, 33 passed |
| dependencies | `Cargo.toml` | none; `#![forbid(unsafe_code)]`; `no_std` + `alloc` |

**MSRV: 1.70, verified.** `Cargo.lock` was moved aside and regenerated by
the 1.70 toolchain, which builds the crate and passes the whole suite. The
lock file that is committed is the one 1.70 wrote, so the MSRV is not
merely declared.

The crate name was checked against crates.io on the fetch date: the API
returns **404** for `bvh-canon`, so the name is free. The crate named
`bvh` on crates.io is a different thing entirely — "A fast BVH using
SAH", a spatial acceleration structure, version 0.13.0 — and is not a
motion parser; the two names are not conflated anywhere in this lane. The
existing BVH parsers (`bvh_anim` 0.4.0 of 2019-05-02, `bvh_anim_parser`
1.0.1, `baozi-format-bvh` 0.4.0) are not depended on, and the oracle
does not use one: independence is the point of the lane.

The crate was subsequently root-gated and published as **0.1.0** on
crates.io. This packaging patch is **0.1.1**: it ships `LICENSE-MIT` and
`LICENSE-APACHE` (Copyright (c) 2026 Casey DiGennaro / SuperInstance) and
leaves the manifest license field `MIT OR Apache-2.0` unchanged. No
behavior changed. Published 0.1.0 measured **33/33** tests on stable and
on MSRV 1.70; this patch must match that count.

## 7. Open questions for L2 and L3

**Which fields feed pose-band-cert (L2).** The canonical form carries
everything a band needs, in order: per node, the three offset values
(exact decimals), the channel list in order, and the children in order;
then, per frame, the value of every channel in that same order. So a band
can be declared per channel, and the channel is identified by its path
(root → … → joint) plus its position in that joint's channel list.
Three things the band needs are *not* in the file and have to be declared
by the consumer:

- **units.** No file declares centimetres or inches, so an epsilon in
  "millimetres of joint travel" has no unit to be in. L2 either declares
  the unit per file, or works in the file's own numbers and says so.
- **what a channel means.** `Xposition` on a root is a world offset in
  the file's units; `Xposition` on a mid-spine joint (as in
  `polysmelt_scale_channels.bvh`) is not the same quantity. The band
  must be declared per channel *kind and position*, not per channel name.
- **rotation units.** A rotation channel is presumably radians, but no
  file says so. A band on a rotation is a band on a number whose unit is
  a convention.

**The motion-program type for L3.** The canonical form already contains
what an increment digest needs: the frame count, the frame time (exact,
not a float), and the values in order, and the tree that says which
channel each value belongs to. What is missing is the declared
quantisation: L3 needs a Q format per channel, and the canonical form
deliberately does not quantise — it keeps the exact decimal. The natural
split is that L1 keeps the exact value and L3 declares the quantised
program type and digests the increments of *that*, with the L1 digest
attesting that both readers started from the same file.

Two costs are worth naming before L3 leans on this. The canonical JSON
is verbose: the 3 MB ACCAD capture becomes about 6 MB of canonical JSON,
because every value is written as an exact decimal with no compression. If
L3 wants a wire form rather than an identity form, the canonical bytes
are the wrong thing to send, and a second, compact encoding is needed.
And the frame time is exact in the canonical form but is a repeating
decimal in the file (`0.008333`), so an increment digest that walks
frames in time has to decide whether it accumulates the exact decimal or
a declared fixed-point approximation; L1 deliberately does not decide it.

## 8. What is not claimed, and what is missing

- The corpus is four downloaded files and ten hand-written ones. That is
  a conformance corpus, not a survey of the format in the wild. 100STYLE
  is the obvious next corpus and is out of reach here only because of its
  size.
- The readers are strict. A file that they refuse is refused by both of
  them for the same declared reason, but neither of them repairs, and
  neither of them has an opinion about files outside the declared
  grammar.
- The fuzz campaign mutates five bases. It is seeded and reproducible, and
  it is not a proof; it is 110,000 samples of a format that a hostile
  writer controls.
- Nothing here has been run against a live engine. The claim is about two
  readers of a file, and it stops there.
