//! Projects in `.airsplice` files, the YAML documents Airsplice tools
//! share: the project is the `graphics` section, with its own version, and
//! a file can hold airsplice-player's playlist and airsplice-lighting's
//! show too. Keys this version does not know are kept when the file is
//! written back.

use std::path::Path;
use std::time::Duration;

use anyhow::{Context as _, Result, bail};
use serde_norway::{Mapping, Value};

use crate::graphic::Project;

pub const EXTENSION: &str = airsplice_file::EXTENSION;
/// The project's section.
pub const SECTION: &str = "graphics";
/// The newest version of the section this reads, and the one it writes.
/// It changes only when an existing key changes meaning or shape.
pub const SECTION_VERSION: u64 = 1;

/// The project in the `.airsplice` file at `path`.
pub fn load(path: &Path) -> Result<Project> {
    let name = file_name(path);
    // Only this section is read: see `airsplice_file::read_section`.
    let mut section = match airsplice_file::read_section(path, SECTION).with_context(|| name.clone())? {
        Some(Value::Mapping(map)) => map,
        Some(Value::Null) => Mapping::new(),
        Some(_) => bail!("{name}: {SECTION}: expected a mapping"),
        None => bail!("{name} has no graphics in it"),
    };
    // The version first: a newer project is reported as newer, not as
    // whatever its new shape fails on.
    airsplice_file::take_section_version(SECTION, &mut section, SECTION_VERSION).with_context(|| name.clone())?;
    let json = serde_json::to_value(Value::Mapping(section))?;
    serde_json::from_value(json).with_context(|| format!("{name}: {SECTION}"))
}

/// How long a save waits for another tool that is saving the same file.
pub const LOCK_WAIT: Duration = Duration::from_secs(5);

/// Write `project` into the `.airsplice` file at `path`, atomically. Over
/// an existing file, every other section stays as it was; a file that
/// cannot be read is left alone rather than lose what is in it. Waits up
/// to `wait` for another tool saving the file, so call it off the window's
/// thread; [`save_within`] is the same for a background task.
pub fn save(project: &Project, path: &Path, wait: Duration) -> Result<()> {
    let name = file_name(path);
    make_folder(path)?;
    // Held from the read to the write: another tool saving at the same
    // moment waits, and then reads what this one wrote.
    let lock = airsplice_file::Lock::take_within(path, wait).with_context(|| name.clone())?;
    write_locked(project, path, &name, lock)
}

/// [`save`], waiting for the lock by `sleep` (an executor's timer) instead
/// of sleeping the thread.
pub async fn save_within<S, F>(project: &Project, path: &Path, wait: Duration, sleep: S) -> Result<()>
where
    S: FnMut(Duration) -> F,
    F: std::future::Future<Output = ()>,
{
    let name = file_name(path);
    make_folder(path)?;
    let lock = airsplice_file::Lock::take_within_async(path, wait, sleep).await.with_context(|| name.clone())?;
    write_locked(project, path, &name, lock)
}

fn make_folder(path: &Path) -> Result<()> {
    if let Some(dir) = path.parent().filter(|d| !d.as_os_str().is_empty()) {
        std::fs::create_dir_all(dir).with_context(|| format!("creating {}", dir.display()))?;
    }
    Ok(())
}

fn write_locked(project: &Project, path: &Path, name: &str, _lock: airsplice_file::Lock) -> Result<()> {
    // Pictures in the file's folder or under it are written relative to it,
    // so the folder can be moved or copied to another computer.
    let project = match path.parent().filter(|f| !f.as_os_str().is_empty()) {
        Some(folder) => project.with_stored_paths(folder),
        None => std::borrow::Cow::Borrowed(project),
    };
    let Value::Mapping(section) = to_plain(&*project)? else { bail!("{name}: the project is not a mapping") };
    // The other sections are carried over as the text they are, unread:
    // a lighting show beside this project can be very large.
    let section = airsplice_file::with_section_version(SECTION_VERSION, section);
    airsplice_file::write_section(path, SECTION, &section).map_err(|e| match e {
        airsplice_file::Error::Io(_) | airsplice_file::Error::Busy => anyhow::Error::new(e).context(name.to_string()),
        e => anyhow::anyhow!("{name} is not readable as an airsplice file ({e}), so it was left alone"),
})
}

/// `path` with the extension, when it has none.
pub fn with_extension(path: &Path) -> std::path::PathBuf {
    if airsplice_file::is_airsplice_file(path) {
        return path.to_path_buf();
    }
    let mut named = path.as_os_str().to_owned();
    named.push(".");
    named.push(EXTENSION);
    named.into()
}

fn file_name(path: &Path) -> String {
    path.file_name().map_or_else(|| path.display().to_string(), |n| n.to_string_lossy().into_owned())
}

/// By way of JSON text: YAML's own data model would write layer kinds and
/// paints as tags (`!text`), where plain mappings are what people write;
/// JSON text keeps fields in their declared order. Keys of digits become
/// numbers again, so they are written without quotes.
fn to_plain<T: serde::Serialize>(t: &T) -> Result<Value> {
    fn numbered(v: Value) -> Value {
        match v {
            Value::Mapping(m) => Value::Mapping(
                m.into_iter()
                    .map(|(k, v)| {
                        let k = match k.as_str().and_then(|s| s.parse::<u64>().ok().filter(|n| n.to_string() == s)) {
                            Some(n) => Value::from(n),
                            None => k,
                        };
                        (k, numbered(v))
                    })
                    .collect(),
            ),
            Value::Sequence(s) => Value::Sequence(s.into_iter().map(numbered).collect()),
            v => v,
        }
    }
    let text = serde_json::to_string(t)?;
    Ok(numbered(serde_norway::from_str(&text)?))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::graphic::*;

    #[test]
    fn a_project_saves_and_loads_beside_other_tools_sections() {
        let dir = std::env::temp_dir().join(format!("airsplice-graphics-project-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("show.airsplice");
        // Another tool's section, kept.
        std::fs::write(&path, "version: 1\nlighting:\n  version: 1\n  cues: []\n").unwrap();
        let mut p = Project::default();
        p.templates.push(Template {
            id: "t1".into(),
            name: "Title".into(),
            layers: vec![Layer {
                name: "Text".into(),
                kind: LayerKind::Text { text: "{Title}".into(), style: TextStyle::default() },
                frame: Frame { x: 0.0, y: 0.0, w: 1920.0, h: 200.0 },
                opacity: 1.0,
                animate_in: Animation { kind: Motion::Fade, duration: 0.5, delay: 0.0, easing: Easing::EaseOut },
                animate_out: Animation::default(),
                animate_on: Default::default(),
                hidden: false,
                locked: false,
                other: Default::default(),
            }],
            fields: vec![FieldDef { name: "Title".into(), default: String::new(), other: Default::default() }],
            other: Default::default(),
        });
        let item = p.item_for(&p.templates[0]);
        p.rundown.push(item);
        save(&p, &path, Duration::from_secs(5)).unwrap();
        let text = std::fs::read_to_string(&path).unwrap();
        assert!(text.contains("lighting:\n  version: 1\n"), "the console's show stays:\n{text}");
        assert!(text.contains("graphics:\n  version: 1\n"), "{text}");
        assert!(text.contains("    text: '{Title}'\n") || text.contains("    text: \"{Title}\"\n"), "a layer's kind as a plain mapping:\n{text}");
        assert!(!text.contains('!'), "no YAML tags:\n{text}");
        assert_eq!(load(&path).unwrap(), p);
        std::fs::write(&path, "version: 1\ngraphics:\n  version: 2\n").unwrap();
        assert!(format!("{:#}", load(&path).unwrap_err()).contains("written for version 2"));
        assert_eq!(with_extension(Path::new("/a/b")), Path::new("/a/b.airsplice"));
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn keys_this_version_does_not_know_survive_a_load_and_save_at_every_level() {
        let dir = std::env::temp_dir().join(format!("airsplice-graphics-unknown-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("show.airsplice");
        let yaml = "version: 1
graphics:
  version: 1
  width: 1280
  height: 720
  grid: {size: 8, snap: true}
  templates:
  - id: t1
    name: Strap
    category: [news, sport]
    layers:
    - name: Name
      text:
        text: '{Name}'
        style: {size: 54, weight: 700, color: '#FFFFFFFF', align: left, valign: middle}
      frame: {x: 0, y: 0, w: 100, h: 50}
      blend: multiply
    fields:
    - name: Name
      default: Name
      max_length: 20
  rundown:
  - id: 1
    name: Ada
    template: t1
    fields: {Name: Ada}
    layer: 1
    colour_tag: 3
  feeds:
  - name: Scores
    path: scores.csv
    refresh: 5
";
        std::fs::write(&path, yaml).unwrap();
        let p = load(&path).unwrap();
        assert_eq!(p.other["grid"], serde_json::json!({"size": 8, "snap": true}));
        assert_eq!(p.templates[0].other["category"], serde_json::json!(["news", "sport"]));
        assert_eq!(p.templates[0].layers[0].other["blend"], "multiply");
        assert_eq!(p.templates[0].fields[0].other["max_length"], 20);
        assert_eq!(p.rundown[0].other["colour_tag"], 3);
        assert_eq!(p.feeds[0].other["refresh"], 5);
        save(&p, &path, Duration::from_secs(5)).unwrap();
        let text = std::fs::read_to_string(&path).unwrap();
        for key in ["grid:", "category:", "blend: multiply", "max_length: 20", "colour_tag: 3", "refresh: 5"] {
            assert!(text.contains(key), "{key} was dropped:\n{text}");
        }
        assert_eq!(load(&path).unwrap(), p);
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn keys_this_version_does_not_know_inside_a_layer_survive_a_load_an_edit_and_a_save() {
        let dir = std::env::temp_dir().join(format!("airsplice-graphics-unknown-inner-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("show.airsplice");
        let yaml = "version: 1
graphics:
  version: 1
  templates:
  - id: t1
    name: Strap
    layers:
    - name: Name
      text:
        text: '{Name}'
        style: {size: 54, color: {gradient: {from: '#FF0000FF', to: '#0000FFFF', angle: 90, stops: 3}}, tracking: 2}
      frame: {x: 0, y: 0, w: 100, h: 50, rotation: 15}
      in: {kind: fade, duration: 0.5, easing: linear, overshoot: 1.2}
      out: {kind: cut, sound: whoosh}
      on: {kind: sway, amount: 24, period: 3, delay: 0.5, repeat: once, wobble: 0.2}
    - name: Bar
      shape: {fill: {gradient: {from: '#000000FF', to: '#FFFFFFFF', angle: 0, midpoint: 0.3}}, corners: [1, 2]}
      frame: {x: 0, y: 0, w: 10, h: 10}
      on: {kind: none, tempo: 96}
";
        std::fs::write(&path, yaml).unwrap();
        let mut p = load(&path).unwrap();
        use crate::graphic::{Cycle, Repeat, Rhythm};
        assert_eq!(p.templates[0].layers[0].animate_on, Cycle { kind: Rhythm::Sway, amount: 24.0, period: 3.0, delay: 0.5, easing: Easing::EaseInOut, repeat: Repeat::Once });
        assert!(p.templates[0].layers[1].animate_on.is_none());
        // An edit to what holds them keeps them.
        p.templates[0].layers[0].frame.x = 40.0;
        p.templates[0].layers[0].animate_in.duration = 1.0;
        p.templates[0].layers[0].animate_on.period = 4.0;
        save(&p, &path, Duration::from_secs(5)).unwrap();
        let text = std::fs::read_to_string(&path).unwrap();
        assert!(text.contains("kind: sway") && text.contains("period: 4") && text.contains("repeat: once"), "{text}");
        for key in ["stops: 3", "tracking: 2", "rotation: 15", "overshoot: 1.2", "sound: whoosh", "midpoint: 0.3", "corners:", "wobble: 0.2", "tempo: 96"] {
            assert!(text.contains(key), "{key} was dropped:\n{text}");
        }
        let again = load(&path).unwrap();
        assert_eq!(again, p);
        assert_eq!(again.templates[0].layers[0].frame.x, 40.0, "the edit is what is written");
        assert_eq!(again.templates[0].layers[0].animate_in.duration, 1.0);
        assert_eq!(again.templates[0].layers[0].animate_on.period, 4.0);
        // An out that stops being a cut keeps its key in the object it is
        // written as now.
        let mut p = again;
        p.templates[0].layers[0].animate_out = crate::graphic::Animation { kind: crate::graphic::Motion::Fade, duration: 0.25, ..Default::default() };
        save(&p, &path, Duration::from_secs(5)).unwrap();
        let back = load(&path).unwrap();
        assert_eq!(back.templates[0].layers[0].animate_out.duration, 0.25);
        assert!(std::fs::read_to_string(&path).unwrap().contains("sound: whoosh"));
        // And so does an on-air animation that stops being none.
        p.templates[0].layers[1].animate_on = Cycle { kind: Rhythm::Pulse, amount: 0.1, period: 2.0, ..Cycle::default() };
        save(&p, &path, Duration::from_secs(5)).unwrap();
        let text = std::fs::read_to_string(&path).unwrap();
        assert!(text.contains("kind: pulse") && text.contains("tempo: 96"), "{text}");
        assert_eq!(load(&path).unwrap().templates[0].layers[1].animate_on, p.templates[0].layers[1].animate_on);
        // A project written by this version has nothing added.
        let plain = crate::graphic::samples::streamer(1920, 1080);
        let json = serde_json::to_value(&plain).unwrap();
        assert_eq!(serde_json::from_value::<crate::graphic::Project>(json.clone()).unwrap(), plain);
        assert_eq!(serde_json::to_value(serde_json::from_value::<crate::graphic::Project>(json.clone()).unwrap()).unwrap(), json);
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn pictures_in_the_files_folder_are_saved_relative_and_others_as_they_were() {
        let dir = std::env::temp_dir().join(format!("airsplice-graphics-pictures-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("show.airsplice");
        let image = |p: std::path::PathBuf| Layer {
            name: "Logo".into(),
            kind: LayerKind::Image { path: p, fit: Fit::Contain },
            frame: Frame { x: 0.0, y: 0.0, w: 10.0, h: 10.0 },
            opacity: 1.0,
            animate_in: Animation::default(),
            animate_out: Animation::default(),
            animate_on: Default::default(),
            hidden: false,
            locked: false,
            other: Default::default(),
        };
        let mut p = Project::default();
        p.templates.push(Template { id: "t1".into(), name: "T".into(), layers: vec![image(dir.join("art/logo.png")), image("/elsewhere/b.png".into()), image("old/relative.png".into())], fields: Vec::new(), other: Default::default() });
        save(&p, &path, Duration::from_secs(5)).unwrap();
        let paths: Vec<_> = load(&path).unwrap().templates[0].layers.iter().map(|l| if let LayerKind::Image { path, .. } = &l.kind { path.clone() } else { unreachable!() }).collect();
        assert_eq!(paths, [std::path::PathBuf::from("art/logo.png"), "/elsewhere/b.png".into(), "old/relative.png".into()]);
        // The project in the window is as it was.
        assert!(matches!(&p.templates[0].layers[0].kind, LayerKind::Image { path, .. } if path.is_absolute()));
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn the_documented_example_is_a_project() {
        let doc = include_str!("../docs/file-format.md");
        let start = doc.find("```yaml\n").unwrap() + 8;
        let end = start + doc[start..].find("```").unwrap();
        let dir = std::env::temp_dir().join(format!("airsplice-graphics-doc-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("example.airsplice");
        std::fs::write(&path, &doc[start..end]).unwrap();
        let p = load(&path).unwrap();
        assert_eq!((p.templates[0].layers.len(), p.rundown[0].hold, p.feeds[0].name.as_str()), (2, Some(8.0), "Scores"));
        assert_eq!(p.templates[0].layers[0].animate_in.kind, Motion::WipeRight);
        assert_eq!((p.templates[0].layers[0].animate_on.kind, p.templates[0].layers[0].animate_on.period), (crate::graphic::Rhythm::Breathe, 3.0));
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn opens_its_part_of_the_whole_show_and_keeps_the_rest() {
        // The whole show in airsplice-file's README, as every tool reads it.
        let readme = airsplice_file::README;
        let start = readme.find("```yaml\n").unwrap() + 8;
        let text = &readme[start..start + readme[start..].find("```").unwrap()];
        let dir = std::env::temp_dir().join(format!("airsplice-graphics-whole-show-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("show.airsplice");
        std::fs::write(&path, text).unwrap();
        let project = load(&path).unwrap();
        assert_eq!((project.width, project.height), (1920, 1080));
        save(&project, &path, Duration::from_secs(5)).unwrap();
        let before = airsplice_file::Document::from_yaml(text).unwrap();
        let after = airsplice_file::Document::read(&path).unwrap();
        assert_eq!(after.player, before.player, "the player's playlist stays");
        for (k, v) in &before.other {
            if k.as_str() != Some(SECTION) {
                assert_eq!(after.other.get(k), Some(v), "{k:?} stays");
            }
        }
        let order: Vec<_> = after.other.keys().filter_map(|k| k.as_str()).collect();
        assert_eq!(order, ["graphics", "lighting", "display"], "in their places");
        let _ = std::fs::remove_dir_all(dir);
    }
}
