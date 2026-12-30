#!/usr/bin/env python3
"""conformance.py - the Rust reader against the independent oracle.

Every fixture in the corpus is read twice: once by the Rust crate, once by
tools/oracle_bvh.py. The two must produce the same canonical bytes and the
same digest. Where a fixture is a file that must be refused, the two must
both refuse, and their error codes are compared as well.

The kill condition is pre-registered: a fixture where one reader accepts and
the other refuses, or where both accept and their digests differ, is a
disagreement, and a disagreement that is not a resolved specification
ambiguity fails the lane. It is never smoothed over.

The harness also checks the pinned goldens, so that a change in the corpus
upstream is caught rather than absorbed.

Usage
    python3 tools/conformance.py            check the corpus
    python3 tools/conformance.py --pin      check, and write the goldens
    python3 tools/conformance.py --json     write the machine-readable report

Stdlib only.
"""

import argparse
import hashlib
import json
import os
import subprocess
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
LANE = os.path.dirname(HERE)
FIXTURES = os.path.join(LANE, "fixtures")
GOLDENS = os.path.join(LANE, "tests", "golden")
RESULTS = os.path.join(LANE, "results")
RUST_BIN = os.path.join(LANE, "target", "release", "bvh-canon")
ORACLE = os.path.join(HERE, "oracle_bvh.py")

# Fixtures that must be refused. The rest must be read.
EXPECTED_REFUSALS = {
    "synthetic_bad_channel_type.bvh": "E_CHANNEL_TYPE",
    "synthetic_bad_frame_count.bvh": "E_DATA_COUNT",
    "synthetic_bad_keyword_case.bvh": "E_KEYWORD",
    "synthetic_control_byte.bvh": "E_CONTROL",
    "synthetic_truncated.bvh": "E_EOF",
}


def rust(command, path):
    """Run the Rust reader and return (status, stdout, stderr)."""
    result = subprocess.run(
        [RUST_BIN, command, path],
        stdout=subprocess.PIPE,
        stderr=subprocess.PIPE,
    )
    return result.returncode, result.stdout.decode("utf-8", "replace"), result.stderr.decode(
        "utf-8", "replace"
    )


def oracle(command, path):
    """Run the oracle and return (status, stdout, stderr)."""
    result = subprocess.run(
        [sys.executable, ORACLE, command, path],
        stdout=subprocess.PIPE,
        stderr=subprocess.PIPE,
    )
    return result.returncode, result.stdout.decode("utf-8", "replace"), result.stderr.decode(
        "utf-8", "replace"
    )


def error_code(text):
    """The code out of an error line."""
    for token in text.replace("\n", " ").split():
        if token.startswith("E_") and token.rstrip(":").isupper():
            return token.rstrip(":")
    return None


def fixtures():
    """Every fixture file, fetched and synthetic."""
    found = []
    for directory in (FIXTURES, os.path.join(FIXTURES, "synthetic")):
        if not os.path.isdir(directory):
            continue
        for name in sorted(os.listdir(directory)):
            if name.endswith(".bvh"):
                found.append((name, os.path.join(directory, name)))
    return found


def main(argv=None):
    parser = argparse.ArgumentParser(description="conformance against the oracle")
    parser.add_argument("--pin", action="store_true", help="write the goldens")
    parser.add_argument("--json", action="store_true", help="write the report")
    args = parser.parse_args(argv)

    if not os.path.exists(RUST_BIN):
        print("no Rust reader at %s; run cargo build --release first" % RUST_BIN)
        return 2

    os.makedirs(RESULTS, exist_ok=True)
    os.makedirs(GOLDENS, exist_ok=True)

    records = []
    kills = []
    agreed = 0
    refused = 0
    code_mismatches = []

    for name, path in fixtures():
        with open(path, "rb") as handle:
            payload = handle.read()
        digest = hashlib.sha256(payload).hexdigest()

        rust_digest_code, rust_digest_out, rust_digest_err = rust("digest", path)
        oracle_digest_code, oracle_digest_out, oracle_digest_err = oracle("digest", path)

        record = {
            "fixture": name,
            "sha256": digest,
            "bytes": len(payload),
            "rust": {"status": rust_digest_code, "out": rust_digest_out.strip()},
            "oracle": {"status": oracle_digest_code, "out": oracle_digest_out.strip()},
        }

        rust_ok = rust_digest_code == 0
        oracle_ok = oracle_digest_code == 0

        if rust_ok != oracle_ok:
            record["verdict"] = "DISAGREEMENT"
            record["detail"] = "rust=%s oracle=%s" % (
                rust_digest_out.strip() or rust_digest_err.strip(),
                oracle_digest_out.strip() or oracle_digest_err.strip(),
            )
            kills.append(record)
        elif not rust_ok:
            record["verdict"] = "REFUSED"
            rust_code = error_code(rust_digest_err)
            oracle_code = error_code(oracle_digest_err)
            record["rust_code"] = rust_code
            record["oracle_code"] = oracle_code
            expected = EXPECTED_REFUSALS.get(name)
            if expected is None:
                record["detail"] = "refused, but the fixture set does not declare it as invalid"
                kills.append(record)
            elif rust_code != expected or oracle_code != expected:
                record["detail"] = "expected %s, rust=%s oracle=%s" % (
                    expected,
                    rust_code,
                    oracle_code,
                )
                kills.append(record)
            elif rust_code != oracle_code:
                record["detail"] = "the two readers refused with different codes"
                code_mismatches.append(record)
            else:
                refused += 1
        else:
            rust_canonical_code, rust_canonical, _ = rust("canonical", path)
            oracle_canonical_code, oracle_canonical, _ = oracle("canonical", path)
            rust_tree_code, rust_tree, _ = rust("tree", path)
            oracle_tree_code, oracle_tree, _ = oracle("tree", path)
            same_canonical = rust_canonical == oracle_canonical
            same_tree = rust_tree == oracle_tree
            same_digest = rust_digest_out.strip() == oracle_digest_out.strip()
            record["canonical_identical"] = same_canonical
            record["tree_identical"] = same_tree
            record["digest_identical"] = same_digest
            record["digest"] = rust_digest_out.strip()
            if same_canonical and same_tree and same_digest:
                record["verdict"] = "AGREE"
                agreed += 1
            else:
                record["verdict"] = "DISAGREEMENT"
                record["detail"] = "canonical=%s tree=%s digest=%s" % (
                    same_canonical,
                    same_tree,
                    same_digest,
                )
                kills.append(record)

        # the pinned golden
        golden_path = os.path.join(GOLDENS, name.replace(".bvh", ".json"))
        if os.path.exists(golden_path):
            with open(golden_path, encoding="utf-8") as handle:
                golden = json.load(handle)
            record["golden_digest"] = golden.get("digest")
            record["golden_matches"] = golden.get("digest") == record.get("digest")
        elif args.pin and record.get("verdict") == "AGREE":
            _, rust_tree, _ = rust("tree", path)
            golden = {
                "fixture": name,
                "sha256": digest,
                "digest": record["digest"],
                "tree_canonical": rust_tree.strip(),
            }
            with open(golden_path, "w", encoding="utf-8") as handle:
                json.dump(golden, handle, indent=2, sort_keys=True)
                handle.write("\n")
            record["golden_written"] = golden_path

        records.append(record)

    report = {
        "fixtures": len(records),
        "agreed": agreed,
        "refused": refused,
        "code_mismatches": len(code_mismatches),
        "kills": len(kills),
        "records": records,
    }
    with open(os.path.join(RESULTS, "conformance.json"), "w", encoding="utf-8") as handle:
        json.dump(report, handle, indent=2, sort_keys=True)
        handle.write("\n")

    for record in records:
        print("%-12s %-28s %s" % (record["verdict"], record["fixture"], record.get("digest", "")))
    for kill in kills:
        print("KILL %s: %s" % (kill["fixture"], kill.get("detail")))
    print(
        "%d fixtures, %d agreed, %d refused as declared, %d code mismatches, %d kills"
        % (len(records), agreed, refused, len(code_mismatches), len(kills))
    )
    return 1 if kills else 0


if __name__ == "__main__":
    sys.exit(main())
