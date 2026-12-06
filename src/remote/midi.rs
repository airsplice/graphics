//! MIDI input from every port the OS has, for MIDI Show Control and plain
//! MIDI: CoreMIDI on macOS, the ALSA sequencer on Linux, WinMM on
//! Windows. Ports plugged in later (or a network MIDI session started)
//! are picked up by [`Inputs::refresh`]. Whole messages are passed on,
//! one at a time: SysEx (put back together per port) and channel
//! messages (with running status filled in).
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

use std::sync::Arc;
use std::time::Duration;

use super::Command;

/// Called with each whole message from any port, on a MIDI thread.
pub type Handler = Arc<dyn Fn(&[u8]) + Send + Sync>;

/// The name shown to other MIDI software (WinMM has none).
#[cfg(any(target_os = "macos", target_os = "linux"))]
const CLIENT_NAME: &str = "Airsplice Graphics";

/// The command a plain (not SysEx) MIDI message means, if any.
pub fn command(message: &[u8]) -> Option<Command> {
    match *message {
        [status, 0, velocity] if status & 0xf0 == 0x90 && velocity > 0 => Some(Command::OutAll),
        [status, note @ 1..=127, velocity] if status & 0xf0 == 0x90 && velocity > 0 => Some(Command::Take(note as usize)),
        [status, 120 | 123, _] if status & 0xf0 == 0xb0 => Some(Command::OutAll),
        _ => None,
    }
}

/// How many data bytes a channel message has.
fn data_len(status: u8) -> usize {
    match status & 0xf0 {
        0xc0 | 0xd0 => 1,
        _ => 2,
    }
}

/// Splits a MIDI byte stream into whole messages: SysEx put back together
/// (some drivers deliver a long one in pieces), channel messages with
/// running status filled in. Real-time bytes (clock, active sensing) may
/// come anywhere and are dropped, as are system common messages.
#[derive(Default)]
pub struct Parser {
    sysex: Option<Vec<u8>>,
    /// The running status, and the data bytes so far.
    status: Option<u8>,
    data: Vec<u8>,
}

impl Parser {
    /// Feed bytes as they arrive; each message they complete.
    pub fn push(&mut self, bytes: &[u8]) -> Vec<Vec<u8>> {
        let mut done = Vec::new();
        for &b in bytes {
            match b {
                0xf0 => {
                    self.sysex = Some(vec![b]);
                    self.status = None;
                }
                0xf7 => {
                    if let Some(mut m) = self.sysex.take() {
                        m.push(b);
                        done.push(m);
                    }
                }
                // Real time: may come anywhere, even inside SysEx.
                0xf8..=0xff => {}
                0x80..=0xef => {
                    self.sysex = None;
                    self.status = Some(b);
                    self.data.clear();
                }
                // System common: ends SysEx and running status.
                0xf1..=0xf6 => {
                    self.sysex = None;
                    self.status = None;
                }
                _ => {
                    if let Some(m) = self.sysex.as_mut() {
                        // A runaway message (no end) is dropped.
                        if m.len() < 4096 {
                            m.push(b);
                        } else {
                            self.sysex = None;
                        }
                    } else if let Some(status) = self.status {
                        self.data.push(b);
                        if self.data.len() == data_len(status) {
                            let mut m = vec![status];
                            m.append(&mut self.data);
                            done.push(m);
                        }
                    }
                }
            }
        }
        done
    }
}

/// Listening on every MIDI input.
pub struct Inputs(imp::Inputs);

impl Inputs {
    pub fn new(on_message: Handler) -> Result<Self, String> {
        imp::Inputs::new(on_message).map(Self)
    }

    /// Connect the ports that have appeared, let go of those that have
    /// gone; the names of those connected, sorted.
    pub fn refresh(&mut self) -> Vec<String> {
        let mut names = self.0.refresh();
        names.sort();
        names
    }

    /// Wait up to `time`, receiving meanwhile.
    pub fn wait(&mut self, time: Duration) {
        self.0.wait(time)
    }

    /// Let go of every input, until the next refresh.
    pub fn close(&mut self) {
        self.0.close()
    }
}

#[cfg(target_os = "macos")]
mod imp {
    use std::collections::HashMap;
    use std::time::Duration;

    use core_foundation_sys::runloop::{CFRunLoopRunInMode, kCFRunLoopDefaultMode};
    use coremidi::{Client, InputPort, PacketList, Sources};

    use super::{CLIENT_NAME, Handler, Parser};

    pub struct Inputs {
        client: Client,
        /// By source id: its name and the port listening to it. A port
        /// each, so each source's stream is parsed on its own.
        ports: HashMap<u32, (String, InputPort)>,
        on: Handler,
    }

    impl Inputs {
        pub fn new(on: Handler) -> Result<Self, String> {
            let client = Client::new(CLIENT_NAME).map_err(|s| format!("CoreMIDI error {s}"))?;
            Ok(Self { client, ports: HashMap::new(), on })
        }

        pub fn refresh(&mut self) -> Vec<String> {
            let now: Vec<_> = Sources.into_iter().filter_map(|s| Some((s.unique_id()?, s))).collect();
            self.ports.retain(|id, _| now.iter().any(|(i, _)| i == id));
            for (id, source) in now {
                if self.ports.contains_key(&id) {
                    continue;
                }
                let name = source.display_name().unwrap_or_else(|| "MIDI input".into());
                let on = self.on.clone();
                let mut parser = Parser::default();
                let port = self.client.input_port(&name, move |packets: &PacketList| {
                    for packet in packets.iter() {
                        for m in parser.push(packet.data()) {
                            on(&m);
                        }
                    }
                });
                match port.and_then(|p| p.connect_source(&source).map(|_| p)) {
                    Ok(port) => {
                        self.ports.insert(id, (name, port));
                    }
                    Err(s) => log::warn!("MIDI input {name}: CoreMIDI error {s}"),
                }
            }
            self.ports.values().map(|(name, _)| name.clone()).collect()
        }

        pub fn close(&mut self) {
            self.ports.clear();
        }

        pub fn wait(&mut self, time: Duration) {
            // CoreMIDI updates its list of sources through this thread's
            // run loop.
            unsafe { CFRunLoopRunInMode(kCFRunLoopDefaultMode, time.as_secs_f64(), 0) };
        }
    }
}

#[cfg(target_os = "linux")]
mod imp {
    use std::collections::HashMap;
    use std::ffi::CString;
    use std::time::{Duration, Instant};

    use alsa::seq::{Addr, ClientIter, EvCtrl, EvNote, EventType, PortCap, PortIter, PortSubscribe, PortType, Seq};
    use alsa::{Direction, PollDescriptors};

    use super::{CLIENT_NAME, Handler, Parser};

    pub struct Inputs {
        seq: Seq,
        /// Our port, that every input is connected to.
        port: i32,
        /// The inputs connected, by address, and their names.
        connected: HashMap<Addr, String>,
        sysex: HashMap<Addr, Parser>,
        on: Handler,
    }

    fn error(e: alsa::Error) -> String {
        format!("ALSA sequencer: {e}")
    }

    impl Inputs {
        pub fn new(on: Handler) -> Result<Self, String> {
            let seq = Seq::open(None, Some(Direction::Capture), true).map_err(error)?;
            let name = CString::new(CLIENT_NAME).unwrap_or_default();
            seq.set_client_name(&name).map_err(error)?;
            let port = seq
                .create_simple_port(c"Remote control", PortCap::WRITE | PortCap::SUBS_WRITE, PortType::MIDI_GENERIC | PortType::APPLICATION)
                .map_err(error)?;
            Ok(Self { seq, port, connected: HashMap::new(), sysex: HashMap::new(), on })
        }

        pub fn refresh(&mut self) -> Vec<String> {
            let Ok(me) = self.seq.client_id() else { return Vec::new() };
            let mut now = Vec::new();
            for client in ClientIter::new(&self.seq) {
                // Not the system's ports (timer, announcements), not ours.
                let id = client.get_client();
                if id == 0 || id == me {
                    continue;
                }
                for port in PortIter::new(&self.seq, id) {
                    let caps = port.get_capability();
                    if caps.contains(PortCap::READ | PortCap::SUBS_READ) && !caps.contains(PortCap::NO_EXPORT) {
                        now.push((port.addr(), port.get_name().unwrap_or("MIDI input").to_string()));
                    }
                }
            }
            // ALSA drops a subscription itself when its port goes.
            self.connected.retain(|addr, _| now.iter().any(|(a, _)| a == addr));
            self.sysex.retain(|addr, _| now.iter().any(|(a, _)| a == addr));
            for (addr, name) in now {
                if self.connected.contains_key(&addr) {
                    continue;
                }
                let subscribe = PortSubscribe::empty().and_then(|s| {
                    s.set_sender(addr);
                    s.set_dest(Addr { client: me, port: self.port });
                    self.seq.subscribe_port(&s)
                });
                match subscribe {
                    Ok(()) => {
                        self.connected.insert(addr, name);
                    }
                    Err(e) => log::warn!("MIDI input {name}: {}", error(e)),
                }
            }
            self.connected.values().cloned().collect()
        }

        pub fn close(&mut self) {
            if let Ok(me) = self.seq.client_id() {
                for addr in self.connected.keys() {
                    let _ = self.seq.unsubscribe_port(*addr, Addr { client: me, port: self.port });
                }
            }
            self.connected.clear();
            self.sysex.clear();
        }

        pub fn wait(&mut self, time: Duration) {
            let until = Instant::now() + time;
            loop {
                let mut input = self.seq.input();
                while let Ok(event) = input.event_input() {
                    // The sequencer delivers channel messages decoded:
                    // they are put back as bytes, 7 bits each.
                    let short = |status: u8, channel: u8, a: u32, b: i64| [status | (channel & 0x0f), (a & 0x7f) as u8, (b & 0x7f) as u8];
                    match event.get_type() {
                        EventType::Sysex => {
                            if let Some(data) = event.get_ext() {
                                for m in self.sysex.entry(event.get_source()).or_default().push(data) {
                                    (self.on)(&m);
                                }
                            }
                        }
                        EventType::Noteon | EventType::Noteoff => {
                            if let Some(n) = event.get_data::<EvNote>() {
                                let status = if event.get_type() == EventType::Noteon { 0x90 } else { 0x80 };
                                (self.on)(&short(status, n.channel, n.note.into(), n.velocity.into()));
                            }
                        }
                        EventType::Controller => {
                            if let Some(c) = event.get_data::<EvCtrl>() {
                                (self.on)(&short(0xb0, c.channel, c.param, c.value.into()));
                            }
                        }
                        _ => {}
                    }
                }
                let left = until.saturating_duration_since(Instant::now());
                if left.is_zero() {
                    return;
                }
                match (&self.seq, Some(Direction::Capture)).get() {
                    Ok(mut fds) => {
                        let _ = alsa::poll::poll(&mut fds, left.as_millis().max(1) as i32);
                    }
                    Err(_) => std::thread::sleep(left),
                }
            }
        }
    }
}

#[cfg(target_os = "windows")]
mod imp {
    use std::collections::HashMap;
    use std::sync::Mutex;
    use std::sync::atomic::{AtomicBool, Ordering};
    use std::time::Duration;

    use windows_sys::Win32::Media::Audio::{
        CALLBACK_FUNCTION, HMIDIIN, MIDIHDR, MIDIINCAPSW, midiInAddBuffer, midiInClose, midiInGetDevCapsW, midiInGetNumDevs, midiInOpen,
        midiInPrepareHeader, midiInReset, midiInStart, midiInStop, midiInUnprepareHeader,
    };
    use windows_sys::Win32::Media::{MM_MIM_DATA, MM_MIM_LONGDATA, MMSYSERR_NOERROR};

    use super::{Handler, Parser, data_len};

    /// SysEx buffers handed to the driver per device, and their size.
    const BUFFERS: usize = 4;
    const BUFFER_SIZE: usize = 1024;

    struct Shared {
        on: Handler,
        sysex: Mutex<Parser>,
        /// While closing, buffers coming back are not handed out again.
        closing: AtomicBool,
    }

    struct Device {
        handle: HMIDIIN,
        // Boxed: the driver holds each header's address while the Vec grows.
        #[allow(clippy::vec_box)]
        headers: Vec<Box<MIDIHDR>>,
        _buffers: Vec<Vec<u8>>,
        shared: Box<Shared>,
    }

    impl Drop for Device {
        fn drop(&mut self) {
            self.shared.closing.store(true, Ordering::SeqCst);
            unsafe {
                midiInStop(self.handle);
                // Hands every buffer back.
                midiInReset(self.handle);
                for h in &mut self.headers {
                    midiInUnprepareHeader(self.handle, &mut **h, size_of::<MIDIHDR>() as u32);
                }
                midiInClose(self.handle);
            }
        }
    }

    extern "system" fn callback(handle: HMIDIIN, msg: u32, instance: usize, param1: usize, _: usize) {
        let shared = unsafe { &*(instance as *const Shared) };
        match msg {
            // A short message, packed: status in the low byte, then the
            // data bytes. WinMM fills in running status.
            MM_MIM_DATA => {
                let [status, a, b, _] = (param1 as u32).to_le_bytes();
                if (0x80..=0xef).contains(&status) {
                    let m = [status, a & 0x7f, b & 0x7f];
                    (shared.on)(&m[..1 + data_len(status)]);
                }
            }
            MM_MIM_LONGDATA => {
                let header = param1 as *mut MIDIHDR;
                let (data, recorded) = unsafe { ((*header).lpData, (*header).dwBytesRecorded as usize) };
                if recorded > 0 {
                    let bytes = unsafe { std::slice::from_raw_parts(data, recorded) };
                    let done = shared.sysex.lock().map(|mut p| p.push(bytes)).unwrap_or_default();
                    for m in done {
                        (shared.on)(&m);
                    }
                }
                if !shared.closing.load(Ordering::SeqCst) {
                    unsafe { midiInAddBuffer(handle, header, size_of::<MIDIHDR>() as u32) };
                }
            }
            _ => {}
        }
    }

    fn open(index: u32, on: &Handler) -> Option<Device> {
        let shared = Box::new(Shared { on: on.clone(), sysex: Mutex::new(Parser::default()), closing: AtomicBool::new(false) });
        let mut handle: HMIDIIN = std::ptr::null_mut();
        let instance = &*shared as *const Shared as usize;
        if unsafe { midiInOpen(&mut handle, index, callback as *const () as usize, instance, CALLBACK_FUNCTION) } != MMSYSERR_NOERROR {
            return None;
        }
        let mut device = Device { handle, headers: Vec::new(), _buffers: Vec::new(), shared };
        for _ in 0..BUFFERS {
            let mut buffer = vec![0u8; BUFFER_SIZE];
            let mut header = Box::new(MIDIHDR { lpData: buffer.as_mut_ptr(), dwBufferLength: BUFFER_SIZE as u32, ..Default::default() });
            unsafe {
                midiInPrepareHeader(handle, &mut *header, size_of::<MIDIHDR>() as u32);
                midiInAddBuffer(handle, &mut *header, size_of::<MIDIHDR>() as u32);
            }
            device.headers.push(header);
            device._buffers.push(buffer);
        }
        (unsafe { midiInStart(handle) } == MMSYSERR_NOERROR).then_some(device)
    }

    fn name(index: u32) -> Option<String> {
        let mut caps = MIDIINCAPSW::default();
        if unsafe { midiInGetDevCapsW(index as usize, &mut caps, size_of::<MIDIINCAPSW>() as u32) } != MMSYSERR_NOERROR {
            return None;
        }
        let name = caps.szPname;
        let len = name.iter().position(|c| *c == 0).unwrap_or(name.len());
        Some(String::from_utf16_lossy(&name[..len]))
    }

    pub struct Inputs {
        /// By name: devices are numbered afresh when one is plugged in.
        devices: HashMap<String, Device>,
        on: Handler,
    }

    // The handles are only used from the thread that owns this.
    unsafe impl Send for Inputs {}

    impl Inputs {
        pub fn new(on: Handler) -> Result<Self, String> {
            Ok(Self { devices: HashMap::new(), on })
        }

        pub fn refresh(&mut self) -> Vec<String> {
            let now: Vec<(u32, String)> = (0..unsafe { midiInGetNumDevs() }).filter_map(|i| Some((i, name(i)?))).collect();
            self.devices.retain(|n, _| now.iter().any(|(_, m)| m == n));
            for (index, name) in now {
                if !self.devices.contains_key(&name) {
                    match open(index, &self.on) {
                        Some(device) => {
                            self.devices.insert(name, device);
                        }
                        None => log::warn!("MIDI input {name}: could not be opened"),
                    }
                }
            }
            self.devices.keys().cloned().collect()
        }

        pub fn close(&mut self) {
            self.devices.clear();
        }

        pub fn wait(&mut self, time: Duration) {
            std::thread::sleep(time);
        }
    }
}

#[cfg(not(any(target_os = "macos", target_os = "linux", target_os = "windows")))]
mod imp {
    use std::time::Duration;

    use super::Handler;

    pub struct Inputs;

    impl Inputs {
        pub fn new(_: Handler) -> Result<Self, String> {
            Err("MIDI is not supported on this system".into())
        }

        pub fn refresh(&mut self) -> Vec<String> {
            Vec::new()
        }

        pub fn close(&mut self) {}

        pub fn wait(&mut self, time: Duration) {
            std::thread::sleep(time);
        }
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

    #[test]
    fn channel_messages_are_split_with_running_status() {
        let mut p = Parser::default();
        assert_eq!(p.push(&[0x90, 60, 100, 61, 0]), vec![vec![0x90, 60, 100], vec![0x90, 61, 0]], "running status");
        assert_eq!(p.push(&[62]), Vec::<Vec<u8>>::new(), "half a message");
        assert_eq!(p.push(&[0xf8, 90]), vec![vec![0x90, 62, 90]], "a clock byte between");
        assert_eq!(p.push(&[0xc3, 5, 6, 0xd0, 40]), vec![vec![0xc3, 5], vec![0xc3, 6], vec![0xd0, 40]], "one data byte");
        assert_eq!(p.push(&[0xb0, 123, 0]), vec![vec![0xb0, 123, 0]]);
        // System common ends running status.
        assert!(p.push(&[0xf3, 1, 60, 100]).is_empty());
        // Data with no status is dropped.
        assert!(Parser::default().push(&[60, 100]).is_empty());
    }

    #[test]
    fn sysex_in_pieces_is_put_back_together() {
        let m = super::super::msc::tests::msc(1, 0x01, 0x01, b"3");
        let mut p = Parser::default();
        assert!(p.push(&m[..3]).is_empty());
        // A clock byte in the middle.
        assert!(p.push(&[0xf8]).is_empty());
        assert_eq!(p.push(&m[3..]), vec![m.clone()]);
        // A note between messages; two in one go.
        let both = [&[0x90, 60, 100][..], &m, &m].concat();
        assert_eq!(p.push(&both), vec![vec![0x90, 60, 100], m.clone(), m.clone()]);
        // A message cut off by a status byte is dropped; the note is kept.
        assert_eq!(p.push(&[0xf0, 0x7f, 0x90, 60, 100, 0xf7]), vec![vec![0x90, 60, 100]]);
        // SysEx ends running status: its data is not a note.
        assert_eq!(p.push(&[0xf0, 0x7f, 0xf7, 60, 100]), vec![vec![0xf0, 0x7f, 0xf7]]);
        // A runaway SysEx is dropped.
        let mut runaway = vec![0xf0];
        runaway.extend(std::iter::repeat_n(1u8, 5000));
        runaway.push(0xf7);
        assert!(p.push(&runaway).is_empty());
    }
}
