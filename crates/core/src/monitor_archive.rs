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

pub fn sync(config: &Path, cancel: &CancelToken) -> Result<SyncSummary> {
    if !cfg!(unix) {
        return Err(Error::new(ErrorKind::Unsupported));
    }
    let db = config.join("monitor.sqlite");
    let root = config.join("monitor-exports").join("auto");
    let as_text = |path: &Path| {
        path.to_str().map(str::to_owned).ok_or_else(|| {
            Error::invalid("path", "monitor archive requires a UTF-8 path")
        })
    };
    let args = vec![
        "-I".into(),
        "-c".into(),
        HELPER.into(),
        "--db".into(),
        as_text(&db)?,
        "sync-auto".into(),
        "--root".into(),
        as_text(&root)?,
    ];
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
    Ok(serde_json::from_str(&output.stdout)?)
}
