//! Phase 2 through the service: a bulk rename's editor runs as a task and
//! its end brings the confirm; a `;` command's output reaches the task
//! list; spot answers the window that asked; the shell history is kept.

use spectra_files_core::model::{Ask, TaskState};

use super::*;

#[spectra_rt::test]
async fn the_editor_ends_and_the_rename_is_confirmed() {
    let t = tempfile::tempdir().unwrap();
    let h = tree(t.path());
    std::fs::write(h.join("docs/b.txt"), "b").unwrap();
    // The stand-in editor renames the second line.
    let fake = FakeSpawner {
        on_run: Some(Arc::new(|s: &crate::open::Spawn| {
            let line = s.argv.last().unwrap();
            if let Some(f) = line
                .split('\'')
                .nth(1)
                .filter(|f| f.contains("bulk-rename"))
            {
                let text = std::fs::read_to_string(f).unwrap();
                std::fs::write(f, text.replace("secret-plan.txt", "plan.txt")).unwrap();
            }
        })),
        output: vec!["it ran".into()],
        ..Default::default()
    };
    let state = t.path().join("state");
    let mut o = opts(t.path(), &h, fake.clone());
    o.state = Some(state.clone());
    with_service(o, |sock| async move {
        let mut w = hello(&sock, "window").await;
        w.send(&ClientMsg::Run {
            seq: 1,
            run: vec![
                "cd docs".into(),
                "toggle_all --state=on".into(),
                "rename".into(),
                "spot".into(),
            ],
        })
        .await
        .unwrap();
        let spot = w
            .within(T, |m: ServerMsg| match m {
                ServerMsg::Spot(s) => Some(s),
                _ => None,
            })
            .await
            .unwrap();
        assert_eq!(spot.name, "b.txt");
        let (id, lines) = w
            .within(T, |m: ServerMsg| match m {
                ServerMsg::Ask(Ask::Confirm { id, lines, .. }) => Some((id, lines)),
                _ => None,
            })
            .await
            .unwrap();
        assert_eq!(lines, ["secret-plan.txt → plan.txt"]);
        w.send(&ClientMsg::Answer {
            id,
            ok: true,
            value: String::new(),
            choice: None,
        })
        .await
        .unwrap();
        w.send(&ClientMsg::Run {
            seq: 2,
            run: vec!["shell 'ls %s' --interactive".into()],
        })
        .await
        .unwrap();
        let id = w
            .within(T, |m: ServerMsg| match m {
                ServerMsg::Ask(Ask::Input { id, .. }) => Some(id),
                _ => None,
            })
            .await
            .unwrap();
        w.send(&ClientMsg::Answer {
            id,
            ok: true,
            value: "ls %s".into(),
            choice: None,
        })
        .await
        .unwrap();
        let task = w
            .within(T, |m: ServerMsg| match m {
                ServerMsg::Tasks { list } => list
                    .into_iter()
                    .find(|t| t.kind == "shell" && t.state == TaskState::Done),
                _ => None,
            })
            .await
            .unwrap();
        assert_eq!(task.log, ["it ran"]);
    })
    .await;
    assert!(h.join("docs/plan.txt").is_file() && h.join("docs/b.txt").is_file());
    let started = fake.taken();
    assert!(
        started.iter().any(|s| s.argv[0] == "xdg-terminal-exec"),
        "the editor in a terminal"
    );
    assert!(
        started
            .iter()
            .any(|s| s.argv.last().unwrap().starts_with("ls "))
    );
    assert!(
        std::fs::read_to_string(state.join("shell-history.json"))
            .unwrap()
            .contains("ls %s")
    );
}
