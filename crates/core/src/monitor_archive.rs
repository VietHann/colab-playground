//! Explicit local synchronization of snapshots into SQLite using the bundled helper.
//! The Python standard library provides SQLite without a new Cargo dependency.

use std::{path::Path, time::Duration};

use serde::Deserialize;

use crate::{CancelToken, Error, ErrorKind, Host, Result};

const HELPER: &str = include_str!("../../../scripts/monitor_archive.py");

#[derive(Debug, Deserialize)]
pub struct SyncSummary {
    pub imported: u64,
    pub duplicate: u64,
    pub failed: u64,
}

fn path_text(path: &Path) -> Result<String> {
    path.to_str()
        .map(str::to_owned)
        .ok_or_else(|| Error::invalid("path", "monitor archive requires a UTF-8 path"))
}

/// Import exactly the freshly written automatic report, rather than rescan the archive.
pub fn import_snapshot(config: &Path, path: &Path, cancel: &CancelToken) -> Result<()> {
    let root = config.join("monitor-exports").join("auto");
    let group_dir = path.parent().ok_or_else(|| Error::invalid("path", "missing group"))?;
    let group = group_dir.file_name().and_then(|name| name.to_str())
        .filter(|name| name.len() == 16 && name.bytes().all(|b| b.is_ascii_hexdigit() && !b.is_ascii_uppercase()))
        .ok_or_else(|| Error::invalid("path", "invalid monitor group"))?;
    if group_dir.parent() != Some(root.as_path()) {
        return Err(Error::invalid("path", "not an automatic snapshot"));
    }
    let args = vec![
        "import".into(),
        "--group".into(),
        format!("auto-{group}"),
        path_text(path)?,
    ];
    run_helper(config, args, cancel)?;
    Ok(())
}

pub fn sync(config: &Path, cancel: &CancelToken) -> Result<SyncSummary> {
    let root = config.join("monitor-exports").join("auto");
    let output = run_helper(config, vec!["sync-auto".into(), "--root".into(), path_text(&root)?], cancel)?;
    Ok(serde_json::from_str(&output)?)
}

fn run_helper(config: &Path, command: Vec<String>, cancel: &CancelToken) -> Result<String> {
    if !cfg!(unix) {
        return Err(Error::new(ErrorKind::Unsupported));
    }
    let db = config.join("monitor.sqlite");
    let mut args = vec![
        "-I".into(),
        "-c".into(),
        HELPER.into(),
        "--db".into(),
        path_text(&db)?,
    ];
    args.extend(command);
    let output = Host::Local.run_program(
        "python3",
        &args,
        &[],
        cancel,
        Some(Duration::from_secs(60)),
    )?;
    if !output.success() {
        return Err(Error::new(ErrorKind::Io).detail("Local monitor archive synchronization failed"));
    }
    Ok(output.stdout)
}
