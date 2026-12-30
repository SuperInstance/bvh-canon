//! The model a file is read into.
//!
//! The model keeps what the file says and nothing else: joint names as they
//! were written, channel names in the order they were declared, offsets as
//! exact decimals. What the file did *not* say — units, frame rate meaning,
//! the rotation order behind a channel name — is not invented here.

use crate::decimal::Decimal;
use alloc::string::String;
use alloc::vec::Vec;

/// What a node is.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum NodeKind {
    /// The root of the hierarchy.
    Root,
    /// A named joint.
    Joint,
    /// The end of a joint's chain.
    End,
}

impl NodeKind {
    /// The canonical spelling of the kind.
    pub const fn as_str(self) -> &'static str {
        match self {
            NodeKind::Root => "ROOT",
            NodeKind::Joint => "JOINT",
            NodeKind::End => "END",
        }
    }
}

/// A channel of a node, from the closed table in `SPEC.md` section 1.1.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Channel {
    /// `Xposition`.
    Xposition,
    /// `Yposition`.
    Yposition,
    /// `Zposition`.
    Zposition,
    /// `Xrotation`.
    Xrotation,
    /// `Yrotation`.
    Yrotation,
    /// `Zrotation`.
    Zrotation,
    /// `Xscale`.
    Xscale,
    /// `Yscale`.
    Yscale,
    /// `Zscale`.
    Zscale,
}

impl Channel {
    /// Every channel of the table, in table order.
    pub const ALL: [Channel; 9] = [
        Channel::Xposition,
        Channel::Yposition,
        Channel::Zposition,
        Channel::Xrotation,
        Channel::Yrotation,
        Channel::Zrotation,
        Channel::Xscale,
        Channel::Yscale,
        Channel::Zscale,
    ];

    /// The canonical spelling of the channel.
    pub const fn as_str(self) -> &'static str {
        match self {
            Channel::Xposition => "Xposition",
            Channel::Yposition => "Yposition",
            Channel::Zposition => "Zposition",
            Channel::Xrotation => "Xrotation",
            Channel::Yrotation => "Yrotation",
            Channel::Zrotation => "Zrotation",
            Channel::Xscale => "Xscale",
            Channel::Yscale => "Yscale",
            Channel::Zscale => "Zscale",
        }
    }

    /// The channel a word names, if the word names one.
    pub fn from_word(word: &str) -> Option<Channel> {
        Channel::ALL.iter().copied().find(|c| c.as_str() == word)
    }
}

/// A node of the hierarchy.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Node {
    /// What the node is.
    pub kind: NodeKind,
    /// The name, for a root or a joint. An end site has none.
    pub name: Option<String>,
    /// The offset from the parent, in file order.
    pub offset: [Decimal; 3],
    /// The channels, in declaration order.
    pub channels: Vec<Channel>,
    /// The children, in file order.
    pub children: Vec<Node>,
}

/// The motion section.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Motion {
    /// The number of frames.
    pub frames: u32,
    /// The time between frames.
    pub frame_time: Decimal,
    /// Every value of every frame, flattened in file order.
    pub values: Vec<Decimal>,
}

/// A whole file.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Bvh {
    /// The root of the hierarchy.
    pub root: Node,
    /// The motion section.
    pub motion: Motion,
}

impl Bvh {
    /// The number of channels of every node, in tree order.
    pub fn total_channels(&self) -> usize {
        fn walk(node: &Node, total: &mut usize) {
            *total += node.channels.len();
            for child in &node.children {
                walk(child, total);
            }
        }
        let mut total = 0usize;
        walk(&self.root, &mut total);
        total
    }
}
