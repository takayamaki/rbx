//! Positions inside an mp3 file that rekordbox keeps with each cue (`rbx::mpeg`).
//! rekordbox stores InMpegFrame / InMpegAbs (and Out*) for cues on VBR mp3 files.
//! The rules here were found by matching 136 cue positions that rekordbox wrote
//! (65 VBR mp3 files, 44.1 kHz) against the frames of those files:
//!
//! - InMpegFrame is the cue position in 1/75 s: InFrame (1/150 s) / 2, rounded down.
//! - InMpegAbs is the byte offset of the frame 8 frames before the cue,
//!   counted from the first frame (rekordbox starts decoding there, so playback is ready at the cue).
//! - The first frame is the first one whose header matches the next frame's.
//!   A LAME Xing frame matches, so it counts as frame 0;
//!   the Xing frame ffmpeg writes says "stereo" while the audio frames say "joint stereo",
//!   so it does not count.
//! - CBR files have 0 in both.

mod common;

use common::{mp3_file, mp3_frame, mp3_frame_mpeg2, vbr_frames, JOINT_STEREO, STEREO};
use rbx::mpeg::{self, Position};

/// A LAME VBR file: the Xing frame (same header as the audio) and `count` audio frames.
fn lame_vbr(count: usize) -> (Vec<i64>, Vec<u8>) {
    let mut frames = vec![mp3_frame(128, 44100, JOINT_STEREO, Some("Xing"))];
    frames.extend(vbr_frames(count, JOINT_STEREO));
    mp3_file(&frames)
}

// Order: the most common file first (a VBR mp3 from LAME),
// then CBR, then rarer file layouts, then files rbx refuses.

// --- VBR mp3 ---

/// A LAME VBR mp3: the Xing frame is frame 0, and InMpegAbs points 8 frames before the cue.
#[test]
fn lame_vbr_points_8_frames_before_the_cue() {
    let (offsets, file) = lame_vbr(40);
    let index = mpeg::index(&file).unwrap();

    // 500 ms = InFrame 75 = InMpegFrame 37 = 37 * 588 samples, in MPEG frame 18 (1152 samples each).
    // 8 frames before that is frame 10, counting the Xing frame as frame 0.
    assert_eq!(
        index.position(500),
        Position {
            mpeg_frame: 37,
            abs: offsets[10]
        }
    );
}

/// InMpegFrame is InFrame / 2 (1/75 s), rounded down.
#[test]
fn mpeg_frame_is_half_of_the_cue_frame() {
    let (_, file) = lame_vbr(1200);
    let index = mpeg::index(&file).unwrap();

    // Pairs rekordbox wrote: 14957 ms = InFrame 2243 → 1121, 29285 ms = InFrame 4392 → 2196
    assert_eq!(index.position(14957).mpeg_frame, 1121);
    assert_eq!(index.position(29285).mpeg_frame, 2196);
}

// --- CBR mp3 ---

/// A CBR mp3 has no positions: both are 0.
#[test]
fn cbr_has_no_positions() {
    let frames: Vec<_> = (0..40)
        .map(|_| mp3_frame(320, 44100, JOINT_STEREO, None))
        .collect();
    let (_, file) = mp3_file(&frames);
    let index = mpeg::index(&file).unwrap();

    assert_eq!(
        index.position(500),
        Position {
            mpeg_frame: 0,
            abs: 0
        }
    );
}

// --- file layouts ---

/// An ID3 tag before the frames does not count: offsets start at the first frame.
#[test]
fn offsets_start_after_the_id3_tag() {
    let (offsets, frames) = lame_vbr(40);
    // ID3v2.3 header with a 300-byte body (size in 7-bit bytes: 2 * 128 + 44)
    let mut file = b"ID3\x03\x00\x00\x00\x00\x02\x2c".to_vec();
    file.extend([0u8; 300]);
    file.extend(frames);
    let index = mpeg::index(&file).unwrap();

    assert_eq!(index.position(500).abs, offsets[10]);
}

/// A VBR mp3 without a Xing frame counts from its first frame.
#[test]
fn vbr_without_xing_counts_from_the_first_frame() {
    let (offsets, file) = mp3_file(&vbr_frames(40, JOINT_STEREO));
    let index = mpeg::index(&file).unwrap();

    assert_eq!(index.position(500).abs, offsets[10]);
}

/// ffmpeg's Xing frame has another channel mode than the audio frames, so counting starts after it.
#[test]
fn ffmpeg_xing_frame_is_not_counted() {
    let mut frames = vec![mp3_frame(64, 44100, STEREO, Some("Xing"))];
    frames.extend(vbr_frames(40, JOINT_STEREO));
    let (offsets, file) = mp3_file(&frames);
    let index = mpeg::index(&file).unwrap();

    // Frame 10 counting from the first audio frame, as an offset from that frame
    assert_eq!(index.position(500).abs, offsets[11] - offsets[1]);
}

/// A cue in the first 8 frames points at the first frame (InMpegAbs 0).
#[test]
fn cue_near_the_start_points_at_the_first_frame() {
    let (offsets, file) = lame_vbr(40);
    let index = mpeg::index(&file).unwrap();

    // Pairs rekordbox wrote in LAME files:
    // 98 ms (InMpegFrame 7, frame 3) → InMpegAbs 0,
    // 262 ms (InMpegFrame 19, frame 9) → frame 1, just after the 417-byte Xing frame.
    assert_eq!(
        index.position(98),
        Position {
            mpeg_frame: 7,
            abs: 0
        }
    );
    assert_eq!(
        index.position(262),
        Position {
            mpeg_frame: 19,
            abs: offsets[1]
        }
    );
    assert_eq!(offsets[1], 417);
}

/// A cue whose position falls just short of a frame boundary still lands in the next frame,
/// as rekordbox does (seen with InMpegFrame 7006 → frame 3576).
#[test]
fn cue_just_before_a_frame_boundary() {
    let (offsets, file) = lame_vbr(3700);
    let index = mpeg::index(&file).unwrap();

    // 93424 ms = InMpegFrame 7006 = 4119528 samples = frame 3575.98.
    // rekordbox seeks from frame 3568 (3576 - 8), as if the cue were in frame 3576.
    // Matching all 136 positions in the library needs 24 to 35 samples added before
    // dividing into frames; rbx adds 30.
    assert_eq!(index.position(93424).abs, offsets[3568]);
}

// --- files rbx refuses ---

/// A VBR mp3 at a sample rate other than 44.1 kHz is refused: no rekordbox sample to check against.
#[test]
fn refuses_vbr_at_other_sample_rates() {
    let frames: Vec<_> = (0..40)
        .map(|i| mp3_frame([128, 192][i % 2], 48000, JOINT_STEREO, None))
        .collect();
    let (_, file) = mp3_file(&frames);

    let error = mpeg::index(&file).err().unwrap();
    assert!(error.contains("48000"), "{}", error);
}

/// A CBR mp3 at 48 kHz is fine: it has no positions anyway.
#[test]
fn cbr_at_other_sample_rates_has_no_positions() {
    let frames: Vec<_> = (0..40)
        .map(|_| mp3_frame(192, 48000, JOINT_STEREO, None))
        .collect();
    let (_, file) = mp3_file(&frames);

    let index = mpeg::index(&file).unwrap();
    assert_eq!(
        index.position(500),
        Position {
            mpeg_frame: 0,
            abs: 0
        }
    );
}

/// A CBR MPEG-2 mp3 (22.05 kHz) also has no positions: rekordbox wrote 0 for one in the library.
#[test]
fn cbr_mpeg2_has_no_positions() {
    let frames: Vec<_> = (0..40)
        .map(|_| mp3_frame_mpeg2(160, 22050, JOINT_STEREO))
        .collect();
    let (_, file) = mp3_file(&frames);

    let index = mpeg::index(&file).unwrap();
    assert_eq!(
        index.position(749),
        Position {
            mpeg_frame: 0,
            abs: 0
        }
    );
}

/// A file with no MPEG frames (e.g. an m4a listed as mp3) is refused.
#[test]
fn refuses_a_file_without_mpeg_frames() {
    // The start of an m4a file
    let mut file = b"\x00\x00\x00\x20ftypM4A \x00\x00\x02\x00M4A isommp42".to_vec();
    file.extend([0u8; 4000]);

    assert!(mpeg::index(&file).is_err());
}
