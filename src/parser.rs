//! The strict reader.
//!
//! Every rule this reader enforces is written down in `SPEC.md`; the
//! reader refuses rather than guesses. It reads bytes into words, words
//! into blocks, blocks into a model, and it never panics: a malformed file
//! is an error value, not a crash.

use crate::decimal::{Decimal, DecimalError};
use crate::error::BvhError;
use crate::model::{Bvh, Channel, Motion, Node, NodeKind};
use alloc::string::{String, ToString};
use alloc::vec::Vec;

/// The deepest hierarchy this reader accepts.
pub const MAX_DEPTH: usize = 64;

/// The largest frame count this reader accepts.
pub const MAX_FRAMES: u64 = 1_000_000;

/// Read a file from its bytes.
///
/// The bytes must be valid UTF-8 and must match the grammar of
/// `SPEC.md` section 2. Anything else is an error.
pub fn parse(bytes: &[u8]) -> Result<Bvh, BvhError> {
    let text = core::str::from_utf8(bytes).map_err(|_| BvhError::Encoding)?;
    // A control byte is a property of the whole file, not of a position in
    // it, so it is reported before any structure is read.
    if bytes
        .iter()
        .any(|byte| *byte < 0x20 && *byte != b'\t' && *byte != b'\n' && *byte != b'\r')
    {
        return Err(BvhError::Control);
    }
    let mut parser = Parser::new(text);
    parser.parse_file()
}

/// A token of the file.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Token<'a> {
    /// A run of non-whitespace, non-brace bytes.
    Word(&'a str),
    /// `{`
    LBrace,
    /// `}`
    RBrace,
}

/// Turns bytes into tokens.
struct Lexer<'a> {
    src: &'a str,
    bytes: &'a [u8],
    pos: usize,
}

impl<'a> Lexer<'a> {
    fn new(src: &'a str) -> Self {
        Lexer {
            src,
            bytes: src.as_bytes(),
            pos: 0,
        }
    }

    fn next(&mut self) -> Result<Option<Token<'a>>, BvhError> {
        while self.pos < self.bytes.len() {
            let byte = self.bytes[self.pos];
            if byte == b' ' || byte == b'\t' || byte == b'\n' || byte == b'\r' {
                self.pos += 1;
                continue;
            }
            if byte < 0x20 {
                return Err(BvhError::Control);
            }
            break;
        }
        if self.pos >= self.bytes.len() {
            return Ok(None);
        }
        let byte = self.bytes[self.pos];
        if byte == b'{' {
            self.pos += 1;
            return Ok(Some(Token::LBrace));
        }
        if byte == b'}' {
            self.pos += 1;
            return Ok(Some(Token::RBrace));
        }
        let start = self.pos;
        while self.pos < self.bytes.len() {
            let byte = self.bytes[self.pos];
            if byte == b' '
                || byte == b'\t'
                || byte == b'\n'
                || byte == b'\r'
                || byte == b'{'
                || byte == b'}'
            {
                break;
            }
            if byte < 0x20 {
                return Err(BvhError::Control);
            }
            self.pos += 1;
        }
        Ok(Some(Token::Word(&self.src[start..self.pos])))
    }
}

/// Reads tokens into a model.
struct Parser<'a> {
    lex: Lexer<'a>,
    peeked: Option<Token<'a>>,
}

impl<'a> Parser<'a> {
    fn new(text: &'a str) -> Self {
        Parser {
            lex: Lexer::new(text),
            peeked: None,
        }
    }

    fn peek(&mut self) -> Result<Option<Token<'a>>, BvhError> {
        if self.peeked.is_none() {
            self.peeked = self.lex.next()?;
        }
        Ok(self.peeked)
    }

    fn bump(&mut self) -> Option<Token<'a>> {
        self.peeked.take()
    }

    fn next_token(&mut self) -> Result<Option<Token<'a>>, BvhError> {
        match self.peeked.take() {
            Some(token) => Ok(Some(token)),
            None => self.lex.next(),
        }
    }

    fn found_word(&mut self) -> Result<Option<&'a str>, BvhError> {
        match self.peek()? {
            Some(Token::Word(word)) => Ok(Some(word)),
            _ => Ok(None),
        }
    }

    fn expect_word(&mut self, expected: &str) -> Result<(), BvhError> {
        match self.peek()? {
            None => Err(BvhError::Eof),
            Some(Token::Word(word)) if word == expected => {
                self.bump();
                Ok(())
            }
            Some(Token::Word(word)) => Err(BvhError::Keyword {
                found: word.to_string(),
                expected: expected.to_string(),
            }),
            Some(Token::LBrace) => Err(BvhError::Keyword {
                found: "{".to_string(),
                expected: expected.to_string(),
            }),
            Some(Token::RBrace) => Err(BvhError::Keyword {
                found: "}".to_string(),
                expected: expected.to_string(),
            }),
        }
    }

    fn expect_lbrace(&mut self) -> Result<(), BvhError> {
        match self.next_token()? {
            None => Err(BvhError::Eof),
            Some(Token::LBrace) => Ok(()),
            Some(Token::RBrace) => Err(BvhError::Structure {
                detail: "expected an opening brace and found a closing one".to_string(),
            }),
            Some(Token::Word(word)) => Err(BvhError::Structure {
                detail: alloc::format!("expected an opening brace and found {word:?}"),
            }),
        }
    }

    fn expect_rbrace(&mut self) -> Result<(), BvhError> {
        match self.next_token()? {
            None => Err(BvhError::Eof),
            Some(Token::RBrace) => Ok(()),
            Some(Token::LBrace) => Err(BvhError::Structure {
                detail: "expected a closing brace and found an opening one".to_string(),
            }),
            Some(Token::Word(word)) => Err(BvhError::Structure {
                detail: alloc::format!("expected a closing brace and found {word:?}"),
            }),
        }
    }

    fn take_name(&mut self) -> Result<String, BvhError> {
        match self.next_token()? {
            None => Err(BvhError::Eof),
            Some(Token::Word(word)) => Ok(word.to_string()),
            Some(Token::LBrace) | Some(Token::RBrace) => Err(BvhError::Name),
        }
    }

    fn take_number(&mut self) -> Result<Decimal, BvhError> {
        match self.next_token()? {
            None => Err(BvhError::Eof),
            Some(Token::Word(word)) => match Decimal::parse(word) {
                Ok(value) => Ok(value),
                Err(DecimalError::Malformed) => Err(BvhError::Number {
                    text: word.to_string(),
                }),
                Err(DecimalError::Range) => Err(BvhError::NumberRange {
                    text: word.to_string(),
                }),
            },
            Some(Token::LBrace) | Some(Token::RBrace) => Err(BvhError::Structure {
                detail: "expected a number and found a brace".to_string(),
            }),
        }
    }

    fn take_digits(&mut self) -> Result<u64, BvhError> {
        let text = match self.next_token()? {
            None => return Err(BvhError::Eof),
            Some(Token::Word(word)) => word,
            Some(Token::LBrace) | Some(Token::RBrace) => {
                return Err(BvhError::Structure {
                    detail: "expected a count and found a brace".to_string(),
                })
            }
        };
        if text.is_empty() || !text.bytes().all(|b| b.is_ascii_digit()) {
            return Err(BvhError::Frames { declared: -1 });
        }
        let mut value: u64 = 0;
        for byte in text.bytes() {
            value = match value
                .checked_mul(10)
                .and_then(|v| v.checked_add(u64::from(byte - b'0')))
            {
                Some(v) => v,
                None => return Err(BvhError::Frames { declared: -1 }),
            };
        }
        Ok(value)
    }

    fn take_offset(&mut self) -> Result<[Decimal; 3], BvhError> {
        self.expect_word("OFFSET")?;
        Ok([
            self.take_number()?,
            self.take_number()?,
            self.take_number()?,
        ])
    }

    fn take_channels(&mut self, minimum: usize) -> Result<Vec<Channel>, BvhError> {
        self.expect_word("CHANNELS")?;
        let declared = self.take_digits()?;
        if declared < minimum as u64 || declared > 9 {
            return Err(BvhError::ChannelCount {
                declared: declared as usize,
                found: declared as usize,
            });
        }
        let mut channels = Vec::new();
        for index in 0..declared as usize {
            match self.next_token()? {
                None => {
                    return Err(BvhError::Eof);
                }
                Some(Token::Word(word)) => match Channel::from_word(word) {
                    Some(channel) => channels.push(channel),
                    None => {
                        return Err(BvhError::ChannelType {
                            found: word.to_string(),
                        })
                    }
                },
                Some(Token::LBrace) | Some(Token::RBrace) => {
                    return Err(BvhError::ChannelCount {
                        declared: declared as usize,
                        found: index,
                    })
                }
            }
        }
        Ok(channels)
    }

    fn parse_file(&mut self) -> Result<Bvh, BvhError> {
        if self.found_word()? == Some("HIERARCHY") {
            self.bump();
        }
        self.expect_word("ROOT")?;
        let name = self.take_name()?;
        self.expect_lbrace()?;
        let root = self.parse_root_body(name)?;
        self.expect_rbrace()?;

        self.expect_word("MOTION")?;
        self.expect_word("Frames:")?;
        let frames = self.take_digits()?;
        if frames > MAX_FRAMES {
            return Err(BvhError::Frames {
                declared: frames as i64,
            });
        }
        self.expect_word("Frame")?;
        self.expect_word("Time:")?;
        let frame_time = self.take_number()?;
        if frame_time.is_negative() {
            return Err(BvhError::FrameTime);
        }

        let total = total_channels(&root);
        let expected = (frames as usize)
            .checked_mul(total)
            .ok_or(BvhError::DataCount {
                expected: 0,
                found: 0,
            })?;
        let mut values = Vec::new();
        while values.len() < expected {
            match self.next_token()? {
                None => {
                    return Err(BvhError::DataCount {
                        expected,
                        found: values.len(),
                    })
                }
                Some(Token::Word(word)) => match Decimal::parse(word) {
                    Ok(value) => values.push(value),
                    Err(DecimalError::Malformed) => {
                        return Err(BvhError::Number {
                            text: word.to_string(),
                        })
                    }
                    Err(DecimalError::Range) => {
                        return Err(BvhError::NumberRange {
                            text: word.to_string(),
                        })
                    }
                },
                Some(Token::LBrace) | Some(Token::RBrace) => {
                    return Err(BvhError::DataCount {
                        expected,
                        found: values.len(),
                    })
                }
            }
        }

        match self.next_token()? {
            None => {}
            Some(Token::Word(word)) => {
                if Decimal::parse(word).is_ok() {
                    return Err(BvhError::DataCount {
                        expected,
                        found: expected + 1,
                    });
                }
                return Err(BvhError::Trailing);
            }
            Some(Token::LBrace) | Some(Token::RBrace) => return Err(BvhError::Trailing),
        }

        Ok(Bvh {
            root,
            motion: Motion {
                frames: frames as u32,
                frame_time,
                values,
            },
        })
    }

    fn parse_root_body(&mut self, name: String) -> Result<Node, BvhError> {
        let offset = self.take_offset()?;
        let channels = self.take_channels(1)?;
        let children = self.parse_children(2)?;
        Ok(Node {
            kind: NodeKind::Root,
            name: Some(name),
            offset,
            channels,
            children,
        })
    }

    fn parse_joint_body(&mut self, name: String, depth: usize) -> Result<Node, BvhError> {
        if depth > MAX_DEPTH {
            return Err(BvhError::Depth { depth });
        }
        let offset = self.take_offset()?;
        let channels = if self.found_word()? == Some("CHANNELS") {
            self.take_channels(0)?
        } else {
            Vec::new()
        };
        let children = self.parse_children(depth + 1)?;
        Ok(Node {
            kind: NodeKind::Joint,
            name: Some(name),
            offset,
            channels,
            children,
        })
    }

    fn parse_end_site(&mut self) -> Result<Node, BvhError> {
        self.expect_word("Site")?;
        self.expect_lbrace()?;
        let offset = self.take_offset()?;
        self.expect_rbrace()?;
        Ok(Node {
            kind: NodeKind::End,
            name: None,
            offset,
            channels: Vec::new(),
            children: Vec::new(),
        })
    }

    fn parse_children(&mut self, depth: usize) -> Result<Vec<Node>, BvhError> {
        if depth > MAX_DEPTH {
            return Err(BvhError::Depth { depth });
        }
        let mut children = Vec::new();
        loop {
            match self.found_word()? {
                Some("JOINT") => {
                    self.bump();
                    let name = self.take_name()?;
                    self.expect_lbrace()?;
                    let joint = self.parse_joint_body(name, depth)?;
                    self.expect_rbrace()?;
                    children.push(joint);
                }
                Some("End") => {
                    self.bump();
                    children.push(self.parse_end_site()?);
                }
                _ => break,
            }
        }
        Ok(children)
    }
}

/// The number of channels of a node and its descendants.
fn total_channels(node: &Node) -> usize {
    let mut total = node.channels.len();
    for child in &node.children {
        total += total_channels(child);
    }
    total
}
