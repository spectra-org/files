//! The shell prompt's history (`;`, `:`): Files' state
//! (`<state>/shell-history.json`), so Up recalls commands across windows
//! and restarts.

use std::path::Path;

use super::Core;

const FILE: &str = "shell-history.json";

pub fn load(state: &Path) -> Vec<String> {
    std::fs::read_to_string(state.join(FILE))
        .ok()
        .and_then(|t| serde_json::from_str(&t).ok())
        .unwrap_or_default()
}

fn save(state: &Path, h: &[String]) -> std::io::Result<()> {
    std::fs::create_dir_all(state)?;
    let tmp = state.join(format!("{FILE}.tmp"));
    std::fs::write(&tmp, serde_json::to_string_pretty(h).unwrap_or_default())?;
    std::fs::rename(tmp, state.join(FILE))
}

impl Core {
    pub(super) fn save_history(&self) {
        if let Some(s) = &self.io.state
            && let Err(e) = save(s, &self.m.shell_history)
        {
            eprintln!("files: shell history: {e}");
        }
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn kept_on_disk() {
        let t = tempfile::tempdir().unwrap();
        assert!(super::load(t.path()).is_empty());
        super::save(t.path(), &["ls".into(), "du -sh %s".into()]).unwrap();
        assert_eq!(super::load(t.path()), ["ls", "du -sh %s"]);
    }
}
