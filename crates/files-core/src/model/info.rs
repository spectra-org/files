use serde::{Deserialize, Serialize};

use super::TaskInfo;

/// What a host (Spectra's daemon, a bar chip) may know of the files app:
/// counts and progress only. Never a file name, path or preview (153, as
/// music's titles, 009): `for_host` is the one place that cuts it.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct FilesInfo {
    /// Tasks waiting or running.
    pub tasks: usize,
    /// Their progress together, 0-1.
    pub progress: f64,
    /// Open pick sessions (file chooser dialogs).
    pub picking: usize,
}

impl FilesInfo {
    /// From the full task list: only counts and progress survive.
    pub fn for_host(tasks: &[TaskInfo], picking: usize) -> FilesInfo {
        let running: Vec<&TaskInfo> = tasks.iter().filter(|t| t.running()).collect();
        let progress = if running.is_empty() {
            0.0
        } else {
            running.iter().map(|t| t.progress()).sum::<f64>() / running.len() as f64
        };
        FilesInfo {
            tasks: running.len(),
            progress,
            picking,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::TaskState;

    #[test]
    fn for_host_has_no_names() {
        let t = TaskInfo {
            id: 1,
            kind: "copy".into(),
            title: "Copy secret-plans.pdf → ~/Private".into(),
            state: TaskState::Running,
            done_bytes: 1,
            total_bytes: 4,
            log: vec!["/home/me/secret-plans.pdf: denied".into()],
            ..Default::default()
        };
        let i = FilesInfo::for_host(&[t], 1);
        let json = serde_json::to_string(&i).unwrap();
        assert!(
            !json.contains("secret") && !json.contains("Private"),
            "{json}"
        );
        assert_eq!(i.tasks, 1);
        assert_eq!(i.progress, 0.25);
        assert_eq!(i.picking, 1);
    }
}
