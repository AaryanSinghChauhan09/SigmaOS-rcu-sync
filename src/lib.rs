#![forbid(unsafe_code)]
//! SigmaOS-rcu-sync — RCU subsystem status.
//!
//! Reads RCU-related sysctls (/proc/sys/kernel/*rcu*),
//! /sys/kernel/rcu_* knobs, CONFIG_TREE_RCU/CONFIG_PREEMPT_RCU
//! from kernel config, and stall-panic posture.

/// One sysctl knob value.
#[derive(Debug, Clone, PartialEq)]
pub struct Knob {
    pub name: String,
    pub value: String,
    pub path: String,
}

/// Scan a sysctl dir for files whose names contain `needle`.
pub fn scan_sysctls(dir: &str, needle: &str) -> Vec<Knob> {
    let mut out = Vec::new();
    let Ok(rd) = std::fs::read_dir(dir) else {
        return out;
    };
    for e in rd.flatten() {
        let name = e.file_name().to_string_lossy().to_string();
        if !name.to_lowercase().contains(needle) {
            continue;
        }
        if let Ok(v) = std::fs::read_to_string(e.path()) {
            out.push(Knob {
                name,
                value: v.trim().to_string(),
                path: e.path().display().to_string(),
            });
        }
    }
    out.sort_by(|a, b| a.name.cmp(&b.name));
    out
}

/// Parse kernel config for RCU flavor options.
pub fn parse_config_rcu(config: &str) -> Vec<(String, String)> {
    config
        .lines()
        .map(str::trim)
        .filter(|l| l.starts_with("CONFIG_") && l.contains("RCU"))
        .map(|l| {
            let (k, v) = l.split_once('=').unwrap_or((l, ""));
            (k.to_string(), v.to_string())
        })
        .collect()
}

/// Detect RCU flavor from config.
pub fn rcu_flavor(config_opts: &[(String, String)]) -> &'static str {
    let get = |k: &str| {
        config_opts
            .iter()
            .find(|(n, _)| n == k)
            .map(|(_, v)| v.as_str())
    };
    if get("CONFIG_PREEMPT_RCU") == Some("y") {
        "preemptible (CONFIG_PREEMPT_RCU)"
    } else if get("CONFIG_TREE_RCU") == Some("y") {
        "tree (CONFIG_TREE_RCU)"
    } else if get("CONFIG_TINY_RCU") == Some("y") {
        "tiny (CONFIG_TINY_RCU)"
    } else {
        "unknown"
    }
}

/// Stall posture assessment.
pub fn stall_assessment(knobs: &[Knob]) -> Vec<String> {
    let mut notes = Vec::new();
    let get = |n: &str| knobs.iter().find(|k| k.name == n).map(|k| k.value.as_str());
    match get("max_rcu_stall_to_panic") {
        Some("0") => notes.push("max_rcu_stall_to_panic=0 — stall will NOT panic".into()),
        Some(v) => notes.push(format!("max_rcu_stall_to_panic={v}")),
        None => notes.push("max_rcu_stall_to_panic knob missing".into()),
    }
    match get("panic_on_rcu_stall") {
        Some("1") => notes.push("panic_on_rcu_stall=1 — any stall panics".into()),
        Some("0") => notes.push("panic_on_rcu_stall=0".into()),
        _ => {}
    }
    notes
}

/// /sys/kernel/rcu_* knob scan.
pub fn sysfs_rcu_knobs(dir: &str) -> Vec<Knob> {
    scan_sysctls(dir, "rcu")
}

/// Whether expedited RCU is enabled (/sys/kernel/rcu_expedited).
pub fn expedited_enabled(sysfs_dir: &str) -> Option<bool> {
    std::fs::read_to_string(format!("{sysfs_dir}/rcu_expedited"))
        .ok()
        .map(|v| v.trim() == "1")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn config_flavor() {
        let opts = parse_config_rcu(
            "CONFIG_TREE_RCU=y\nCONFIG_PREEMPT_RCU=y\nCONFIG_TASKS_RCU=y\n# CONFIG_RCU_EXPERT is not set\n",
        );
        assert_eq!(rcu_flavor(&opts), "preemptible (CONFIG_PREEMPT_RCU)");
    }

    #[test]
    fn config_tiny() {
        let opts = parse_config_rcu("CONFIG_TINY_RCU=y\n");
        assert_eq!(rcu_flavor(&opts), "tiny (CONFIG_TINY_RCU)");
    }

    #[test]
    fn stall_notes() {
        let knobs = vec![
            Knob {
                name: "max_rcu_stall_to_panic".into(),
                value: "0".into(),
                path: "/p".into(),
            },
            Knob {
                name: "panic_on_rcu_stall".into(),
                value: "0".into(),
                path: "/p".into(),
            },
        ];
        let n = stall_assessment(&knobs);
        assert!(n.iter().any(|s| s.contains("will NOT panic")));
    }

    #[test]
    fn knob_scan_tempdir() {
        let d = std::env::temp_dir().join(format!("rcu-test-{}", std::process::id()));
        std::fs::create_dir_all(&d).unwrap();
        std::fs::write(d.join("max_rcu_stall_to_panic"), "21\n").unwrap();
        std::fs::write(d.join("other"), "x\n").unwrap();
        let v = scan_sysctls(d.to_str().unwrap(), "rcu");
        assert_eq!(v.len(), 1);
        assert_eq!(v[0].value, "21");
        let _ = std::fs::remove_dir_all(&d);
    }
}
