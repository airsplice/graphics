//! airsplice-graphics: broadcast graphics made from templates and played
//! from a rundown.
//!
//! | Module | Does |
//! |---|---|
//! | `graphic` | the project: templates, layers, animations, the rundown, data feeds |
//! | `render` | drawing a scene off screen, with alpha |
//! | `playout` | what is on air, and the scene it makes at each moment |
//! | `stage` | playout kept in time by the render thread: what the window hands it, what remotes ask of it |
//! | `time` | the one clock everything on air is timed by |
//! | `output` | the render thread, and OMT, Syphon and Spout outputs, fill and key |
//! | `data` | data feeds: CSV, JSON and spreadsheet files, watched |
//! | `project` | projects in `.airsplice` files |
//! | `ui` | the window |
//! | `remote` | remote control: OSC, MIDI and MIDI Show Control |

pub mod data;
pub mod graphic;
pub mod memory;
pub mod output;
pub mod playout;
pub mod project;
pub mod remote;
pub mod render;
pub mod stage;
pub mod time;
pub mod ui;
