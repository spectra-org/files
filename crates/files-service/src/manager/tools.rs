//! The header's toolbar commands of their own (156): a terminal in this
//! folder. ("Move to…" is `drop.rs`, the Places popup `mounts`, the
//! settings page the service's `settings`.)

use super::Manager;
use crate::open::Spawn;

impl Manager {
    /// `terminal`: `[files] terminal` running the login shell here (the
    /// shell as its command, so `kitty -e` and `xdg-terminal-exec` both work).
    pub(super) fn terminal(&mut self, sid: &str) {
        let Some(cwd) = self.tab(sid).map(|t| t.cwd.clone()) else {
            return;
        };
        if super::is_virtual(&cwd) {
            self.notice(sid, "warn", "Not a folder here: open one first");
            return;
        }
        if self.cfg.terminal.is_empty() {
            self.notice(sid, "warn", "No terminal set ([files] terminal)");
            return;
        }
        let shell = self.login_shell.clone();
        let mut argv = self.cfg.terminal.clone();
        argv.push(shell);
        self.out.spawns.push(Spawn {
            argv,
            cwd,
            env: Vec::new(),
        });
    }
}
