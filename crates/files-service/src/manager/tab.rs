//! One tab: its folder, the listing as shown (hidden files, filter, the
//! pick's file type, sort), the cursor, the selection and visual mode, and
//! the history (`H`/`L`).

use std::collections::{BTreeSet, HashMap};
use std::path::{Path, PathBuf};
use std::sync::Arc;

use spectra_files_core::config::{Groups, Linemode, Mgr};
use spectra_files_core::model::{Filter, Group};

use crate::fs::{Entry, SortOpts, sort};
use crate::open::glob_match;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Visual {
    pub anchor: usize,
    /// `V`: the range is unselected.
    pub unset: bool,
}

#[derive(Clone, Debug)]
pub struct Tab {
    pub cwd: PathBuf,
    pub name: Option<String>,
    pub back: Vec<PathBuf>,
    pub fwd: Vec<PathBuf>,
    pub cursor: usize,
    /// The hovered name per folder, so returning lands where it was.
    pub hovered_in: HashMap<PathBuf, String>,
    pub selected: BTreeSet<PathBuf>,
    pub visual: Option<Visual>,
    pub filter: String,
    /// The last find pattern (`/`, `?`), for `n` and `N`.
    pub find: String,
    pub sort: SortOpts,
    pub linemode: Linemode,
    pub show_hidden: bool,
    /// Date groups as this folder has them (157), and the groups shown.
    pub groups: Groups,
    pub group_list: Vec<Group>,
    /// The folder whose sort the tab took (another means: take it again).
    pub sorted_for: Option<PathBuf>,
    pub items: Vec<Arc<Entry>>,
    /// Bumped whenever `items` changes.
    pub rev: u64,
    /// A search shown instead of the folder (`s`, `S`; yazi's search
    /// folder): its hits are named by their path from `cwd`.
    pub search: Option<super::search::Search>,
    /// The first row of the window the client has.
    pub offset: usize,
}

/// Smart case: case-insensitive unless the pattern has an upper case letter.
pub fn smart_match(pattern: &str, name: &str) -> bool {
    if pattern.chars().any(char::is_uppercase) {
        name.contains(pattern)
    } else {
        name.to_lowercase().contains(&pattern.to_lowercase())
    }
}

/// Whether a file passes a pick's file type filter (folders always do).
/// `mimes` gives every type the file may have; a filter's type is compared
/// without its parameters (`text/plain; charset=utf-8`), any case.
pub fn filter_ok(f: &Filter, e: &Entry, mimes: impl Fn() -> Vec<String>) -> bool {
    if e.dir || (f.globs.is_empty() && f.mimes.is_empty()) {
        return true;
    }
    f.globs.iter().any(|g| glob_match(g, &e.name)) || {
        let have = mimes();
        f.mimes.iter().any(|p| {
            let p = p.split(';').next().unwrap_or_default().trim();
            have.iter().any(|m| glob_match(p, m))
        })
    }
}

impl Tab {
    pub fn new(cwd: PathBuf, mgr: &Mgr) -> Tab {
        Tab {
            cwd,
            name: None,
            back: Vec::new(),
            fwd: Vec::new(),
            cursor: 0,
            hovered_in: HashMap::new(),
            selected: BTreeSet::new(),
            visual: None,
            filter: String::new(),
            find: String::new(),
            sort: SortOpts {
                by: mgr.sort_by,
                reverse: mgr.sort_reverse,
                dir_first: mgr.sort_dir_first,
                sensitive: mgr.sort_sensitive,
            },
            linemode: mgr.linemode,
            show_hidden: mgr.show_hidden,
            groups: mgr.groups,
            group_list: Vec::new(),
            sorted_for: None,
            items: Vec::new(),
            search: None,
            rev: 0,
            offset: 0,
        }
    }

    pub fn hovered(&self) -> Option<&Arc<Entry>> {
        self.items.get(self.cursor)
    }

    /// A row's file: in its folder, or a trashed one where the trash keeps it.
    pub fn path_of(&self, e: &Entry) -> PathBuf {
        match &e.trashed {
            Some(t) => t.file.clone(),
            None => self.cwd.join(&e.name),
        }
    }

    pub fn hovered_path(&self) -> Option<PathBuf> {
        self.hovered().map(|e| self.path_of(e))
    }

    /// The shown listing from the folder's entries; the cursor stays on the
    /// same name (or the remembered one, or index 0).
    pub fn set_items(&mut self, all: &[Arc<Entry>], keep: impl Fn(&Entry) -> bool) {
        let was = self
            .hovered()
            .map(|e| e.name.clone())
            .or_else(|| self.hovered_in.get(&self.cwd).cloned());
        // A save pick's rows to save (158) come first, always shown.
        let saving: Vec<Arc<Entry>> = all.iter().filter(|e| e.save).cloned().collect();
        let mut items: Vec<Arc<Entry>> = all
            .iter()
            .filter(|e| !e.save)
            .filter(|e| self.show_hidden || !e.hidden())
            .filter(|e| self.filter.is_empty() || smart_match(&self.filter, &e.name))
            .filter(|e| keep(e))
            .cloned()
            .collect();
        // Places keeps its own order (sections).
        let mut groups = Vec::new();
        if self.grouped() {
            groups = super::sorting::groups::arrange(&mut items, self.sort, chrono::Local::now());
        } else if !super::places::is_places(&self.cwd) {
            sort(&mut items, self.sort);
        }
        if !saving.is_empty() {
            for g in &mut groups {
                g.start += saving.len();
            }
            items.splice(0..0, saving);
        }
        let changed = items != self.items || groups != self.group_list;
        self.items = items;
        self.group_list = groups;
        if changed {
            self.rev += 1;
        }
        self.cursor = was
            .and_then(|n| self.items.iter().position(|e| e.name == n))
            .unwrap_or(self.cursor.min(self.items.len().saturating_sub(1)));
        self.remember();
    }

    /// Shown in date groups: asked for, sorted by a time, a real folder
    /// (not a search, Places or the trash).
    pub fn grouped(&self) -> bool {
        self.groups == Groups::Date
            && super::sorting::groups::by_time(self.sort.by)
            && self.search.is_none()
            && !super::is_virtual(&self.cwd)
    }

    pub fn remember(&mut self) {
        if let Some(n) = self.hovered().map(|e| e.name.clone()) {
            self.hovered_in.insert(self.cwd.clone(), n);
        }
    }

    /// yazi's `arrow`: `prev`/`next` wrap, numbers and percentages (of the
    /// visible rows) stop at the ends, `top`/`bot`.
    pub fn arrow(&mut self, step: &str, page: usize) {
        let n = self.items.len();
        if n == 0 {
            return;
        }
        let cur = self.cursor as i64;
        let last = n as i64 - 1;
        let to = match step {
            "prev" => (cur - 1).rem_euclid(n as i64),
            "next" => (cur + 1).rem_euclid(n as i64),
            "top" => 0,
            "bot" => last,
            s => {
                let delta = if let Some(p) = s.strip_suffix('%') {
                    p.parse::<i64>().unwrap_or(0) * page.max(1) as i64 / 100
                } else {
                    s.parse::<i64>().unwrap_or(0)
                };
                (cur + delta).clamp(0, last)
            }
        };
        self.cursor = to as usize;
        self.remember();
    }

    /// The visual range, if any.
    pub fn visual_range(&self) -> Option<(usize, usize, bool)> {
        self.visual.map(|v| {
            let (a, b) = (v.anchor.min(self.cursor), v.anchor.max(self.cursor));
            (a, b.min(self.items.len().saturating_sub(1)), v.unset)
        })
    }

    /// Leaves visual mode, applying its range to the selection.
    pub fn commit_visual(&mut self) {
        if let Some((a, b, unset)) = self.visual_range() {
            for i in a..=b {
                let Some(p) = self.items.get(i).map(|e| self.path_of(e)) else {
                    continue;
                };
                if unset {
                    self.selected.remove(&p);
                } else {
                    self.selected.insert(p);
                }
            }
        }
        self.visual = None;
    }

    /// Whether row `i` shows as selected (visual range included).
    pub fn is_selected(&self, i: usize) -> bool {
        let Some(e) = self.items.get(i) else {
            return false;
        };
        let base = self.selected.contains(&self.path_of(e));
        match self.visual_range() {
            Some((a, b, unset)) if (a..=b).contains(&i) => !unset,
            _ => base,
        }
    }

    /// What an operation acts on: the selection (visual committed), else
    /// the hovered file.
    pub fn targets(&mut self) -> Vec<PathBuf> {
        self.commit_visual();
        if self.selected.is_empty() {
            self.hovered_path().into_iter().collect()
        } else {
            self.selected.iter().cloned().collect()
        }
    }

    /// Goes to `dir`, recording history unless `history` is false.
    pub fn go(&mut self, dir: &Path, history: bool) {
        if dir == self.cwd {
            return;
        }
        self.remember();
        if history {
            self.back.push(self.cwd.clone());
            self.fwd.clear();
        }
        self.cwd = dir.to_path_buf();
        self.search = None;
        self.visual = None;
        self.filter.clear();
        self.items.clear();
        self.cursor = 0;
        self.offset = 0;
        self.rev += 1;
    }

    pub fn title(&self) -> String {
        if self.name.is_none() && super::places::is_places(&self.cwd) {
            return "Places".into();
        }
        if self.name.is_none() && super::trash::is_trash(&self.cwd) {
            return "Trash".into();
        }
        self.name.clone().unwrap_or_else(|| {
            self.cwd
                .file_name()
                .map(|n| n.to_string_lossy().into_owned())
                .unwrap_or_else(|| "/".into())
        })
    }
}
