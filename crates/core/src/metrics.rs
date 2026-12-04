//! On-demand, read-only resource samples. Missing data is not zero.

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Memory {
    pub used_mib: u64,
    pub total_mib: u64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Gpu {
    pub name: String,
    pub utilization: Option<f64>,
    pub memory: Option<Memory>,
    pub temperature: Option<f64>,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct ResourceSample {
    pub cpu_percent: Option<f64>,
    pub ram: Option<Memory>,
    pub disk: Option<Memory>,
    pub gpus: Vec<Gpu>,
    #[serde(default)]
    pub training: Option<TrainingSnapshot>,
    #[serde(default)]
    pub training_jobs: Vec<TrainingSnapshot>,
}

/// Opt-in structured training metadata written by the user's training script.
/// This is the last reported state, not proof the process is still alive.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct TrainingSnapshot {
    pub job: String,
    pub state: String,
    pub epoch: Option<u32>,
    pub epochs: Option<u32>,
    pub loss: Option<f64>,
    pub val_loss: Option<f64>,
    pub learning_rate: Option<f64>,
    pub checkpoint: Option<String>,
    pub reported_at: u64,
}

impl TrainingSnapshot {
    fn checked(mut self) -> Option<Self> {
        if self.job.is_empty()
            || self.job.len() > 128
            || self.job.chars().any(char::is_control)
            || !matches!(self.state.as_str(), "running" | "completed" | "failed" | "paused")
        {
            return None;
        }
        if self.epochs == Some(0) || matches!((self.epoch, self.epochs), (Some(e), Some(n)) if e > n) {
            self.epoch = None;
            self.epochs = None;
        }
        self.loss = self.loss.filter(|v| v.is_finite());
        self.val_loss = self.val_loss.filter(|v| v.is_finite());
        self.learning_rate = self.learning_rate.filter(|v| v.is_finite() && *v >= 0.0);
        self.checkpoint = self.checkpoint.filter(|p| {
            p.starts_with("/content/") && p.len() <= 512 && !p.chars().any(char::is_control)
                && !p.split('/').any(|part| part == "..")
        });
        Some(self)
    }
}

/// Observed epoch reports for one job in one runtime, bounded and chronological.
#[derive(Debug, Clone, Default)]
pub struct TrainingHistory {
    points: std::collections::VecDeque<TrainingSnapshot>,
    last_reported_at: Option<u64>,
}

impl TrainingHistory {
    pub fn points(&self) -> &std::collections::VecDeque<TrainingSnapshot> {
        &self.points
    }

    pub fn observe(&mut self, report: &TrainingSnapshot) {
        let Some(epoch) = report.epoch else {
            return;
        };
        if self.last_reported_at.is_some_and(|at| report.reported_at <= at) {
            return;
        }
        self.last_reported_at = Some(report.reported_at);
        if let Some(last) = self.points.back() {
            if report.job != last.job || report.epochs != last.epochs
                || last.epoch.is_some_and(|previous| epoch < previous)
            {
                self.points.clear();
            } else if last.epoch == Some(epoch) {
                // Preserve the first observation time for timing, but accept a later
                // validation result or checkpoint for this epoch.
                let mut updated = report.clone();
                updated.reported_at = last.reported_at;
                if let Some(point) = self.points.back_mut() {
                    *point = updated;
                }
                return;
            }
        }
        self.points.push_back(report.clone());
        if self.points.len() > 60 {
            self.points.pop_front();
        }
    }

    /// Recent elapsed time per epoch, based on up to six distinct reports.
    /// Includes pauses and logging delays; it is an estimate, not measured GPU time.
    pub fn seconds_per_epoch(&self) -> Option<f64> {
        let end = self.points.back()?;
        let start = self.points.get(self.points.len().saturating_sub(6))?;
        let epochs = end.epoch?.checked_sub(start.epoch?)?;
        let elapsed = end.reported_at.checked_sub(start.reported_at)?;
        if epochs == 0 || elapsed == 0 {
            return None;
        }
        Some(elapsed as f64 / f64::from(epochs))
    }

    pub fn remaining(&self, report: &TrainingSnapshot) -> Option<std::time::Duration> {
        if report.state != "running" {
            return None;
        }
        let latest = self.points.back()?;
        if report.job != latest.job || report.epoch != latest.epoch
            || report.epochs != latest.epochs
        {
            return None;
        }
        let left = report.epochs?.checked_sub(report.epoch?)?;
        let seconds = self.seconds_per_epoch()? * f64::from(left);
        // Avoid invalid/overflowing durations from untrusted remote timestamps.
        (seconds.is_finite() && (0.0..=31_536_000.0).contains(&seconds))
            .then(|| std::time::Duration::from_secs_f64(seconds))
    }
}

impl ResourceSample {
    pub fn from_json(mut value: serde_json::Value) -> crate::Result<Self> {
        let training = value.as_object_mut().and_then(|map| map.remove("training"));
        let jobs = value.as_object_mut().and_then(|map| map.remove("training_jobs"));
        let mut sample: Self = serde_json::from_value(value)
            .map_err(|error| crate::Error::new(crate::ErrorKind::Parse).detail(error.to_string()))?;
        let percent = |v: f64| v.is_finite() && (0.0..=100.0).contains(&v);
        let memory = |m: &Memory| m.total_mib > 0 && m.used_mib <= m.total_mib;
        sample.cpu_percent = sample.cpu_percent.filter(|v| percent(*v));
        sample.ram = sample.ram.filter(memory);
        sample.disk = sample.disk.filter(memory);
        for gpu in &mut sample.gpus {
            gpu.utilization = gpu.utilization.filter(|v| percent(*v));
            gpu.memory = gpu.memory.take().filter(memory);
            gpu.temperature = gpu.temperature.filter(|v| v.is_finite());
        }
        sample.training = training
            .and_then(|v| serde_json::from_value::<TrainingSnapshot>(v).ok())
            .and_then(TrainingSnapshot::checked);
        let mut by_job = std::collections::BTreeMap::<String, TrainingSnapshot>::new();
        for report in jobs
            .and_then(|v| v.as_array().cloned())
            .unwrap_or_default()
            .into_iter()
            .take(16)
            .filter_map(|v| serde_json::from_value::<TrainingSnapshot>(v).ok())
            .filter_map(TrainingSnapshot::checked)
            .chain(sample.training.iter().cloned())
        {
            let replace = by_job.get(&report.job).is_none_or(|old| old.reported_at < report.reported_at);
            if replace {
                by_job.insert(report.job.clone(), report);
            }
        }
        sample.training_jobs = by_job.into_values().collect();
        sample.training_jobs.sort_by(|a, b| b.reported_at.cmp(&a.reported_at).then_with(|| a.job.cmp(&b.job)));
        sample.training_jobs.truncate(16);
        Ok(sample)
    }
}

/// A short Linux probe with no dependency installation, files or background process.
/// It only runs after an explicit request, not as a keep-alive.
pub const PROBE: &str = r#"def _cpg_resource_sample():
    import json, os, shutil, stat, subprocess, time
    result = {"cpu_percent": None, "ram": None, "disk": None, "gpus": []}
    def cpu():
        with open("/proc/stat") as f:
            fields = [int(x) for x in f.readline().split()[1:9]]
        return sum(fields), fields[3] + fields[4]
    try:
        a, ai = cpu()
        time.sleep(0.2)
        b, bi = cpu()
        if b > a:
            result["cpu_percent"] = round(100 * (1 - (bi-ai)/(b-a)), 1)
    except (OSError, ValueError, IndexError):
        pass
    try:
        with open("/proc/meminfo") as f:
            m = {x.split(":")[0]: int(x.split()[1]) for x in f if x.split()[0] in ("MemTotal:", "MemAvailable:")}
        result["ram"] = {"used_mib": (m["MemTotal"]-m["MemAvailable"])//1024, "total_mib": m["MemTotal"]//1024}
    except (OSError, KeyError, ValueError, IndexError):
        pass
    try:
        d = shutil.disk_usage("/content")
        result["disk"] = {"used_mib": d.used//1048576, "total_mib": d.total//1048576}
    except OSError:
        pass
    def number(x):
        try:
            v = float(x)
            return v if abs(v) < float("inf") else None
        except ValueError:
            return None
    try:
        p = subprocess.run(["nvidia-smi", "--query-gpu=name,utilization.gpu,memory.used,memory.total,temperature.gpu",
                            "--format=csv,noheader,nounits"], capture_output=True, text=True, timeout=5)
        if p.returncode == 0:
            for line in p.stdout.splitlines():
                f = [x.strip() for x in line.split(",")]
                if len(f) != 5:
                    continue
                used, total = number(f[2]), number(f[3])
                mem = None if used is None or total is None or used < 0 or total <= 0 else {"used_mib": int(used), "total_mib": int(total)}
                result["gpus"].append({"name": f[0], "utilization": number(f[1]), "memory": mem, "temperature": number(f[4])})
    except (OSError, subprocess.TimeoutExpired):
        pass
    # Bounded, opt-in status metadata. Never read checkpoint contents or arbitrary logs.
    def read_report(path):
        try:
            fd = os.open(path, os.O_RDONLY | os.O_NOFOLLOW | os.O_NONBLOCK)
            with os.fdopen(fd, "rb") as f:
                info = os.fstat(f.fileno())
                if not stat.S_ISREG(info.st_mode) or info.st_size > 16384:
                    return None
                raw = f.read(16385)
                if len(raw) > 16384:
                    return None
                data = json.loads(raw)
                if not isinstance(data, dict):
                    return None
                fields = ("job", "state", "epoch", "epochs", "loss", "val_loss", "learning_rate", "checkpoint", "reported_at")
                selected = {k: data[k] for k in fields if k in data}
                json.dumps(selected, allow_nan=False)
                return selected
        except (OSError, ValueError, TypeError, RecursionError):
            return None
    result["training"] = read_report("/content/.colab-playground/training.json")
    result["training_jobs"] = []
    try:
        directory = "/content/.colab-playground/jobs"
        if not os.path.islink(directory):
            candidates = []
            with os.scandir(directory) as entries:
                for index, entry in enumerate(entries):
                    if index >= 256:
                        break
                    if entry.name.endswith(".json") and entry.is_file(follow_symlinks=False):
                        try:
                            candidates.append((entry.stat(follow_symlinks=False).st_mtime, entry.path))
                        except OSError:
                            pass
            for _, path in sorted(candidates, reverse=True)[:16]:
                report = read_report(path)
                if report is not None:
                    result["training_jobs"].append(report)
    except OSError:
        pass
    print("__CPG_RESULT__ " + json.dumps(result, allow_nan=False))
_cpg_resource_sample()
del _cpg_resource_sample
"#;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn training_metadata_is_optional_and_validated() {
        let mut data = serde_json::json!({
            "cpu_percent": 10, "ram": null, "disk": null, "gpus": [],
            "training": {"job": "baseline", "state": "running", "epoch": 4,
                         "epochs": 200, "loss": 0.5, "learning_rate": 0.0001,
                         "reported_at": 123, "checkpoint": "/content/checkpoints/last.pt"}
        });
        let sample = ResourceSample::from_json(data.clone()).unwrap();
        assert_eq!(sample.training.unwrap().epoch, Some(4));
        data["training"]["state"] = serde_json::json!("unknown");
        assert!(ResourceSample::from_json(data).unwrap().training.is_none());
    }

    #[test]
    fn a_later_report_for_the_same_epoch_updates_metrics_without_changing_timing() {
        let mut report = TrainingSnapshot {
            job: "baseline".into(),
            state: "running".into(),
            epoch: Some(1),
            epochs: Some(10),
            loss: Some(0.5),
            val_loss: None,
            learning_rate: None,
            checkpoint: None,
            reported_at: 100,
        };
        let mut history = TrainingHistory::default();
        history.observe(&report);
        report.reported_at = 120;
        report.val_loss = Some(0.6);
        history.observe(&report);
        assert_eq!(history.points().len(), 1);
        assert_eq!(history.points()[0].reported_at, 100);
        assert_eq!(history.points()[0].val_loss, Some(0.6));
        report.reported_at = 160;
        report.epoch = Some(2);
        history.observe(&report);
        assert_eq!(history.seconds_per_epoch(), Some(60.0));
    }

    #[test]
    fn history_counts_epoch_advances_not_poll_frequency() {
        let mut history = TrainingHistory::default();
        let mut report = TrainingSnapshot {
            job: "baseline".into(),
            state: "running".into(),
            epoch: Some(1),
            epochs: Some(10),
            loss: Some(-3.0),
            val_loss: None,
            learning_rate: None,
            checkpoint: None,
            reported_at: 100,
        };
        history.observe(&report);
        report.reported_at = 105;
        history.observe(&report);
        report.reported_at = 220;
        report.epoch = Some(3);
        history.observe(&report);
        assert_eq!(history.points().len(), 2);
        assert_eq!(history.seconds_per_epoch(), Some(60.0));
        assert_eq!(history.remaining(&report), Some(std::time::Duration::from_secs(420)));
        report.state = "paused".into();
        assert!(history.remaining(&report).is_none());
        report.reported_at = 300;
        report.epoch = Some(1);
        history.observe(&report);
        assert_eq!(history.points().len(), 1);
        assert!(history.seconds_per_epoch().is_none());
    }

    #[test]
    fn job_reports_are_deduplicated_by_latest_timestamp() {
        let sample = ResourceSample::from_json(serde_json::json!({
            "cpu_percent": null, "ram": null, "disk": null, "gpus": [],
            "training": {"job": "baseline", "state": "running", "epoch": 2, "reported_at": 10},
            "training_jobs": [
                {"job": "baseline", "state": "running", "epoch": 4, "reported_at": 20},
                {"job": "ldf", "state": "paused", "epoch": 3, "reported_at": 15},
                {"job": "invalid", "state": "unknown", "reported_at": 99}
            ]
        })).unwrap();
        assert_eq!(sample.training_jobs.len(), 2);
        assert_eq!(sample.training_jobs[0].job, "baseline");
        assert_eq!(sample.training_jobs[0].epoch, Some(4));
        assert_eq!(sample.training_jobs[1].job, "ldf");
    }

    #[test]
    fn invalid_and_missing_values_do_not_become_zero() {
        let sample = ResourceSample::from_json(serde_json::json!({
            "cpu_percent": 150,
            "ram": {"used_mib": 7, "total_mib": 6},
            "disk": {"used_mib": 4, "total_mib": 10},
            "gpus": [{"name": "T4", "utilization": 0, "memory": null, "temperature": null}]
        }))
        .unwrap();
        assert_eq!(sample.cpu_percent, None);
        assert_eq!(sample.ram, None);
        assert_eq!(sample.disk.unwrap().used_mib, 4);
        assert_eq!(sample.gpus[0].utilization, Some(0.0));
        assert!(sample.gpus[0].memory.is_none());
    }
}
