//! The commands that talk to a running service.

use std::time::Duration;

use anyhow::Context;
use spectra_files_core::model::TaskState;
use spectra_files_core::protocol::{ClientMsg, ServerMsg};
use spectra_servicekit::link::Link;

const WAIT: Duration = Duration::from_secs(5);

async fn connect(role: &str, session: Option<String>) -> anyhow::Result<Link> {
    let sock = super::socket()?;
    let mut l = Link::connect(&sock)
        .await
        .with_context(|| format!("no files service on {}", sock.display()))?;
    l.send(&ClientMsg::Hello {
        client: "cli".into(),
        role: role.into(),
        session,
    })
    .await?;
    Ok(l)
}

pub async fn status() -> anyhow::Result<()> {
    let mut l = connect("host", None).await?;
    let mut who = String::new();
    let i = l
        .within(WAIT, |m: ServerMsg| match m {
            ServerMsg::Hello {
                pid, exe, roots, ..
            } => {
                // Live checks assert on this line before they act.
                let limit = match roots {
                    Some(n) => format!("limited to {n} root(s)"),
                    None => "not limited".into(),
                };
                who = format!("service: pid {pid}, {exe}\nroots: {limit}");
                None
            }
            ServerMsg::Info(i) => Some(i),
            _ => None,
        })
        .await
        .context("the service did not answer")?;
    println!("{who}");
    println!(
        "tasks: {} ({:.0}%), file dialogs open: {}",
        i.tasks,
        i.progress * 100.0,
        i.picking
    );
    Ok(())
}

pub async fn tasks() -> anyhow::Result<()> {
    let mut l = connect("cli", None).await?;
    let list = l
        .within(WAIT, |m: ServerMsg| match m {
            ServerMsg::Tasks { list } => Some(list),
            _ => None,
        })
        .await
        .context("the service did not answer")?;
    for t in list {
        let state = match t.state {
            TaskState::Waiting => "waiting".to_string(),
            TaskState::Running => format!("{:.0}%", t.progress() * 100.0),
            TaskState::Done => "done".into(),
            TaskState::Failed => "failed".into(),
            TaskState::Cancelled => "cancelled".into(),
        };
        println!("{:>4}  {:<9}  {}", t.id, state, t.title);
        for line in t.log {
            println!("        {line}");
        }
    }
    Ok(())
}

/// Runs commands in a session and prints the cwd after (`rows`: and the
/// rows shown, as the status line has them).
pub async fn run(session: Option<String>, cmds: Vec<String>, rows: bool) -> anyhow::Result<()> {
    let mut l = connect("cli", session).await?;
    // Rows come before their view: the last ones seen are the current.
    let mut shown = None;
    l.within(WAIT, |m: ServerMsg| match m {
        ServerMsg::Rows { which, rows } if which == "current" => {
            shown = Some(rows);
            None
        }
        ServerMsg::View(_) => Some(()),
        _ => None,
    })
    .await
    .context("no such session")?;
    let seq = u64::MAX / 2;
    l.send(&ClientMsg::Run { seq, run: cmds }).await?;
    let v = l
        .within(WAIT, |m: ServerMsg| match m {
            ServerMsg::Rows { which, rows } if which == "current" => {
                shown = Some(rows);
                None
            }
            ServerMsg::View(v) if v.ack >= seq => Some(Some(v)),
            ServerMsg::Close => Some(None),
            _ => None,
        })
        .await
        .context("the service did not answer")?;
    match v {
        Some(v) => {
            let mut line = format!("{} [{}/{}]", v.cwd, v.cursor + 1, v.count);
            if v.selected_count > 0 {
                line += &format!(" {} selected", v.selected_count);
            }
            if v.tabs.len() > 1 {
                line += &format!(" tab {}/{}", v.tab + 1, v.tabs.len());
            }
            if v.sort != "alphabetical" || v.sort_reverse {
                let rev = if v.sort_reverse { " reversed" } else { "" };
                line += &format!(" sort {}{rev}", v.sort);
            }
            let g = shown
                .as_ref()
                .map(|r| r.groups.as_slice())
                .unwrap_or_default();
            if !g.is_empty() {
                let g: Vec<String> = g
                    .iter()
                    .map(|g| format!("{}@{}", g.label, g.start + 1))
                    .collect();
                line += &format!(" groups [{}]", g.join(", "));
            }
            if v.sort_kept {
                line += " kept";
            }
            if v.hidden {
                line += " hidden";
            }
            if let Some(c) = &v.carry {
                line += &format!(" carrying {}", c.count);
            }
            if let Some(s) = &v.search {
                let state = if s.running { " running" } else { "" };
                line += &format!(" search {} {:?}{state}", s.via, s.subject);
            }
            println!("{line}");
            for r in shown.filter(|_| rows).map(|r| r.rows).unwrap_or_default() {
                let mode = r.mode & 0o7777;
                let hit = if r.hit.is_empty() {
                    String::new()
                } else {
                    format!("\t{}", r.hit)
                };
                println!("  {}\t{mode:o}\t{}\t{}{hit}", r.name, r.owner, r.group);
            }
        }
        None => println!("closed"),
    }
    Ok(())
}

pub async fn quit() -> anyhow::Result<()> {
    let mut l = connect("cli", None).await?;
    l.send(&ClientMsg::Quit).await?;
    Ok(())
}

/// `open <path>`: the main session shows it (`show`: a folder opened, a
/// file hovered in its folder, a Nextcloud conflict's overlay), waiting up
/// to 5 s for a service that is just starting.
pub async fn show(path: &std::path::Path) -> anyhow::Result<()> {
    let sock = super::socket()?;
    let mut tries = 0;
    let mut l = loop {
        match connect("cli", None).await {
            Ok(l) => break l,
            Err(e) if tries >= 50 => return Err(e),
            Err(_) => {
                tries += 1;
                spectra_rt::time::sleep(Duration::from_millis(100)).await;
            }
        }
    };
    l.within(WAIT, |m: ServerMsg| {
        matches!(m, ServerMsg::View(_)).then_some(())
    })
    .await
    .with_context(|| format!("no files service on {}", sock.display()))?;
    let seq = u64::MAX / 2;
    let quoted = format!(
        "\"{}\"",
        path.to_string_lossy()
            .replace('\\', "\\\\")
            .replace('"', "\\\"")
    );
    l.send(&ClientMsg::Run {
        seq,
        run: vec![format!("show {quoted}")],
    })
    .await?;
    l.within(WAIT, |m: ServerMsg| match m {
        ServerMsg::View(v) if v.ack >= seq => Some(()),
        _ => None,
    })
    .await
    .context("the service did not answer")?;
    Ok(())
}
