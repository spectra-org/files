//! Sorts per folder and date groups (157).

use spectra_files_core::config::{Groups, Linemode, Remember, SortBy};

use super::*;

/// The test home with a Downloads folder (no user-dirs.dirs: its English name).
fn downloads() -> (tempfile::TempDir, PathBuf, PathBuf) {
    let (t, h) = tree();
    let d = h.join("Downloads");
    std::fs::create_dir_all(d.join("folder")).unwrap();
    std::fs::write(d.join("a.pdf"), "a").unwrap();
    std::fs::write(d.join("b.iso"), "b").unwrap();
    (t, h, d)
}

fn cd(m: &mut Manager, p: &Path) {
    m.run(MAIN, &format!("cd '{}'", p.display()));
}

#[test]
fn downloads_sorts_newest_first_by_birth_time_in_groups() {
    let (_t, h, d) = downloads();
    let mut m = mgr(&h);
    assert_eq!(m.tab(MAIN).unwrap().sort.by, SortBy::Alphabetical);
    assert!(m.tab(MAIN).unwrap().group_list.is_empty());
    cd(&mut m, &d);
    let t = m.tab(MAIN).unwrap();
    assert_eq!(
        (t.sort.by, t.sort.reverse, t.sort.dir_first),
        (SortBy::Btime, true, false)
    );
    assert_eq!(t.linemode, Linemode::Btime);
    assert_eq!(t.groups, Groups::Date);
    assert_eq!(t.group_list.len(), 1, "everything arrived today");
    assert_eq!(
        (t.group_list[0].start, t.group_list[0].label.as_str()),
        (0, "Today")
    );
    let rows = m.rows(MAIN).unwrap();
    assert_eq!(rows.groups, t.group_list);
    let v = m.view(MAIN, 0, -1.0).unwrap();
    assert_eq!((v.groups.as_str(), v.sort_kept), ("date", false));
    // Out again: [mgr]'s sort, no groups.
    run(&mut m, MAIN, &["leave"]);
    let t = m.tab(MAIN).unwrap();
    assert_eq!(t.sort.by, SortBy::Alphabetical);
    assert!(t.group_list.is_empty());
    assert!(m.rows(MAIN).unwrap().groups.is_empty());
}

#[test]
fn a_sort_changed_with_comma_sticks_to_its_folder() {
    let (_t, h, d) = downloads();
    let mut m = mgr(&h);
    cd(&mut m, &d);
    m.out.take();
    run(&mut m, MAIN, &["sort size --reverse=yes", "linemode size"]);
    assert!(m.out.take().sorts, "saved");
    assert!(
        m.tab(MAIN).unwrap().group_list.is_empty(),
        "no groups by size"
    );
    run(&mut m, MAIN, &["leave"]);
    assert_eq!(
        m.tab(MAIN).unwrap().sort.by,
        SortBy::Alphabetical,
        "home keeps its own"
    );
    cd(&mut m, &d);
    let t = m.tab(MAIN).unwrap();
    assert_eq!(
        (t.sort.by, t.sort.reverse, t.linemode),
        (SortBy::Size, true, Linemode::Size)
    );
    assert!(m.view(MAIN, 0, -1.0).unwrap().sort_kept);

    // A new service with the kept sorts (sort.json) sorts Downloads so.
    let kept = m.sorts.clone();
    let mut m2 = mgr(&h);
    m2.sorts = kept;
    m2.sorts_loaded();
    cd(&mut m2, &d);
    assert_eq!(m2.tab(MAIN).unwrap().sort.by, SortBy::Size);

    // Back to this folder's default.
    m2.out.take();
    run(&mut m2, MAIN, &["sort --reset"]);
    assert!(m2.out.take().sorts);
    let t = m2.tab(MAIN).unwrap();
    assert_eq!((t.sort.by, t.sort.reverse), (SortBy::Btime, true));
    assert_eq!(t.group_list.len(), 1);
    assert!(!m2.view(MAIN, 0, -1.0).unwrap().sort_kept);
}

#[test]
fn groups_on_and_off_alone_keep_the_sort() {
    let (_t, h, d) = downloads();
    let mut m = mgr(&h);
    cd(&mut m, &d);
    run(&mut m, MAIN, &["sort --groups=off"]);
    let t = m.tab(MAIN).unwrap();
    assert_eq!(
        (t.sort.by, t.sort.reverse, t.groups),
        (SortBy::Btime, true, Groups::Off)
    );
    assert!(t.group_list.is_empty());
    run(&mut m, MAIN, &["sort --groups=date"]);
    assert_eq!(m.tab(MAIN).unwrap().group_list.len(), 1);
    // Any folder can have them.
    run(
        &mut m,
        MAIN,
        &["leave", "sort mtime --reverse=yes --groups=date"],
    );
    let t = m.tab(MAIN).unwrap();
    assert!(!t.group_list.is_empty());
    assert_eq!(t.group_list[0].start, 0);
}

#[test]
fn no_groups_in_a_search_places_or_the_trash() {
    let (_t, h, d) = downloads();
    let mut m = mgr(&h);
    cd(&mut m, &d);
    run(&mut m, MAIN, &["places"]);
    assert!(m.tab(MAIN).unwrap().group_list.is_empty());
    assert!(!m.tab(MAIN).unwrap().grouped());
}

#[test]
fn the_cursor_and_visual_ranges_count_files_only() {
    let (_t, h, d) = downloads();
    let mut m = mgr(&h);
    cd(&mut m, &d);
    let n = m.tab(MAIN).unwrap().items.len();
    run(&mut m, MAIN, &["arrow bot"]);
    assert_eq!(m.tab(MAIN).unwrap().cursor, n - 1);
    run(&mut m, MAIN, &["arrow top", "visual_mode", "arrow 2"]);
    let v = m.view(MAIN, 0, -1.0).unwrap();
    assert_eq!(v.selected, vec![0, 1, 2]);
    assert_eq!(v.count, n);
}

#[test]
fn session_only_sorts_are_not_saved() {
    let (_t, h, d) = downloads();
    let mut cfg = Config::default();
    cfg.sort.remember = Remember::Session;
    let mut m = Manager::new(cfg, h.clone());
    cd(&mut m, &d);
    run(&mut m, MAIN, &["sort alphabetical --reverse=no"]);
    // The manager keeps it for the run; the service saves only with "state".
    run(&mut m, MAIN, &["leave"]);
    cd(&mut m, &d);
    assert_eq!(m.tab(MAIN).unwrap().sort.by, SortBy::Alphabetical);
}
