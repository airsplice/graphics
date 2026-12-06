//! OSC commands. Everything is under `/airsplice/graphics`:
//!
//! | Address | Arguments | Does |
//! |---------|-----------|------|
//! | `/take/<n>` | none, or a press | take rundown entry n (from 1) to air |
//! | `/take` | n | the same, the entry as an argument |
//! | `/cue/<n>` | none, or a press | cue entry n, without taking it |
//! | `/cue` | n | the same, the entry as an argument |
//! | `/next` | none, or a press | take the cued entry (or the one after the last taken) |
//! | `/out` | none, or a press (true) | take everything out |
//! | `/out/<n>` | none, or a press | take out playout layer n (from 1) |
//! | `/out` | n | the same, the layer as an argument |
//! | `/set/<n>/<field>` | one value: a string, int or float | set that field of entry n |
//!
//! Buttons on control surfaces send 1 when pressed and 0 when released, so
//! a lone 0 (or false) does nothing where no argument is needed. Note
//! that `/out` with a number takes out that layer: a button sending 1 to
//! `/out` takes out layer 1, and taking everything out needs no argument
//! (or true).
//!
//! Entry and layer numbers are whole: `3` or `3.0`, not `3.5` or `0`. A
//! value for `/set` is sent as text, floats without trailing zeros where
//! whole (`2.0` is `"2"`, `2.5` is `"2.5"`). Bundles run at once, in
//! order; their time tags are not waited for.

use rosc::{OscPacket, OscType};

use super::Command;

/// What every address starts with.
pub const PREFIX: &str = "/airsplice/graphics";

/// The commands in an OSC packet, in order; none if it is not OSC or not
/// for us.
pub fn commands(packet: &[u8]) -> Vec<Command> {
    let mut out = Vec::new();
    if let Ok((_, packet)) = rosc::decoder::decode_udp(packet) {
        collect(packet, &mut out);
    }
    out
}

fn collect(packet: OscPacket, out: &mut Vec<Command>) {
    match packet {
        OscPacket::Message(m) => out.extend(command(&m.addr, &m.args)),
        OscPacket::Bundle(b) => {
            for p in b.content {
                collect(p, out);
            }
        }
    }
}

fn number(arg: Option<&OscType>) -> Option<f64> {
    match arg? {
        OscType::Int(v) => Some(*v as f64),
        OscType::Long(v) => Some(*v as f64),
        OscType::Float(v) => Some(*v as f64),
        OscType::Double(v) => Some(*v),
        OscType::Bool(v) => Some(*v as u8 as f64),
        _ => None,
    }
}

/// A trigger: no arguments, or a button's press (anything but 0).
fn pressed(args: &[OscType]) -> bool {
    args.is_empty() || number(args.first()).is_some_and(|v| v != 0.0)
}

/// A whole number from 1, up to `max`.
fn whole(v: f64, max: f64) -> Option<f64> {
    (v >= 1.0 && v.fract() == 0.0 && v <= max).then_some(v)
}

/// An entry or layer number as an argument: an int or a whole float, not
/// a bool.
fn argument(args: &[OscType], max: f64) -> Option<f64> {
    match args {
        [OscType::Bool(_)] => None,
        [arg] => whole(number(Some(arg))?, max),
        _ => None,
    }
}

/// An entry or layer number in an address: digits only.
fn path_number<T: std::str::FromStr>(text: &str) -> Option<T> {
    if text.is_empty() || !text.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    text.parse().ok()
}

/// A float as text, as sent (an f32's 0.1 is "0.1", not 0.10000000149),
/// without trailing zeros; -0 is "0".
fn float<T: ToString + Into<f64> + Copy>(v: T) -> Option<String> {
    let wide: f64 = v.into();
    wide.is_finite().then(|| if wide == 0.0 { "0".into() } else { v.to_string() })
}

/// A value for `/set`, as text.
fn text(args: &[OscType]) -> Option<String> {
    match args {
        [OscType::String(s)] => Some(s.clone()),
        [OscType::Int(v)] => Some(v.to_string()),
        [OscType::Long(v)] => Some(v.to_string()),
        [OscType::Float(v)] => float(*v),
        [OscType::Double(v)] => float(*v),
        _ => None,
    }
}

/// The command a message means, if any. `addr` is the whole address.
pub fn command(addr: &str, args: &[OscType]) -> Option<Command> {
    let rest = addr.strip_prefix(PREFIX)?.strip_prefix('/')?;
    let entry = |n: &str| path_number::<usize>(n).filter(|n| *n >= 1);
    let layer = |n: &str| path_number::<u32>(n).filter(|n| *n >= 1);
    let trigger = |c: Command| pressed(args).then_some(c);
    let (word, tail) = match rest.split_once('/') {
        Some((word, tail)) => (word, Some(tail)),
        None => (rest, None),
    };
    match (word, tail) {
        ("take", Some(n)) => trigger(Command::Take(entry(n)?)),
        ("take", None) => Some(Command::Take(argument(args, usize::MAX as f64)? as usize)),
        ("cue", Some(n)) => trigger(Command::Cue(entry(n)?)),
        ("cue", None) => Some(Command::Cue(argument(args, usize::MAX as f64)? as usize)),
        ("next", None) => trigger(Command::Next),
        ("update", Some(n)) => trigger(Command::Update(Some(entry(n)?))),
        ("update", None) => trigger(Command::Update(None)),
        ("out", Some(n)) => trigger(Command::OutLayer(layer(n)?)),
        ("out", None) => match args {
            [] | [OscType::Bool(true)] => Some(Command::OutAll),
            _ => Some(Command::OutLayer(argument(args, u32::MAX as f64)? as u32)),
        },
        ("set", Some(tail)) => {
            let (n, field) = tail.split_once('/')?;
            if field.is_empty() {
                return None;
            }
            Some(Command::Set { entry: entry(n)?, field: field.into(), value: text(args)? })
        }
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use rosc::{OscBundle, OscMessage, OscTime, encoder};

    fn at(path: &str, args: Vec<OscType>) -> Option<Command> {
        command(&format!("{PREFIX}{path}"), &args)
    }

    fn set(entry: usize, field: &str, value: &str) -> Option<Command> {
        Some(Command::Set { entry, field: field.into(), value: value.into() })
    }

    #[test]
    fn update_the_cued_entry_or_one_by_number() {
        assert_eq!(at("/update", vec![]), Some(Command::Update(None)));
        assert_eq!(at("/update/4", vec![OscType::Float(1.0)]), Some(Command::Update(Some(4))));
        assert_eq!(at("/update/4", vec![OscType::Float(0.0)]), None, "release");
        assert_eq!(at("/update/0", vec![]), None);
    }

    #[test]
    fn take_and_cue_by_address_or_argument() {
        for (word, c) in [("take", Command::Take as fn(usize) -> Command), ("cue", Command::Cue)] {
            assert_eq!(at(&format!("/{word}/3"), vec![]), Some(c(3)));
            assert_eq!(at(&format!("/{word}/3"), vec![OscType::Float(1.0)]), Some(c(3)), "press");
            assert_eq!(at(&format!("/{word}/3"), vec![OscType::Bool(true)]), Some(c(3)), "press");
            assert_eq!(at(&format!("/{word}/3"), vec![OscType::Float(0.0)]), None, "release");
            assert_eq!(at(&format!("/{word}/3"), vec![OscType::Int(0)]), None, "release");
            assert_eq!(at(&format!("/{word}/3"), vec![OscType::Bool(false)]), None, "release");
            assert_eq!(at(&format!("/{word}"), vec![OscType::Int(12)]), Some(c(12)));
            assert_eq!(at(&format!("/{word}"), vec![OscType::Long(12)]), Some(c(12)));
            assert_eq!(at(&format!("/{word}"), vec![OscType::Float(2.0)]), Some(c(2)));
            assert_eq!(at(&format!("/{word}"), vec![OscType::Double(2.0)]), Some(c(2)));
            for bad in [
                vec![],
                vec![OscType::Int(0)],
                vec![OscType::Int(-1)],
                vec![OscType::Float(2.5)],
                vec![OscType::Float(f32::NAN)],
                vec![OscType::Bool(true)],
                vec![OscType::String("3".into())],
                vec![OscType::Int(3), OscType::Int(4)],
            ] {
                assert_eq!(at(&format!("/{word}"), bad.clone()), None, "{word} {bad:?}");
            }
            for bad in ["0", "x", "-1", "+3", "3.0", "", "3/4"] {
                assert_eq!(at(&format!("/{word}/{bad}"), vec![]), None, "{word}/{bad}");
            }
        }
    }

    #[test]
    fn next_triggers_on_press_only() {
        assert_eq!(at("/next", vec![]), Some(Command::Next));
        assert_eq!(at("/next", vec![OscType::Int(1)]), Some(Command::Next));
        assert_eq!(at("/next", vec![OscType::Float(1.0)]), Some(Command::Next));
        assert_eq!(at("/next", vec![OscType::Bool(true)]), Some(Command::Next));
        assert_eq!(at("/next", vec![OscType::Int(0)]), None);
        assert_eq!(at("/next", vec![OscType::Float(0.0)]), None);
        assert_eq!(at("/next", vec![OscType::Bool(false)]), None);
        assert_eq!(at("/next/2", vec![]), None);
    }

    #[test]
    fn out_all_or_by_layer() {
        assert_eq!(at("/out", vec![]), Some(Command::OutAll));
        assert_eq!(at("/out", vec![OscType::Bool(true)]), Some(Command::OutAll), "press");
        assert_eq!(at("/out", vec![OscType::Bool(false)]), None, "release");
        assert_eq!(at("/out", vec![OscType::Int(0)]), None, "release");
        assert_eq!(at("/out", vec![OscType::Float(0.0)]), None, "release");
        assert_eq!(at("/out", vec![OscType::Int(2)]), Some(Command::OutLayer(2)));
        assert_eq!(at("/out", vec![OscType::Float(2.0)]), Some(Command::OutLayer(2)));
        assert_eq!(at("/out", vec![OscType::Float(2.5)]), None);
        assert_eq!(at("/out", vec![OscType::Long(u32::MAX as i64 + 1)]), None, "too big a layer");
        assert_eq!(at("/out/4", vec![]), Some(Command::OutLayer(4)));
        assert_eq!(at("/out/4", vec![OscType::Int(1)]), Some(Command::OutLayer(4)), "press");
        assert_eq!(at("/out/4", vec![OscType::Int(0)]), None, "release");
        assert_eq!(at("/out/0", vec![]), None);
        assert_eq!(at("/out/4294967296", vec![]), None, "too big a layer");
    }

    #[test]
    fn set_sends_one_value_as_text() {
        assert_eq!(at("/set/2/name", vec![OscType::String("Ada Lovelace".into())]), set(2, "name", "Ada Lovelace"));
        assert_eq!(at("/set/2/name", vec![OscType::String(String::new())]), set(2, "name", ""), "clearing a field");
        assert_eq!(at("/set/2/score", vec![OscType::Int(-7)]), set(2, "score", "-7"));
        assert_eq!(at("/set/2/score", vec![OscType::Long(1 << 40)]), set(2, "score", "1099511627776"));
        assert_eq!(at("/set/2/score", vec![OscType::Float(3.0)]), set(2, "score", "3"), "no trailing zeros");
        assert_eq!(at("/set/2/score", vec![OscType::Float(2.5)]), set(2, "score", "2.5"));
        assert_eq!(at("/set/2/score", vec![OscType::Float(0.1)]), set(2, "score", "0.1"), "as sent, not widened");
        assert_eq!(at("/set/2/score", vec![OscType::Float(-0.0)]), set(2, "score", "0"));
        assert_eq!(at("/set/2/score", vec![OscType::Double(12.0)]), set(2, "score", "12"));
        assert_eq!(at("/set/2/score", vec![OscType::Double(1.25)]), set(2, "score", "1.25"));
        assert_eq!(at("/set/2/score", vec![OscType::Float(1e6)]), set(2, "score", "1000000"));
        for bad in [
            vec![],
            vec![OscType::String("a".into()), OscType::String("b".into())],
            vec![OscType::Float(f32::INFINITY)],
            vec![OscType::Double(f64::NAN)],
            vec![OscType::Bool(true)],
            vec![OscType::Nil],
        ] {
            assert_eq!(at("/set/2/score", bad.clone()), None, "{bad:?}");
        }
        let v = || vec![OscType::String("x".into())];
        assert_eq!(at("/set/0/name", v()), None, "entries count from 1");
        assert_eq!(at("/set/2/", v()), None, "no field");
        assert_eq!(at("/set/2", v()), None, "no field");
        assert_eq!(at("/set", v()), None);
        assert_eq!(at("/set/x/name", v()), None);
    }

    #[test]
    fn other_addresses_are_ignored() {
        assert_eq!(command("/airsplice/graphics", &[]), None);
        assert_eq!(command("/airsplice/graphics/", &[]), None);
        assert_eq!(command("/airsplice/graphicstake/1", &[]), None);
        assert_eq!(command("/airsplice/clip/1", &[]), None, "the player's");
        assert_eq!(command("/airsplice/graphics/play", &[]), None);
        assert_eq!(command("/other/graphics/take/1", &[]), None);
    }

    #[test]
    fn packets_and_bundles_run_in_order() {
        let msg = |addr: &str| OscPacket::Message(OscMessage { addr: addr.into(), args: vec![] });
        let bundle = OscPacket::Bundle(OscBundle {
            timetag: OscTime { seconds: 0, fractional: 1 },
            content: vec![
                msg("/airsplice/graphics/cue/2"),
                msg("/other/take/2"),
                OscPacket::Bundle(OscBundle { timetag: OscTime { seconds: 0, fractional: 1 }, content: vec![msg("/airsplice/graphics/next")] }),
                msg("/airsplice/graphics/out"),
            ],
        });
        assert_eq!(commands(&encoder::encode(&bundle).unwrap()), vec![Command::Cue(2), Command::Next, Command::OutAll]);
        assert_eq!(commands(&encoder::encode(&msg("/airsplice/graphics/take/9")).unwrap()), vec![Command::Take(9)]);
        assert_eq!(commands(b"not osc"), vec![]);
        assert_eq!(commands(&[]), vec![]);
    }
}
