//! The reader refuses what the contract says it refuses, and reads
//! what the contract says it reads.

use bvh_canon::{parse, BvhError};

const MINIMAL: &str = "HIERARCHY
ROOT Root
{
  OFFSET 0.0 0.0 0.0
  CHANNELS 6 Xposition Yposition Zposition Zrotation Xrotation Yrotation
  JOINT Child
  {
    OFFSET 0.0 1.0 0.0
    CHANNELS 3 Zrotation Xrotation Yrotation
    End Site
    {
      OFFSET 0.0 0.0 0.5
    }
  }
}
MOTION
Frames: 1
Frame Time: 0.033333
0 0 0 0 0 0 0 0 0
";

fn refuse(text: &str, expected: &str) {
    match parse(text.as_bytes()) {
        Ok(_) => panic!("{text:?} should have been refused"),
        Err(error) => assert_eq!(error.code(), expected, "for {text:?}: {error}"),
    }
}

#[test]
fn a_minimal_file_is_read() {
    let file = parse(MINIMAL.as_bytes()).expect("the minimal file is valid");
    assert_eq!(file.motion.frames, 1);
    assert_eq!(file.total_channels(), 9);
    assert_eq!(file.root.name.as_deref(), Some("Root"));
    assert_eq!(file.root.children.len(), 1);
    assert_eq!(file.root.children[0].children.len(), 1);
    assert_eq!(
        file.root.children[0].children[0].kind,
        bvh_canon::NodeKind::End
    );
}

#[test]
fn the_hierarchy_prefix_is_optional() {
    let without = MINIMAL.replace("HIERARCHY\n", "");
    assert!(parse(without.as_bytes()).is_ok());
}

#[test]
fn a_keyword_in_the_wrong_case_is_refused() {
    refuse(&MINIMAL.replace("ROOT Root", "root Root"), "E_KEYWORD");
    refuse(&MINIMAL.replace("MOTION", "motion"), "E_KEYWORD");
    refuse(
        &MINIMAL.replace("OFFSET 0.0 0.0 0.0", "Offset 0.0 0.0 0.0"),
        "E_KEYWORD",
    );
    // A keyword in the wrong case ends the block, so the block is what fails.
    refuse(&MINIMAL.replace("End Site", "end Site"), "E_STRUCTURE");
    refuse(&MINIMAL.replace("Frames:", "frames:"), "E_KEYWORD");
}

#[test]
fn a_channel_outside_the_table_is_refused() {
    refuse(
        &MINIMAL.replace(
            "Zrotation Xrotation Yrotation",
            "Zrotation Xtwist Yrotation",
        ),
        "E_CHANNEL_TYPE",
    );
}

#[test]
fn a_channel_count_that_does_not_match_is_refused() {
    // A declared count that is not matched by the names that follow reads
    // as a name outside the table: the reader cannot know the intent.
    refuse(
        &MINIMAL.replace(
            "CHANNELS 3 Zrotation Xrotation Yrotation",
            "CHANNELS 4 Zrotation Xrotation Yrotation",
        ),
        "E_CHANNEL_TYPE",
    );
    refuse(
        &MINIMAL.replace("CHANNELS 6 ", "CHANNELS 12 "),
        "E_CHANNEL_COUNT",
    );
}

#[test]
fn a_frame_count_that_does_not_match_the_data_is_refused() {
    refuse(&MINIMAL.replace("Frames: 1", "Frames: 2"), "E_DATA_COUNT");
    refuse(&MINIMAL.replace("Frames: 1", "Frames: 0"), "E_DATA_COUNT");
}

#[test]
fn a_truncated_file_is_refused() {
    let cut = &MINIMAL[..MINIMAL.len() / 2];
    refuse(cut, "E_EOF");
}

#[test]
fn a_control_byte_is_refused() {
    let with_control = MINIMAL.replace("MOTION", "MOT\u{0c}ION");
    refuse(&with_control, "E_CONTROL");
}

#[test]
fn bytes_that_are_not_utf8_are_refused() {
    let mut bytes = MINIMAL.as_bytes().to_vec();
    bytes.insert(0, 0xff);
    match parse(&bytes) {
        Err(BvhError::Encoding) => {}
        other => panic!("expected an encoding refusal, got {other:?}"),
    }
}

#[test]
fn a_negative_frame_time_is_refused() {
    refuse(
        &MINIMAL.replace("Frame Time: 0.033333", "Frame Time: -0.033333"),
        "E_FRAME_TIME",
    );
}

#[test]
fn something_after_the_data_is_refused() {
    refuse(
        &MINIMAL.replace("0 0 0 0 0 0 0 0 0\n", "0 0 0 0 0 0 0 0 0\n1 2 3\n"),
        "E_DATA_COUNT",
    );
    refuse(
        &MINIMAL.replace("0 0 0 0 0 0 0 0 0\n", "0 0 0 0 0 0 0 0 0\nend\n"),
        "E_TRAILING",
    );
}

#[test]
fn a_negative_frame_count_is_refused() {
    refuse(&MINIMAL.replace("Frames: 1", "Frames: -1"), "E_FRAMES");
}

#[test]
fn a_negative_offset_is_read() {
    let file = parse(
        MINIMAL
            .replace("OFFSET 0.0 1.0 0.0", "OFFSET -3.64953 1.0 0.0")
            .as_bytes(),
    )
    .expect("a negative offset is legal");
    let offset = file.root.children[0].offset[0];
    assert_eq!(offset.canonical_text(), "-3.64953");
}

#[test]
fn a_joint_without_a_channel_declaration_has_no_channels() {
    let text = MINIMAL
        .replace("    CHANNELS 3 Zrotation Xrotation Yrotation\n", "")
        .replace("0 0 0 0 0 0 0 0 0", "0 0 0 0 0 0");
    let file = parse(text.as_bytes()).expect("a joint may omit its channels");
    assert_eq!(file.root.children[0].channels.len(), 0);
    // and the frame count follows the channels that are actually there
    assert_eq!(file.total_channels(), 6);
}

#[test]
fn a_name_that_is_not_ascii_is_kept_verbatim() {
    let text = MINIMAL.replace("JOINT Child", "JOINT Spiné中");
    let file = parse(text.as_bytes()).expect("a name may hold any UTF-8");
    assert_eq!(file.root.children[0].name.as_deref(), Some("Spiné中"));
    assert!(file.canonical_json().contains("Spiné中"));
}

#[test]
fn a_name_that_spells_a_keyword_is_kept_verbatim() {
    let text = MINIMAL.replace("JOINT Child", "JOINT End");
    let file = parse(text.as_bytes()).expect("a name may spell a keyword");
    assert_eq!(file.root.children[0].name.as_deref(), Some("End"));
}

#[test]
fn whitespace_does_not_change_the_digest() {
    let spaced = MINIMAL
        .replace("OFFSET 0.0 0.0 0.0", "OFFSET\t0.0   0.0\n  0.0")
        .replace("Frames: 1", "Frames:\t1");
    let left = parse(MINIMAL.as_bytes()).unwrap();
    let right = parse(spaced.as_bytes()).unwrap();
    assert_eq!(left.digest(), right.digest());
}
