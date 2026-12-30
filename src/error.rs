//! Why this crate refused, and the closed vocabulary it maps onto.
//!
//! Every refusal here comes from a rule in `SPEC.md`; the code strings are
//! the ones the independent oracle reports, so that a conformance harness
//! can compare two readers without either of them leaking internal detail.

use alloc::string::String;

/// A declaration or a reading this crate could not honour.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum BvhError {
    /// The input is not valid UTF-8.
    Encoding,
    /// The input holds a control byte that is not tab, CR or LF.
    Control,
    /// A number is not in the accepted syntax.
    Number {
        /// The offending text.
        text: String,
    },
    /// A number is outside the representable range.
    NumberRange {
        /// The offending text.
        text: String,
    },
    /// A word appeared where a keyword was required.
    Keyword {
        /// The word that was found.
        found: String,
        /// The keyword that was required.
        expected: String,
    },
    /// A name is missing, or a brace appeared where a name was required.
    Name,
    /// A block does not match the grammar.
    Structure {
        /// What the reader was doing.
        detail: String,
    },
    /// The hierarchy nests deeper than the declared limit.
    Depth {
        /// The depth that was reached.
        depth: usize,
    },
    /// A channel name is outside the declared table.
    ChannelType {
        /// The channel name that was found.
        found: String,
    },
    /// A channel count is outside the declared range, or the number of
    /// channel names does not match the declared count.
    ChannelCount {
        /// The count that was declared.
        declared: usize,
        /// The number of channel names that were read.
        found: usize,
    },
    /// A frame count is negative or above the declared limit.
    Frames {
        /// The count that was declared.
        declared: i64,
    },
    /// A frame time is negative.
    FrameTime,
    /// The data section is not exactly `frames * channels` numbers.
    DataCount {
        /// The number of values the section must hold.
        expected: usize,
        /// The number of values it held.
        found: usize,
    },
    /// Something follows the data section.
    Trailing,
    /// The input ended in the middle of a declaration.
    Eof,
}

impl BvhError {
    /// The closed code vocabulary of `SPEC.md` section 6.
    pub const fn code(&self) -> &'static str {
        match self {
            Self::Encoding => "E_ENCODING",
            Self::Control => "E_CONTROL",
            Self::Number { .. } => "E_NUMBER",
            Self::NumberRange { .. } => "E_NUMBER_RANGE",
            Self::Keyword { .. } => "E_KEYWORD",
            Self::Name => "E_NAME",
            Self::Structure { .. } => "E_STRUCTURE",
            Self::Depth { .. } => "E_DEPTH",
            Self::ChannelType { .. } => "E_CHANNEL_TYPE",
            Self::ChannelCount { .. } => "E_CHANNEL_COUNT",
            Self::Frames { .. } => "E_FRAMES",
            Self::FrameTime => "E_FRAME_TIME",
            Self::DataCount { .. } => "E_DATA_COUNT",
            Self::Trailing => "E_TRAILING",
            Self::Eof => "E_EOF",
        }
    }
}

impl core::fmt::Display for BvhError {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        match self {
            Self::Encoding => f.write_str("the input is not valid UTF-8"),
            Self::Control => {
                f.write_str("the input holds a control byte that is not tab, CR or LF")
            }
            Self::Number { text } => write!(f, "{text:?} is not a number this crate accepts"),
            Self::NumberRange { text } => write!(f, "{text:?} is outside the representable range"),
            Self::Keyword { found, expected } => {
                write!(f, "expected {expected:?} and found {found:?}")
            }
            Self::Name => {
                f.write_str("a name is missing, or a brace appeared where one was required")
            }
            Self::Structure { detail } => {
                write!(f, "the block does not match the grammar: {detail}")
            }
            Self::Depth { depth } => write!(f, "the hierarchy nests {depth} blocks deep"),
            Self::ChannelType { found } => write!(f, "{found:?} is not a channel in the table"),
            Self::ChannelCount { declared, found } => {
                write!(
                    f,
                    "the channel count {declared} does not match {found} channel names"
                )
            }
            Self::Frames { declared } => write!(f, "the frame count {declared} is not usable"),
            Self::FrameTime => f.write_str("the frame time is negative"),
            Self::DataCount { expected, found } => {
                write!(
                    f,
                    "the data section holds {found} values and must hold {expected}"
                )
            }
            Self::Trailing => f.write_str("something follows the data section"),
            Self::Eof => f.write_str("the input ended in the middle of a declaration"),
        }
    }
}

#[cfg(feature = "std")]
impl std::error::Error for BvhError {}
