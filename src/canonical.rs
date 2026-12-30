//! The canonical form, its digest, and the decoder that reads it back.
//!
//! The canonical form is a compact JSON document with a fixed key order. It
//! keeps what is semantic in a motion file — the joint names, the channel
//! order, the offsets, the values — and drops what is not: whitespace,
//! how a number was spelled, how the tree was indented. Two readers that
//! agree on this document agree on the digest, and the document is a fixed
//! point: reading it back and writing it again reproduces it byte for byte.

use crate::decimal::{Decimal, DecimalError};
use crate::error::BvhError;
use crate::json::Json;
use crate::model::{Bvh, Channel, Motion, Node, NodeKind};
use crate::sha256::{self, Digest, Sha256};
use alloc::string::{String, ToString};
use alloc::vec;
use alloc::vec::Vec;

/// The format tag of the full canonical form.
pub const FORMAT: &str = "bvh-canon/v1";

/// The format tag of the tree-only canonical form.
pub const FORMAT_TREE: &str = "bvh-canon/v1-tree";

/// The canonical form of a whole file.
pub fn canonical_json(bvh: &Bvh) -> String {
    Json::object(vec![
        ("format", Json::Str(FORMAT.to_string())),
        ("tree", node_json(&bvh.root)),
        ("motion", motion_json(&bvh.motion)),
    ])
    .render()
}

/// The canonical form of the hierarchy alone, without the motion section.
///
/// This is the form the pinned goldens hold: it is small enough to read and
/// it still pins the shape of the file.
pub fn canonical_tree_json(bvh: &Bvh) -> String {
    Json::object(vec![
        ("format", Json::Str(FORMAT_TREE.to_string())),
        ("tree", node_json(&bvh.root)),
    ])
    .render()
}

/// The canonical form of a whole file, as bytes.
pub fn canonical_bytes(bvh: &Bvh) -> Vec<u8> {
    canonical_json(bvh).into_bytes()
}

/// The digest of the canonical form of a whole file.
///
/// SHA-256 over the canonical bytes, and over nothing else.
pub fn digest(bvh: &Bvh) -> Digest {
    let mut hasher = Sha256::new();
    hasher.update(&canonical_bytes(bvh));
    hasher.finalize()
}

/// The digest of the canonical form, as lower-case hex.
pub fn digest_hex(bvh: &Bvh) -> String {
    let bytes = sha256::hex(&digest(bvh));
    // The hex table is ASCII by construction.
    core::str::from_utf8(&bytes).unwrap_or("").to_string()
}

fn node_json(node: &Node) -> Json {
    let offset = Json::Array(vec![
        Json::Dec(node.offset[0]),
        Json::Dec(node.offset[1]),
        Json::Dec(node.offset[2]),
    ]);
    match node.kind {
        NodeKind::End => Json::object(vec![
            ("kind", Json::Str("END".to_string())),
            ("offset", offset),
        ]),
        NodeKind::Root | NodeKind::Joint => Json::object(vec![
            ("kind", Json::Str(node.kind.as_str().to_string())),
            ("name", Json::Str(node.name.clone().unwrap_or_default())),
            ("offset", offset),
            (
                "channels",
                Json::Array(
                    node.channels
                        .iter()
                        .map(|channel| Json::Str(channel.as_str().to_string()))
                        .collect(),
                ),
            ),
            (
                "children",
                Json::Array(node.children.iter().map(node_json).collect()),
            ),
        ]),
    }
}

fn motion_json(motion: &Motion) -> Json {
    Json::object(vec![
        ("frames", Json::Int(i128::from(motion.frames))),
        ("frame_time", Json::Dec(motion.frame_time)),
        (
            "values",
            Json::Array(motion.values.iter().map(|v| Json::Dec(*v)).collect()),
        ),
    ])
}

// ---------------------------------------------------------------- decoding

/// A value of the canonical JSON.
#[derive(Clone, Debug, PartialEq, Eq)]
enum JValue {
    Null,
    Bool(bool),
    Num(Decimal),
    Str(String),
    Arr(Vec<JValue>),
    Obj(Vec<(String, JValue)>),
}

impl JValue {
    fn get(&self, key: &str) -> Option<&JValue> {
        match self {
            JValue::Obj(fields) => fields.iter().find(|(k, _)| k == key).map(|(_, v)| v),
            _ => None,
        }
    }

    fn as_str(&self) -> Result<&str, BvhError> {
        match self {
            JValue::Str(s) => Ok(s),
            _ => Err(structure("expected a string")),
        }
    }

    fn as_array(&self) -> Result<&[JValue], BvhError> {
        match self {
            JValue::Arr(items) => Ok(items),
            _ => Err(structure("expected an array")),
        }
    }
}

fn structure(detail: &str) -> BvhError {
    BvhError::Structure {
        detail: String::from(detail),
    }
}

/// Read a canonical form back into a model.
///
/// The canonical form is a fixed point: this function returns a model whose
/// canonical form is the text it was given.
pub fn decode_canonical(text: &str) -> Result<Bvh, BvhError> {
    let value = Reader::new(text).value()?;
    let format = value
        .get("format")
        .ok_or_else(|| structure("the canonical form has no format"))?
        .as_str()?;
    if format != FORMAT {
        return Err(structure("the canonical form is not a full document"));
    }
    let tree = value
        .get("tree")
        .ok_or_else(|| structure("the canonical form has no tree"))?;
    let motion = value
        .get("motion")
        .ok_or_else(|| structure("the canonical form has no motion"))?;
    Ok(Bvh {
        root: decode_node(tree)?,
        motion: decode_motion(motion)?,
    })
}

fn decode_node(value: &JValue) -> Result<Node, BvhError> {
    let kind = value
        .get("kind")
        .ok_or_else(|| structure("a node has no kind"))?
        .as_str()?;
    let offset_value = value
        .get("offset")
        .ok_or_else(|| structure("a node has no offset"))?
        .as_array()?;
    if offset_value.len() != 3 {
        return Err(structure("an offset does not hold three numbers"));
    }
    let mut offset = [Decimal::ZERO; 3];
    for (index, item) in offset_value.iter().enumerate() {
        offset[index] = decode_decimal(item)?;
    }
    match kind {
        "END" => Ok(Node {
            kind: NodeKind::End,
            name: None,
            offset,
            channels: Vec::new(),
            children: Vec::new(),
        }),
        "ROOT" | "JOINT" => {
            let name = value
                .get("name")
                .ok_or_else(|| structure("a joint has no name"))?
                .as_str()?
                .to_string();
            let channels_value = value
                .get("channels")
                .ok_or_else(|| structure("a joint has no channels"))?
                .as_array()?;
            let mut channels = Vec::new();
            for item in channels_value {
                let word = item.as_str()?;
                channels.push(
                    Channel::from_word(word).ok_or_else(|| BvhError::ChannelType {
                        found: word.to_string(),
                    })?,
                );
            }
            let children_value = value
                .get("children")
                .ok_or_else(|| structure("a joint has no children"))?
                .as_array()?;
            let mut children = Vec::new();
            for item in children_value {
                children.push(decode_node(item)?);
            }
            let node_kind = if kind == "ROOT" {
                NodeKind::Root
            } else {
                NodeKind::Joint
            };
            Ok(Node {
                kind: node_kind,
                name: Some(name),
                offset,
                channels,
                children,
            })
        }
        _ => Err(structure("a node has an unknown kind")),
    }
}

fn decode_motion(value: &JValue) -> Result<Motion, BvhError> {
    let frames_value = value
        .get("frames")
        .ok_or_else(|| structure("the motion has no frame count"))?;
    let frames_text = match frames_value {
        JValue::Num(decimal) => decimal.canonical_text(),
        _ => return Err(structure("the frame count is not a number")),
    };
    if frames_text.is_empty() || !frames_text.bytes().all(|b| b.is_ascii_digit()) {
        return Err(structure("the frame count is not an integer"));
    }
    let frames: u32 = frames_text
        .parse()
        .map_err(|_| structure("the frame count is out of range"))?;
    let frame_time = decode_decimal(
        value
            .get("frame_time")
            .ok_or_else(|| structure("the motion has no frame time"))?,
    )?;
    let values_value = value
        .get("values")
        .ok_or_else(|| structure("the motion has no values"))?
        .as_array()?;
    let mut values = Vec::with_capacity(values_value.len());
    for item in values_value {
        values.push(decode_decimal(item)?);
    }
    Ok(Motion {
        frames,
        frame_time,
        values,
    })
}

fn decode_decimal(value: &JValue) -> Result<Decimal, BvhError> {
    match value {
        JValue::Num(decimal) => Ok(*decimal),
        _ => Err(structure("expected a number")),
    }
}

/// A reader for the canonical JSON.
struct Reader<'a> {
    src: &'a str,
    bytes: &'a [u8],
    pos: usize,
}

impl<'a> Reader<'a> {
    fn new(src: &'a str) -> Self {
        Reader {
            src,
            bytes: src.as_bytes(),
            pos: 0,
        }
    }

    fn skip_ws(&mut self) {
        while self.pos < self.bytes.len() {
            let byte = self.bytes[self.pos];
            if byte == b' ' || byte == b'\t' || byte == b'\n' || byte == b'\r' {
                self.pos += 1;
            } else {
                break;
            }
        }
    }

    fn peek(&self) -> Option<u8> {
        self.bytes.get(self.pos).copied()
    }

    fn expect(&mut self, byte: u8) -> Result<(), BvhError> {
        if self.peek() == Some(byte) {
            self.pos += 1;
            Ok(())
        } else {
            Err(structure("the canonical form is not well formed"))
        }
    }

    fn value(&mut self) -> Result<JValue, BvhError> {
        self.skip_ws();
        match self.peek() {
            None => Err(structure("the canonical form ended early")),
            Some(b'{') => self.object(),
            Some(b'[') => self.array(),
            Some(b'"') => Ok(JValue::Str(self.string()?)),
            Some(b't') => {
                self.literal("true")?;
                Ok(JValue::Bool(true))
            }
            Some(b'f') => {
                self.literal("false")?;
                Ok(JValue::Bool(false))
            }
            Some(b'n') => {
                self.literal("null")?;
                Ok(JValue::Null)
            }
            Some(_) => self.number(),
        }
    }

    fn literal(&mut self, text: &str) -> Result<(), BvhError> {
        if self.src[self.pos..].starts_with(text) {
            self.pos += text.len();
            Ok(())
        } else {
            Err(structure("the canonical form is not well formed"))
        }
    }

    fn object(&mut self) -> Result<JValue, BvhError> {
        self.expect(b'{')?;
        let mut fields = Vec::new();
        self.skip_ws();
        if self.peek() == Some(b'}') {
            self.pos += 1;
            return Ok(JValue::Obj(fields));
        }
        loop {
            self.skip_ws();
            let key = self.string()?;
            self.skip_ws();
            self.expect(b':')?;
            let value = self.value()?;
            fields.push((key, value));
            self.skip_ws();
            match self.peek() {
                Some(b',') => {
                    self.pos += 1;
                }
                Some(b'}') => {
                    self.pos += 1;
                    break;
                }
                _ => return Err(structure("the canonical form is not well formed")),
            }
        }
        Ok(JValue::Obj(fields))
    }

    fn array(&mut self) -> Result<JValue, BvhError> {
        self.expect(b'[')?;
        let mut items = Vec::new();
        self.skip_ws();
        if self.peek() == Some(b']') {
            self.pos += 1;
            return Ok(JValue::Arr(items));
        }
        loop {
            let value = self.value()?;
            items.push(value);
            self.skip_ws();
            match self.peek() {
                Some(b',') => {
                    self.pos += 1;
                }
                Some(b']') => {
                    self.pos += 1;
                    break;
                }
                _ => return Err(structure("the canonical form is not well formed")),
            }
        }
        Ok(JValue::Arr(items))
    }

    fn string(&mut self) -> Result<String, BvhError> {
        self.expect(b'"')?;
        let mut out = String::new();
        loop {
            let byte = match self.peek() {
                None => return Err(structure("the canonical form ended early")),
                Some(byte) => byte,
            };
            self.pos += 1;
            match byte {
                b'"' => break,
                b'\\' => {
                    let escape = match self.peek() {
                        None => return Err(structure("the canonical form ended early")),
                        Some(escape) => escape,
                    };
                    self.pos += 1;
                    match escape {
                        b'"' => out.push('"'),
                        b'\\' => out.push('\\'),
                        b'/' => out.push('/'),
                        b'b' => out.push('\u{8}'),
                        b'f' => out.push('\u{c}'),
                        b'n' => out.push('\n'),
                        b'r' => out.push('\r'),
                        b't' => out.push('\t'),
                        b'u' => {
                            let code = self.hex4()?;
                            let ch = if (0xd800..0xdc00).contains(&code) {
                                self.expect(b'\\')?;
                                let low = self.hex4()?;
                                if !(0xdc00..0xe000).contains(&low) {
                                    return Err(structure("the canonical form is not well formed"));
                                }
                                let combined = 0x10000
                                    + ((u32::from(code) - 0xd800) << 10)
                                    + (u32::from(low) - 0xdc00);
                                char::from_u32(combined)
                            } else {
                                char::from_u32(u32::from(code))
                            };
                            match ch {
                                Some(ch) => out.push(ch),
                                None => {
                                    return Err(structure("the canonical form is not well formed"))
                                }
                            }
                        }
                        _ => return Err(structure("the canonical form is not well formed")),
                    }
                }
                byte if byte < 0x20 => {
                    return Err(structure("the canonical form is not well formed"))
                }
                byte => {
                    // Copy the whole UTF-8 sequence this byte starts.
                    let start = self.pos - 1;
                    let width = utf8_width(byte);
                    if start + width > self.bytes.len() {
                        return Err(structure("the canonical form is not well formed"));
                    }
                    self.pos = start + width;
                    match self.src.get(start..self.pos) {
                        Some(text) => out.push_str(text),
                        None => return Err(structure("the canonical form is not well formed")),
                    }
                }
            }
        }
        Ok(out)
    }

    fn hex4(&mut self) -> Result<u16, BvhError> {
        if self.pos + 4 > self.bytes.len() {
            return Err(structure("the canonical form is not well formed"));
        }
        let text = &self.src[self.pos..self.pos + 4];
        match u16::from_str_radix(text, 16) {
            Ok(value) => {
                self.pos += 4;
                Ok(value)
            }
            Err(_) => Err(structure("the canonical form is not well formed")),
        }
    }

    fn number(&mut self) -> Result<JValue, BvhError> {
        let start = self.pos;
        while self.pos < self.bytes.len() {
            let byte = self.bytes[self.pos];
            if byte.is_ascii_digit()
                || byte == b'-'
                || byte == b'+'
                || byte == b'.'
                || byte == b'e'
                || byte == b'E'
            {
                self.pos += 1;
            } else {
                break;
            }
        }
        let text = &self.src[start..self.pos];
        match Decimal::parse(text) {
            Ok(value) => Ok(JValue::Num(value)),
            Err(DecimalError::Malformed) => Err(structure("the canonical form holds a bad number")),
            Err(DecimalError::Range) => Err(structure("the canonical form holds a bad number")),
        }
    }
}

fn utf8_width(first: u8) -> usize {
    match first {
        0x00..=0x7f => 1,
        0xc0..=0xdf => 2,
        0xe0..=0xef => 3,
        0xf0..=0xf7 => 4,
        _ => 1,
    }
}
