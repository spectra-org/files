//! What the window gets: the view (small, after every command), the rows of
//! the current and parent folder (only when they change) and the preview.

use std::path::PathBuf;

use spectra_files_core::model::{Mode, Place, RemoteInfo, Rows, TabInfo, View, ViewConf};
use spectra_files_core::protocol::Preview;

use super::Manager;
use super::nav::WINDOW;
use crate::fs::Entry;

/// The hovered thing's preview: ready (a folder, nothing), or a file the
/// service previews off its loop (`service::previews`).
pub enum Want {
    Ready(Box<Preview>),
    File(PathBuf, Entry),
}

/// How many rows a folder preview shows.
const PREVIEW_ROWS: usize = 200;

impl Manager {
    pub fn view(&self, sid: &str, tasks: usize, progress: f64) -> Option<View> {
        let s = self.sessions.get(sid)?;
        let t = s.tab();
        let end = (t.offset + WINDOW).min(t.items.len());
        let in_window = |i: &usize| (t.offset..end).contains(i);
        let selected: Vec<usize> = (t.offset..end).filter(|&i| t.is_selected(i)).collect();
        let selected_count = t.selected.len()
            + t.visual_range().filter(|v| !v.2).map_or(0, |(a, b, _)| {
                (a..=b)
                    .filter(|&i| !t.selected.contains(&t.path_of(&t.items[i])))
                    .count()
            });
        let save_cut = s.saving.as_ref().is_some_and(|v| v.cut);
        let yanked: Vec<usize> = (t.offset..end)
            .filter(|i| {
                let e = &t.items[*i];
                (save_cut && e.save)
                    || self
                        .yank
                        .as_ref()
                        .is_some_and(|y| y.paths.contains(&t.path_of(e)))
            })
            .collect();
        let mode = match t.visual {
            Some(v) if v.unset => Mode::Unset,
            Some(_) => Mode::Select,
            None => Mode::Normal,
        };
        let cfg = &self.cfg;
        Some(View {
            ack: 0,
            tabs: s
                .tabs
                .iter()
                .map(|t| TabInfo {
                    name: t.title(),
                    cwd: t.cwd.to_string_lossy().into_owned(),
                })
                .collect(),
            tab: s.tab,
            can_back: !t.back.is_empty(),
            can_forward: !t.fwd.is_empty(),
            cwd: t.cwd.to_string_lossy().into_owned(),
            rev: t.rev,
            cursor: t.cursor,
            count: t.items.len(),
            mode,
            anchor: t.visual.map(|v| v.anchor).filter(in_window),
            selected,
            selected_count,
            yanked,
            yanked_count: self.yank.as_ref().map_or(0, |y| y.paths.len())
                + s.saving
                    .as_ref()
                    .filter(|v| v.cut)
                    .map_or(0, |v| v.names.len()),
            cut: save_cut || self.yank.as_ref().is_some_and(|y| y.cut),
            filter: t.filter.clone(),
            find: t.find.clone(),
            sort: t.sort.by.as_str().into(),
            sort_reverse: t.sort.reverse,
            sort_dir_first: t.sort.dir_first,
            groups: t.groups.as_str().into(),
            sort_kept: self.sorts.get(&t.cwd).is_some(),
            linemode: t.linemode.as_str().into(),
            hidden: t.show_hidden,
            tasks,
            progress,
            places: super::places::is_places(&t.cwd),
            trash: super::trash::is_trash(&t.cwd),
            remote: self.remote_info(&t.cwd),
            sharing: self.sharing,
            share_known: self.share_known,
            conf: ViewConf {
                ratio: cfg.mgr.ratio.clone(),
                scrolloff: cfg.mgr.scrolloff,
                show_symlink: cfg.mgr.show_symlink,
                window: cfg.window.window.as_str().into(),
                close: cfg.window.close.as_str().into(),
                sharing: cfg.modes.sharing.as_str().into(),
                nc_emblems: cfg.nextcloud.emblems.as_str().into(),
                decorations: cfg.window.decorations.as_str().into(),
            },
            pick: s.pick.as_ref().map(|p| {
                let mut i = p.info(s.filter, &s.choices);
                if let Some(v) = &s.saving {
                    i.saving = v.names.clone();
                    i.save_dir = v.dir.to_string_lossy().into_owned();
                    i.save_cut = v.cut;
                    // The type its name matches (158).
                    i.filter = v
                        .names
                        .first()
                        .and_then(|n| super::pick::filter_for(p, n))
                        .or(p.filter);
                }
                i
            }),
            carry: s.carry.as_ref().map(|c| c.info()),
            search: t.search.as_ref().map(|x| x.info()),
            undo: self.journal.labels().0,
            redo: self.journal.labels().1,
            phones: self.phones.clone(),
            nextcloud: self.nc_view(&t.cwd).or_else(|| self.ncc_view(t)),
            nc_roots: self.nc_roots(&t.cwd),
        })
    }

    /// The current folder's window of rows.
    pub fn rows(&self, sid: &str) -> Option<Rows> {
        let t = self.sessions.get(sid)?.tab();
        let end = (t.offset + WINDOW).min(t.items.len());
        Some(Rows {
            path: t.cwd.to_string_lossy().into_owned(),
            rev: t.rev,
            offset: t.offset,
            count: t.items.len(),
            groups: t.group_list.clone(),
            rows: {
                let ov = self.owner_view(&t.cwd);
                let lines = t.search.as_ref().map(|s| &s.lines);
                t.items[t.offset..end]
                    .iter()
                    .map(|e| {
                        let mut r = ov.row(e);
                        if let Some(l) = lines.and_then(|l| l.get(&e.name)) {
                            r.hit = l.clone();
                        } else if lines.is_none() {
                            self.nc_decorate(&t.cwd, &mut r);
                        }
                        r
                    })
                    .collect()
            },
        })
    }

    /// The parent folder's rows around the current folder (hidden files and
    /// sort as the tab's); `cursor` is the current folder's index.
    pub fn parent_rows(&mut self, sid: &str) -> Option<(Rows, usize)> {
        let t = self.sessions.get(sid)?.tab().clone();
        if super::is_virtual(&t.cwd) {
            return None;
        }
        let parent = t.cwd.parent()?.to_path_buf();
        let name = t.cwd.file_name()?.to_string_lossy().into_owned();
        let entries = self.folders.get(&parent).entries.clone();
        let mut pt = super::tab::Tab::new(parent.clone(), &self.cfg.mgr);
        pt.sort = t.sort;
        pt.show_hidden = t.show_hidden || name.starts_with('.');
        pt.hovered_in.insert(parent.clone(), name);
        pt.set_items(&entries, |_| true);
        let offset = pt.cursor.saturating_sub(WINDOW / 2);
        let end = (offset + WINDOW).min(pt.items.len());
        let ov = self.owner_view(&parent);
        Some((
            Rows {
                path: parent.to_string_lossy().into_owned(),
                rev: 0,
                offset,
                count: pt.items.len(),
                // Only a synced folder itself carries its state here: the
                // parent's other rows are not followed (`Nc::follow`).
                rows: pt.items[offset..end]
                    .iter()
                    .map(|e| {
                        let mut r = ov.row(e);
                        if e.dir
                            && let Some(s) = self
                                .sync()
                                .and_then(|p| p.root_state(&parent.join(&e.name)))
                        {
                            r.nc = s.into();
                        }
                        r
                    })
                    .collect(),
                groups: Vec::new(),
            },
            pt.cursor,
        ))
    }

    /// The hovered file's preview.
    pub fn preview(&mut self, sid: &str) -> Option<Want> {
        let t = self.sessions.get(sid)?.tab().clone();
        let Some(e) = t.hovered().cloned() else {
            return Some(Want::Ready(Box::new(Preview {
                kind: "none".into(),
                ..Default::default()
            })));
        };
        if let Some(p) = &e.place {
            return Some(Want::Ready(Box::new(self.place_preview(p, &t))));
        }
        let path = t.path_of(&e);
        if e.save {
            // Nothing on disk yet: the window says what will be saved.
            return Some(Want::Ready(Box::new(Preview {
                path: path.to_string_lossy().into_owned(),
                kind: "save".into(),
                ..Default::default()
            })));
        }
        if e.dir {
            let entries = self.folders.get(&path).clone();
            let mut pt = super::tab::Tab::new(path.clone(), &self.cfg.mgr);
            pt.sort = t.sort;
            pt.show_hidden = t.show_hidden;
            pt.set_items(&entries.entries, |_| true);
            let n = pt.items.len().min(PREVIEW_ROWS);
            let ov = self.owner_view(&path);
            return Some(Want::Ready(Box::new(Preview {
                path: path.to_string_lossy().into_owned(),
                kind: "folder".into(),
                rows: Some(Rows {
                    path: path.to_string_lossy().into_owned(),
                    rev: 0,
                    offset: 0,
                    count: pt.items.len(),
                    rows: pt.items[..n].iter().map(|e| ov.row(e)).collect(),
                    groups: Vec::new(),
                }),
                error: entries.error.unwrap_or_default(),
                ..Default::default()
            })));
        }
        Some(Want::File(path, (*e).clone()))
    }

    /// A row of Places: the place itself and, when it has a folder now,
    /// that folder's first rows.
    fn place_preview(&mut self, p: &Place, t: &super::tab::Tab) -> Preview {
        let hovered = t
            .hovered_path()
            .map(|p| p.to_string_lossy().into_owned())
            .unwrap_or_default();
        let rows = (!p.path.is_empty()).then(|| {
            let dir = PathBuf::from(&p.path);
            let entries = self.folders.get(&dir).entries.clone();
            let mut pt = super::tab::Tab::new(dir.clone(), &self.cfg.mgr);
            pt.set_items(&entries, |_| true);
            let n = pt.items.len().min(PREVIEW_ROWS);
            let ov = self.owner_view(&dir);
            Rows {
                path: p.path.clone(),
                rev: 0,
                offset: 0,
                count: pt.items.len(),
                rows: pt.items[..n].iter().map(|e| ov.row(e)).collect(),
                groups: Vec::new(),
            }
        });
        Preview {
            path: hovered,
            kind: "place".into(),
            rows,
            place: Some(p.clone()),
            ..Default::default()
        }
    }

    /// The server of a folder on one (NW2's chip), offline when it went away.
    pub fn remote_info(&self, dir: &std::path::Path) -> Option<RemoteInfo> {
        let mut i = [self.env.gvfs.as_deref(), self.env.sudo.as_deref()]
            .into_iter()
            .flatten()
            .find_map(|r| crate::places::remote::info(r, dir))?;
        i.preview_max = self.cfg.remote.preview_max;
        if let Some(o) = self.remote_root(dir).and_then(|r| self.offline.get(&r)) {
            i.offline = true;
            i.tries = o.tries;
        }
        Some(i)
    }
}
