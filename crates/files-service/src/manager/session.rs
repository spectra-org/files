//! A session: the window's own (`main`) or a pick's: its tabs
//! and how many rows its window shows.

use std::path::Path;

use spectra_files_core::config::Mgr;
use spectra_files_core::model::PickSpec;

use super::tab::Tab;

pub struct Session {
    pub id: String,
    pub tabs: Vec<Tab>,
    pub tab: usize,
    pub viewport: usize,
    pub pick: Option<PickSpec>,
    /// The pick's file type filter (index into its filters).
    pub filter: Option<usize>,
    /// "Move to…" / "Copy to…" on their way (`move_to`).
    pub carry: Option<super::drop::Carry>,
    /// The app's extra options with their values now (a pick).
    pub choices: Vec<spectra_files_core::model::Choice>,
    /// A save pick's files to save (158): rows with no file behind them.
    pub saving: Option<super::pick::saving::Saving>,
    /// Whose folder a pick remembers (the app id, else its window class).
    pub app_key: String,
}

impl Session {
    pub fn new(id: &str, dir: &Path, mgr: &Mgr, pick: Option<PickSpec>) -> Session {
        let filter = pick.as_ref().and_then(|p| {
            p.filter
                .filter(|&i| i < p.filters.len())
                .or((!p.filters.is_empty()).then_some(0))
        });
        let choices = pick.as_ref().map(|p| p.choices.clone()).unwrap_or_default();
        let saving = pick
            .as_ref()
            .and_then(|p| super::pick::saving::Saving::for_pick(p, dir));
        let app_key = pick.as_ref().map(|p| p.app_id.clone()).unwrap_or_default();
        Session {
            id: id.to_string(),
            tabs: vec![Tab::new(dir.to_path_buf(), mgr)],
            tab: 0,
            viewport: 20,
            pick,
            filter,
            carry: None,
            choices,
            saving,
            app_key,
        }
    }

    pub fn tab(&self) -> &Tab {
        &self.tabs[self.tab]
    }

    pub fn tab_mut(&mut self) -> &mut Tab {
        &mut self.tabs[self.tab]
    }
}
