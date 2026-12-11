//! A session's view, rows and preview to its clients, only what changed.

use spectra_files_core::model::FilesInfo;
use spectra_files_core::protocol::{Preview, ServerMsg, line};

use super::Core;
use crate::manager::Want;

impl Core {
    pub(super) fn publish(&mut self, sid: &str) {
        let ids = self.of(sid);
        if ids.is_empty() {
            return;
        }
        let running = self.tasks.running();
        let infos = self.tasks.infos();
        let progress = FilesInfo::for_host(&infos, 0).progress;
        let Some(view) = self.m.view(sid, running, progress) else {
            return;
        };
        let rows_key = (
            view.cwd.clone(),
            view.rev,
            self.m.tab(sid).map_or(0, |t| t.offset),
            // A row's Nextcloud state (174, 179) changes without the listing.
            self.m.nc.rev.wrapping_add(self.m.ncc.rev << 32),
        );
        let hovered = self
            .m
            .tab(sid)
            .and_then(|t| t.hovered_path())
            .map(|p| p.to_string_lossy().into_owned())
            .unwrap_or_default();
        let epoch = self.epoch;
        let need_rows = ids.iter().any(|c| self.clients[c].sent.rows != rows_key);
        let need_parent = ids
            .iter()
            .any(|c| self.clients[c].sent.parent != (view.cwd.clone(), epoch));
        let need_preview = ids
            .iter()
            .any(|c| self.clients[c].sent.preview != (hovered.clone(), epoch));
        let rows = need_rows.then(|| self.m.rows(sid)).flatten();
        let parent = need_parent.then(|| self.m.parent_rows(sid)).flatten();
        let hide = self.previews_hidden();
        let preview = need_preview
            .then(|| match self.m.preview(sid)? {
                Want::Ready(p) => Some(*p),
                // During a share a file's preview is not made at all (no
                // job, nothing from the cache): the window shows "hidden".
                Want::File(path, _) if hide => Some(Preview {
                    path: path.to_string_lossy().into_owned(),
                    kind: "hidden".into(),
                    ..Default::default()
                }),
                Want::File(path, e) => self.previews.want(&path, &e),
            })
            .flatten();
        for cid in ids {
            let c = self.clients.get_mut(&cid).unwrap();
            if let Some(r) = rows.as_ref().filter(|_| c.sent.rows != rows_key) {
                let _ = c.tx.send(line(&ServerMsg::Rows {
                    which: "current".into(),
                    rows: r.clone(),
                }));
                c.sent.rows = rows_key.clone();
            }
            if c.sent.parent != (view.cwd.clone(), epoch) {
                let msg = match &parent {
                    Some((r, cur)) => ServerMsg::Rows {
                        which: format!("parent:{cur}"),
                        rows: r.clone(),
                    },
                    None => ServerMsg::Rows {
                        which: "parent:0".into(),
                        rows: Default::default(),
                    },
                };
                let _ = c.tx.send(line(&msg));
                c.sent.parent = (view.cwd.clone(), epoch);
            }
            if let Some(p) = preview
                .as_ref()
                .filter(|_| c.sent.preview != (hovered.clone(), epoch))
            {
                let _ = c.tx.send(line(&ServerMsg::Preview(Box::new(p.clone()))));
                c.sent.preview = (hovered.clone(), epoch);
            }
            let mut mine = view.clone();
            mine.ack = c.seq;
            let view_line = line(&ServerMsg::View(Box::new(mine)));
            if c.sent.view != view_line {
                let _ = c.tx.send(view_line.clone());
                c.sent.view = view_line;
            }
        }
    }
}
