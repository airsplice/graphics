//! MIDI Show Control: SysEx messages `F0 7F <device> 02 <format> <command>
//! <data> F7`, from a lighting desk or show controller.
//!
//! | Command | Does |
//! |---------|------|
//! | GO, with a cue number | take that rundown entry, from 1 |
//! | GO, without one | take the next (the cued entry, or the one after the last taken) |
//! | TIMED GO | as GO; its time is not used |
//! | LOAD, with a cue number | cue that entry, without taking it |
//! | STOP, GO OFF, without a cue number | take everything out |
//! | ALL OFF, RESET | take everything out |
//!
//! Cue numbers are the entry's place in the rundown, so only whole
//! numbers fire (`3` or `3.0`; `3.5` does nothing). STOP and GO OFF with
//! a cue number do nothing, as there is no taking out of one entry; nor
//! do LOAD without one, cue lists and paths (which are not used), and
//! other commands.
//!
//! The device ID is ours (0 to 111) or the all-call (127). The command
//! format can be any, or only video ones (0x30, Video General, to 0x3F)
//! and All-types (0x7F).

use super::Command;

/// The all-call device ID: every device answers it.
pub const ALL_CALL: u8 = 0x7f;
/// The highest individual device ID (0x6F); 0x70 to 0x7E are groups.
pub const MAX_DEVICE: u8 = 111;

/// Which messages to answer.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Filter {
    /// Our device ID, 0 to [`MAX_DEVICE`]. The all-call is always answered.
    pub device: u8,
    /// Every command format (lighting, sound, video...), or only video
    /// ones and All-types.
    pub any_format: bool,
}

impl Default for Filter {
    fn default() -> Self {
        Self { device: 1, any_format: true }
    }
}

/// Whether a command format is a video one: 0x30 (Video General) to 0x3F,
/// or All-types.
fn video_format(format: u8) -> bool {
    matches!(format, 0x30..=0x3f | 0x7f)
}

/// A cue number's place in the rundown: a whole number from 1.
fn entry(cue: &[u8]) -> Option<usize> {
    let text = std::str::from_utf8(cue).ok()?;
    let (whole, fraction) = text.split_once('.').unwrap_or((text, ""));
    if whole.is_empty() || !whole.bytes().all(|b| b.is_ascii_digit()) || !fraction.bytes().all(|b| b == b'0') {
        return None;
    }
    whole.parse().ok().filter(|n| *n >= 1)
}

/// The command an MSC message means and what to show for it, such as
/// "GO 3"; `None` when it is not MSC, not for us, or not a command used.
pub fn command(message: &[u8], filter: Filter) -> Option<(Command, String)> {
    let [0xf0, 0x7f, device, 0x02, format, command, rest @ ..] = message else { return None };
    let data = rest.strip_suffix(&[0xf7])?;
    if *device != filter.device && *device != ALL_CALL {
        return None;
    }
    if !filter.any_format && !video_format(*format) {
        return None;
    }
    // The cue number runs to a 0 (before a cue list) or the end: none,
    // or a whole one; anything else is not for us.
    let cue_at = |data: &[u8]| -> Option<Option<usize>> {
        let cue = data.split(|b| *b == 0).next().unwrap_or(&[]);
        if cue.is_empty() { Some(None) } else { entry(cue).map(Some) }
    };
    let go = |name: &str, data: &[u8]| {
        Some(match cue_at(data)? {
            Some(n) => (Command::Take(n), format!("{name} {n}")),
            None => (Command::Next, name.to_string()),
        })
    };
    let off = |name: &str| match cue_at(data) {
        Some(None) => Some((Command::OutAll, name.to_string())),
        _ => None,
    };
    match command {
        0x01 => go("GO", data),
        // Five bytes of time, then the cue.
        0x04 => go("TIMED GO", data.get(5..).unwrap_or(&[])),
        0x05 => {
            let n = cue_at(data)??;
            Some((Command::Cue(n), format!("LOAD {n}")))
        }
        0x02 => off("STOP"),
        0x0b => off("GO OFF"),
        0x08 => Some((Command::OutAll, "ALL OFF".into())),
        0x0a => Some((Command::OutAll, "RESET".into())),
        _ => None,
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    const ANY: Filter = Filter { device: 1, any_format: true };
    const VIDEO: Filter = Filter { device: 1, any_format: false };

    /// An MSC message to `device` in `format`.
    pub fn msc(device: u8, format: u8, command: u8, data: &[u8]) -> Vec<u8> {
        let mut m = vec![0xf0, 0x7f, device, 0x02, format, command];
        m.extend(data);
        m.push(0xf7);
        m
    }

    fn run(m: &[u8], filter: Filter) -> Option<(Command, String)> {
        super::command(m, filter)
    }

    fn does(c: Command, label: &str) -> Option<(Command, String)> {
        Some((c, label.into()))
    }

    #[test]
    fn go_takes_the_cue_numbered_entry_or_the_next() {
        assert_eq!(run(&msc(1, 0x01, 0x01, b"3"), ANY), does(Command::Take(3), "GO 3"));
        assert_eq!(run(&msc(1, 0x01, 0x01, b"3.0"), ANY), does(Command::Take(3), "GO 3"));
        assert_eq!(run(&msc(1, 0x01, 0x01, b"3."), ANY), does(Command::Take(3), "GO 3"));
        assert_eq!(run(&msc(1, 0x01, 0x01, b"12.00\x001"), ANY), does(Command::Take(12), "GO 12"), "with a cue list");
        assert_eq!(run(&msc(1, 0x01, 0x01, b""), ANY), does(Command::Next, "GO"));
        assert_eq!(run(&msc(1, 0x01, 0x01, b"\x001"), ANY), does(Command::Next, "GO"), "a cue list alone");
        for bad in [&b"3.5"[..], b"0", b"0.0", b".5", b"-3", b"x", b"3a", &[0xff]] {
            assert_eq!(run(&msc(1, 0x01, 0x01, bad), ANY), None, "{bad:?}");
        }
        assert_eq!(run(&msc(1, 0x01, 0x04, &[0, 0, 5, 0, 0, b'7']), ANY), does(Command::Take(7), "TIMED GO 7"));
        assert_eq!(run(&msc(1, 0x01, 0x04, &[0, 0, 5, 0, 0]), ANY), does(Command::Next, "TIMED GO"));
    }

    #[test]
    fn load_cues() {
        assert_eq!(run(&msc(1, 0x30, 0x05, b"4"), ANY), does(Command::Cue(4), "LOAD 4"));
        assert_eq!(run(&msc(1, 0x30, 0x05, b"4.0\x002"), ANY), does(Command::Cue(4), "LOAD 4"));
        assert_eq!(run(&msc(1, 0x30, 0x05, b""), ANY), None, "LOAD needs a cue");
        assert_eq!(run(&msc(1, 0x30, 0x05, b"4.5"), ANY), None);
    }

    #[test]
    fn stop_go_off_all_off_and_reset_take_everything_out() {
        assert_eq!(run(&msc(1, 0x30, 0x02, b""), ANY), does(Command::OutAll, "STOP"));
        assert_eq!(run(&msc(1, 0x30, 0x0b, b""), ANY), does(Command::OutAll, "GO OFF"));
        assert_eq!(run(&msc(1, 0x30, 0x02, b"3"), ANY), None, "STOP of one cue");
        assert_eq!(run(&msc(1, 0x30, 0x0b, b"3"), ANY), None, "GO OFF of one cue");
        assert_eq!(run(&msc(1, 0x30, 0x08, b""), ANY), does(Command::OutAll, "ALL OFF"));
        assert_eq!(run(&msc(1, 0x30, 0x0a, b""), ANY), does(Command::OutAll, "RESET"));
        assert_eq!(run(&msc(1, 0x30, 0x03, b""), ANY), None, "RESUME is not used");
        assert_eq!(run(&msc(1, 0x30, 0x07, b"\x05"), ANY), None, "FIRE is not used");
    }

    #[test]
    fn only_our_device_or_the_all_call_answers() {
        assert_eq!(run(&msc(2, 0x01, 0x01, b"3"), ANY), None, "another device");
        assert_eq!(run(&msc(0x70, 0x01, 0x01, b"3"), ANY), None, "a group");
        assert!(run(&msc(ALL_CALL, 0x01, 0x01, b"3"), ANY).is_some(), "the all-call");
        for device in [0, MAX_DEVICE] {
            let f = Filter { device, any_format: true };
            assert_eq!(run(&msc(device, 0x01, 0x01, b"3"), f), does(Command::Take(3), "GO 3"), "device {device}");
            assert_eq!(run(&msc(device ^ 1, 0x01, 0x01, b"3"), f), None);
        }
    }

    #[test]
    fn formats_any_or_video_only() {
        assert!(run(&msc(1, 0x01, 0x01, b"3"), ANY).is_some(), "lighting, any format");
        assert!(run(&msc(1, 0x10, 0x01, b"3"), ANY).is_some(), "sound, any format");
        assert_eq!(run(&msc(1, 0x01, 0x01, b"3"), VIDEO), None, "lighting");
        assert_eq!(run(&msc(1, 0x10, 0x01, b"3"), VIDEO), None, "sound");
        assert_eq!(run(&msc(1, 0x40, 0x01, b"3"), VIDEO), None, "projection");
        assert!(run(&msc(1, 0x30, 0x01, b"3"), VIDEO).is_some(), "Video General");
        assert!(run(&msc(1, 0x3f, 0x01, b"3"), VIDEO).is_some(), "another video format");
        assert!(run(&msc(1, 0x7f, 0x01, b"3"), VIDEO).is_some(), "All-types");
        assert!(run(&msc(ALL_CALL, 0x30, 0x01, b"3"), VIDEO).is_some(), "the all-call, in video");
    }

    #[test]
    fn other_messages_are_ignored() {
        assert_eq!(run(&[0x90, 60, 100], ANY), None, "a note");
        assert_eq!(run(&[0xf0, 0x7e, 1, 0x06, 0x01, 0xf7], ANY), None, "another SysEx");
        assert_eq!(run(&[0xf0, 0x7f, 1, 0x01, 0x01, 0x01, 0xf7], ANY), None, "MIDI time code, not MSC");
        assert_eq!(run(&msc(1, 0x01, 0x01, b"3")[..7], ANY), None, "cut short");
        assert_eq!(run(&[], ANY), None);
        assert_eq!(run(&[0xf0, 0xf7], ANY), None);
    }
}
