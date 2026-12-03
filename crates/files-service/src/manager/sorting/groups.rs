//! Date groups (157): Today, Yesterday, This week, Last week, This month,
//! the month's name for the rest of this year, then the year. A group is
//! a label row in the window, never a row: the cursor, counts, visual
//! ranges and the mouse only ever see files.

use std::sync::Arc;

use chrono::{DateTime, Datelike, Local, NaiveDate, TimeZone};
use spectra_files_core::config::SortBy;
use spectra_files_core::model::Group;

use crate::fs::{Entry, SortOpts, sort, time_of};

/// The group of a time `t` (seconds) seen at `now`, local time.
pub fn label(t: i64, now: DateTime<Local>) -> String {
    let Some(d) = (t > 0)
        .then(|| Local.timestamp_opt(t, 0).single())
        .flatten()
        .map(|d| d.date_naive())
    else {
        return "Unknown".into();
    };
    let today = now.date_naive();
    let days = (today - d).num_days();
    let week = today - chrono::Duration::days(today.weekday().num_days_from_monday() as i64);
    match () {
        _ if days < 0 => "Later".into(),
        _ if days == 0 => "Today".into(),
        _ if days == 1 => "Yesterday".into(),
        _ if d >= week => "This week".into(),
        _ if d >= week - chrono::Duration::days(7) => "Last week".into(),
        _ if same_month(d, today) => "This month".into(),
        _ if d.year() == today.year() => d.format("%B").to_string(),
        _ => d.year().to_string(),
    }
}

fn same_month(a: NaiveDate, b: NaiveDate) -> bool {
    a.year() == b.year() && a.month() == b.month()
}

/// Whether a sort groups by date (only by a time).
pub fn by_time(by: SortBy) -> bool {
    matches!(by, SortBy::Mtime | SortBy::Btime)
}

/// Sorts `items` and returns their groups: each run of one label is a
/// group; with `dir_first` folders come first inside each group, so a
/// label never shows twice.
pub fn arrange(items: &mut [Arc<Entry>], o: SortOpts, now: DateTime<Local>) -> Vec<Group> {
    sort(
        items,
        SortOpts {
            dir_first: false,
            ..o
        },
    );
    let labels: Vec<String> = items.iter().map(|e| label(time_of(e, o.by), now)).collect();
    let mut run = 0usize;
    let mut runs = Vec::with_capacity(items.len());
    for (i, l) in labels.iter().enumerate() {
        if i > 0 && *l != labels[i - 1] {
            run += 1;
        }
        runs.push(run);
    }
    if o.dir_first {
        let mut keyed: Vec<(usize, bool, Arc<Entry>)> = items
            .iter()
            .zip(&runs)
            .map(|(e, r)| (*r, !e.dir, e.clone()))
            .collect();
        keyed.sort_by_key(|k| (k.0, k.1));
        for (slot, k) in items.iter_mut().zip(keyed) {
            *slot = k.2;
        }
    }
    let mut out: Vec<Group> = Vec::new();
    for (i, e) in items.iter().enumerate() {
        let l = label(time_of(e, o.by), now);
        if out.last().is_none_or(|g| g.label != l) {
            out.push(Group { start: i, label: l });
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    // Thursday 2026-12-03 15:00 local.
    fn now() -> DateTime<Local> {
        Local.with_ymd_and_hms(2026, 12, 3, 15, 0, 0).unwrap()
    }
    fn at(y: i32, m: u32, d: u32, h: u32) -> i64 {
        Local
            .with_ymd_and_hms(y, m, d, h, 0, 0)
            .unwrap()
            .timestamp()
    }
    fn e(name: &str, dir: bool, btime: i64, mtime: i64) -> Arc<Entry> {
        Arc::new(Entry {
            name: name.into(),
            dir,
            btime,
            mtime,
            ..Default::default()
        })
    }

    #[test]
    fn labels_by_day_week_month_year() {
        let n = now();
        assert_eq!(label(at(2026, 12, 3, 9), n), "Today");
        assert_eq!(label(at(2026, 12, 2, 23), n), "Yesterday");
        assert_eq!(label(at(2026, 11, 30, 8), n), "This week", "Monday");
        assert_eq!(label(at(2026, 11, 29, 8), n), "Last week", "Sunday before");
        assert_eq!(label(at(2026, 11, 23, 8), n), "Last week");
        assert_eq!(label(at(2026, 11, 22, 8), n), "November");
        assert_eq!(label(at(2026, 1, 2, 8), n), "January");
        assert_eq!(label(at(2025, 12, 31, 8), n), "2025");
        assert_eq!(label(at(2026, 12, 5, 8), n), "Later");
        assert_eq!(label(0, n), "Unknown");
    }

    #[test]
    fn this_month_is_between_last_week_and_the_month_names() {
        // Thursday 2026-10-29: the 1st to the 18th is "This month".
        let n = Local.with_ymd_and_hms(2026, 10, 29, 12, 0, 0).unwrap();
        assert_eq!(label(at(2026, 10, 18, 8), n), "This month");
        assert_eq!(label(at(2026, 10, 19, 8), n), "Last week");
        assert_eq!(label(at(2026, 9, 30, 8), n), "September");
    }

    #[test]
    fn newest_first_by_birth_time_with_groups() {
        let mut items = vec![
            e("old.pdf", false, at(2025, 3, 1, 8), at(2025, 3, 1, 8)),
            // Downloaded today, but the server's date kept as mtime.
            e("today.iso", false, at(2026, 12, 3, 10), at(2019, 1, 1, 8)),
            e(
                "yesterday.png",
                false,
                at(2026, 12, 2, 10),
                at(2026, 12, 2, 10),
            ),
            e("earlier.txt", false, at(2026, 12, 3, 8), at(2026, 12, 3, 8)),
        ];
        let o = SortOpts {
            by: SortBy::Btime,
            reverse: true,
            dir_first: false,
            sensitive: false,
        };
        let g = arrange(&mut items, o, now());
        let names: Vec<&str> = items.iter().map(|e| e.name.as_str()).collect();
        assert_eq!(
            names,
            ["today.iso", "earlier.txt", "yesterday.png", "old.pdf"]
        );
        let gs: Vec<(usize, &str)> = g.iter().map(|g| (g.start, g.label.as_str())).collect();
        assert_eq!(gs, [(0, "Today"), (2, "Yesterday"), (3, "2025")]);
    }

    #[test]
    fn no_birth_time_falls_back_to_modified() {
        let mut items = vec![
            e("a", false, 0, at(2026, 12, 1, 8)),
            e("b", false, 0, at(2026, 12, 3, 8)),
        ];
        let o = SortOpts {
            by: SortBy::Btime,
            reverse: true,
            dir_first: false,
            sensitive: false,
        };
        let g = arrange(&mut items, o, now());
        assert_eq!(items[0].name, "b");
        assert_eq!(g[0].label, "Today");
        assert_eq!(g[1].label, "This week");
    }

    #[test]
    fn folders_first_inside_each_group() {
        let mut items = vec![
            e("f-today", false, at(2026, 12, 3, 12), 0),
            e("d-today", true, at(2026, 12, 3, 9), 0),
            e("f-old", false, at(2025, 1, 1, 9), 0),
            e("d-old", true, at(2025, 1, 2, 9), 0),
        ];
        let o = SortOpts {
            by: SortBy::Btime,
            reverse: true,
            dir_first: true,
            sensitive: false,
        };
        let g = arrange(&mut items, o, now());
        let names: Vec<&str> = items.iter().map(|e| e.name.as_str()).collect();
        assert_eq!(names, ["d-today", "f-today", "d-old", "f-old"]);
        assert_eq!(g.len(), 2);
        assert_eq!(g[1].start, 2);
    }
}
