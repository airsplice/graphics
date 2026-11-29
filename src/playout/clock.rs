//! Clocks and timers as text.
//!
//! A format is written with these, anything else as it is:
//!
//! | Token | Is |
//! |---|---|
//! | `HH`, `H` | hours, 00 to 23 (a timer's whole hours), two digits or as few as needed |
//! | `hh`, `h` | hours on a 12-hour clock, 1 to 12 |
//! | `mm`, `m` | minutes (a timer without hours in its format counts all of them) |
//! | `ss`, `s` | seconds (likewise) |
//! | `f` | tenths of a second |
//! | `a` | AM or PM |

use crate::graphic::Clock;

/// A clock's text, `elapsed` seconds after it was taken, at `local`
/// seconds after midnight.
pub fn read(clock: &Clock, elapsed: f64, local: f64) -> String {
    match clock {
        Clock::TimeOfDay { format: f } => format(f, local.rem_euclid(86_400.0), true),
        // A countdown shows a second until it has fully passed, as on any
        // timer: 10 s reads 10 for its first second.
        Clock::Countdown { seconds, format: f } => {
            let left = (seconds - elapsed.max(0.0)).max(0.0);
            let shown = if f.contains('f') { left } else { left.ceil() };
            format(f, shown, false)
        }
        Clock::CountUp { format: f } => format(f, elapsed.max(0.0), false),
    }
}

/// `secs` written as `pattern` says: a time of day, or a duration.
pub fn format(pattern: &str, secs: f64, time_of_day: bool) -> String {
    let total = secs.max(0.0);
    let tenths = ((total * 10.0).floor() as u64) % 10;
    let whole = total.floor() as u64;
    let has = |t: char| pattern.contains(t);
    // A duration's biggest unit holds the rest: "mm:ss" for 70 minutes
    // reads 70:00.
    let (h, m, s) = if time_of_day || has('H') || has('h') {
        (whole / 3600, (whole / 60) % 60, whole % 60)
    } else if has('m') {
        (0, whole / 60, whole % 60)
    } else {
        (0, 0, whole)
    };
    let h24 = if time_of_day { h % 24 } else { h };
    let h12 = match h24 % 12 {
        0 => 12,
        x => x,
    };
    let mut out = String::new();
    let chars: Vec<char> = pattern.chars().collect();
    let mut i = 0;
    while i < chars.len() {
        let c = chars[i];
        let double = chars.get(i + 1) == Some(&c);
        let n = if double { 2 } else { 1 };
        let num = |v: u64| if double { format!("{v:02}") } else { v.to_string() };
        match c {
            'H' => out.push_str(&num(h24)),
            'h' => out.push_str(&num(h12)),
            'm' => out.push_str(&num(m)),
            's' => out.push_str(&num(s)),
            'f' => {
                out.push_str(&tenths.to_string());
                i += 1;
                continue;
            }
            'a' => {
                out.push_str(if h24 < 12 { "AM" } else { "PM" });
                i += 1;
                continue;
            }
            other => {
                out.push(other);
                i += 1;
                continue;
            }
        }
        i += n;
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn times_of_day() {
        let t = 13.0 * 3600.0 + 5.0 * 60.0 + 9.0;
        assert_eq!(format("HH:mm:ss", t, true), "13:05:09");
        assert_eq!(format("h:mm a", t, true), "1:05 PM");
        assert_eq!(format("h:mm a", 30.0, true), "12:00 AM");
        assert_eq!(read(&Clock::TimeOfDay { format: "HH:mm".into() }, 0.0, 86_400.0 + 60.0), "00:01");
    }

    #[test]
    fn timers() {
        let down = Clock::Countdown { seconds: 90.0, format: "m:ss".into() };
        assert_eq!(read(&down, 0.0, 0.0), "1:30");
        assert_eq!(read(&down, 0.5, 0.0), "1:30", "a second shows until it has passed");
        assert_eq!(read(&down, 89.5, 0.0), "0:01");
        assert_eq!(read(&down, 200.0, 0.0), "0:00", "holds at zero");
        assert_eq!(read(&Clock::Countdown { seconds: 5.0, format: "s.f".into() }, 1.25, 0.0), "3.7");
        assert_eq!(read(&Clock::CountUp { format: "mm:ss".into() }, 4200.0, 0.0), "70:00", "minutes hold the hours");
        assert_eq!(read(&Clock::CountUp { format: "H:mm:ss".into() }, 4200.0, 0.0), "1:10:00");
    }
}
