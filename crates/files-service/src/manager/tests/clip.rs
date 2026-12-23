//! Ctrl+C, Ctrl+X and Ctrl+V: the system clipboard beside `y`, `x` and `p`.

use spectra_files_core::protocol::MAIN;

use super::*;

#[test]
fn ctrl_c_and_ctrl_x_put_the_files_on_the_clipboard_y_and_x_do_not() {
    let (_t, h) = tree();
    let mut m = mgr(&h);
    run(&mut m, MAIN, &["arrow 2", "yank"]);
    assert!(m.out.take().clip_set.is_none(), "y stays inside Files");
    run(&mut m, MAIN, &["yank --clipboard"]);
    let (sid, paths, cut) = m.out.take().clip_set.unwrap();
    assert_eq!(
        (sid.as_str(), paths, cut),
        (MAIN, vec![h.join("notes.txt")], false)
    );
    run(&mut m, MAIN, &["yank --cut --clipboard"]);
    assert!(m.out.take().clip_set.unwrap().2, "a cut says so");
    assert!(m.yank.as_ref().unwrap().clip);
}

#[test]
fn p_after_y_pastes_what_y_took_not_the_clipboard() {
    let (_t, h) = tree();
    let mut m = mgr(&h);
    run(&mut m, MAIN, &["arrow 2", "yank", "cd ~/docs", "paste"]);
    assert!(matches!(
        m.out.take().jobs[0],
        Job::Paste { cut: false, .. }
    ));
}

#[test]
fn p_with_nothing_yanked_reads_the_clipboard() {
    let (_t, h) = tree();
    let mut m = mgr(&h);
    run(&mut m, MAIN, &["cd ~/docs", "paste"]);
    let out = m.out.take();
    let Job::PasteClip {
        dir,
        fallback,
        force,
        ..
    } = &out.jobs[0]
    else {
        panic!("{:?}", out.jobs)
    };
    assert_eq!((dir, fallback, force), (&h.join("docs"), &None, &false));
}

#[test]
fn ctrl_v_after_ctrl_c_reads_the_clipboard_and_keeps_the_files_as_a_fallback() {
    let (_t, h) = tree();
    let mut m = mgr(&h);
    run(
        &mut m,
        MAIN,
        &["arrow 2", "yank --clipboard", "cd ~/docs", "paste"],
    );
    let Job::PasteClip { fallback, .. } = &m.out.take().jobs[0] else {
        panic!()
    };
    assert_eq!(fallback, &Some((vec![h.join("notes.txt")], false)));
    assert!(m.yank.is_some(), "a copy stays yanked");
    run(
        &mut m,
        MAIN,
        &[
            "cd ~",
            "arrow 2",
            "yank --cut --clipboard",
            "cd ~/docs",
            "paste",
        ],
    );
    m.out.take();
    assert!(m.yank.is_none(), "a cut ends the yank");
}
