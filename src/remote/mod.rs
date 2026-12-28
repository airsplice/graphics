//! Remote control from show software, control surfaces and desks: OSC
//! messages, MIDI Show Control and plain MIDI notes.
//!
//! Each listener turns what it hears into [`Command`]s and hands them to
//! the app as [`Event`]s, on the listener's own thread, as they arrive
//! ([`Events`]): the app carries commands out there and then, without
//! waiting for its window.
//! Nothing listens until the app switches a listener on (a [`Config`]
//! with it set, given to [`Remote::start`]); dropping the [`Remote`]
//! stops them all.
//!
//! Entries are numbered from 1, by their place in the rundown; playout
//! layers from 1.
//!
//! | Command | OSC (under `/airsplice/graphics`) | MSC | MIDI |
//! |---------|-----------------------------------|-----|------|
//! | [`Command::Take`] n | `/take/<n>`, or `/take` with n | GO n, TIMED GO n | Note On n (1 to 127) |
//! | [`Command::Cue`] n | `/cue/<n>`, or `/cue` with n | LOAD n | |
//! | [`Command::Next`] | `/next` | GO, TIMED GO, without a cue | |
//! | [`Command::OutLayer`] n | `/out/<n>`, or `/out` with n | | |
//! | [`Command::OutAll`] | `/out` | STOP, GO OFF (without a cue), ALL OFF, RESET | Note On 0; CC 120 or 123 |
//! | [`Command::Set`] | `/set/<n>/<field>` with the value | | |
//! | [`Command::Update`] | `/update/<n>`, or `/update` for the cued entry | | |
//!
//! The details are in [`osc`], [`msc`] and [`midi`]. Anything else, or
//! anything malformed, is ignored.

pub mod midi;
pub mod msc;
pub mod osc;

use std::io;
use std::net::{IpAddr, Ipv4Addr, SocketAddr, UdpSocket};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use async_channel::Sender;
use socket2::{Domain, Socket, Type};

/// What a remote asks for.
#[derive(Clone, Debug, PartialEq)]
pub enum Command {
    /// Take rundown entry n (from 1, its place in the rundown) to air.
    Take(usize),
    /// Cue entry n: select it as the next to take, without taking it.
    Cue(usize),
    /// Take the cued entry.
    Next,
    /// Take out what is on playout layer n (from 1).
    OutLayer(u32),
    /// Take everything out.
    OutAll,
    /// Set field `field` of entry n to `value`. On air, it shows once
    /// updated.
    Set { entry: usize, field: String, value: String },
    /// Put entry n's field values (or the cued entry's) into its graphic
    /// on air, in place.
    Update(Option<usize>),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Source {
    Osc,
    Msc,
    Midi,
}

/// Where listeners hand their events: called on the listener's thread as
/// each arrives, so it must not take long. It answers false once nobody is
/// left to hear them. A channel's sender is one.
#[derive(Clone)]
pub struct Events(Arc<dyn Fn(Event) -> bool + Send + Sync>);

impl Events {
    pub fn new(hear: impl Fn(Event) -> bool + Send + Sync + 'static) -> Self {
        Events(Arc::new(hear))
    }

    fn send(&self, event: Event) -> bool {
        (self.0)(event)
    }
}

impl From<Sender<Event>> for Events {
    fn from(tx: Sender<Event>) -> Self {
        Events::new(move |e| tx.try_send(e).is_ok())
    }
}

#[derive(Clone, Debug, PartialEq)]
pub enum Event {
    Command(Command),
    /// Whether a source is sending: true at its first message, false once
    /// it has been quiet for [`QUIET`].
    Receiving(Source, bool),
    /// The MIDI inputs listened to, sorted, when they change.
    MidiInputs(Vec<String>),
    /// An MSC message for us, as the settings show it ("GO 3"), before
    /// its command.
    Msc(String),
}

/// How long without a message before a source counts as not sending.
pub const QUIET: Duration = Duration::from_secs(3);

/// The OSC port unless set otherwise: not airsplice-player's 8000, so
/// both can run on one machine.
pub const OSC_PORT: u16 = 8100;

/// Which listeners to run. The default runs none.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Config {
    /// The UDP port to hear OSC on.
    pub osc: Option<u16>,
    /// The address of this computer OSC is heard on (one network, or
    /// `127.0.0.1` for this computer alone); none for every one.
    pub osc_address: Option<IpAddr>,
    /// Which MIDI Show Control messages to answer, from every MIDI input.
    pub msc: Option<msc::Filter>,
    /// Answer plain MIDI notes and controllers, from every MIDI input.
    pub midi: bool,
}

/// The listeners for one [`Config`]. Dropping it stops them.
pub struct Remote {
    stop: Arc<AtomicBool>,
    threads: Vec<JoinHandle<()>>,
    /// Shared with the thread that opens MIDI, which says here why it
    /// could not.
    problems: Arc<Mutex<Vec<(Source, String)>>>,
    /// Our turn on the MIDI thread, once listening to MIDI. Taken with the
    /// lock held, so a `Remote` dropped while MIDI opens never leaves a
    /// turn behind.
    midi: Arc<Mutex<Option<u64>>>,
}

/// How long a listener waits for a packet before checking whether to stop.
const POLL: Duration = Duration::from_millis(50);

impl Remote {
    pub fn start(config: &Config, events: impl Into<Events>) -> Self {
        let events: Events = events.into();
        let mut remote = Self { stop: Arc::default(), threads: Vec::new(), problems: Arc::default(), midi: Arc::default() };
        if config.msc.is_some() || config.midi {
            // Opening MIDI the first time can take seconds: it is waited for
            // on a thread of its own, not by the caller (the window). Why it
            // failed is in `problems` afterwards, and said with an empty
            // list of inputs, so the window looks again.
            let (stop, turn, problems, events) = (remote.stop.clone(), remote.midi.clone(), remote.problems.clone(), events.clone());
            let (msc, notes) = (config.msc, config.midi);
            let started = std::thread::Builder::new().name("remote-midi-open".into()).spawn(move || match Midi::get() {
                Ok(midi) => {
                    let mut turn = turn.lock().unwrap_or_else(|e| e.into_inner());
                    if !stop.load(Ordering::Relaxed) {
                        *turn = Some(midi.listen(msc, notes, events));
                    }
                }
                Err(e) => {
                    let sources = [(msc.is_some(), Source::Msc), (notes, Source::Midi)];
                    problems.lock().unwrap_or_else(|e| e.into_inner()).extend(sources.into_iter().filter(|(on, _)| *on).map(|(_, s)| (s, e.clone())));
                    if !stop.load(Ordering::Relaxed) {
                        events.send(Event::MidiInputs(Vec::new()));
                    }
                }
            });
            if let Err(e) = started {
                remote.problems.lock().unwrap_or_else(|e| e.into_inner()).push((Source::Midi, format!("Can't start ({e})")));
            }
        }
        if let Some(port) = config.osc {
            // One app per port: OSC is sent to one address, so sharing
            // would leave each listener with only some of the messages.
            match bind(config.osc_address, port, false) {
                Ok(socket) => remote.spawn("remote-osc", socket, Source::Osc, events, |packet| {
                    Some(osc::commands(packet).into_iter().map(Event::Command).collect())
                }),
                Err(e) => remote.problems.lock().unwrap_or_else(|e| e.into_inner()).push((Source::Osc, bind_problem(port, &e))),
            }
        }
        remote
    }

    /// Why a listener could not start, one line each. MIDI's arrive once
    /// it has been tried, with an [`Event::MidiInputs`].
    pub fn problems(&self) -> Vec<(Source, String)> {
        self.problems.lock().unwrap_or_else(|e| e.into_inner()).clone()
    }

    /// Listen on `socket`, passing each packet to `handle`, which returns
    /// the events it means, or `None` when the packet is not for us.
    fn spawn(
        &mut self,
        name: &str,
        socket: UdpSocket,
        source: Source,
        events: Events,
        mut handle: impl FnMut(&[u8]) -> Option<Vec<Event>> + Send + 'static,
    ) {
        let stop = self.stop.clone();
        let started = std::thread::Builder::new().name(name.into()).spawn(move || {
            let mut buf = [0u8; 8192];
            let mut heard: Option<Instant> = None;
            while !stop.load(Ordering::Relaxed) {
                let got = match socket.recv(&mut buf) {
                    Ok(n) => handle(&buf[..n]),
                    Err(e) if matches!(e.kind(), io::ErrorKind::WouldBlock | io::ErrorKind::TimedOut) => None,
                    // A Windows quirk: an earlier send to a closed port.
                    Err(e) if e.kind() == io::ErrorKind::ConnectionReset => None,
                    Err(e) => {
                        log::warn!("{source:?} remote: {e}");
                        std::thread::sleep(POLL);
                        None
                    }
                };
                // Checked again: the app may have moved on while waiting.
                if stop.load(Ordering::Relaxed) {
                    break;
                }
                let sent = match got {
                    Some(got) => {
                        let first = heard.is_none();
                        heard = Some(Instant::now());
                        (!first || events.send(Event::Receiving(source, true)))
                            && got.into_iter().all(|e| events.send(e))
                    }
                    None if heard.is_some_and(|at| at.elapsed() >= QUIET) => {
                        heard = None;
                        events.send(Event::Receiving(source, false))
                    }
                    None => true,
                };
                // The app has gone.
                if !sent {
                    break;
                }
            }
        });
        match started {
            Ok(thread) => self.threads.push(thread),
            Err(e) => self.problems.lock().unwrap_or_else(|e| e.into_inner()).push((source, format!("Can't start listening ({e})"))),
        }
    }
}

impl Remote {
    /// Stop the listeners and wait for them to let go of their ports, so
    /// listeners that replace them can open the same ones. Each wakes
    /// within `POLL`: call it off the window's thread.
    pub fn stop(mut self) {
        self.halt();
        for thread in self.threads.drain(..) {
            let _ = thread.join();
        }
    }

    /// Tell the listeners to stop, and give up the turn on MIDI.
    fn halt(&mut self) {
        // Stopped first, so MIDI opening now takes no turn.
        self.stop.store(true, Ordering::Relaxed);
        let turn = self.midi.lock().unwrap_or_else(|e| e.into_inner()).take();
        // Open already, since it gave us a turn: no wait.
        if let Some(turn) = turn
            && let Ok(midi) = Midi::get()
        {
            midi.stop(turn);
        }
    }
}

impl Drop for Remote {
    /// Tells the listeners to stop and does not wait: each ends within
    /// `POLL` on its own. To reuse their ports at once, `stop` waits.
    fn drop(&mut self) {
        self.halt();
    }
}

/// Who the MIDI thread is listening for.
struct Listener {
    turn: u64,
    /// MSC messages to answer, if any.
    msc: Option<msc::Filter>,
    /// Whether to answer notes and controllers.
    notes: bool,
    events: Events,
    /// When MSC and plain MIDI were last heard, while sending.
    heard_msc: Option<Instant>,
    heard_midi: Option<Instant>,
}

impl Listener {
    /// A message from a MIDI input, on a MIDI thread.
    fn hear(&mut self, message: &[u8]) {
        let mut out = Vec::new();
        let heard = if message.first() == Some(&0xf0) {
            let Some(filter) = self.msc else { return };
            let Some((command, label)) = msc::command(message, filter) else { return };
            out.push(Event::Msc(label));
            out.push(Event::Command(command));
            (Source::Msc, &mut self.heard_msc)
        } else {
            // Any channel message counts as sending, a command or not.
            if !self.notes || !matches!(message.first(), Some(0x80..=0xef)) {
                return;
            }
            out.extend(midi::command(message).map(Event::Command));
            (Source::Midi, &mut self.heard_midi)
        };
        let (source, at) = heard;
        if at.replace(Instant::now()).is_none() {
            let _ = self.events.send(Event::Receiving(source, true));
        }
        for e in out {
            let _ = self.events.send(e);
        }
    }

    /// Tell of sources gone quiet.
    fn check_quiet(&mut self) {
        for (source, at) in [(Source::Msc, &mut self.heard_msc), (Source::Midi, &mut self.heard_midi)] {
            if at.is_some_and(|t| t.elapsed() >= QUIET) {
                *at = None;
                let _ = self.events.send(Event::Receiving(source, false));
            }
        }
    }
}

/// The one MIDI thread, for MSC and notes. It lives as long as the app:
/// CoreMIDI tells a process about inputs plugged in on the run loop of
/// the thread that first opened MIDI, so a thread per [`Remote`] would
/// stop hearing of new inputs after the first was stopped. Each `Remote`
/// takes a turn on it; with no turn, the inputs are let go.
struct Midi {
    listener: Mutex<Option<Listener>>,
    turns: AtomicU64,
}

/// The MIDI thread, once started; retried if it could not open MIDI.
static MIDI: Mutex<Option<Arc<Midi>>> = Mutex::new(None);

impl Midi {
    fn get() -> Result<Arc<Midi>, String> {
        let mut midi = MIDI.lock().unwrap_or_else(|e| e.into_inner());
        if let Some(m) = midi.as_ref() {
            return Ok(m.clone());
        }
        let m = Arc::new(Midi { listener: Mutex::new(None), turns: AtomicU64::new(0) });
        let (ready, started) = std::sync::mpsc::channel();
        let thread_midi = m.clone();
        std::thread::Builder::new()
            .name("remote-midi".into())
            .spawn(move || thread_midi.run(ready))
            .map_err(|e| format!("Can't start ({e})"))?;
        match started.recv_timeout(Duration::from_secs(5)) {
            Ok(Ok(())) => {
                *midi = Some(m.clone());
                Ok(m)
            }
            Ok(Err(e)) => Err(e),
            Err(_) => Err("MIDI did not open".into()),
        }
    }

    fn lock(&self) -> std::sync::MutexGuard<'_, Option<Listener>> {
        self.listener.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// Listen for MSC (`msc`) and notes, sending events to `events`, in
    /// place of whoever was listening; the turn, to stop with.
    fn listen(&self, msc: Option<msc::Filter>, notes: bool, events: Events) -> u64 {
        let turn = self.turns.fetch_add(1, Ordering::Relaxed) + 1;
        *self.lock() = Some(Listener { turn, msc, notes, events, heard_msc: None, heard_midi: None });
        turn
    }

    /// End `turn`, unless another has begun since.
    fn stop(&self, turn: u64) {
        let mut listener = self.lock();
        if listener.as_ref().is_some_and(|l| l.turn == turn) {
            *listener = None;
        }
    }

    /// The current turn and where it sends events.
    fn current(&self) -> Option<(u64, Events)> {
        self.lock().as_ref().map(|l| (l.turn, l.events.clone()))
    }

    fn run(self: Arc<Self>, ready: std::sync::mpsc::Sender<Result<(), String>>) {
        let me = self.clone();
        let on: midi::Handler = Arc::new(move |message: &[u8]| {
            if let Some(l) = me.lock().as_mut() {
                l.hear(message);
            }
        });
        let mut inputs = match midi::Inputs::new(midi::NAMES, midi::Messages::All, on) {
            Ok(inputs) => inputs,
            Err(e) => {
                let _ = ready.send(Err(e));
                return;
            }
        };
        let _ = ready.send(Ok(()));
        // The inputs last told to each turn.
        let mut told: Option<(u64, Vec<String>)> = None;
        loop {
            let Some((turn, events)) = self.current() else {
                inputs.close();
                told = None;
                inputs.wait(POLL);
                continue;
            };
            let names = inputs.refresh();
            if told.as_ref() != Some(&(turn, names.clone())) {
                let _ = events.send(Event::MidiInputs(names.clone()));
                told = Some((turn, names));
            }
            // New inputs are looked for every second; a new turn at once.
            for _ in 0..20 {
                if self.current().map(|(t, _)| t) != Some(turn) {
                    break;
                }
                inputs.wait(POLL);
                if let Some(l) = self.lock().as_mut() {
                    l.check_quiet();
                }
            }
        }
    }
}

/// A UDP socket on `port` at `address` (none: every IPv4 address).
fn bind(address: Option<IpAddr>, port: u16, shared: bool) -> io::Result<UdpSocket> {
    let at = SocketAddr::new(address.unwrap_or(IpAddr::V4(Ipv4Addr::UNSPECIFIED)), port);
    let socket = Socket::new(Domain::for_address(at), Type::DGRAM, Some(socket2::Protocol::UDP))?;
    if shared {
        socket.set_reuse_address(true)?;
        // macOS and the BSDs need this too for two sockets on one port.
        // Not on Linux, where it would deal unicast packets out between
        // the sockets rather than copy them.
        #[cfg(all(unix, not(any(target_os = "linux", target_os = "android"))))]
        socket.set_reuse_port(true)?;
    }
    socket.bind(&at.into())?;
    let socket: UdpSocket = socket.into();
    socket.set_read_timeout(Some(POLL))?;
    Ok(socket)
}

fn bind_problem(port: u16, e: &io::Error) -> String {
    match e.kind() {
        io::ErrorKind::AddrInUse => format!("Port {port} is in use"),
        io::ErrorKind::PermissionDenied => format!("Port {port} is not allowed"),
        io::ErrorKind::AddrNotAvailable => format!("Port {port}: that address is not this computer's"),
        _ => format!("Port {port}: {e}"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use airsplice_remote::osc::OscType;

    /// Ports for these tests: the listener tries the first half, the
    /// port-in-use test the second, so they never meet.
    const LISTEN_PORTS: std::ops::Range<u16> = 46400..46450;
    const TAKEN_PORTS: std::ops::Range<u16> = 46450..46500;

    fn send(port: u16, packet: &[u8]) {
        UdpSocket::bind("127.0.0.1:0").unwrap().send_to(packet, ("127.0.0.1", port)).unwrap();
    }

    fn osc(addr: &str, args: Vec<OscType>) -> Vec<u8> {
        airsplice_remote::osc::message(addr, &args)
    }

    /// The next event, within a few seconds; polled with a growing wait.
    fn next(rx: &async_channel::Receiver<Event>) -> Event {
        let deadline = Instant::now() + Duration::from_secs(5);
        let mut wait = Duration::from_millis(1);
        loop {
            match rx.try_recv() {
                Ok(e) => return e,
                Err(_) if Instant::now() < deadline => {
                    std::thread::sleep(wait);
                    wait = (wait * 2).min(Duration::from_millis(50));
                }
                Err(e) => panic!("no event: {e}"),
            }
        }
    }

    /// OSC listening on the first free port of [`LISTEN_PORTS`].
    fn listening() -> (Remote, async_channel::Receiver<Event>, u16) {
        for port in LISTEN_PORTS {
            let (tx, rx) = async_channel::unbounded();
            let remote = Remote::start(&Config { osc: Some(port), ..Default::default() }, tx);
            if remote.problems().is_empty() {
                return (remote, rx, port);
            }
        }
        panic!("no free port in {LISTEN_PORTS:?}");
    }

    #[test]
    fn nothing_listens_by_default() {
        let (tx, rx) = async_channel::unbounded();
        let remote = Remote::start(&Config::default(), tx);
        assert!(remote.problems().is_empty());
        assert!(remote.threads.is_empty() && remote.midi.lock().unwrap().is_none());
        drop(remote);
        assert!(rx.try_recv().is_err());
    }

    #[test]
    fn osc_messages_arrive_as_commands() {
        let (remote, rx, port) = listening();
        send(port, &osc("/airsplice/graphics/take/4", vec![]));
        assert_eq!(next(&rx), Event::Receiving(Source::Osc, true));
        assert_eq!(next(&rx), Event::Command(Command::Take(4)));
        send(port, &osc("/airsplice/graphics/set/2/name", vec![OscType::String("Ada".into())]));
        let set = Command::Set { entry: 2, field: "name".into(), value: "Ada".into() };
        assert_eq!(next(&rx), Event::Command(set), "no second Receiving while sending");
        drop(remote);
        assert!(rx.try_recv().is_err(), "nothing after stopping");
    }

    #[test]
    fn osc_is_heard_on_the_address_asked_for() {
        // This computer alone: what is sent to it arrives.
        let (remote, rx, port) = LISTEN_PORTS
            .into_iter()
            .find_map(|port| {
                let (tx, rx) = async_channel::unbounded();
                let remote = Remote::start(&Config { osc: Some(port), osc_address: Some(Ipv4Addr::LOCALHOST.into()), ..Default::default() }, tx);
                remote.problems().is_empty().then_some((remote, rx, port))
            })
            .expect("a free port");
        send(port, &osc("/airsplice/graphics/take/1", vec![]));
        assert_eq!(next(&rx), Event::Receiving(Source::Osc, true));
        assert_eq!(next(&rx), Event::Command(Command::Take(1)));
        drop(remote);
        // An address that is not this computer's is said, not heard on
        // every address instead.
        let (tx, _rx) = async_channel::unbounded();
        let remote = Remote::start(&Config { osc: Some(port), osc_address: Some("192.0.2.1".parse().unwrap()), ..Default::default() }, tx);
        assert_eq!(remote.problems(), [(Source::Osc, format!("Port {port}: that address is not this computer's"))]);
    }

    #[test]
    fn dropping_does_not_wait_and_stopping_frees_the_port() {
        // Dropped: back at once, though the listener is inside its wait.
        let (remote, _rx, _) = listening();
        std::thread::sleep(Duration::from_millis(5));
        let started = Instant::now();
        drop(remote);
        assert!(started.elapsed() < POLL / 2, "drop waited {:?}", started.elapsed());
        // Stopped: the port is free as soon as it returns.
        let (remote, _rx, port) = listening();
        remote.stop();
        let (tx, _rx) = async_channel::unbounded();
        let again = Remote::start(&Config { osc: Some(port), ..Default::default() }, tx);
        assert!(again.problems().is_empty(), "{:?}", again.problems());
    }

    #[test]
    fn a_port_in_use_is_reported() {
        let taken = TAKEN_PORTS.into_iter().find_map(|p| UdpSocket::bind(("0.0.0.0", p)).ok()).expect("a free port");
        let port = taken.local_addr().unwrap().port();
        let (tx, _rx) = async_channel::unbounded();
        let remote = Remote::start(&Config { osc: Some(port), ..Default::default() }, tx);
        assert_eq!(remote.problems(), [(Source::Osc, format!("Port {port} is in use"))]);
    }

    #[test]
    fn switching_midi_on_does_not_wait_for_it_to_open() {
        // MIDI held up: whoever opens it now waits.
        let held = MIDI.lock().unwrap_or_else(|e| e.into_inner());
        let (done, started) = std::sync::mpsc::channel();
        std::thread::spawn(move || {
            let (tx, rx) = async_channel::unbounded();
            let remote = Remote::start(&Config { midi: true, ..Default::default() }, tx);
            let _ = done.send(());
            (remote, rx)
        });
        let returned = started.recv_timeout(Duration::from_secs(2));
        drop(held);
        assert!(returned.is_ok(), "Remote::start waited for MIDI to open");
    }

    #[test]
    fn midi_listener_answers_msc_and_notes_as_configured() {
        let (tx, rx) = async_channel::unbounded();
        let filter = msc::Filter { device: 1, any_format: true };
        let mut l = Listener { turn: 1, msc: Some(filter), notes: false, events: tx.into(), heard_msc: None, heard_midi: None };
        l.hear(&[0x90, 5, 100]);
        assert!(rx.try_recv().is_err(), "notes are off");
        l.hear(&msc::tests::msc(2, 0x01, 0x01, b"3"));
        assert!(rx.try_recv().is_err(), "another device");
        l.hear(&msc::tests::msc(1, 0x01, 0x01, b"3"));
        assert_eq!(rx.try_recv(), Ok(Event::Receiving(Source::Msc, true)));
        assert_eq!(rx.try_recv(), Ok(Event::Msc("GO 3".into())));
        assert_eq!(rx.try_recv(), Ok(Event::Command(Command::Take(3))));
        l.msc = None;
        l.notes = true;
        l.hear(&msc::tests::msc(1, 0x01, 0x01, b"3"));
        assert!(rx.try_recv().is_err(), "MSC is off");
        l.hear(&[0x80, 5, 0]);
        assert_eq!(rx.try_recv(), Ok(Event::Receiving(Source::Midi, true)), "a note off is sending, not a command");
        assert!(rx.try_recv().is_err());
        l.hear(&[0x91, 5, 100]);
        assert_eq!(rx.try_recv(), Ok(Event::Command(Command::Take(5))));
        l.heard_midi = Some(Instant::now() - QUIET);
        l.heard_msc = Some(Instant::now());
        l.check_quiet();
        assert_eq!(rx.try_recv(), Ok(Event::Receiving(Source::Midi, false)));
        assert!(rx.try_recv().is_err(), "MSC is still sending");
    }

    /// A desk on a virtual MIDI input, plugged in by another process, as a
    /// real one is: CoreMIDI tells a process about other processes' inputs
    /// only through the run loop of the thread that first opened MIDI.
    /// Started, stopped and started again, as changing a setting does.
    /// CoreMIDI only, as the ALSA sequencer is not there in the Linux test
    /// container. The desk is virtual: nothing goes to a real device.
    #[cfg(target_os = "macos")]
    #[test]
    fn msc_and_notes_arrive_from_a_midi_input_plugged_in_after_a_restart() {
        let config = Config { msc: Some(msc::Filter { device: 1, any_format: true }), midi: true, ..Default::default() };
        let start = || {
            let (tx, rx) = async_channel::unbounded();
            let remote = Remote::start(&config, tx);
            assert!(remote.problems().is_empty(), "{:?}", remote.problems());
            (remote, rx)
        };
        let (first, rx) = start();
        assert!(matches!(next(&rx), Event::MidiInputs(_)));
        drop(first);
        let (_remote, rx) = start();
        assert!(matches!(next(&rx), Event::MidiInputs(_)));
        // The desk: this test program again, running the helper below.
        let mut desk = std::process::Command::new(std::env::current_exe().unwrap())
            .args(["--exact", "remote::tests::a_midi_desk_for_another_test", "--ignored", "--test-threads=1"])
            .env("AIRSPLICE_GRAPHICS_MIDI_DESK", "1")
            .stdout(std::process::Stdio::null())
            .spawn()
            .unwrap();
        let found = loop {
            match next(&rx) {
                Event::MidiInputs(names) if names.iter().any(|n| n.contains("Airsplice Graphics test desk")) => break true,
                Event::MidiInputs(_) => {}
                e => break { eprintln!("{e:?}"); false },
            }
        };
        assert!(found, "the desk's input was found");
        assert_eq!(next(&rx), Event::Receiving(Source::Msc, true), "another device's message is not ours");
        assert_eq!(next(&rx), Event::Msc("GO 3".into()));
        assert_eq!(next(&rx), Event::Command(Command::Take(3)));
        assert_eq!(next(&rx), Event::Receiving(Source::Midi, true));
        assert_eq!(next(&rx), Event::Command(Command::Take(7)), "a note by running status");
        assert_eq!(next(&rx), Event::Command(Command::OutAll), "note 0");
        assert!(desk.wait().unwrap().success());
    }

    /// Run by the test above, in a process of its own: a desk that plugs
    /// in, gives us time to find it, and sends its messages.
    #[cfg(target_os = "macos")]
    #[test]
    #[ignore = "a helper for msc_and_notes_arrive_from_a_midi_input_plugged_in_after_a_restart"]
    fn a_midi_desk_for_another_test() {
        if std::env::var_os("AIRSPLICE_GRAPHICS_MIDI_DESK").is_none() {
            return;
        }
        let client = coremidi::Client::new("airsplice-graphics-test").unwrap();
        let desk = client.virtual_source("Airsplice Graphics test desk").unwrap();
        // Inputs are looked for every second.
        std::thread::sleep(Duration::from_millis(2500));
        let send = |m: &[u8]| desk.received(&coremidi::PacketBuffer::new(0, m)).unwrap();
        send(&msc::tests::msc(2, 0x01, 0x01, b"9"));
        send(&msc::tests::msc(1, 0x01, 0x01, b"3"));
        // A note off (On, velocity 0), then two more by running status.
        send(&[0x92, 7, 0, 7, 100, 0, 90]);
        std::thread::sleep(Duration::from_millis(500));
    }
}
