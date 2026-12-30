# bvh-canon/1 — the canonical Biovision Hierarchy contract

This file is the *only* shared artifact between the Rust implementation
(`bvh-canon`, `src/`) and the independent Python oracle
(`tools/oracle_bvh.py`). Both are written against this document and against
nothing else: the oracle does not read the Rust source, and the Rust crate
does not read the oracle.

Two readers of the same bytes must produce the same canonical bytes and the
same digest. That is the whole claim of this lane, and this document is what
makes it checkable.

## 1. Vocabulary

A **token** is a maximal run of non-whitespace bytes, except that `{` and `}`
are always tokens on their own. Whitespace is space, tab, CR and LF.

A **word** is a token that is not a brace.

Keywords are **case-sensitive** and must appear exactly as written here:

| Keyword | Where it may appear |
|---|---|
| `HIERARCHY` | optional, once, before `ROOT` |
| `ROOT` | once, at the top level |
| `JOINT` | inside a `ROOT` or `JOINT` block |
| `End` `Site` | two words, inside a `ROOT` or `JOINT` block |
| `OFFSET` | once per block that has an offset |
| `CHANNELS` | once per `ROOT`, optional in a `JOINT` |
| `MOTION` | once, after the hierarchy |
| `Frames:` | once, after `MOTION` |
| `Frame` `Time:` | once, after `Frames:` |

A joint name may be any word, including one that spells a keyword
(`test_simple.bvh` has a joint literally named `End`). A name is taken
verbatim: case, spacing inside the token, and non-ASCII characters are
preserved.

### 1.1 The channel table

A `CHANNELS` count is followed by exactly that many channel names, each of
which must be one of these nine words, spelled exactly:

`Xposition`, `Yposition`, `Zposition`,
`Xrotation`, `Yrotation`, `Zrotation`,
`Xscale`, `Yscale`, `Zscale`.

Any other channel word is an error. The table is closed on purpose: a file
whose channel names are outside it is not a file this lane has an opinion
about.

## 2. Grammar

```text
file        := [ "HIERARCHY" ] hierarchy motion
hierarchy   := "ROOT" name "{" root_body "}"
root_body   := "OFFSET" num num num
                "CHANNELS" count channel_name{count}
                child*
joint_body  := "OFFSET" num num num
                [ "CHANNELS" count channel_name{count} ]
                child*
child       := "JOINT" name "{" joint_body "}"
             | "End" "Site" "{" "OFFSET" num num num "}"
motion      := "MOTION" "Frames:" uint "Frame" "Time:" num data
data        := num{frames * total_channels}
```

Rules, all of them load-bearing:

1. The input must be valid UTF-8. A byte below `0x20` that is not tab, CR
   or LF is an error. Both are properties of the whole file rather than of
   a position in it, and both are checked before the structure is read: a
   file that is not UTF-8 is `E_ENCODING`, and a file that holds a control
   byte is `E_CONTROL`, whatever else is also wrong with it.
2. `OFFSET` takes exactly three numbers. A `ROOT` and a `JOINT` have
   exactly one `OFFSET`; an `End Site` has exactly one `OFFSET` and
   nothing else.
3. `ROOT` must have a `CHANNELS` declaration with a count of at least 1
   and at most 9.
4. A `JOINT` may omit `CHANNELS`. An omitted declaration means zero
   channels — declared, not silently inferred: the canonical form of a joint
   without a declaration and of a joint with `CHANNELS 0` is the same
   zero-channel joint.
5. A joint may have at most 9 channels.
6. The block order is `OFFSET`, then `CHANNELS`, then children. A second
   `OFFSET` or a second `CHANNELS` in one block is an error.
7. An `End Site` block holds an `OFFSET` and nothing else: no channels, no
   children.
8. Nesting depth is at most 64 blocks.
9. `Frames:` is a non-negative integer no larger than 1 000 000.
10. `Frame Time:` is a number no smaller than 0.
11. The data section holds exactly `frames * total_channels` numbers, where
    `total_channels` is the sum of the channel counts of every node in
    tree order (root first, then children in file order). Fewer or more is
    an error.
12. Nothing may follow the data section except whitespace.
13. The layout of the data across lines is not checked: a frame's values may
    be split across lines. What is checked is the count.

## 3. Numbers

A number is parsed by exact integer arithmetic. **No floating point is used
anywhere in this lane**, in either implementation, at any stage.

Accepted syntax: an optional `+` or `-`, at least one digit, an optional
fraction (`.` followed by at least one digit), and an optional decimal
exponent (`e` or `E`, optional sign, at least one digit). Nothing else:
no `inf`, no `nan`, no hexadecimal, no digit grouping.

A number is carried as a pair `(mantissa, exponent)` with the value

```text
value = mantissa * 10^exponent
```

where `mantissa` is an `i128` and `exponent` is an `i32`. The mantissa
must fit in `i128` and the exponent must lie in `[-60, 60]`; outside that
the number is an error, not a rounded value.

### 3.1 Canonical number text

The canonical text of a number is derived from the pair, and is the only
number text this lane ever writes:

1. If the mantissa is zero, the text is `0`. A negative zero loses its
   sign.
2. Otherwise, trailing zeros are stripped from the mantissa, raising the
   exponent by one for each zero stripped, until the mantissa no longer
   ends in zero.
3. If the exponent is now non-negative, the text is the decimal digits of
   the mantissa followed by that many `0` characters.
4. If the exponent is negative, let `f = -exponent`. The mantissa's digits
   are split `f` places from the right. If the mantissa has fewer than
   `f` digits, the text is `0.` followed by `f` minus that many zeros
   followed by the digits. Otherwise the text is the leading part, a
   `.`, and the trailing part.
5. A negative mantissa is written with a leading `-`.

Worked examples (input, canonical text):

| input | canonical |
|---|---|
| `0.0000` | `0` |
| `-0.0000` | `0` |
| `15.70580` | `15.7058` |
| `-3.64953` | `-3.64953` |
| `90` | `90` |
| `0.5` | `0.5` |
| `0.50` | `0.5` |
| `3.0` | `3` |
| `1e-3` | `0.001` |
| `1.5E2` | `150` |

Two files that differ only in how a number is written therefore have the
same canonical form, and two files that differ only in whitespace, in
keyword-free layout, or in the spelling of a decimal have the same digest.
What is *not* insensitive: the order of channels, the order of children, the
names, the counts, and the values themselves.

## 4. Canonical form

The canonical form of a parsed file is a UTF-8 JSON document, written
compactly: no space outside of strings, keys in the order given below,
arrays in the order given below.

```json
{"format":"bvh-canon/v1","tree":{...},"motion":{...}}
```

A node is one of

```json
{"kind":"ROOT","name":"root","offset":[0,0,0],"channels":["Xposition"],"children":[...]}
{"kind":"JOINT","name":"lowerback","offset":[0,0,0],"channels":["Zrotation"],"children":[...]}
{"kind":"END","offset":[0,0,0]}
```

and the motion section is

```json
{"frames":7200,"frame_time":0.008333,"values":[0,0,0,...]}
```

* `kind` is one of the three strings above.
* `name` is the joint name, verbatim, for `ROOT` and `JOINT`. An
  `END` node has no name.
* `offset` is the three canonical number texts, as JSON numbers.
* `channels` is the channel names in file order, verbatim.
* `children` is the child nodes in file order.
* `values` is every frame's data, flattened in the order the file stores
  it: for each frame, for each node in tree order, for each channel of that
  node, one value.

Strings are JSON strings with the escaping table: `"` becomes `\"`, `\`
becomes `\\`, `\b`, `\f`, `\n`, `\r`, `\t` take their short
escapes, any other byte below `0x20` becomes `\u00XX` with lower-case hex
digits, and every other character is written as itself in UTF-8.

The **tree-only** canonical form is the same document without the motion
section and with `"format":"bvh-canon/v1-tree"`. It is used for pinned
goldens; it is not digested.

## 5. Digest

The digest is SHA-256 (FIPS 180-4) over the UTF-8 bytes of the full
canonical form, and nothing else. Two readers that agree on the canonical
form agree on the digest; a reader that disagrees on any byte of the
canonical form disagrees on the digest with overwhelming probability.

The canonical form is a fixed point: decoding a canonical form and
re-encoding it must reproduce the same bytes and the same digest. This is
the property the fuzz campaign checks on every accepted input.

## 6. Errors

A reader refuses with one of these codes. The code set is closed.

| code | meaning |
|---|---|
| `E_ENCODING` | not valid UTF-8 |
| `E_CONTROL` | a control byte that is not tab, CR or LF |
| `E_NUMBER` | a number that is not in the accepted syntax |
| `E_NUMBER_RANGE` | a number outside the representable range |
| `E_KEYWORD` | a word where a keyword was required |
| `E_NAME` | a name that is missing or is a brace |
| `E_STRUCTURE` | a block that does not match the grammar, including a closing brace that is not there |
| `E_DEPTH` | nesting deeper than 64 blocks |
| `E_CHANNEL_TYPE` | a channel name outside the table |
| `E_CHANNEL_COUNT` | a channel count outside 0..=9 |
| `E_FRAMES` | a frame count that is negative or above 1 000 000 |
| `E_FRAME_TIME` | a negative frame time |
| `E_DATA_COUNT` | the data section is not exactly frames * channels numbers |
| `E_TRAILING` | something follows the data section |
| `E_EOF` | the input ended in the middle of a declaration |
| `E_OP` | a malformed mutation line (the harness only) |

## 7. Harness glue: the mutation language

The differential fuzzer needs both readers to look at the *same* bytes. The
mutation itself is therefore shared harness glue, not parser logic: it is
specified here so that the two implementations cannot drift on it.

A **base** is a byte string. A **mutation** is a comma-separated list of
operations applied to the base in order. Positions are taken modulo the
current length of the buffer; a count is taken modulo
`len + 1`.

| operation | effect |
|---|---|
| `f<pos>` | flip the byte at `pos` (XOR with `0xFF`) |
| `s<pos>:<hex>` | set the byte at `pos` to `<hex>` |
| `i<pos>:<hex>` | insert the bytes `<hex>` before `pos` |
| `d<pos>:<n>` | delete `n` bytes at `pos` |
| `r<pos>:<n>:<hex>` | replace `n` bytes at `pos` with `<hex>` |
| `t<n>` | truncate the buffer to `n` bytes |

`<hex>` is an even number of lower-case hex digits. The fuzzer writes one
mutation per line and reads one result per line from each reader.

## 8. The agreement protocol

For a corpus file, both readers must produce the same canonical bytes and
the same digest. Any disagreement that is not a resolved specification
ambiguity is a lane failure, and it is reported as one; it is never
smoothed over by normalising either side.

For a mutated file the protocol is narrower, and is stated here so that it
cannot be widened after the fact:

* **agree** — both readers accept and their digests are equal.
* **reject** — both readers refuse. Their error codes may differ; the code
  pair is recorded, not adjudicated. (In the campaign that ended the run
  the two readers named the same refusal in every case; the codes are still
  recorded, because the protocol does not rely on them agreeing.)
* **disagreement** — one reader accepts and the other refuses, or both
  accept with different digests. This is a kill.

The oracle must never raise an uncaught exception on any input. An input
that makes the oracle raise is counted as an oracle crash and is a kill.
