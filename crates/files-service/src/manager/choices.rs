//! A pick's extra options (the portal's `choices`: "Open read-only", an
//! encoding): `pick_choice <id>` moves one on (a checkbox flips),
//! `pick_choice <id> <value>` sets it, `pick_choice` alone lists them
//! (yazi's pick layer; Enter moves the one under the cursor on and lists
//! them again). Their values go back with the pick.

use spectra_files_core::model::Ask;

use super::cmd::Cmd;
use super::{Manager, Then};

impl Manager {
    pub(super) fn pick_choice(&mut self, sid: &str, c: &Cmd) {
        let Some(s) = self.sessions.get_mut(sid) else {
            return;
        };
        if s.choices.is_empty() {
            self.notice(sid, "warn", "This app has no options");
            return;
        }
        let Some(id) = c.arg(0) else {
            self.ask_choices(sid);
            return;
        };
        let Some(ch) = s.choices.iter_mut().find(|x| x.id == id) else {
            return;
        };
        let value = match c.arg(1) {
            Some(v) if ch.checkbox() && matches!(v, "true" | "false") => v.to_string(),
            Some(v) if ch.options.iter().any(|(o, _)| o == v) => v.to_string(),
            Some(_) => return,
            None => ch.next(),
        };
        ch.value = value;
    }

    fn ask_choices(&mut self, sid: &str) {
        let options = self.sessions[sid]
            .choices
            .iter()
            .map(|c| format!("{}: {}", c.label, c.shown()))
            .collect();
        let id = self.ask_id();
        self.ask(sid, id, Then::Choice, |id| Ask::Pick {
            id,
            title: "Options:".into(),
            options,
            icon: String::new(),
        });
    }

    /// The options list's answer: that one moves on, the list again.
    pub(super) fn choice_picked(&mut self, sid: &str, value: &str) {
        let Some(i) = value.parse::<usize>().ok() else {
            return;
        };
        let Some(id) = self
            .sessions
            .get(sid)
            .and_then(|s| s.choices.get(i))
            .map(|c| c.id.clone())
        else {
            return;
        };
        self.pick_choice(sid, &super::cmd::parse(&format!("pick_choice {id:?}")));
        self.ask_choices(sid);
    }
}
