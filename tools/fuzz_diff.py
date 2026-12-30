#!/usr/bin/env python3
"""fuzz_diff.py - a seeded byte-mutation campaign across two readers.

The Rust reader and the independent oracle are shown the *same* mutated
bytes, and the campaign asks of each mutant one question: do the two
readers agree?

The protocol is pre-registered in SPEC.md section 8:

  * agree      - both accept, and their digests are equal.
  * reject     - both refuse.  Their error codes may differ; the code pair
                  is recorded, not adjudicated.
  * disagreement - one accepts and the other refuses, or both accept with
                  different digests, or either reader crashes.  This is a
                  kill.

A Rust panic and an oracle crash are both kills.  They are counted, not
hidden: the readers report them as CRASH lines so that the campaign can
finish and the count can be read off.

The mutation families are chosen so that the campaign is not only a pile of
rejections.  The "digit" and "space" families keep the file readable, so
they exercise the part of the contract that two readers are most likely to
get wrong: how a number is spelled, and that whitespace is not semantic.

Usage
    python3 tools/fuzz_diff.py --total 110000
    python3 tools/fuzz_diff.py --total 2000 --seed 7

Stdlib only.  No cargo publish, no git, no modification of the fixtures.
"""

import argparse
import hashlib
import json
import os
import random
import re
import subprocess
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
LANE = os.path.dirname(HERE)
FIXTURES = os.path.join(LANE, "fixtures")
WORK = os.path.join(LANE, ".fuzz-work")
RESULTS = os.path.join(LANE, "results")
RUST_BIN = os.path.join(LANE, "target", "release", "bvh-canon")
ORACLE = os.path.join(HERE, "oracle_bvh.py")

NUMBER_RE = re.compile(rb"[-+]?[0-9]+(\.[0-9]+)?([eE][-+]?[0-9]+)?")
KEYWORD_RE = re.compile(rb"ROOT|JOINT|OFFSET|CHANNELS|MOTION|Frames:|Frame|Time:|End|Site")

FAMILIES = ("digit", "space", "case", "flip", "truncate", "junk", "delete", "replace")


def base_files():
    """The bases the campaign mutates."""
    bases = []
    synthetic = os.path.join(FIXTURES, "synthetic")
    for name, count in (
        ("synthetic_minimal.bvh", 30000),
        ("synthetic_deep_scale.bvh", 25000),
        ("bvh_anim_test_simple.bvh", 25000),
        ("polysmelt_scale_channels.bvh", 25000),
    ):
        path = os.path.join(synthetic, name)
        if not os.path.exists(path):
            path = os.path.join(FIXTURES, name)
        if os.path.exists(path):
            bases.append((path, count))
    trimmed = trimmed_accad()
    if trimmed is not None:
        bases.append((trimmed, 5000))
    return bases


def trimmed_accad(frames=20):
    """A small base cut from the ACCAD capture.

    The full capture is three megabytes and seven thousand frames; parsing
    it a hundred thousand times is a waste of time that proves nothing. The
    trimmed base keeps the header and the first twenty frames, and the
    frame count is rewritten to match, so that the base is a valid file.
    """
    source = os.path.join(FIXTURES, "accad_swagger.bvh")
    if not os.path.exists(source):
        return None
    os.makedirs(WORK, exist_ok=True)
    dest = os.path.join(WORK, "accad_swagger_%df.bvh" % frames)
    with open(source, "rb") as handle:
        lines = handle.read().split(b"\n")
    out = []
    data_left = frames
    in_data = False
    for line in lines:
        if line.startswith(b"Frames:"):
            out.append(b"Frames: " + str(frames).encode("ascii"))
            in_data = True
            continue
        if in_data:
            if data_left <= 0:
                break
            out.append(line)
            data_left -= 1
            continue
        out.append(line)
    payload = b"\n".join(out) + b"\n"
    with open(dest, "wb") as handle:
        handle.write(payload)
    return dest


def make_mutation(base, rng, family):
    """Build one mutation line for a family."""
    if not base:
        return "t0"
    size = len(base)
    if family == "digit":
        matches = list(NUMBER_RE.finditer(base))
        if not matches:
            return "f%d" % rng.randrange(size)
        match = matches[rng.randrange(len(matches))]
        digits = [i for i in range(match.start(), match.end()) if chr(base[i]).isdigit()]
        if not digits:
            return "f%d" % rng.randrange(size)
        pos = digits[rng.randrange(len(digits))]
        old = base[pos]
        new = rng.choice([d for d in b"0123456789" if d != old])
        return "s%d:%02x" % (pos, new)
    if family == "space":
        pos = rng.randrange(size + 1)
        return "i%d:%02x" % (pos, rng.choice([0x20, 0x09, 0x0A, 0x0D]))
    if family == "case":
        matches = list(KEYWORD_RE.finditer(base))
        if not matches:
            return "f%d" % rng.randrange(size)
        match = matches[rng.randrange(len(matches))]
        letters = [i for i in range(match.start(), match.end()) if chr(base[i]).isalpha()]
        if not letters:
            return "f%d" % rng.randrange(size)
        pos = letters[rng.randrange(len(letters))]
        byte = base[pos]
        flipped = byte ^ 0x20 if chr(byte).isalpha() else byte
        return "s%d:%02x" % (pos, flipped)
    if family == "flip":
        return "f%d" % rng.randrange(size)
    if family == "truncate":
        return "t%d" % rng.randrange(size + 1)
    if family == "junk":
        pos = rng.randrange(size + 1)
        payload = rng.choice(["c3a9", "e4b880", "f09f9880", "00", "0c", "7f"])
        return "i%d:%s" % (pos, payload)
    if family == "delete":
        pos = rng.randrange(size)
        return "d%d:%d" % (pos, rng.randrange(1, 8))
    if family == "replace":
        pos = rng.randrange(size)
        length = rng.randrange(1, 8)
        payload = bytes(rng.randrange(256) for _ in range(length)).hex()
        return "r%d:%d:%s" % (pos, length, payload)
    raise ValueError("unknown family %r" % family)


def classify(rust_line, oracle_line):
    """Classify one pair of answers."""
    rust_kind = rust_line.split(" ", 1)[0] if rust_line else "NONE"
    oracle_kind = oracle_line.split(" ", 1)[0] if oracle_line else "NONE"
    if rust_kind == "CRASH" or oracle_kind == "CRASH":
        return "CRASH"
    if rust_kind == "OK" and oracle_kind == "OK":
        return "AGREE" if rust_line == oracle_line else "KILL"
    if rust_kind == "ERR" and oracle_kind == "ERR":
        return "REJECT"
    return "KILL"


def main(argv=None):
    parser = argparse.ArgumentParser(description="differential byte-mutation campaign")
    parser.add_argument("--total", type=int, default=110000, help="mutations to run")
    parser.add_argument("--seed", type=int, default=20261230, help="the campaign seed")
    parser.add_argument("--out", default=RESULTS, help="where to write the report")
    args = parser.parse_args(argv)

    if not os.path.exists(RUST_BIN):
        print("no Rust reader at %s; run cargo build --release first" % RUST_BIN)
        return 2
    os.makedirs(args.out, exist_ok=True)

    bases = base_files()
    if not bases:
        print("no fixtures on disk; run tools/fetch_fixtures.py first")
        return 2

    counts = {"AGREE": 0, "REJECT": 0, "KILL": 0, "CRASH": 0}
    by_family = {}
    kills = []
    crashes = []
    code_pairs = {}
    total = 0

    for path, share in bases:
        with open(path, "rb") as handle:
            base = handle.read()
        rust = subprocess.Popen(
            [RUST_BIN, "batch", path],
            stdin=subprocess.PIPE,
            stdout=subprocess.PIPE,
        )
        oracle = subprocess.Popen(
            [sys.executable, ORACLE, "batch", path],
            stdin=subprocess.PIPE,
            stdout=subprocess.PIPE,
        )
        rng = random.Random("%d:%s" % (args.seed, os.path.basename(path)))
        for index in range(share):
            if total >= args.total:
                break
            family = FAMILIES[index % len(FAMILIES)]
            line = make_mutation(base, rng, family)
            rust.stdin.write((line + "\n").encode("ascii"))
            rust.stdin.flush()
            oracle.stdin.write((line + "\n").encode("ascii"))
            oracle.stdin.flush()
            rust_line = rust.stdout.readline().decode("utf-8", "replace").strip()
            oracle_line = oracle.stdout.readline().decode("utf-8", "replace").strip()
            verdict = classify(rust_line, oracle_line)
            counts[verdict] += 1
            total += 1
            slot = by_family.setdefault(
                family, {"AGREE": 0, "REJECT": 0, "KILL": 0, "CRASH": 0}
            )
            slot[verdict] += 1
            if verdict == "REJECT":
                pair = (rust_line.split(" ", 1)[1], oracle_line.split(" ", 1)[1])
                code_pairs[pair] = code_pairs.get(pair, 0) + 1
            elif verdict == "KILL":
                kills.append(
                    {
                        "base": os.path.basename(path),
                        "family": family,
                        "mutation": line,
                        "rust": rust_line,
                        "oracle": oracle_line,
                    }
                )
            elif verdict == "CRASH":
                crashes.append(
                    {
                        "base": os.path.basename(path),
                        "family": family,
                        "mutation": line,
                        "rust": rust_line,
                        "oracle": oracle_line,
                    }
                )
        rust.stdin.close()
        oracle.stdin.close()
        rust.wait()
        oracle.wait()

    report = {
        "seed": args.seed,
        "requested": args.total,
        "mutations": total,
        "counts": counts,
        "by_family": by_family,
        "reject_code_pairs": {
            "%s|%s" % (pair[0], pair[1]): count for pair, count in code_pairs.items()
        },
        "kills": kills[:100],
        "kill_count": len(kills),
        "crashes": crashes[:100],
        "crash_count": len(crashes),
    }
    with open(os.path.join(args.out, "fuzz.json"), "w", encoding="utf-8") as handle:
        json.dump(report, handle, indent=2, sort_keys=True)
        handle.write("\n")

    print(
        "%d mutations: %d agree, %d reject, %d kills, %d crashes"
        % (total, counts["AGREE"], counts["REJECT"], counts["KILL"], counts["CRASH"])
    )
    for family, slot in sorted(by_family.items()):
        print("  %-9s agree=%-6d reject=%-6d kill=%-4d crash=%d" % (
            family, slot["AGREE"], slot["REJECT"], slot["KILL"], slot["CRASH"]
        ))
    for kill in kills[:10]:
        print("KILL %s %s: rust=%s oracle=%s" % (
            kill["base"], kill["mutation"], kill["rust"], kill["oracle"]
        ))
    for crash in crashes[:10]:
        print("CRASH %s %s: rust=%s oracle=%s" % (
            crash["base"], crash["mutation"], crash["rust"], crash["oracle"]
        ))
    return 1 if (kills or crashes) else 0


if __name__ == "__main__":
    sys.exit(main())
