//! MIDI input from every port the OS has, for MIDI Show Control and plain
//! MIDI, through `airsplice-midi`: whole messages, one at a time, SysEx
//! and channel messages both.
//!
//! Plain MIDI, on any channel:
//!
//! | Message | Does |
//! |---------|------|
//! | Note On n (1 to 127), velocity above 0 | take rundown entry n |
//! | Note On 0, velocity above 0 | take everything out |
//! | Control Change 120 (all sound off) or 123 (all notes off) | take everything out |
//!
//! A Note On with velocity 0 is a Note Off, and like Note Off does
//! nothing; so do other messages.

pub use airsplice_midi::{Handler, Inputs, Messages, Names};

use super::Command;

/// What Graphics shows other MIDI software: its client, and on Linux the
/// port every input is connected to.
pub const NAMES: Names = Names { client: "Airsplice Graphics", port: "Remote control" };

/// The command a plain (not SysEx) MIDI message means, if any.
pub fn command(message: &[u8]) -> Option<Command> {
    match *message {
        [status, 0, velocity] if status & 0xf0 == 0x90 && velocity > 0 => Some(Command::OutAll),
        [status, note @ 1..=127, velocity] if status & 0xf0 == 0x90 && velocity > 0 => Some(Command::Take(note as usize)),
        [status, 120 | 123, _] if status & 0xf0 == 0xb0 => Some(Command::OutAll),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn notes_take_entries_and_note_0_takes_everything_out() {
        assert_eq!(command(&[0x90, 1, 100]), Some(Command::Take(1)));
        assert_eq!(command(&[0x90, 127, 1]), Some(Command::Take(127)));
        assert_eq!(command(&[0x9f, 12, 64]), Some(Command::Take(12)), "any channel");
        assert_eq!(command(&[0x90, 0, 100]), Some(Command::OutAll));
        assert_eq!(command(&[0x95, 0, 1]), Some(Command::OutAll));
        assert_eq!(command(&[0x90, 12, 0]), None, "velocity 0 is a Note Off");
        assert_eq!(command(&[0x90, 0, 0]), None, "velocity 0 is a Note Off");
        assert_eq!(command(&[0x80, 12, 64]), None, "Note Off");
        assert_eq!(command(&[0x90, 128, 64]), None, "not a data byte");
        assert_eq!(command(&[0xa0, 12, 64]), None, "aftertouch");
    }

    #[test]
    fn all_sound_and_all_notes_off_take_everything_out() {
        assert_eq!(command(&[0xb0, 120, 0]), Some(Command::OutAll));
        assert_eq!(command(&[0xb9, 123, 0]), Some(Command::OutAll), "any channel");
        for cc in [0, 1, 7, 64, 121, 122, 124, 127] {
            assert_eq!(command(&[0xb0, cc, 0]), None, "CC {cc}");
        }
    }

    #[test]
    fn other_messages_do_nothing() {
        assert_eq!(command(&[0xc0, 5]), None, "program change");
        assert_eq!(command(&[0xe0, 0, 64]), None, "pitch bend");
        assert_eq!(command(&[0x90, 12]), None, "cut short");
        assert_eq!(command(&[0xf0, 0x7f, 1, 0x02, 0x01, 0x01, 0xf7]), None, "SysEx");
        assert_eq!(command(&[]), None);
    }
}
