//! A mount's questions: a password (with Nautilus' remember choices for a
//! server, none for a LUKS disk), a user name, a question with choices (a
//! new host key: yazi's confirm).

use spectra_files_core::model::Ask;

use super::{Keep, Op, OpKind, REMEMBER, REMEMBER_DEFAULT, Remember};
use crate::manager::{Manager, Then};
use crate::places::{MountCmd, PasswordAsk, Reply, Secret};

impl Manager {
    /// A mount asks a password: the window's input, with Nautilus' remember
    /// choices when the password could be kept (a server, not a LUKS disk).
    pub fn ask_password(&mut self, op: u64, a: PasswordAsk) {
        let Some(o) = self.ops.get(&op).cloned() else {
            self.out.mounts.push(MountCmd::Reply {
                op,
                reply: Reply::Abort,
            });
            return;
        };
        // Files keeps a server's password itself (memory or the kit's
        // keyring), so it offers to whether or not GVfs could.
        let keep = self.op_key(op).is_some();
        if a.need_user && !a.anonymous {
            let id = self.ask_id();
            let user = a.user.clone();
            let title = format!("User for {}:", o.name);
            self.ask(&o.sid, id, Then::AuthUser { op, ask: a, keep }, |id| {
                let n = user.chars().count();
                Ask::input(id, &title, user, n, "top", false)
            });
            self.ask_ops.insert(op, id);
            return;
        }
        self.ask_secret(op, &o, a, keep);
    }

    pub(crate) fn ask_secret(&mut self, op: u64, o: &Op, a: PasswordAsk, keep: bool) {
        let id = self.ask_id();
        let title = match &o.kind {
            OpKind::Mount(_) => format!("Unlock {}", o.name),
            _ if a.sudo => format!("sudo password of {}", a.user),
            _ if !a.user.is_empty() => format!("Password for {}@{}", a.user, o.name),
            _ => format!("Password for {}", o.name),
        };
        let body = a
            .message
            .lines()
            .map(str::trim)
            .filter(|l| !l.is_empty())
            .collect::<Vec<_>>()
            .join(" ");
        let body = match &o.kind {
            OpKind::Mount(_) => "The passphrase goes to udisks once and is never kept.".into(),
            _ if a.sudo && body.is_empty() => format!("To open {} as root (sudo).", o.name),
            _ => body,
        };
        let sudo = a.sudo;
        self.ask(&o.sid, id, Then::Password { op, ask: a, keep }, |id| {
            let mut x = Ask::input(id, &title, String::new(), 0, "top", false);
            if let Ask::Input {
                body: b,
                secret,
                choices,
                choice,
                ..
            } = &mut x
            {
                *b = body;
                *secret = true;
                if keep {
                    *choices = REMEMBER.iter().map(|s| s.to_string()).collect();
                    // sudo's password is forgotten unless you say otherwise.
                    *choice = if sudo { 0 } else { REMEMBER_DEFAULT };
                }
            }
            x
        });
        self.ask_ops.insert(op, id);
    }

    /// The password was typed: to GVfs now, kept by the service once the
    /// mount worked (`Remember`).
    pub(crate) fn password_given(
        &mut self,
        op: u64,
        a: &PasswordAsk,
        keep: bool,
        value: &str,
        choice: Option<usize>,
    ) {
        let password = Secret(value.to_string());
        let reply = Reply::Password {
            user: a.need_user.then(|| a.user.clone()),
            domain: a.need_domain.then(|| a.domain.clone()),
            password: password.clone(),
            anonymous: false,
        };
        self.out.mounts.push(MountCmd::Reply { op, reply });
        let k = if !keep {
            Keep::Never
        } else {
            match choice.unwrap_or(REMEMBER_DEFAULT) {
                0 => Keep::Never,
                2 => Keep::Forever,
                _ => Keep::Session,
            }
        };
        if let (Keep::Session | Keep::Forever, Some(key)) = (k, self.op_key(op)) {
            self.out.remember.push(Remember {
                op,
                key,
                keep: k,
                user: a.user.clone(),
                domain: a.domain.clone(),
                password,
            });
        }
    }

    /// A question (a new host key): yazi's confirm for two choices (y the
    /// first, n the last), else a pick.
    pub fn ask_question(&mut self, op: u64, message: &str, choices: Vec<String>) {
        let Some(o) = self.ops.get(&op).cloned() else {
            self.out.mounts.push(MountCmd::Reply {
                op,
                reply: Reply::Abort,
            });
            return;
        };
        let mut lines = wrap(message, 72);
        let title = if lines.is_empty() {
            o.name.clone()
        } else {
            lines.remove(0)
        };
        let id = self.ask_id();
        let n = choices.len();
        if n == 2 {
            let body = format!("y: {} · n: {}", choices[0], choices[1]);
            self.ask(&o.sid, id, Then::Question { op, n }, |id| Ask::Confirm {
                id,
                title,
                body,
                lines,
                danger: false,
                icon: "key".into(),
                accept: choices[0].clone(),
                cancel: choices[1].clone(),
            });
        } else {
            self.ask(&o.sid, id, Then::Question { op, n }, |id| Ask::Pick {
                id,
                title,
                options: choices,
                icon: String::new(),
            });
        }
        self.ask_ops.insert(op, id);
    }
}

/// A message in lines of at most `w` characters (words kept whole).
pub fn wrap(text: &str, w: usize) -> Vec<String> {
    let mut out = Vec::new();
    for para in text.lines() {
        let mut cur = String::new();
        for word in para.split_whitespace() {
            if !cur.is_empty() && cur.chars().count() + 1 + word.chars().count() > w {
                out.push(std::mem::take(&mut cur));
            }
            if !cur.is_empty() {
                cur.push(' ');
            }
            cur.push_str(word);
        }
        if !cur.is_empty() {
            out.push(cur);
        }
    }
    out
}
