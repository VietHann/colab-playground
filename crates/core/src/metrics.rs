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
}

impl ResourceSample {
    pub fn from_json(value: serde_json::Value) -> crate::Result<Self> {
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
        Ok(sample)
    }
}

/// A short Linux probe with no dependency installation, files or background process.
/// It only runs after an explicit request, not as a keep-alive.
pub const PROBE: &str = r#"def _cpg_resource_sample():
    import json, shutil, subprocess, time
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
    print("__CPG_RESULT__ " + json.dumps(result, allow_nan=False))
_cpg_resource_sample()
del _cpg_resource_sample
"#;

#[cfg(test)]
mod tests {
    use super::*;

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
