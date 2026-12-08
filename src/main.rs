#![forbid(unsafe_code)]
use rcu_sync::*;

fn main() {
    let kver = std::process::Command::new("uname")
        .arg("-r")
        .output()
        .ok()
        .map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string())
        .unwrap_or_default();
    let cfg = std::fs::read_to_string(format!("/boot/config-{kver}")).unwrap_or_default();
    let opts = parse_config_rcu(&cfg);
    println!("kernel: {kver}");
    println!("RCU flavor: {}", rcu_flavor(&opts));
    println!("config RCU options: {}", opts.len());
    let knobs = scan_sysctls("/proc/sys/kernel", "rcu");
    for k in &knobs {
        println!("  {} = {}", k.name, k.value);
    }
    for n in stall_assessment(&knobs) {
        println!("note: {n}");
    }
    if let Some(e) = expedited_enabled("/sys/kernel") {
        println!("rcu_expedited: {e}");
    }
}
