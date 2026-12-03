//! What a bulk rename or create would do, checked before anything is
//! touched (pure but for `exists`): the lines as edited against the names
//! they were, in an order that never renames onto a name still in use
//! (yazi's `prioritized_paths`). A conflict refuses the whole list.

use std::collections::{HashMap, HashSet};

/// Renames to do, old and new relative to their common folder, in order.
pub type Todo = Vec<(String, String)>;

/// The edited lines against the old names; `exists` says whether a path
/// (relative, as written) is taken on disk.
pub fn rename(old: &[String], edited: &str, exists: impl Fn(&str) -> bool) -> Result<Todo, String> {
    let new: Vec<&str> = edited.lines().take(old.len()).collect();
    if new.len() != old.len() {
        return Err(format!(
            "Number of new and old file names mismatch (New: {}, Old: {})",
            new.len(),
            old.len()
        ));
    }
    let pairs: Vec<(String, String)> = old
        .iter()
        .zip(&new)
        .filter(|(o, n)| o.as_str() != **n)
        .map(|(o, n)| (o.clone(), n.to_string()))
        .collect();
    let mut finals: HashSet<&str> = HashSet::new();
    for (o, n) in old.iter().zip(&new) {
        let name = if o.as_str() == *n { o.as_str() } else { n };
        if name.trim().is_empty() || name.split('/').any(|p| p == ".." || p == ".") {
            return Err(format!("“{o}” would get no usable name"));
        }
        if !finals.insert(name) {
            return Err(format!("two files would be “{name}”"));
        }
    }
    let leaving: HashSet<&str> = pairs.iter().map(|(o, _)| o.as_str()).collect();
    for (_, n) in &pairs {
        if exists(n) && !leaving.contains(n.as_str()) {
            return Err(format!("“{n}” is there already"));
        }
    }
    order(pairs)
}

/// Each rename after the one that frees its new name; a cycle (a and b
/// swap) has none to start with and is refused.
fn order(pairs: Todo) -> Result<Todo, String> {
    let mut left: HashMap<String, String> = pairs.iter().cloned().collect();
    let mut out = Vec::with_capacity(pairs.len());
    while !left.is_empty() {
        let ready: Vec<String> = pairs
            .iter()
            .filter(|(o, n)| left.contains_key(o) && !left.contains_key(n))
            .map(|(o, _)| o.clone())
            .collect();
        if ready.is_empty() {
            let mut names: Vec<&String> = left.keys().collect();
            names.sort();
            let list: Vec<&str> = names.iter().map(|s| s.as_str()).collect();
            return Err(format!(
                "{} swap names in a circle: rename one to a free name first",
                list.join(", ")
            ));
        }
        for o in ready {
            let n = left.remove(&o).unwrap();
            out.push((o, n));
        }
    }
    Ok(out)
}

/// A bulk create's lines: a path each (relative to the folder), a
/// trailing `/` for a folder; blank lines skipped.
pub fn create(edited: &str, exists: impl Fn(&str) -> bool) -> Result<Vec<(String, bool)>, String> {
    let mut out: Vec<(String, bool)> = Vec::new();
    for l in edited.lines() {
        let (p, dir) = match l.strip_suffix('/') {
            Some(p) => (p, true),
            None => (l, false),
        };
        if p.trim().is_empty() {
            continue;
        }
        if p.split('/').any(|s| s == "..") {
            return Err(format!("“{l}” leaves the folder"));
        }
        if out.iter().any(|(q, _)| q == p) {
            return Err(format!("“{p}” is there twice"));
        }
        if exists(p) {
            return Err(format!("“{p}” is there already"));
        }
        out.push((p.to_string(), dir));
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn s(v: &[&str]) -> Vec<String> {
        v.iter().map(|x| x.to_string()).collect()
    }
    fn none(_: &str) -> bool {
        false
    }

    #[test]
    fn renames_only_what_changed_in_a_safe_order() {
        let old = s(&["1", "2", "3"]);
        // 2 → 3 needs 3 gone first, 1 → 2 needs 2 gone (yazi's cases).
        let todo = rename(&old, "2\n3\n4\n", |n| ["1", "2", "3"].contains(&n)).unwrap();
        assert_eq!(
            todo,
            [
                ("3".into(), "4".into()),
                ("2".into(), "3".into()),
                ("1".into(), "2".into())
            ]
        );
        assert_eq!(
            rename(&old, "1\n2\n3", none).unwrap(),
            Vec::<(String, String)>::new()
        );
        let todo = rename(&s(&["a", "b"]), "a_\nb_", none).unwrap();
        assert_eq!(todo.len(), 2);
    }

    #[test]
    fn refuses_conflicts() {
        let old = s(&["a.txt", "b.txt"]);
        assert!(
            rename(&old, "a.txt", none)
                .unwrap_err()
                .contains("mismatch")
        );
        assert!(
            rename(&old, "c.txt\nc.txt", none)
                .unwrap_err()
                .contains("two files")
        );
        assert!(
            rename(&old, "a.txt\na.txt", none)
                .unwrap_err()
                .contains("two files")
        );
        let taken = |n: &str| n == "z.txt";
        assert!(
            rename(&old, "z.txt\nb.txt", taken)
                .unwrap_err()
                .contains("there already")
        );
        assert!(
            rename(&old, "\nb.txt", none)
                .unwrap_err()
                .contains("no usable")
        );
        assert!(
            rename(&old, "../x\nb.txt", none)
                .unwrap_err()
                .contains("no usable")
        );
        assert!(
            rename(&old, "b.txt\na.txt", |_| true)
                .unwrap_err()
                .contains("circle")
        );
        // Extra lines after the names are ignored, as yazi does.
        assert_eq!(rename(&old, "a.txt\nc.txt\nmore\n", none).unwrap().len(), 1);
    }

    #[test]
    fn create_reads_files_and_folders() {
        let got = create("notes.md\n\nsrc/\nsrc/main.rs\n", none).unwrap();
        assert_eq!(
            got,
            [
                ("notes.md".into(), false),
                ("src".into(), true),
                ("src/main.rs".into(), false)
            ]
        );
        assert!(create("a\na", none).unwrap_err().contains("twice"));
        assert!(create("x", |p| p == "x").unwrap_err().contains("already"));
        assert!(create("../x", none).unwrap_err().contains("leaves"));
    }
}
