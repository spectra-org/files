//! Adapter: the preview tools as child processes (ffmpeg, ffprobe,
//! pdftoppm, pdfinfo, 7zz, resvg, magick; the package puts them on PATH,
//! `previewTools`). Each run has a timeout and is killed when its preview
//! is dropped (the cursor moved on).

use std::ffi::OsStr;
use std::process::Stdio;
use std::time::Duration;

const TIMEOUT: Duration = Duration::from_secs(15);

/// Runs `program args…`; its stdout, or why not ("needs ffmpeg" when it is
/// not installed).
pub async fn run<S: AsRef<OsStr>>(program: &str, args: &[S]) -> Result<Vec<u8>, String> {
    let mut cmd = spectra_rt::process::Command::new(program);
    cmd.args(args)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .kill_on_drop(true);
    let child = match cmd.spawn() {
        Ok(c) => c,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
            return Err(format!("needs {program}"));
        }
        Err(e) => return Err(format!("{program}: {e}")),
    };
    let out = spectra_rt::time::timeout(TIMEOUT, child.output())
        .await
        .map_err(|_| format!("{program} took too long"))?
        .map_err(|e| format!("{program}: {e}"))?;
    if !out.status.success() {
        return Err(format!("{program} could not read it"));
    }
    Ok(out.stdout)
}

/// Whether `program` is on PATH (tests skip what is not installed).
pub fn installed(program: &str) -> bool {
    std::env::var_os("PATH").is_some_and(|p| {
        std::env::split_paths(&p).any(|d| {
            let f = d.join(program);
            f.is_file()
                && std::fs::metadata(&f)
                    .map(|m| std::os::unix::fs::PermissionsExt::mode(&m.permissions()) & 0o111 != 0)
                    .unwrap_or(false)
        })
    })
}
