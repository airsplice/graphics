//! Data feeds: CSV, JSON and spreadsheet files that placeholders read,
//! read again when they change.
//!
//! A feed's kind comes from its file's extension, in any case: `.csv`;
//! `.json`; `.xlsx`, `.xlsm`, `.xlsb`, `.xls` and `.ods` spreadsheets. A
//! relative path is taken from the project file's folder. Feed names are
//! matched exactly (case-sensitive), after trimming.
//!
//! # Tables (CSV and spreadsheets)
//!
//! Rows count from 1 and columns are letters (`A`..`Z`, `AA`.., any case;
//! `$` is ignored, so `$B$2` is `B2`). Row 1 is an ordinary row: it is
//! only special for finding a column by its header.
//!
//! One value (`{Scores:B2}`):
//! - `B2`: the cell at column B, row 2.
//! - `Title:3`: the column whose row 1 reads `Title` (trimmed, exact case),
//!   at row 3, the same row `B3` would be; `Title:1` is the header itself.
//!   If no header matches, the part before the colon is read as column
//!   letters, so `B:3` is `B3`.
//!
//! A cell past the end of the data is empty. An unknown header, a row 0 or
//! anything else that is not a reference gives nothing, so the placeholder
//! shows as written.
//!
//! Many values (a ticker's items):
//! - `Title`: the column headed `Title`, from row 2.
//! - `A`: column A from row 1, when no header reads `A`.
//!
//! A header match wins over column letters, so a column headed `ID` is
//! found by name. Trailing empty cells are dropped; empty cells between
//! values are kept.
//!
//! Spreadsheet cells read as text: numbers to 15 significant digits, as
//! spreadsheets show them, without a trailing `.0` (`3`, `2.5`); booleans
//! `TRUE` or `FALSE`; dates `2025-03-01`, `2025-03-01T18:30:00`, or
//! `18:30:00` for a time alone; durations `1:30:00`; ODS dates and
//! durations as the file writes them (ISO 8601); errors as shown (`#DIV/0!`);
//! formulas as their last calculated value. An empty `sheet` reads the
//! first sheet. CSV cells are as written: quoted fields are unquoted, a
//! UTF-8 byte order mark is skipped, and the file must be UTF-8.
//!
//! # JSON
//!
//! A reference is an RFC 6901 JSON pointer (`/home/score`; `~1` is `/`,
//! `~0` is `~`; the empty reference is the whole document). Strings read
//! as they are, numbers as JSON writes them, booleans `true` or `false`,
//! `null` as empty, and objects and arrays as compact JSON.
//!
//! Many values: a pointer to an array gives each element; anything else
//! found gives that one value. A `*` segment fans out over an array's
//! elements: `/items/*/title` gives each item's title, skipping items that
//! have none. (So in many values a key named `*` cannot be addressed.)
//!
//! # Changes
//!
//! Files are watched; [`Feeds::poll`] reads again only the files that
//! changed. The app keeps its feeds on a thread of their own ([`Live`]),
//! so neither the window nor what is on air waits for a file to be read:
//! both are given the contents as last read ([`Contents`]). A file that cannot be read (missing, empty, half written,
//! invalid) keeps the feed's last good contents, and [`Feeds::problems`]
//! says why until it reads cleanly again. An empty file counts as half
//! written: editors often empty a file before writing it again.

use std::collections::BTreeMap;
use std::io::Cursor;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender, channel};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant, SystemTime};

use calamine::{Ods, Range, Reader as Sheets, Xls, Xlsb, Xlsx};
use notify::{EventKind, RecursiveMode, Watcher};
use serde_json::Value;

use crate::graphic::Feed;
use crate::graphic::text::Data;

/// How often modified times are compared for files the watcher can't see,
/// and for feeds with a problem.
const STAMP_INTERVAL: Duration = Duration::from_millis(500);

/// The feeds' current contents, read from their files and read again when a file changes.
pub struct Feeds {
    sources: Vec<Source>,
    /// Feeds that are not read: no name, or a name already taken.
    ignored: BTreeMap<String, String>,
    watcher: Option<notify::RecommendedWatcher>,
    events: Receiver<notify::Result<notify::Event>>,
    last_stamps: Instant,
    /// The project file's folder.
    folder: Option<PathBuf>,
}

struct Source {
    name: String,
    path: PathBuf,
    kind: Result<Kind, String>,
    sheet: String,
    /// A spreadsheet's sheets, by name, as last read.
    sheets: Vec<String>,
    /// The last good contents.
    content: Option<Arc<Content>>,
    problem: Option<String>,
    /// Modified time and length when last read.
    stamp: Option<(SystemTime, u64)>,
    /// The watcher sees its folder.
    watched: bool,
    dirty: bool,
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Kind {
    Csv,
    Json,
    Xlsx,
    Xlsb,
    Xls,
    Ods,
}

#[derive(Debug, PartialEq)]
enum Content {
    /// Rows of cells, trailing empty cells and rows dropped.
    Table(Vec<Vec<String>>),
    Json(Value),
}

impl Feeds {
    /// Start reading `feeds` (and watching their files). Replaces any previous set.
    ///
    /// Reads every file now. `base` is the project file's folder, for relative paths.
    pub fn new(feeds: &[Feed], base: Option<&Path>) -> Self {
        let mut sources: Vec<Source> = Vec::new();
        let mut ignored = BTreeMap::new();
        for feed in feeds {
            let name = feed.name.trim().to_string();
            if name.is_empty() {
                ignored.insert(String::new(), "A feed needs a name".to_string());
                continue;
            }
            if sources.iter().any(|s| s.name == name) {
                ignored.insert(name.clone(), format!("More than one feed is called {name}: only the first is read"));
                continue;
            }
            let path = match base {
                Some(base) if feed.path.is_relative() => base.join(&feed.path),
                _ => feed.path.clone(),
            };
            sources.push(Source {
                kind: kind_of(&path),
                name,
                path,
                sheet: feed.sheet.clone(),
                sheets: Vec::new(),
                content: None,
                problem: None,
                stamp: None,
                watched: false,
                dirty: true,
            });
        }

        let (send, events) = channel();
        let watcher = match notify::recommended_watcher(move |e| {
            let _ = send.send(e);
        }) {
            Ok(mut watcher) => {
                // Folders, not files: saving often replaces the file.
                let mut folders: Vec<PathBuf> = Vec::new();
                for s in &sources {
                    let folder = folder_of(&s.path);
                    if !folders.contains(&folder) {
                        folders.push(folder);
                    }
                }
                for folder in folders {
                    match watcher.watch(&folder, RecursiveMode::NonRecursive) {
                        Ok(()) => {
                            for s in sources.iter_mut().filter(|s| folder_of(&s.path) == folder) {
                                s.watched = true;
                            }
                        }
                        Err(e) => log::warn!("Can't watch {} for feed changes: {e}", folder.display()),
                    }
                }
                Some(watcher)
            }
            Err(e) => {
                log::warn!("Can't watch feed files, checking modified times instead: {e}");
                None
            }
        };

        let mut feeds = Feeds { sources, ignored, watcher, events, last_stamps: Instant::now(), folder: base.map(Path::to_path_buf) };
        feeds.read_dirty();
        feeds
    }

    /// Re-read files that changed since the last call; true if any feed's
    /// contents or problems changed.
    ///
    /// Without changes this reads nothing from disk; it compares modified
    /// times, at most twice a second, only for files the watcher can't see
    /// and for feeds with a problem.
    pub fn poll(&mut self) -> bool {
        while let Ok(event) = self.events.try_recv() {
            match event {
                Ok(event) => self.note(&event),
                Err(e) => {
                    log::warn!("Watching feed files failed, checking modified times instead: {e}");
                    self.watcher = None;
                    for s in &mut self.sources {
                        s.watched = false;
                        s.dirty = true;
                    }
                }
            }
        }
        if self.last_stamps.elapsed() >= STAMP_INTERVAL {
            self.last_stamps = Instant::now();
            for s in &mut self.sources {
                if (!s.watched || s.problem.is_some()) && s.kind.is_ok() && stamp(&s.path) != s.stamp {
                    s.dirty = true;
                }
            }
        }
        self.read_dirty()
    }

    /// The feeds' contents as they are now, for any thread to read. What a
    /// file holds is shared with it, not copied.
    pub fn contents(&self) -> Contents {
        Contents {
            entries: self.sources.iter().map(|s| Entry { name: s.name.clone(), sheets: s.sheets.clone(), content: s.content.clone(), problem: s.problem.clone() }).collect(),
            ignored: self.ignored.clone(),
            folder: self.folder.clone(),
        }
    }

    /// Why a feed can't be read, by feed name (missing file, bad CSV, unknown sheet...).
    pub fn problems(&self) -> BTreeMap<String, String> {
        self.contents().problems()
    }

    /// A spreadsheet feed's sheets, by name.
    pub fn sheets(&self, name: &str) -> Vec<String> {
        self.contents().sheets(name)
    }

    /// A feed's contents, for the UI to preview: see [`Contents::table`].
    pub fn table(&self, name: &str) -> Option<Vec<Vec<String>>> {
        self.contents().table(name)
    }

    /// Marks the feeds a watcher event may touch.
    fn note(&mut self, event: &notify::Event) {
        // Our own reads show up as accesses; only a write closing matters.
        if let EventKind::Access(kind) = event.kind
            && kind != notify::event::AccessKind::Close(notify::event::AccessMode::Write)
        {
            return;
        }
        if event.need_rescan() || event.paths.is_empty() {
            for s in &mut self.sources {
                s.dirty = true;
            }
            return;
        }
        // By file name: the watcher may report a folder's real path
        // (`/private/var` for `/var`). A needless read changes nothing.
        for path in &event.paths {
            let Some(file) = path.file_name() else { continue };
            for s in &mut self.sources {
                if s.path.file_name() == Some(file) {
                    s.dirty = true;
                }
            }
        }
    }

    fn read_dirty(&mut self) -> bool {
        let mut changed = false;
        for s in self.sources.iter_mut().filter(|s| s.dirty) {
            s.dirty = false;
            changed |= s.read();
        }
        changed
    }
}

impl Source {
    /// Reads the file; true if the contents or the problem changed.
    fn read(&mut self) -> bool {
        let kind = match &self.kind {
            Ok(kind) => *kind,
            Err(problem) => {
                let changed = self.problem.as_ref() != Some(problem);
                self.problem = Some(problem.clone());
                return changed;
            }
        };
        self.stamp = stamp(&self.path);
        let (read, sheets) = read_file(&self.path, kind, &self.sheet);
        self.sheets = sheets;
        match read {
            Ok(content) => {
                let changed = self.content.as_deref() != Some(&content) || self.problem.is_some();
                self.content = Some(Arc::new(content));
                self.problem = None;
                changed
            }
            Err(problem) => {
                let changed = self.problem.as_ref() != Some(&problem);
                if changed {
                    log::info!("Feed {}: {problem}", self.name);
                }
                self.problem = Some(problem);
                changed
            }
        }
    }
}

impl Data for Feeds {
    fn folder(&self) -> Option<PathBuf> {
        self.folder.clone()
    }


    fn value(&self, feed: &str, reference: &str) -> Option<String> {
        self.contents().value(feed, reference)
    }

    fn values(&self, feed: &str, reference: &str) -> Vec<String> {
        self.contents().values(feed, reference)
    }
}

/// One feed as last read.
struct Entry {
    name: String,
    sheets: Vec<String>,
    content: Option<Arc<Content>>,
    problem: Option<String>,
}

/// The feeds' contents at one moment: what placeholders read, and what the
/// window shows of the feeds. It does not change; a file read again makes
/// new contents.
#[derive(Default)]
pub struct Contents {
    entries: Vec<Entry>,
    /// Feeds that are not read: no name, or a name already taken.
    ignored: BTreeMap<String, String>,
    /// The project file's folder, which pictures' relative paths are from.
    folder: Option<PathBuf>,
}

impl Contents {
    /// Why a feed can't be read, by feed name (missing file, bad CSV, unknown sheet...).
    pub fn problems(&self) -> BTreeMap<String, String> {
        let mut out: BTreeMap<String, String> = self.entries.iter().filter_map(|s| Some((s.name.clone(), s.problem.clone()?))).collect();
        for (name, problem) in &self.ignored {
            out.entry(name.clone())
                .and_modify(|p| {
                    p.push_str(". ");
                    p.push_str(problem);
                })
                .or_insert_with(|| problem.clone());
        }
        out
    }

    /// A spreadsheet feed's sheets, by name.
    pub fn sheets(&self, name: &str) -> Vec<String> {
        self.entry(name).map(|s| s.sheets.clone()).unwrap_or_default()
    }

    /// A feed's contents, for the UI to preview: rows of cells as text, rows
    /// possibly of different lengths. None for a JSON feed, an unknown name,
    /// or a feed never read cleanly.
    pub fn table(&self, name: &str) -> Option<Vec<Vec<String>>> {
        match self.entry(name)?.content.as_deref() {
            Some(Content::Table(rows)) => Some(rows.clone()),
            _ => None,
        }
    }

    fn entry(&self, name: &str) -> Option<&Entry> {
        let name = name.trim();
        self.entries.iter().find(|s| s.name == name)
    }
}

impl Data for Contents {
    fn folder(&self) -> Option<PathBuf> {
        self.folder.clone()
    }


    fn value(&self, feed: &str, reference: &str) -> Option<String> {
        match self.entry(feed)?.content.as_deref()? {
            Content::Table(rows) => table_value(rows, reference.trim()),
            Content::Json(json) => {
                let reference = reference.trim();
                if !reference.is_empty() && !reference.starts_with('/') {
                    return None;
                }
                json.pointer(reference).map(json_text)
            }
        }
    }

    fn values(&self, feed: &str, reference: &str) -> Vec<String> {
        let Some(content) = self.entry(feed).and_then(|s| s.content.as_deref()) else { return Vec::new() };
        match content {
            Content::Table(rows) => table_values(rows, reference.trim()),
            Content::Json(json) => json_values(json, reference.trim()),
        }
    }
}

/// How often the feeds' thread looks for changed files.
const LOOK: Duration = Duration::from_millis(20);

/// The contents as last read, and how many times they have changed.
#[derive(Default)]
struct Latest {
    contents: Mutex<Arc<Contents>>,
    version: AtomicU64,
    /// The reading that may write the contents: the latest started. One
    /// started before it has been told to stop and is no longer heard.
    reading: AtomicU64,
    /// The reading the contents are from.
    read: AtomicU64,
}

/// The contents of feeds kept by a [`Live`], for whoever reads them: the
/// window, and what is on air. Cloning gives another reader of the same.
/// The default reads no feeds.
#[derive(Clone, Default)]
pub struct Reader(Arc<Latest>);

impl Reader {
    /// The contents as last read.
    pub fn contents(&self) -> Arc<Contents> {
        self.0.contents.lock().unwrap_or_else(|e| e.into_inner()).clone()
    }

    /// Counts the changes to the contents: different from when last asked,
    /// there is something new to show.
    pub fn version(&self) -> u64 {
        self.0.version.load(Ordering::Acquire)
    }

    /// Whether the contents are from the feeds as last asked for: false
    /// while they are being read again, and the earlier contents stand.
    pub fn current(&self) -> bool {
        self.0.read.load(Ordering::Acquire) == self.0.reading.load(Ordering::Acquire)
    }

    /// Put contents read by `reading`, unless a later reading has started.
    /// Checked under the lock, so one told to stop never writes over the
    /// contents of the one after it.
    fn put(&self, reading: u64, contents: Contents) {
        let mut at = self.0.contents.lock().unwrap_or_else(|e| e.into_inner());
        if self.0.reading.load(Ordering::Acquire) != reading {
            return;
        }
        *at = Arc::new(contents);
        self.0.read.store(reading, Ordering::Release);
        self.0.version.fetch_add(1, Ordering::Release);
    }
}

/// Feeds read and watched on a thread of their own (`graphics-feeds`), so
/// a big file read again holds up neither the window nor what is on air.
/// Dropping it stops the thread.
pub struct Live {
    reader: Reader,
    /// Dropped to stop the thread.
    _stop: Option<Sender<()>>,
}

impl Live {
    /// Start reading `feeds`, as [`Feeds::new`] does, and keep reading
    /// them as their files change. Every file has been read once when this
    /// returns, so what is drawn next has its values.
    pub fn new(feeds: &[Feed], base: Option<&Path>) -> Self {
        let mut live = Live { reader: Reader::default(), _stop: None };
        if let Some(first) = live.start(feeds, base) {
            let _ = first.recv();
        }
        live
    }

    /// Read `feeds` instead, from `base`, on the feeds' thread: this does
    /// not wait. The contents read so far stand, for the window and for
    /// air, until the new ones have been read; then they change at once
    /// (`Reader::version`), for every reader of this one.
    pub fn read_again(&mut self, feeds: &[Feed], base: Option<&Path>) {
        let _ = self.start(feeds, base);
    }

    /// Stop the thread reading now and start one reading `feeds`. What it
    /// says once it has read them all for the first time, if it started.
    fn start(&mut self, feeds: &[Feed], base: Option<&Path>) -> Option<Receiver<()>> {
        let reading = self.reader.0.reading.fetch_add(1, Ordering::AcqRel) + 1;
        self._stop = None;
        if feeds.is_empty() {
            // No feeds to read, but pictures still find their folder.
            self.reader.put(reading, Contents { folder: base.map(Path::to_path_buf), ..Contents::default() });
            return None;
        }
        let (stop, stopped) = channel::<()>();
        let (ready, first) = channel::<()>();
        let (theirs, feeds, base) = (self.reader.clone(), feeds.to_vec(), base.map(Path::to_path_buf));
        // The watcher is made on the thread that uses it.
        let started = std::thread::Builder::new().name("graphics-feeds".into()).spawn(move || {
            let mut feeds = Feeds::new(&feeds, base.as_deref());
            theirs.put(reading, feeds.contents());
            let _ = ready.send(());
            while let Err(RecvTimeoutError::Timeout) = stopped.recv_timeout(LOOK) {
                if feeds.poll() {
                    theirs.put(reading, feeds.contents());
                }
            }
        });
        match started {
            Ok(_) => {
                self._stop = Some(stop);
                Some(first)
            }
            Err(e) => {
                log::warn!("Can't start reading the feeds: {e}");
                None
            }
        }
    }

    /// The feeds' contents, to hand to another thread.
    pub fn reader(&self) -> Reader {
        self.reader.clone()
    }

    /// The contents as last read.
    pub fn contents(&self) -> Arc<Contents> {
        self.reader.contents()
    }

    /// Counts the changes to the contents.
    pub fn version(&self) -> u64 {
        self.reader.version()
    }
}

impl Data for Reader {
    fn folder(&self) -> Option<PathBuf> {
        self.contents().folder()
    }

    fn value(&self, feed: &str, reference: &str) -> Option<String> {
        self.contents().value(feed, reference)
    }

    fn values(&self, feed: &str, reference: &str) -> Vec<String> {
        self.contents().values(feed, reference)
    }
}

impl Data for Live {
    fn folder(&self) -> Option<PathBuf> {
        self.contents().folder()
    }


    fn value(&self, feed: &str, reference: &str) -> Option<String> {
        self.contents().value(feed, reference)
    }

    fn values(&self, feed: &str, reference: &str) -> Vec<String> {
        self.contents().values(feed, reference)
    }
}

fn kind_of(path: &Path) -> Result<Kind, String> {
    let ext = path.extension().and_then(|e| e.to_str()).unwrap_or_default().to_ascii_lowercase();
    Ok(match ext.as_str() {
        "csv" => Kind::Csv,
        "json" => Kind::Json,
        "xlsx" | "xlsm" => Kind::Xlsx,
        "xlsb" => Kind::Xlsb,
        "xls" => Kind::Xls,
        "ods" => Kind::Ods,
        _ => return Err(format!("{} is not a CSV, JSON, XLSX, XLS or ODS file", path.display())),
    })
}

fn folder_of(path: &Path) -> PathBuf {
    match path.parent() {
        Some(p) if !p.as_os_str().is_empty() => p.to_path_buf(),
        _ => PathBuf::from("."),
    }
}

fn stamp(path: &Path) -> Option<(SystemTime, u64)> {
    let meta = std::fs::metadata(path).ok()?;
    Some((meta.modified().ok()?, meta.len()))
}

/// A file's contents, and a spreadsheet's sheet names (read even when
/// the sheet asked for is not among them).
fn read_file(path: &Path, kind: Kind, sheet: &str) -> (Result<Content, String>, Vec<String>) {
    let bytes = match std::fs::read(path) {
        Ok(b) => b,
        Err(e) => {
            let problem = match e.kind() {
                std::io::ErrorKind::NotFound => format!("{} can't be found", path.display()),
                _ => format!("Can't read {}: {e}", path.display()),
            };
            return (Err(problem), Vec::new());
        }
    };
    if bytes.is_empty() {
        return (Err(format!("{} is empty", path.display())), Vec::new());
    }
    match kind {
        Kind::Csv => (read_csv(&bytes).map(Content::Table), Vec::new()),
        Kind::Json => (serde_json::from_slice(&bytes).map(Content::Json).map_err(|e| format!("Not valid JSON: {e}")), Vec::new()),
        _ => {
            // A damaged file must not take the app down with it.
            let read = catch_unwind(AssertUnwindSafe(|| {
                let cursor = Cursor::new(bytes);
                match kind {
                    Kind::Xlsx => read_sheet(Xlsx::new(cursor), sheet),
                    Kind::Xlsb => read_sheet(Xlsb::new(cursor), sheet),
                    Kind::Xls => read_sheet(Xls::new(cursor), sheet),
                    _ => read_sheet(Ods::new(cursor), sheet),
                }
            }));
            let (rows, names) = read.unwrap_or_else(|_| (Err("Can't read the spreadsheet".into()), Vec::new()));
            (rows.map(Content::Table), names)
        }
    }
}

fn read_csv(bytes: &[u8]) -> Result<Vec<Vec<String>>, String> {
    let mut reader = csv::ReaderBuilder::new().has_headers(false).flexible(true).from_reader(bytes);
    let mut rows = Vec::new();
    for record in reader.records() {
        let record = record.map_err(|e| format!("Not valid CSV: {e}"))?;
        rows.push(record.iter().map(str::to_string).collect());
    }
    Ok(trim(rows))
}

/// A sheet's cells, and the workbook's sheet names.
fn read_sheet<R, E>(workbook: Result<R, E>, sheet: &str) -> (Result<Vec<Vec<String>>, String>, Vec<String>)
where
    R: Sheets<Cursor<Vec<u8>>, Error = E>,
    E: std::fmt::Display,
{
    let mut workbook = match workbook {
        Ok(w) => w,
        Err(e) => return (Err(format!("Not a readable spreadsheet: {e}")), Vec::new()),
    };
    let names = workbook.sheet_names();
    let range = if sheet.is_empty() {
        match workbook.worksheet_range_at(0) {
            Some(r) => r,
            None => return (Err("The spreadsheet has no sheets".into()), names),
        }
    } else {
        if !names.iter().any(|n| n == sheet) {
            let problem = format!("No sheet called {sheet} (there are {})", names.join(", "));
            return (Err(problem), names);
        }
        workbook.worksheet_range(sheet)
    };
    (range.map(|r| grid(&r)).map_err(|e| format!("Can't read the sheet: {e}")), names)
}

/// A sheet's cells as text, from A1.
fn grid(range: &Range<calamine::Data>) -> Vec<Vec<String>> {
    let Some((top, left)) = range.start() else { return Vec::new() };
    let mut rows: Vec<Vec<String>> = vec![Vec::new(); top as usize];
    for row in range.rows() {
        let mut cells = vec![String::new(); left as usize];
        cells.extend(row.iter().map(cell_text));
        rows.push(cells);
    }
    trim(rows)
}

fn cell_text(cell: &calamine::Data) -> String {
    use calamine::Data as D;
    match cell {
        D::Empty => String::new(),
        D::String(s) | D::DateTimeIso(s) | D::DurationIso(s) => s.clone(),
        D::Int(i) => i.to_string(),
        D::Float(f) => number(*f),
        D::Bool(b) => if *b { "TRUE" } else { "FALSE" }.into(),
        D::DateTime(d) => date(d),
        D::Error(e) => e.to_string(),
    }
}

/// To 15 significant digits, as spreadsheets show numbers, without `.0`.
fn number(f: f64) -> String {
    if !f.is_finite() {
        return f.to_string();
    }
    let f: f64 = format!("{f:.14e}").parse().unwrap_or(f);
    if f == f.trunc() && f.abs() < 1e15 { format!("{}", f as i64) } else { f.to_string() }
}

fn date(d: &calamine::ExcelDateTime) -> String {
    if d.is_duration() {
        let seconds = (d.as_f64() * 86_400.0).round();
        let sign = if seconds < 0.0 { "-" } else { "" };
        let s = seconds.abs().min(i64::MAX as f64) as i64;
        return format!("{sign}{}:{:02}:{:02}", s / 3600, s / 60 % 60, s % 60);
    }
    let (y, mo, day, h, mi, s, ms) = d.to_ymd_hms_milli();
    let time = if ms > 0 { format!("{h:02}:{mi:02}:{s:02}.{ms:03}") } else { format!("{h:02}:{mi:02}:{s:02}") };
    let v = d.as_f64();
    if (0.0..1.0).contains(&v) {
        time
    } else if (h, mi, s, ms) == (0, 0, 0, 0) {
        format!("{y:04}-{mo:02}-{day:02}")
    } else {
        format!("{y:04}-{mo:02}-{day:02}T{time}")
    }
}

/// Without trailing empty cells, nor trailing empty rows.
fn trim(mut rows: Vec<Vec<String>>) -> Vec<Vec<String>> {
    for row in &mut rows {
        while row.last().is_some_and(String::is_empty) {
            row.pop();
        }
    }
    while rows.last().is_some_and(Vec::is_empty) {
        rows.pop();
    }
    rows
}

/// A column index from letters: `A` is 0, `AA` 26. Up to `ZZZ`.
fn column_index(letters: &str) -> Option<usize> {
    let letters = letters.trim().trim_start_matches('$');
    if letters.is_empty() || letters.len() > 3 || !letters.bytes().all(|b| b.is_ascii_alphabetic()) {
        return None;
    }
    Some(letters.bytes().fold(0, |n, b| n * 26 + (b.to_ascii_uppercase() - b'A') as usize + 1) - 1)
}

/// A row index from a 1-based number.
fn row_index(number: &str) -> Option<usize> {
    let number = number.trim().trim_start_matches('$');
    if number.is_empty() || !number.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    number.parse::<usize>().ok()?.checked_sub(1)
}

fn header_column(rows: &[Vec<String>], header: &str) -> Option<usize> {
    let header = header.trim();
    rows.first()?.iter().position(|h| h.trim() == header)
}

fn cell(rows: &[Vec<String>], row: usize, column: usize) -> String {
    rows.get(row).and_then(|r| r.get(column)).cloned().unwrap_or_default()
}

fn table_value(rows: &[Vec<String>], reference: &str) -> Option<String> {
    if let Some((column, row)) = reference.rsplit_once(':') {
        let column = header_column(rows, column).or_else(|| column_index(column))?;
        return Some(cell(rows, row_index(row)?, column));
    }
    let a1 = reference.replace('$', "");
    let split = a1.find(|c: char| c.is_ascii_digit())?;
    let (letters, digits) = a1.split_at(split);
    Some(cell(rows, row_index(digits)?, column_index(letters)?))
}

fn table_values(rows: &[Vec<String>], reference: &str) -> Vec<String> {
    let (column, first) = match header_column(rows, reference) {
        Some(c) => (c, 1),
        None => match column_index(reference) {
            Some(c) => (c, 0),
            None => return Vec::new(),
        },
    };
    let mut out: Vec<String> = rows.iter().skip(first).map(|r| r.get(column).cloned().unwrap_or_default()).collect();
    while out.last().is_some_and(String::is_empty) {
        out.pop();
    }
    out
}

fn json_text(v: &Value) -> String {
    match v {
        Value::Null => String::new(),
        Value::String(s) => s.clone(),
        Value::Bool(b) => b.to_string(),
        Value::Number(n) => n.to_string(),
        _ => v.to_string(),
    }
}

fn json_values(json: &Value, reference: &str) -> Vec<String> {
    if !reference.is_empty() && !reference.starts_with('/') {
        return Vec::new();
    }
    let segments: Vec<String> =
        reference.split('/').skip(1).map(|s| s.replace("~1", "/").replace("~0", "~")).collect();
    if !segments.iter().any(|s| s == "*") {
        return match json.pointer(reference) {
            Some(Value::Array(items)) => items.iter().map(json_text).collect(),
            Some(v) => vec![json_text(v)],
            None => Vec::new(),
        };
    }
    let mut found = Vec::new();
    fan_out(json, &segments, &mut found);
    found.into_iter().map(json_text).collect()
}

fn fan_out<'a>(v: &'a Value, segments: &[String], found: &mut Vec<&'a Value>) {
    let Some((first, rest)) = segments.split_first() else {
        found.push(v);
        return;
    };
    if first == "*" {
        if let Value::Array(items) = v {
            for item in items {
                fan_out(item, rest, found);
            }
        }
        return;
    }
    let child = match v {
        Value::Object(map) => map.get(first.as_str()),
        // RFC 6901: no leading zeros.
        Value::Array(items) if first == "0" || !first.starts_with('0') => {
            first.parse::<usize>().ok().and_then(|i| items.get(i))
        }
        _ => None,
    };
    if let Some(child) = child {
        fan_out(child, rest, found);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::graphic::text::fill;
    use std::sync::atomic::{AtomicU32, Ordering};

    /// A fresh folder, removed when dropped.
    struct TempDir(PathBuf);

    impl TempDir {
        fn new(name: &str) -> Self {
            static NEXT: AtomicU32 = AtomicU32::new(0);
            let n = NEXT.fetch_add(1, Ordering::Relaxed);
            let dir = std::env::temp_dir().join(format!("airsplice-data-{}-{name}-{n}", std::process::id()));
            let _ = std::fs::remove_dir_all(&dir);
            std::fs::create_dir_all(&dir).unwrap();
            TempDir(dir)
        }
        fn write(&self, file: &str, contents: impl AsRef<[u8]>) {
            std::fs::write(self.0.join(file), contents).unwrap();
        }
    }

    impl Drop for TempDir {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }

    fn feed(name: &str, path: &str, sheet: &str) -> Feed {
        Feed { name: name.into(), path: path.into(), sheet: sheet.into(), other: Default::default() }
    }

    /// Polls until `done`, for up to 3 s.
    fn poll_until(feeds: &mut Feeds, done: impl Fn(&Feeds) -> bool) -> bool {
        let deadline = Instant::now() + Duration::from_secs(3);
        while Instant::now() < deadline {
            feeds.poll();
            if done(feeds) {
                return true;
            }
            std::thread::sleep(Duration::from_millis(10));
        }
        false
    }

    #[test]
    fn csv_cells_headers_and_columns() {
        let dir = TempDir::new("csv");
        dir.write("scores.CSV", "\u{feff}Team,Score,Note\nHome,3,\"Late, late goal\"\nAway,1\n\"Quote \"\"q\"\"\",,x\n");
        let feeds = Feeds::new(&[feed(" Scores ", "scores.CSV", "")], Some(&dir.0));
        assert!(feeds.problems().is_empty(), "{:?}", feeds.problems());
        let v = |r: &str| feeds.value("Scores", r);
        assert_eq!(v("A1").as_deref(), Some("Team"), "the byte order mark is skipped");
        assert_eq!(v("B2").as_deref(), Some("3"));
        assert_eq!(v("b2").as_deref(), Some("3"));
        assert_eq!(v("$C$2").as_deref(), Some("Late, late goal"));
        assert_eq!(v("A4").as_deref(), Some("Quote \"q\""));
        assert_eq!(v("Z99").as_deref(), Some(""), "past the data is empty");
        assert_eq!(v("Score:2").as_deref(), Some("3"), "header refs count rows as A1 refs do");
        assert_eq!(v("Score:3").as_deref(), Some("1"));
        assert_eq!(v("Team:1").as_deref(), Some("Team"));
        assert_eq!(v("B:3").as_deref(), Some("1"), "column letters when no header matches");
        assert_eq!(v("Nope:2"), None);
        assert_eq!(v("Score:0"), None);
        assert_eq!(v("A0"), None);
        assert_eq!(v("Title"), None);
        assert_eq!(feeds.value("scores", "B2"), None, "names are case-sensitive");
        assert_eq!(feeds.values("Scores", "Team"), ["Home", "Away", "Quote \"q\""]);
        assert_eq!(feeds.values("Scores", "Score"), ["3", "1"], "trailing empty cells are dropped");
        assert_eq!(feeds.values("Scores", "A"), ["Team", "Home", "Away", "Quote \"q\""]);
        assert_eq!(feeds.values("Scores", "C"), ["Note", "Late, late goal", "", "x"], "empty cells between values are kept");
        assert!(feeds.values("Scores", "Nope!").is_empty());
        assert_eq!(feeds.table("Scores").unwrap()[2], ["Away", "1"]);
    }

    #[test]
    fn json_pointers_wildcards_and_types() {
        let dir = TempDir::new("json");
        let json = r#"{"home":{"score":3,"name":"Reds"},"ratio":2.5,"live":true,"none":null,
            "a/b":"slash","items":[{"title":"One","n":1},{"n":2},{"title":"Three","tags":["x"]}],
            "lines":["First",2,false]}"#;
        dir.write("match.json", json);
        let feeds = Feeds::new(&[feed("Match", "match.json", "")], Some(&dir.0));
        let v = |r: &str| feeds.value("Match", r);
        assert_eq!(v("/home/score").as_deref(), Some("3"));
        assert_eq!(v("/home/name").as_deref(), Some("Reds"));
        assert_eq!(v("/ratio").as_deref(), Some("2.5"));
        assert_eq!(v("/live").as_deref(), Some("true"));
        assert_eq!(v("/none").as_deref(), Some(""));
        assert_eq!(v("/a~1b").as_deref(), Some("slash"));
        // Key order depends on serde_json's features; compare as JSON.
        let home: Value = serde_json::from_str(&v("/home").unwrap()).unwrap();
        assert_eq!(home, serde_json::json!({"name": "Reds", "score": 3}));
        assert!(!v("/home").unwrap().contains(' '), "compact");
        assert_eq!(v("/items/2/tags").as_deref(), Some(r#"["x"]"#));
        assert_eq!(v("/missing"), None);
        assert_eq!(v("home"), None);
        assert_eq!(feeds.values("Match", "/lines"), ["First", "2", "false"]);
        assert_eq!(feeds.values("Match", "/items/*/title"), ["One", "Three"]);
        assert_eq!(feeds.values("Match", "/items/*/n"), ["1", "2"]);
        assert_eq!(feeds.values("Match", "/home/score"), ["3"]);
        assert!(feeds.values("Match", "/nope/*").is_empty());
        assert_eq!(feeds.table("Match"), None);
    }

    /// A zip of `files`, stored (uncompressed).
    fn zip(files: &[(&str, &str)]) -> Vec<u8> {
        fn crc32(data: &[u8]) -> u32 {
            let mut crc = !0u32;
            for &b in data {
                crc ^= b as u32;
                for _ in 0..8 {
                    crc = if crc & 1 != 0 { (crc >> 1) ^ 0xEDB8_8320 } else { crc >> 1 };
                }
            }
            !crc
        }
        let mut out = Vec::new();
        let mut central = Vec::new();
        for (name, data) in files {
            let (name, data) = (name.as_bytes(), data.as_bytes());
            let offset = out.len() as u32;
            let mut common = Vec::new();
            for v in [20u16, 0, 0, 0, 0x21] {
                common.extend(v.to_le_bytes());
            }
            for v in [crc32(data), data.len() as u32, data.len() as u32] {
                common.extend(v.to_le_bytes());
            }
            common.extend((name.len() as u16).to_le_bytes());
            common.extend(0u16.to_le_bytes());
            out.extend(0x0403_4b50u32.to_le_bytes());
            out.extend(&common);
            out.extend(name);
            out.extend(data);
            central.extend(0x0201_4b50u32.to_le_bytes());
            central.extend(20u16.to_le_bytes());
            central.extend(&common);
            for v in [0u16, 0, 0] {
                central.extend(v.to_le_bytes());
            }
            central.extend(0u32.to_le_bytes());
            central.extend(offset.to_le_bytes());
            central.extend(name);
        }
        let (start, size) = (out.len() as u32, central.len() as u32);
        out.extend(&central);
        out.extend(0x0605_4b50u32.to_le_bytes());
        for v in [0u16, 0, files.len() as u16, files.len() as u16] {
            out.extend(v.to_le_bytes());
        }
        out.extend(size.to_le_bytes());
        out.extend(start.to_le_bytes());
        out.extend(0u16.to_le_bytes());
        out
    }

    fn xlsx() -> Vec<u8> {
        const MAIN: &str = "http://schemas.openxmlformats.org/spreadsheetml/2006/main";
        const REL: &str = "http://schemas.openxmlformats.org/officeDocument/2006/relationships";
        let s = |r: &str, t: &str| format!(r#"<c r="{r}" t="inlineStr"><is><t>{t}</t></is></c>"#);
        let types = r#"<?xml version="1.0" encoding="UTF-8"?><Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types"><Default Extension="rels" ContentType="application/vnd.openxmlformats-package.relationships+xml"/><Default Extension="xml" ContentType="application/xml"/><Override PartName="/xl/workbook.xml" ContentType="application/vnd.openxmlformats-officedocument.spreadsheetml.sheet.main+xml"/><Override PartName="/xl/worksheets/sheet1.xml" ContentType="application/vnd.openxmlformats-officedocument.spreadsheetml.worksheet+xml"/><Override PartName="/xl/worksheets/sheet2.xml" ContentType="application/vnd.openxmlformats-officedocument.spreadsheetml.worksheet+xml"/><Override PartName="/xl/styles.xml" ContentType="application/vnd.openxmlformats-officedocument.spreadsheetml.styles+xml"/></Types>"#;
        let rels = format!(r#"<?xml version="1.0" encoding="UTF-8"?><Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"><Relationship Id="rId1" Type="{REL}/officeDocument" Target="xl/workbook.xml"/></Relationships>"#);
        let workbook = format!(r#"<?xml version="1.0" encoding="UTF-8"?><workbook xmlns="{MAIN}" xmlns:r="{REL}"><sheets><sheet name="Teams" sheetId="1" r:id="rId1"/><sheet name="Scores" sheetId="2" r:id="rId2"/></sheets></workbook>"#);
        let workbook_rels = format!(r#"<?xml version="1.0" encoding="UTF-8"?><Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"><Relationship Id="rId1" Type="{REL}/worksheet" Target="worksheets/sheet1.xml"/><Relationship Id="rId2" Type="{REL}/worksheet" Target="worksheets/sheet2.xml"/><Relationship Id="rId3" Type="{REL}/styles" Target="styles.xml"/></Relationships>"#);
        let styles = format!(r#"<?xml version="1.0" encoding="UTF-8"?><styleSheet xmlns="{MAIN}"><cellXfs count="2"><xf numFmtId="0"/><xf numFmtId="14" applyNumberFormat="1"/></cellXfs></styleSheet>"#);
        let sheet1 = format!(
            r#"<?xml version="1.0" encoding="UTF-8"?><worksheet xmlns="{MAIN}"><sheetData><row r="1">{}{}{}{}</row><row r="2">{}<c r="B2"><v>3</v></c><c r="C2" s="1"><v>45717</v></c><c r="D2" t="b"><v>1</v></c></row><row r="3">{}<c r="B3"><v>2.5</v></c><c r="D3" t="b"><v>0</v></c><c r="E3"><v>0.30000000000000004</v></c></row></sheetData></worksheet>"#,
            s("A1", "Team"),
            s("B1", "Score"),
            s("C1", "Date"),
            s("D1", "Live"),
            s("A2", "Home"),
            s("A3", "Away"),
        );
        let sheet2 = format!(r#"<?xml version="1.0" encoding="UTF-8"?><worksheet xmlns="{MAIN}"><sheetData><row r="2"><c r="B2"><v>7</v></c></row></sheetData></worksheet>"#);
        zip(&[
            ("[Content_Types].xml", types),
            ("_rels/.rels", &rels),
            ("xl/workbook.xml", &workbook),
            ("xl/_rels/workbook.xml.rels", &workbook_rels),
            ("xl/styles.xml", &styles),
            ("xl/worksheets/sheet1.xml", &sheet1),
            ("xl/worksheets/sheet2.xml", &sheet2),
        ])
    }

    #[test]
    fn xlsx_cells_types_and_sheets() {
        let dir = TempDir::new("xlsx");
        dir.write("book.xlsx", xlsx());
        // An upper-case extension reads the same (a file of its own: names
        // are case-sensitive on Linux).
        dir.write("upper.XLSX", xlsx());
        let feeds = Feeds::new(
            &[feed("First", "book.xlsx", ""), feed("Scores", "upper.XLSX", "Scores"), feed("Bad", "book.xlsx", "Nope")],
            Some(&dir.0),
        );
        assert_eq!(feeds.problems().keys().collect::<Vec<_>>(), ["Bad"], "{:?}", feeds.problems());
        assert!(feeds.problems()["Bad"].contains("No sheet called Nope"));
        let sheets = feeds.sheets("First");
        assert!(sheets.len() >= 2 && sheets.contains(&"Scores".to_string()), "the sheets to pick from: {sheets:?}");
        assert_eq!(feeds.sheets("Bad"), sheets, "known even when the one asked for is not there");
        let v = |r: &str| feeds.value("First", r);
        assert_eq!(v("A1").as_deref(), Some("Team"));
        assert_eq!(v("B2").as_deref(), Some("3"), "whole numbers without .0");
        assert_eq!(v("Score:3").as_deref(), Some("2.5"));
        assert_eq!(v("C2").as_deref(), Some("2025-03-01"));
        assert_eq!(v("Live:2").as_deref(), Some("TRUE"));
        assert_eq!(v("D3").as_deref(), Some("FALSE"));
        assert_eq!(v("E3").as_deref(), Some("0.3"), "15 significant digits");
        assert_eq!(v("C3").as_deref(), Some(""));
        assert_eq!(feeds.values("First", "Team"), ["Home", "Away"]);
        assert_eq!(feeds.value("Scores", "B2").as_deref(), Some("7"), "a sheet whose data starts at B2");
        assert_eq!(feeds.value("Scores", "A1").as_deref(), Some(""));
    }

    #[test]
    fn ods_cells_and_types() {
        let dir = TempDir::new("ods");
        let content = r#"<?xml version="1.0" encoding="UTF-8"?><office:document-content xmlns:office="urn:oasis:names:tc:opendocument:xmlns:office:1.0" xmlns:table="urn:oasis:names:tc:opendocument:xmlns:table:1.0" xmlns:text="urn:oasis:names:tc:opendocument:xmlns:text:1.0" office:version="1.2"><office:body><office:spreadsheet><table:table table:name="Sheet1"><table:table-row><table:table-cell office:value-type="string"><text:p>Name</text:p></table:table-cell><table:table-cell office:value-type="string"><text:p>Points</text:p></table:table-cell></table:table-row><table:table-row><table:table-cell office:value-type="string"><text:p>Ada</text:p></table:table-cell><table:table-cell office:value-type="float" office:value="12"><text:p>12</text:p></table:table-cell><table:table-cell office:value-type="boolean" office:boolean-value="true"><text:p>TRUE</text:p></table:table-cell><table:table-cell office:value-type="date" office:date-value="2025-03-01"><text:p>01/03/25</text:p></table:table-cell></table:table-row></table:table></office:spreadsheet></office:body></office:document-content>"#;
        let manifest = r#"<?xml version="1.0" encoding="UTF-8"?><manifest:manifest xmlns:manifest="urn:oasis:names:tc:opendocument:xmlns:manifest:1.0"><manifest:file-entry manifest:full-path="/" manifest:media-type="application/vnd.oasis.opendocument.spreadsheet"/></manifest:manifest>"#;
        dir.write(
            "table.ods",
            zip(&[
                ("mimetype", "application/vnd.oasis.opendocument.spreadsheet"),
                ("META-INF/manifest.xml", manifest),
                ("content.xml", content),
            ]),
        );
        let feeds = Feeds::new(&[feed("T", "table.ods", "")], Some(&dir.0));
        assert!(feeds.problems().is_empty(), "{:?}", feeds.problems());
        assert_eq!(feeds.value("T", "Points:2").as_deref(), Some("12"));
        assert_eq!(feeds.value("T", "A2").as_deref(), Some("Ada"));
        assert_eq!(feeds.value("T", "C2").as_deref(), Some("TRUE"));
        assert_eq!(feeds.value("T", "D2").as_deref(), Some("2025-03-01"));
    }

    #[test]
    fn number_and_date_text() {
        use calamine::{ExcelDateTime, ExcelDateTimeType as T};
        assert_eq!(number(3.0), "3");
        assert_eq!(number(-0.0), "0");
        assert_eq!(number(1234567.25), "1234567.25");
        assert_eq!(number(1e20), "100000000000000000000");
        assert_eq!(date(&ExcelDateTime::new(45717.5, T::DateTime, false)), "2025-03-01T12:00:00");
        assert_eq!(date(&ExcelDateTime::new(0.25, T::DateTime, false)), "06:00:00");
        assert_eq!(date(&ExcelDateTime::new(1.0625, T::TimeDelta, false)), "25:30:00");
    }

    #[test]
    fn a_changed_file_is_read_again() {
        let dir = TempDir::new("change");
        dir.write("s.csv", "1,2\n");
        let mut feeds = Feeds::new(&[feed("S", "s.csv", "")], Some(&dir.0));
        assert!(!feeds.poll(), "nothing changed yet");
        dir.write("s.csv", "5,2\n");
        assert!(poll_until(&mut feeds, |f| f.value("S", "A1").as_deref() == Some("5")), "the change was not seen");
        // Replaced, as editors save.
        dir.write("s.tmp", "6,2\n");
        std::fs::rename(dir.0.join("s.tmp"), dir.0.join("s.csv")).unwrap();
        assert!(poll_until(&mut feeds, |f| f.value("S", "A1").as_deref() == Some("6")), "the replacement was not seen");
    }

    #[test]
    fn the_contents_know_the_project_folder_with_feeds_or_without() {
        let dir = TempDir::new("folder");
        dir.write("s.csv", "1,2\n");
        assert_eq!(Live::new(&[], Some(&dir.0)).folder().as_deref(), Some(dir.0.as_path()));
        assert_eq!(Live::new(&[feed("S", "s.csv", "")], Some(&dir.0)).folder().as_deref(), Some(dir.0.as_path()));
        assert_eq!(Live::new(&[], None).folder(), None);
    }

    #[test]
    fn live_feeds_are_read_again_with_nobody_polling() {
        let dir = TempDir::new("live");
        dir.write("s.csv", "1,2\n");
        let live = Live::new(&[feed("S", "s.csv", ""), feed("Gone", "gone.json", "")], Some(&dir.0));
        // Read once before it is handed back.
        let reader = live.reader();
        let (first, version) = (reader.contents(), reader.version());
        assert_eq!(first.value("S", "A1").as_deref(), Some("1"));
        assert!(first.problems()["Gone"].contains("can't be found"));
        dir.write("s.csv", "5,2\n");
        let deadline = Instant::now() + Duration::from_secs(3);
        while reader.version() == version {
            assert!(Instant::now() < deadline, "the change was not seen");
            std::thread::sleep(Duration::from_millis(5));
        }
        assert_eq!(live.value("S", "A1").as_deref(), Some("5"));
        assert_eq!(first.value("S", "A1").as_deref(), Some("1"), "contents handed out do not change under their reader");
        assert_eq!(Live::new(&[], None).contents().problems(), BTreeMap::new());
    }

    #[test]
    fn read_again_does_not_wait_keeps_what_was_read_until_then_and_hears_only_the_latest() {
        let dir = TempDir::new("again");
        dir.write("a.csv", "A\n1\n");
        dir.write("b.csv", "B\n2\n");
        let mut live = Live::new(&[feed("S", "a.csv", "")], Some(&dir.0));
        let reader = live.reader();
        assert!(reader.current() && reader.value("S", "A2").as_deref() == Some("1"));
        // Asked twice at once: the first is stopped, and only the second's
        // contents are heard, in the reader the stage already has.
        live.read_again(&[feed("S", "missing.csv", "")], Some(&dir.0));
        live.read_again(&[feed("S", "b.csv", "")], Some(&dir.0));
        let deadline = Instant::now() + Duration::from_secs(5);
        while !reader.current() {
            assert_eq!(reader.value("S", "A2").as_deref(), Some("1"), "the earlier contents stand meanwhile");
            assert!(Instant::now() < deadline, "never read again");
            std::thread::sleep(Duration::from_millis(2));
        }
        assert_eq!(reader.value("S", "A2").as_deref(), Some("2"));
        assert!(reader.contents().problems().is_empty(), "the stopped reading was not heard");
        // No feeds: read at once.
        live.read_again(&[], Some(&dir.0));
        assert!(reader.current() && reader.value("S", "A2").is_none());
    }

    #[test]
    fn without_a_watcher_modified_times_are_compared() {
        let dir = TempDir::new("stamps");
        dir.write("s.csv", "1\n");
        let mut feeds = Feeds::new(&[feed("S", "s.csv", "")], Some(&dir.0));
        feeds.watcher = None;
        feeds.sources[0].watched = false;
        while feeds.events.try_recv().is_ok() {}
        dir.write("s.csv", "22\n");
        assert!(poll_until(&mut feeds, |f| f.value("S", "A1").as_deref() == Some("22")));
    }

    #[test]
    fn a_missing_file_is_read_when_it_appears() {
        let dir = TempDir::new("appear");
        let mut feeds = Feeds::new(&[feed("S", "s.json", "")], Some(&dir.0));
        assert!(feeds.problems()["S"].contains("can't be found"));
        assert_eq!(feeds.value("S", "/a"), None);
        dir.write("s.json", r#"{"a":1}"#);
        assert!(poll_until(&mut feeds, |f| f.value("S", "/a").as_deref() == Some("1")));
        assert!(feeds.problems().is_empty());
    }

    #[test]
    fn a_broken_rewrite_keeps_the_last_good_data() {
        let dir = TempDir::new("broken");
        dir.write("m.json", r#"{"score":1}"#);
        let mut feeds = Feeds::new(&[feed("M", "m.json", "")], Some(&dir.0));
        dir.write("m.json", r#"{"score":"#);
        assert!(poll_until(&mut feeds, |f| f.problems().contains_key("M")), "the problem was not reported");
        assert_eq!(feeds.value("M", "/score").as_deref(), Some("1"));
        dir.write("m.json", "");
        assert!(poll_until(&mut feeds, |f| f.problems().get("M").is_some_and(|p| p.contains("empty"))));
        assert_eq!(feeds.value("M", "/score").as_deref(), Some("1"), "an empty file is half written");
        dir.write("m.json", r#"{"score":2}"#);
        assert!(poll_until(&mut feeds, |f| f.value("M", "/score").as_deref() == Some("2") && f.problems().is_empty()));
    }

    #[test]
    fn bad_feeds_are_reported_without_panicking() {
        let dir = TempDir::new("bad");
        dir.write("notes.txt", "x");
        dir.write("bad.xlsx", "not a zip");
        dir.write("bad.ods", zip(&[("mimetype", "application/vnd.oasis.opendocument.spreadsheet")]));
        dir.write("bad.csv", [0xff, 0xfe, b',', b'\n']);
        let feeds = Feeds::new(
            &[
                feed("Txt", "notes.txt", ""),
                feed("X", "bad.xlsx", ""),
                feed("O", "bad.ods", ""),
                feed("C", "bad.csv", ""),
                feed("C", "other.csv", ""),
                feed("  ", "x.csv", ""),
            ],
            Some(&dir.0),
        );
        let problems = feeds.problems();
        assert_eq!(problems.keys().collect::<Vec<_>>(), ["", "C", "O", "Txt", "X"], "{problems:?}");
        assert!(problems["C"].contains("More than one feed"), "{}", problems["C"]);
        assert_eq!(feeds.value("X", "A1"), None);
        assert!(feeds.values("Nope", "A").is_empty());
    }

    #[test]
    fn fill_reads_feeds() {
        let dir = TempDir::new("fill");
        dir.write("scores.csv", "Team,Score\nHome,3\nAway,1\n");
        dir.write("match.json", r#"{"clock":"45:00"}"#);
        let feeds = Feeds::new(&[feed("Scores", "scores.csv", ""), feed("Match", "match.json", "")], Some(&dir.0));
        let fields: BTreeMap<String, String> = [("Home".to_string(), "{Scores:Team:2}".to_string())].into();
        assert_eq!(
            fill("{Home} {Scores:B2}-{Scores:Score:3} ({ Match : /clock }) {Scores:Nope:2}", &fields, &feeds),
            "Home 3-1 (45:00) {Scores:Nope:2}"
        );
    }
}
