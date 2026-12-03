//! yazi's formatting parameters in a shell command (26.9.1's `Splatter`):
//! `%h` the hovered file, `%s` the selected ones (the hovered one when
//! none is), `%sN` the N-th, `%d` / `%dN` their folders, `%y` / `%yN` the
//! yanked ones, `%t…` / `%T…` the same of the next / previous tab, `%%` a
//! `%`; upper case (`%H`, `%S`, …) the URLs, which for local files are the
//! paths again (as yazi's). Anything else after `%` stays as written. Each
//! path is quoted so sh, bash, zsh and fish read it back the same.

use std::path::{Path, PathBuf};

/// What a command may name, taken when it is asked for (yazi's `MgrSnap`).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Snap {
    /// The current tab, from 1.
    pub tab: usize,
    pub tabs: Vec<TabSnap>,
    pub yanked: Vec<PathBuf>,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct TabSnap {
    pub selected: Vec<PathBuf>,
    pub hovered: Option<PathBuf>,
}

impl Snap {
    fn tab(&self, n: usize) -> Option<&TabSnap> {
        n.checked_sub(1).and_then(|i| self.tabs.get(i))
    }

    /// The selection, else the hovered file.
    fn selected(&self, tab: usize, idx: Option<usize>) -> Vec<PathBuf> {
        let all: Vec<PathBuf> = match self.tab(tab) {
            Some(t) if !t.selected.is_empty() => t.selected.clone(),
            Some(t) => t.hovered.clone().into_iter().collect(),
            None => Vec::new(),
        };
        pick(all, idx)
    }
}

fn pick(all: Vec<PathBuf>, idx: Option<usize>) -> Vec<PathBuf> {
    // yazi's `%s0` is all of them, as `%s`.
    match idx {
        Some(i) if i > 0 => all.into_iter().skip(i - 1).take(1).collect(),
        _ => all,
    }
}

/// A word every common shell reads back as `s`: bare when it is only safe
/// characters, else in single quotes with `'` and `\` closed out and
/// escaped (fish reads `\` inside single quotes, sh does not).
pub fn quote(s: &str) -> String {
    let safe = |c: char| c.is_ascii_alphanumeric() || "-_=/,.+".contains(c);
    if !s.is_empty() && s.chars().all(safe) {
        return s.to_string();
    }
    let mut out = String::from("'");
    for c in s.chars() {
        match c {
            '\'' => out.push_str("'\\''"),
            '\\' => out.push_str("'\\\\'"),
            c => out.push(c),
        }
    }
    out.push('\'');
    out
}

fn cue(buf: &mut String, p: &Path) {
    buf.push_str(&quote(&p.to_string_lossy()));
}

fn join(buf: &mut String, paths: &[PathBuf], idx: Option<usize>) {
    for (i, p) in paths.iter().enumerate() {
        if i > 0 {
            buf.push(' ');
        }
        cue(buf, p);
    }
    if paths.is_empty() && idx.is_some() {
        buf.push_str("''");
    }
}

/// The command with its parameters filled in.
pub fn splat(cmd: &str, snap: &Snap) -> String {
    let chars: Vec<char> = cmd.chars().collect();
    let mut buf = String::new();
    let mut i = 0;
    while i < chars.len() {
        if chars[i] == '%' && i + 1 < chars.len() {
            i = visit(&chars, i + 1, snap.tab, snap, &mut buf);
        } else {
            buf.push(chars[i]);
            i += 1;
        }
    }
    buf
}

/// One parameter at `i` (after its `%`); where reading goes on.
fn visit(c: &[char], i: usize, tab: usize, snap: &Snap, buf: &mut String) -> usize {
    let digits = |from: usize| -> (Option<usize>, usize) {
        let mut j = from;
        let mut n: Option<usize> = None;
        while j < c.len()
            && let Some(d) = c[j].to_digit(10)
        {
            n = n
                .unwrap_or(0)
                .checked_mul(10)
                .and_then(|x| x.checked_add(d as usize));
            j += 1;
        }
        (n, j)
    };
    match c[i] {
        's' | 'S' => {
            let (idx, next) = digits(i + 1);
            join(buf, &snap.selected(tab, idx), idx);
            next
        }
        'd' | 'D' => {
            let (idx, next) = digits(i + 1);
            let dirs: Vec<PathBuf> = snap
                .selected(tab, idx)
                .iter()
                .map(|p| p.parent().unwrap_or(Path::new("")).to_path_buf())
                .collect();
            join(buf, &dirs, idx);
            next
        }
        'y' | 'Y' => {
            let (idx, next) = digits(i + 1);
            join(buf, &pick(snap.yanked.clone(), idx), idx);
            next
        }
        'h' | 'H' => {
            let h = snap.tab(tab).and_then(|t| t.hovered.clone());
            cue(buf, &h.unwrap_or_default());
            i + 1
        }
        't' | 'T' if i + 1 < c.len() => {
            let other = if c[i] == 't' {
                tab.saturating_add(1)
            } else {
                tab.saturating_sub(1)
            };
            visit(c, i + 1, other, snap, buf)
        }
        '%' => {
            buf.push('%');
            i + 1
        }
        other => {
            buf.push('%');
            buf.push(other);
            i + 1
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn snap(tab: usize) -> Snap {
        let p = |s: &str| PathBuf::from(s);
        Snap {
            tab,
            tabs: vec![
                TabSnap {
                    selected: vec![p("t1/s1"), p("t1/s2")],
                    hovered: Some(p("hovered")),
                },
                TabSnap {
                    selected: vec![p("t 2/s 1"), p("t 2/s 2")],
                    hovered: Some(p("hover ed")),
                },
            ],
            yanked: vec![p("y1"), p("y 2"), p("y3")],
        }
    }

    /// yazi 26.9.1's own cases (`yazi-fs/src/splatter.rs`).
    #[test]
    fn yazis_cases() {
        let cases = [
            (1, "ls %s", "ls t1/s1 t1/s2"),
            (1, "ls %s1 %s2 %s3", "ls t1/s1 t1/s2 ''"),
            (1, "ls %s %s2 %s", "ls t1/s1 t1/s2 t1/s2 t1/s1 t1/s2"),
            (2, "ls %s", "ls 't 2/s 1' 't 2/s 2'"),
            (2, "ls %s1 %s3 %s2", "ls 't 2/s 1' '' 't 2/s 2'"),
            (3, "ls %s", "ls "),
            (3, "ls %s1 %s %s2", "ls ''  ''"),
            (1, "ls %h", "ls hovered"),
            (2, "ls %h", "ls 'hover ed'"),
            (3, "ls %h", "ls ''"),
            (1, "cd %d", "cd t1 t1"),
            (2, "cd %d", "cd 't 2' 't 2'"),
            (2, "cd %d1 %d3 %d2", "cd 't 2' '' 't 2'"),
            (3, "cd %d %d1", "cd  ''"),
            (1, "cd %y", "cd y1 'y 2' y3"),
            (3, "cd %y", "cd y1 'y 2' y3"),
            (1, "cd %y1 %y3 %y2 %y4", "cd y1 y3 'y 2' ''"),
            (
                1,
                "ls %s %ts %s",
                "ls t1/s1 t1/s2 't 2/s 1' 't 2/s 2' t1/s1 t1/s2",
            ),
            (2, "ls %s1 %ts %s2", "ls 't 2/s 1'  't 2/s 2'"),
            (
                2,
                "ls %s1 %Ts1 %s2 %Ts2",
                "ls 't 2/s 1' t1/s1 't 2/s 2' t1/s2",
            ),
            (1, "ls %s1 %Ts1 %s2 %Ts2", "ls t1/s1 '' t1/s2 ''"),
            (1, "ls %ty", "ls y1 'y 2' y3"),
            (
                1,
                "echo % %% %s2 %%h %d %%%y %%%%ts %%%%%ts1",
                "echo % % t1/s2 %h t1 t1 %y1 'y 2' y3 %%ts %%'t 2/s 1'",
            ),
        ];
        for (tab, cmd, want) in cases {
            assert_eq!(splat(cmd, &snap(tab)), want, "{cmd}");
        }
    }

    #[test]
    fn hovered_stands_in_for_no_selection() {
        let mut s = snap(1);
        s.tabs[0].selected.clear();
        assert_eq!(splat("rm %s; echo %s1", &s), "rm hovered; echo hovered");
    }

    #[test]
    fn quotes_hold_in_every_shell() {
        assert_eq!(quote("a.txt"), "a.txt");
        assert_eq!(quote(""), "''");
        assert_eq!(quote("it's"), "'it'\\''s'");
        assert_eq!(quote("a\\b"), "'a'\\\\'b'");
        assert_eq!(quote("$HOME `x` \"y\""), "'$HOME `x` \"y\"'");
    }
}
