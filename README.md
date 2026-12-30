# bvh-canon

**Claim (falsifiable):** two independent readers of the same Biovision
Hierarchy file produce the same canonical bytes and the same SHA-256
digest, on a licensed corpus of real motion capture and on a seeded
campaign of a hundred thousand mutated files. Measured: 14 fixtures, 9 read
and agreed byte for byte, 5 refused as declared, 0 disagreements; 110,000
mutations, 0 disagreements, 0 crashes. Threshold: 0 disagreements on the
declared corpus and 0 crashes in the campaign. See RESULTS-L1.md.

## What this crate is for

A motion file is not a canonical thing. The same motion can be written with
different whitespace, with a different indentation, and with the same
number spelled four different ways, and it is still the same motion. Two
tools that read the same file and then disagree about what it says have no
way to notice. That is the problem this crate addresses, and it addresses
it narrowly: it identifies a *file*.

It does not say that two engines will play the same motion. It says nothing
about units, about frames per second, or about what a rotation means. A
digest that matched would mean two readers read the same file the same
way, nothing more. Anything stronger than that needs a different claim and
a different certificate.

## What is in the box

- a strict reader: a malformed file is an error value with a code, never a
  panic, and the rules it enforces are written down in [SPEC.md](SPEC.md);
- a canonical form: a compact JSON document with a fixed key order, in
  which the joint names, the channel order, the offsets and every value are
  kept, and the spelling of a number and the whitespace are not;
- a digest: SHA-256 over exactly those canonical bytes, and nothing else;
- a second implementation of the same contract in Python, written against
  the same document, so that agreement is evidence rather than a tautology.

The crate has no dependencies, uses no floating point at any stage, and is
`no_std` with `alloc`.

## What the canonical form keeps, and what it drops

| kept | dropped |
|---|---|
| joint names, verbatim | whitespace |
| channel names and their order | indentation |
| offsets, as exact decimals | how a number was spelled (`0.500` and `0.5` are one number) |
| frame count and frame time | the line a value was written on |
| every value, in file order | |

Channel order is semantic and is preserved exactly. The name of a joint is
semantic and is preserved exactly. Two files that differ only in what the
table above drops have the same digest.

## Numbers are exact

Every number is carried as a mantissa and an exponent, with the value
`mantissa * 10^exponent`, and the mantissa is an `i128`. No value ever
passes through a float, so `0.1` and `1e-1` cannot drift apart and
`15.70580` cannot round. The canonical text of a number is the shortest
exact spelling of the value: trailing zeros are stripped, and a zero loses
its sign.

## The corpus, and why it is fetched

The corpus is fetched, never vendored. Nothing in `fixtures/` comes from
a dataset that cannot be redistributed, and the repository carries only
the licence record: for every file, where it came from, under which
licence, with which attribution string, on which date, and with which
sha256. See [fixtures/LICENSES.md](fixtures/LICENSES.md).

```sh
python3 tools/fetch_fixtures.py     # fetch the corpus, write the licence record
python3 tools/conformance.py        # check the Rust reader against the oracle
python3 tools/fuzz_diff.py --total 110000
```

The four downloaded files are two captures from the ACCAD Open Motion
Project (CC BY 3.0), one synthetic fixture from the `bvh_anim` repository
(MIT), and one from the `polysmelt` repository (MIT No Attribution). Four
downloads, under three hundred kilobytes. Datasets that are licence-clean
but too large (100STYLE), free for research only (SFU), or of incomplete
provenance (the CMU-derived three.js example) were checked and left out,
with the reason recorded.

`fixtures/synthetic/` holds ten hand-written files that cover what the
fetched corpus does not: a joint with more than three channels, a hierarchy
eight joints deep, a second unit scale, a joint with no channel
declaration, a keyword in the wrong case, a channel name outside the table,
a truncated file, a control byte, and a name that is not ASCII.

## The second reader

`tools/oracle_bvh.py` is a second implementation of [SPEC.md](SPEC.md).
It is written against that document and against nothing else: it does not
read this crate's source and it shares no code with it. It is built in a
different shape on purpose, so that a shared mistake is unlikely: it
scans text with a regular expression where this crate scans bytes, it
walks a token list where this crate runs a byte-level lexer, and it carries
decimals as Python integers where this crate carries them as an `i128`
pair.

```sh
python3 tools/oracle_bvh.py digest    motion.bvh
python3 tools/oracle_bvh.py canonical motion.bvh
```

## What is not claimed

- That two engines play the same motion. This crate says nothing about
  engines, frames per second, or interpolation.
- That a file is well-formed in general. The reader refuses what it does
  not understand; it does not repair.
- That the corpus is representative. Four downloaded files and ten
  hand-written ones are a conformance corpus, not a survey of the format in
  the wild.
- That the digest survives a change of the format. It is a digest of a
  declared canonical form; a different canonical form is a different
  digest.

## Licence

MIT OR Apache-2.0, as the rest of the fleet.
