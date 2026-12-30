//! Shared helpers for the test suite: a fixed-seed generator and a
//! builder for valid files.

/// A small fixed-seed generator: xorshift64, seeded by the caller.
///
/// The point of a fixed seed is that a failure is reproducible. Nothing
/// here is random at run time.
pub struct Rng {
    state: u64,
}

impl Rng {
    /// A generator with a fixed seed.
    pub fn new(seed: u64) -> Rng {
        Rng {
            state: seed ^ 0x9e3779b97f4a7c15,
        }
    }

    /// The next value.
    pub fn next_u64(&mut self) -> u64 {
        let mut x = self.state;
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        self.state = x;
        x
    }

    /// A value below `bound`.
    pub fn below(&mut self, bound: u64) -> u64 {
        if bound == 0 {
            return 0;
        }
        self.next_u64() % bound
    }

    /// Bytes from this generator.
    pub fn bytes(&mut self, length: usize) -> Vec<u8> {
        let mut out = Vec::with_capacity(length);
        while out.len() < length {
            let word = self.next_u64().to_le_bytes();
            let take = core::cmp::min(8, length - out.len());
            out.extend_from_slice(&word[..take]);
        }
        out
    }
}

/// One joint of a generated skeleton.
pub struct Joint {
    /// The name of the joint.
    pub name: String,
    /// The channel names, in order.
    pub channels: Vec<&'static str>,
    /// Whether the joint carries an end site.
    pub end_site: bool,
}

/// Build a valid file around a skeleton.
///
/// The values are generated, so the file is different every time, but the
/// shape is always one the contract accepts.
pub fn build_file(rng: &mut Rng, joints: &[Joint], frames: usize) -> Vec<u8> {
    let mut text = String::new();
    text.push_str(
        "HIERARCHY
ROOT Root
{
",
    );
    text.push_str(
        "  OFFSET 0.0 0.0 0.0
",
    );
    text.push_str(
        "  CHANNELS 6 Xposition Yposition Zposition Zrotation Xrotation Yrotation
",
    );
    for joint in joints {
        text.push_str(&format!(
            "  JOINT {}
  {{
",
            joint.name
        ));
        text.push_str(
            "    OFFSET 0.0 1.0 0.0
",
        );
        if !joint.channels.is_empty() {
            text.push_str(&format!(
                "    CHANNELS {} {}
",
                joint.channels.len(),
                joint.channels.join(" ")
            ));
        }
        if joint.end_site {
            text.push_str(
                "    End Site
    {
      OFFSET 0.0 0.0 0.5
    }
",
            );
        }
        text.push_str(
            "  }
",
        );
    }
    text.push_str(
        "}
MOTION
",
    );
    let total: usize = 6 + joints.iter().map(|j| j.channels.len()).sum::<usize>();
    text.push_str(&format!(
        "Frames: {frames}
"
    ));
    text.push_str(
        "Frame Time: 0.033333
",
    );
    for frame in 0..frames {
        let mut parts = Vec::with_capacity(total);
        for _ in 0..total {
            let value = (rng.below(2000) as i64) - 1000;
            parts.push(format!("{value}.0"));
        }
        let _ = frame;
        text.push_str(&parts.join(" "));
        text.push('\n');
    }
    text.into_bytes()
}

/// The names of the channels a generated joint may carry.
pub const CHANNELS: [&str; 9] = [
    "Xposition",
    "Yposition",
    "Zposition",
    "Xrotation",
    "Yrotation",
    "Zrotation",
    "Xscale",
    "Yscale",
    "Zscale",
];
