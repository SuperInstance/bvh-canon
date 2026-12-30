#!/usr/bin/env python3
"""oracle_bvh.py - an independent reader of the bvh-canon/1 contract.

This is the second implementation of `SPEC.md`. It was written against that
document and against nothing else: it does not read the Rust source, it does
not import the crate, and it shares no code with it. Its purpose is to be
able to disagree with the Rust reader, so that a disagreement is evidence
rather than a surprise.

It is deliberately built in a different shape from the Rust reader:

  * the Rust reader scans bytes; this one scans the text with a regular
    expression;
  * the Rust reader is a byte-level lexer with a one-token lookahead; this
    one splits into a token list and walks it with an index;
  * the Rust reader carries decimals as an `i128` mantissa and an `i32`
    exponent; this one carries them as Python integers and checks the same
    bounds.

Usage
    python3 tools/oracle_bvh.py digest    <file>
    python3 tools/oracle_bvh.py canonical <file>
    python3 tools/oracle_bvh.py tree      <file>
    python3 tools/oracle_bvh.py batch     <base>

`batch` reads one mutation per line on stdin and writes one result per
line: `OK <hex>`, `ERR <code>`, or `CRASH <exception>`. An unexpected
exception is reported, never hidden: it is a kill in the fuzz campaign.

Stdlib only.  No cargo, no git, no network.
"""

import argparse
import hashlib
import json
import re
import sys

SPEC_VERSION = "bvh-canon/v1"
SPEC_VERSION_TREE = "bvh-canon/v1-tree"

MAX_DEPTH = 64
MAX_FRAMES = 1000000
MAX_EXPONENT = 60
MIN_EXPONENT = -60
I128_MAX = (1 << 127) - 1

CHANNEL_TABLE = (
    "Xposition",
    "Yposition",
    "Zposition",
    "Xrotation",
    "Yrotation",
    "Zrotation",
    "Xscale",
    "Yscale",
    "Zscale",
)

TOKEN_RE = re.compile(r"\{|\}|[^\s{}]+")


class Refusal(Exception):
    """A refusal with the code the contract declares for it."""

    def __init__(self, code, detail=""):
        super().__init__(code if not detail else "%s: %s" % (code, detail))
        self.code = code
        self.detail = detail


# ------------------------------------------------------------------ numbers


def parse_decimal(text):
    """Read a number as an exact (mantissa, exponent) pair.

    Returns the pair; raises Refusal with E_NUMBER or E_NUMBER_RANGE.
    """
    body = text
    negative = False
    if body[:1] in ("+", "-"):
        negative = body[0] == "-"
        body = body[1:]
    exponent = 0
    if "e" in body or "E" in body:
        # only one exponent marker is allowed, and it must come last
        marker = body.find("e") if "e" in body else body.find("E")
        tail = body[marker + 1:]
        body = body[:marker]
        exp_negative = False
        if tail[:1] in ("+", "-"):
            exp_negative = tail[0] == "-"
            tail = tail[1:]
        if not tail.isdigit() or not tail.isascii():
            raise Refusal("E_NUMBER", text)
        if len(tail) > 10:
            raise Refusal("E_NUMBER_RANGE", text)
        exponent = int(tail)
        if exponent > (1 << 31) - 1:
            raise Refusal("E_NUMBER_RANGE", text)
        if exp_negative:
            exponent = -exponent
        if "e" in body or "E" in body:
            raise Refusal("E_NUMBER", text)
    if "." in body:
        head, _, frac = body.partition(".")
        if frac == "" or not frac.isdigit() or not frac.isascii():
            raise Refusal("E_NUMBER", text)
    else:
        head, frac = body, ""
    if head == "" or not head.isdigit() or not head.isascii():
        raise Refusal("E_NUMBER", text)
    mantissa = int(head + frac)
    if mantissa > I128_MAX:
        raise Refusal("E_NUMBER_RANGE", text)
    if negative:
        mantissa = -mantissa
    final_exponent = exponent - len(frac)
    if final_exponent > MAX_EXPONENT or final_exponent < MIN_EXPONENT:
        raise Refusal("E_NUMBER_RANGE", text)
    return {"mantissa": mantissa, "exponent": final_exponent}


def canonical_decimal(mantissa, exponent):
    """The canonical text of a number."""
    if mantissa == 0:
        return "0"
    while mantissa % 10 == 0:
        mantissa //= 10
        exponent += 1
    negative = mantissa < 0
    digits = str(abs(mantissa))
    if exponent >= 0:
        text = digits + "0" * exponent
    else:
        frac = -exponent
        if len(digits) <= frac:
            text = "0." + "0" * (frac - len(digits)) + digits
        else:
            cut = len(digits) - frac
            text = digits[:cut] + "." + digits[cut:]
    return ("-" + text) if negative else text


# ----------------------------------------------------------------- lexing


def tokenize(text):
    """Split text into tokens, and refuse control bytes."""
    for ch in text:
        code = ord(ch)
        if code < 0x20 and ch not in "\t\n\r":
            raise Refusal("E_CONTROL")
    return TOKEN_RE.findall(text)


# ------------------------------------------------------------------ model


def parse(tokens):
    """Read a token list into the model."""
    state = {"pos": 0}

    def peek():
        if state["pos"] >= len(tokens):
            return None
        return tokens[state["pos"]]

    def take():
        token = peek()
        if token is None:
            raise Refusal("E_EOF")
        state["pos"] += 1
        return token

    def take_word(expected):
        token = peek()
        if token is None:
            raise Refusal("E_EOF")
        if token != expected:
            raise Refusal("E_KEYWORD", "%s != %s" % (token, expected))
        state["pos"] += 1

    def take_brace(expected):
        """A brace that is not there is a structure failure, not a keyword one."""
        token = peek()
        if token is None:
            raise Refusal("E_EOF")
        if token != expected:
            raise Refusal("E_STRUCTURE", "expected %s and found %s" % (expected, token))
        state["pos"] += 1

    def take_name():
        token = peek()
        if token is None:
            raise Refusal("E_EOF")
        if token in ("{", "}"):
            raise Refusal("E_NAME")
        state["pos"] += 1
        return token

    def take_number():
        token = peek()
        if token is None:
            raise Refusal("E_EOF")
        if token in ("{", "}"):
            raise Refusal("E_STRUCTURE", "brace where a number was required")
        state["pos"] += 1
        return parse_decimal(token)

    def take_digits():
        token = peek()
        if token is None:
            raise Refusal("E_EOF")
        if token in ("{", "}"):
            raise Refusal("E_STRUCTURE", "brace where a count was required")
        state["pos"] += 1
        if not token.isdigit() or not token.isascii():
            raise Refusal("E_FRAMES", token)
        return int(token)

    def take_offset():
        take_word("OFFSET")
        return [take_number(), take_number(), take_number()]

    def take_channels(minimum):
        take_word("CHANNELS")
        declared = take_digits()
        if declared < minimum or declared > 9:
            raise Refusal("E_CHANNEL_COUNT", "%d" % declared)
        channels = []
        for index in range(declared):
            token = peek()
            if token is None:
                raise Refusal("E_EOF")
            if token in ("{", "}"):
                # a brace where a channel name should be: the count did not
                # match the names that are there
                raise Refusal("E_CHANNEL_COUNT", "%d of %d" % (index, declared))
            if token not in CHANNEL_TABLE:
                raise Refusal("E_CHANNEL_TYPE", token)
            state["pos"] += 1
            channels.append(token)
        return channels

    def parse_children(depth):
        if depth > MAX_DEPTH:
            raise Refusal("E_DEPTH", "%d" % depth)
        children = []
        while True:
            token = peek()
            if token == "JOINT":
                state["pos"] += 1
                name = take_name()
                take_brace("{")
                joint = parse_joint_body(name, depth)
                take_brace("}")
                children.append(joint)
            elif token == "End":
                state["pos"] += 1
                children.append(parse_end_site())
            else:
                break
        return children

    def parse_end_site():
        take_word("Site")
        take_brace("{")
        offset = take_offset()
        take_brace("}")
        return {"kind": "END", "offset": offset}

    def parse_joint_body(name, depth):
        if depth > MAX_DEPTH:
            raise Refusal("E_DEPTH", "%d" % depth)
        offset = take_offset()
        channels = []
        if peek() == "CHANNELS":
            channels = take_channels(0)
        children = parse_children(depth + 1)
        return {
            "kind": "JOINT",
            "name": name,
            "offset": offset,
            "channels": channels,
            "children": children,
        }

    def parse_root_body(name):
        offset = take_offset()
        channels = take_channels(1)
        children = parse_children(2)
        return {
            "kind": "ROOT",
            "name": name,
            "offset": offset,
            "channels": channels,
            "children": children,
        }

    # the file
    if peek() == "HIERARCHY":
        state["pos"] += 1
    take_word("ROOT")
    root_name = take_name()
    take_brace("{")
    root = parse_root_body(root_name)
    take_brace("}")

    take_word("MOTION")
    take_word("Frames:")
    frames = take_digits()
    if frames > MAX_FRAMES:
        raise Refusal("E_FRAMES", "%d" % frames)
    take_word("Frame")
    take_word("Time:")
    frame_time = take_number()
    if frame_time["mantissa"] < 0:
        raise Refusal("E_FRAME_TIME")

    total = count_channels(root)
    expected = frames * total
    values = []
    while len(values) < expected:
        token = peek()
        if token is None:
            raise Refusal("E_DATA_COUNT", "%d of %d" % (len(values), expected))
        if token in ("{", "}"):
            raise Refusal("E_DATA_COUNT", "%d of %d" % (len(values), expected))
        state["pos"] += 1
        values.append(parse_decimal(token))
    if peek() is not None:
        token = peek()
        try:
            parse_decimal(token)
        except Refusal:
            raise Refusal("E_TRAILING", token)
        raise Refusal("E_DATA_COUNT", "%d of %d" % (expected + 1, expected))

    return {
        "tree": root,
        "motion": {"frames": frames, "frame_time": frame_time, "values": values},
    }


def count_channels(node):
    total = len(node.get("channels", []))
    for child in node.get("children", []):
        total += count_channels(child)
    return total


# ------------------------------------------------------------- canonical


def escape(text):
    out = []
    for ch in text:
        code = ord(ch)
        if ch == '"':
            out.append('\\"')
        elif ch == "\\":
            out.append("\\\\")
        elif code == 0x08:
            out.append("\\b")
        elif code == 0x0C:
            out.append("\\f")
        elif ch == "\n":
            out.append("\\n")
        elif ch == "\r":
            out.append("\\r")
        elif ch == "\t":
            out.append("\\t")
        elif code < 0x20:
            out.append("\\u%04x" % code)
        else:
            out.append(ch)
    return "".join(out)


def number_json(value):
    return canonical_decimal(value["mantissa"], value["exponent"])


def node_json(node):
    parts = ['{"kind":"%s"' % node["kind"]]
    if node["kind"] != "END":
        parts.append(',"name":"%s"' % escape(node["name"]))
    parts.append(
        ',"offset":[%s,%s,%s]'
        % (
            number_json(node["offset"][0]),
            number_json(node["offset"][1]),
            number_json(node["offset"][2]),
        )
    )
    if node["kind"] != "END":
        parts.append(
            ',"channels":[%s]' % ",".join('"%s"' % c for c in node["channels"])
        )
        parts.append(
            ',"children":[%s]' % ",".join(node_json(c) for c in node["children"])
        )
    parts.append("}")
    return "".join(parts)


def canonical_json(model):
    motion = model["motion"]
    values = ",".join(number_json(v) for v in motion["values"])
    return '{"format":"%s","tree":%s,"motion":{"frames":%d,"frame_time":%s,"values":[%s]}}' % (
        SPEC_VERSION,
        node_json(model["tree"]),
        motion["frames"],
        number_json(motion["frame_time"]),
        values,
    )


def canonical_tree_json(model):
    return '{"format":"%s","tree":%s}' % (SPEC_VERSION_TREE, node_json(model["tree"]))


def digest_hex(text):
    return hashlib.sha256(text.encode("utf-8")).hexdigest()


# ------------------------------------------------------------- mutations


def parse_ops(line):
    """Split a mutation line into operations."""
    ops = []
    for chunk in line.split(","):
        chunk = chunk.strip()
        if not chunk:
            continue
        kind = chunk[0]
        args = chunk[1:].split(":")
        ops.append((kind, args))
    return ops


def apply_ops(base, line):
    """Apply a mutation to a base file.

    The mutation language is described in SPEC.md section 7. It is harness
    glue: it exists so that both readers are shown the same bytes.
    """
    buffer = bytearray(base)
    for kind, args in parse_ops(line):
        if kind == "f":
            pos = int(args[0])
            if buffer:
                buffer[pos % len(buffer)] ^= 0xFF
        elif kind == "s":
            pos = int(args[0])
            value = int(args[1], 16)
            if buffer:
                buffer[pos % len(buffer)] = value
        elif kind == "i":
            pos = int(args[0])
            payload = bytes.fromhex(args[1])
            index = pos % len(buffer) if buffer else 0
            buffer[index:index] = payload
        elif kind == "d":
            pos = int(args[0])
            count = int(args[1])
            if buffer:
                index = pos % len(buffer)
                count = count % (len(buffer) - index + 1)
                del buffer[index:index + count]
        elif kind == "r":
            pos = int(args[0])
            count = int(args[1])
            payload = bytes.fromhex(args[2])
            if buffer:
                index = pos % len(buffer)
                count = count % (len(buffer) - index + 1)
                buffer[index:index + count] = payload
        elif kind == "t":
            count = int(args[0])
            count = count % (len(buffer) + 1)
            del buffer[count:]
        else:
            raise ValueError("unknown operation %r" % kind)
    return bytes(buffer)


# ------------------------------------------------------------------- cli


def read_file(path):
    with open(path, "rb") as handle:
        return handle.read()


def run_one(data):
    """Read bytes and return (canonical, digest)."""
    try:
        text = data.decode("utf-8")
    except UnicodeDecodeError:
        # The contract refuses bytes that are not UTF-8; it does not crash
        # on them, and neither does this reader.
        raise Refusal("E_ENCODING")
    tokens = tokenize(text)
    model = parse(tokens)
    canonical = canonical_json(model)
    return canonical, digest_hex(canonical)


def main(argv=None):
    parser = argparse.ArgumentParser(description="independent bvh-canon reader")
    parser.add_argument("command", choices=("digest", "canonical", "tree", "batch"))
    parser.add_argument("path")
    args = parser.parse_args(argv)

    if args.command == "batch":
        base = read_file(args.path)
        out = sys.stdout
        for line in sys.stdin:
            line = line.rstrip("\n").rstrip("\r")
            try:
                data = apply_ops(base, line)
            except Exception as exc:  # noqa: BLE001 - the harness counts crashes
                out.write("CRASH %s\n" % type(exc).__name__)
                out.flush()
                continue
            try:
                _, digest = run_one(data)
                out.write("OK %s\n" % digest)
            except Refusal as refusal:
                out.write("ERR %s\n" % refusal.code)
            except Exception as exc:  # noqa: BLE001
                out.write("CRASH %s\n" % type(exc).__name__)
            out.flush()
        return 0

    try:
        data = read_file(args.path)
        canonical, digest = run_one(data)
    except Refusal as refusal:
        sys.stderr.write("ERR %s: %s\n" % (refusal.code, refusal.detail))
        return 1
    except UnicodeDecodeError:
        sys.stderr.write("ERR E_ENCODING\n")
        return 1
    except Exception as exc:  # noqa: BLE001
        sys.stderr.write("CRASH %s\n" % type(exc).__name__)
        return 1

    if args.command == "digest":
        print(digest)
    elif args.command == "canonical":
        print(canonical)
    else:
        text = data.decode("utf-8")
        print(canonical_tree_json(parse(tokenize(text))))
    return 0


if __name__ == "__main__":
    sys.exit(main())
