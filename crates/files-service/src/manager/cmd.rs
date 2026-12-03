//! A command in yazi's form: a name, words and `--options` (`--reverse=yes`,
//! `--cut`), split like a shell line (quotes kept together).

use std::collections::BTreeMap;

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Cmd {
    /// With its layer prefix when one was given (`tasks:show`).
    pub name: String,
    pub args: Vec<String>,
    pub opts: BTreeMap<String, String>,
}

impl Cmd {
    pub fn flag(&self, k: &str) -> bool {
        self.opts
            .get(k)
            .is_some_and(|v| v.is_empty() || matches!(v.as_str(), "yes" | "true"))
    }

    pub fn opt(&self, k: &str) -> Option<&str> {
        self.opts.get(k).map(String::as_str)
    }

    pub fn arg(&self, i: usize) -> Option<&str> {
        self.args.get(i).map(String::as_str)
    }
}

/// Words, shell style: whitespace splits, '…' and "…" group, \ escapes.
pub fn words(s: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut cur = String::new();
    let mut any = false;
    let mut q: Option<char> = None;
    let mut it = s.chars();
    while let Some(c) = it.next() {
        match (q, c) {
            (Some(o), c) if c == o => q = None,
            (Some('"') | None, '\\') => {
                if let Some(n) = it.next() {
                    cur.push(n);
                }
                any = true;
            }
            (Some(_), c) => cur.push(c),
            (None, '\'' | '"') => {
                q = Some(c);
                any = true;
            }
            (None, c) if c.is_whitespace() => {
                if any || !cur.is_empty() {
                    out.push(std::mem::take(&mut cur));
                }
                any = false;
            }
            (None, c) => cur.push(c),
        }
    }
    if any || !cur.is_empty() {
        out.push(cur);
    }
    out
}

pub fn parse(s: &str) -> Cmd {
    let mut w = words(s).into_iter();
    let mut c = Cmd {
        name: w.next().unwrap_or_default(),
        ..Default::default()
    };
    let mut only_args = false;
    for a in w {
        if only_args {
            c.args.push(a);
        } else if a == "--" {
            only_args = true;
        } else if let Some(o) = a.strip_prefix("--") {
            let (k, v) = o.split_once('=').unwrap_or((o, ""));
            c.opts.insert(k.to_string(), v.to_string());
        } else {
            c.args.push(a);
        }
    }
    c
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn yazi_commands() {
        let c = parse("sort mtime --reverse=yes");
        assert_eq!(c.name, "sort");
        assert_eq!(c.args, ["mtime"]);
        assert!(c.flag("reverse"));
        assert!(parse("yank --cut").flag("cut"));
        assert!(!parse("sort size --reverse=no").flag("reverse"));
        assert_eq!(parse("arrow -50%").args, ["-50%"]);
        assert_eq!(parse("cd '~/My Files'").args, ["~/My Files"]);
        assert_eq!(
            parse("rename --cursor=before_ext").opt("cursor"),
            Some("before_ext")
        );
        assert_eq!(parse("tasks:show").name, "tasks:show");
        assert_eq!(words(r#"a "b c" d\ e ''"#), ["a", "b c", "d e", ""]);
    }
}
