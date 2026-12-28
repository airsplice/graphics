//! Remote control, as a model: the OSC and MIDI listeners the settings ask
//! for, started, changed and stopped off the window's thread, and what the
//! status bar says of them. Commands do not come through here: listeners
//! hand them to the stage themselves.

use std::collections::BTreeSet;

use gpui::{Context, Task};

use crate::remote::{Config, Events, Remote, Source};

#[derive(Default)]
pub struct Remotes {
    /// The listeners running, and what they were started for.
    running: Option<(Config, Remote)>,
    /// What was asked for last, and the change to it under way.
    wanted: Option<Config>,
    job: Option<Task<()>>,
    /// The sources heard from lately, for the status bar.
    receiving: BTreeSet<String>,
}

impl Remotes {
    /// Listen as `config` says, handing what is heard to `events`. The old
    /// listeners are stopped and the new ones started on the background
    /// executor (stopping waits for them to let go of their ports), one
    /// change after another in the order made. `events` is made only when
    /// the listeners change.
    pub fn apply(&mut self, config: Config, events: impl FnOnce() -> Events, cx: &mut Context<Self>) {
        if self.wanted.as_ref() == Some(&config) {
            return;
        }
        self.wanted = Some(config.clone());
        let events = events();
        let before = self.job.take();
        let executor = cx.background_executor().clone();
        self.job = Some(cx.spawn(async move |this, cx| {
            if let Some(before) = before {
                before.await;
            }
            let Ok(old) = this.update(cx, |this, cx| {
                this.receiving.clear();
                cx.notify();
                this.running.take()
            }) else {
                return;
            };
            let started = executor
                .spawn(async move {
                    // The old listeners let go of their ports before new ones open.
                    if let Some((_, old)) = old {
                        old.stop();
                    }
                    (config != Config::default()).then(|| (config.clone(), Remote::start(&config, events)))
                })
                .await;
            let _ = this.update(cx, |this, cx| {
                this.running = started;
                cx.notify();
            });
        }));
    }

    /// What the listeners are running for, once started.
    pub fn running(&self) -> Option<&Config> {
        self.running.as_ref().map(|(c, _)| c)
    }

    /// A source has started or stopped being heard from.
    pub fn receiving(&mut self, source: Source, on: bool, cx: &mut Context<Self>) {
        let changed = if on { self.receiving.insert(format!("{source:?}")) } else { self.receiving.remove(&format!("{source:?}")) };
        if changed {
            cx.notify();
        }
    }

    /// What the status bar says of remote control: listening, receiving,
    /// or why a listener could not start.
    pub fn status(&self) -> Option<String> {
        let (config, remote) = self.running.as_ref()?;
        if let Some((_, problem)) = remote.problems().first() {
            return Some(problem.clone());
        }
        let mut parts = Vec::new();
        if let Some(port) = config.osc {
            let at = config.osc_address.map_or(port.to_string(), |a| std::net::SocketAddr::new(a, port).to_string());
            parts.push(if self.receiving.contains("Osc") { format!("OSC {at}, receiving") } else { format!("OSC {at}") });
        }
        if config.midi {
            parts.push(if self.receiving.contains("Midi") || self.receiving.contains("Msc") { "MIDI, receiving".to_string() } else { "MIDI".to_string() });
        }
        Some(parts.join(", "))
    }
}

#[cfg(test)]
mod tests {
    use gpui::AppContext as _;

    use super::*;

    fn osc(port: u16) -> Config {
        Config { osc: Some(port), ..Default::default() }
    }

    #[gpui::test]
    fn listeners_change_in_order_off_the_window_with_no_window(cx: &mut gpui::TestAppContext) {
        let remotes = cx.new(|_| Remotes::default());
        let (tx, _rx) = async_channel::unbounded();
        let events = || Events::from(tx.clone());
        // Port 0: any free one. Three changes at once end as the last asked.
        remotes.update(cx, |r, cx| {
            r.apply(osc(0), events, cx);
            r.apply(Config::default(), events, cx);
            r.apply(Config { osc_address: Some(std::net::Ipv4Addr::LOCALHOST.into()), ..osc(0) }, events, cx);
        });
        assert!(remotes.read_with(cx, |r, _| r.running().is_none()), "nothing started on the caller's thread");
        cx.run_until_parked();
        assert_eq!(remotes.read_with(cx, |r, _| r.running().and_then(|c| c.osc_address)), Some(std::net::Ipv4Addr::LOCALHOST.into()));
        assert_eq!(remotes.read_with(cx, |r, _| r.status()), Some("OSC 127.0.0.1:0".to_string()));
        remotes.update(cx, |r, cx| r.receiving(Source::Osc, true, cx));
        assert_eq!(remotes.read_with(cx, |r, _| r.status()), Some("OSC 127.0.0.1:0, receiving".to_string()));
        // Asked again for what is running: nothing restarts.
        remotes.update(cx, |r, cx| r.apply(Config { osc_address: Some(std::net::Ipv4Addr::LOCALHOST.into()), ..osc(0) }, || unreachable!("not restarted"), cx));
        remotes.update(cx, |r, cx| r.apply(Config::default(), events, cx));
        cx.run_until_parked();
        assert!(remotes.read_with(cx, |r, _| r.running().is_none() && r.status().is_none()));
    }
}
