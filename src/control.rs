use crate::audio::{is_recording, which};
use crate::config::load_config;
use crate::setup::run_setup;
use crate::update::run_update;
use std::io::{self, Write};
use std::path::Path;
use std::process::Command;

const VERSION: &str = env!("CARGO_PKG_VERSION");

fn service_state() -> String {
    if which("systemctl").is_none() {
        return "systemctl unavailable".to_string();
    }
    let out = Command::new("systemctl")
        .args(["--user", "is-active", "tode-voice.service"])
        .output();
    match out {
        Ok(o) => {
            let s = String::from_utf8_lossy(&o.stdout).trim().to_string();
            if s.is_empty() {
                "inactive".to_string()
            } else {
                s
            }
        }
        Err(_) => "unknown".to_string(),
    }
}

pub fn run_status(cfg_path: Option<&Path>) -> Result<(), String> {
    let cfg = load_config(cfg_path)?;
    let rec = match is_recording() {
        Some(pid) => format!("recording (pid {pid})"),
        None => "idle".to_string(),
    };
    println!("Tode Voice v{VERSION}");
    println!("  Dictation: {rec}");
    println!("  Daemon service: {}", service_state());
    println!(
        "  Audio: {} (chime={})",
        cfg.audio.backend, cfg.audio.play_chime
    );
    println!("  STT: {}", cfg.stt.backend);
    println!("  Cleanup: {}", cfg.cleanup.backend);
    println!(
        "  Auto-paste: {} ({})",
        cfg.paste.auto_paste, cfg.paste.tool
    );
    Ok(())
}

pub fn run_service(action: &str) -> Result<(), String> {
    if which("systemctl").is_none() {
        return Err("systemctl not found on this system.".to_string());
    }
    match action {
        "logs" => {
            let status = Command::new("journalctl")
                .args(["--user", "-u", "tode-voice.service", "-n", "50", "--no-pager"])
                .status()
                .map_err(|e| format!("Failed to run journalctl: {e}"))?;
            if !status.success() {
                return Err(format!("journalctl exited with {status}"));
            }
        }
        "start" | "stop" | "restart" | "enable" | "disable" | "status" => {
            let status = Command::new("systemctl")
                .args(["--user", action, "tode-voice.service"])
                .status()
                .map_err(|e| format!("Failed to run systemctl: {e}"))?;
            if !status.success() && action != "status" {
                return Err(format!("systemctl {action} exited with {status}"));
            }
        }
        other => {
            return Err(format!(
                "Unknown service action '{other}'. Use: start, stop, restart, enable, disable, status, logs."
            ))
        }
    }
    Ok(())
}

pub fn run_menu(cfg_path: Option<&Path>) -> Result<(), String> {
    let stdin = io::stdin();
    let mut stdout = io::stdout();

    loop {
        println!("\n=== Tode Voice Control Center (v{VERSION}) ===");
        let _ = run_status(cfg_path);
        println!("\n  1) Run Setup Wizard");
        println!("  2) Start Hold-to-Talk Service");
        println!("  3) Stop Hold-to-Talk Service");
        println!("  4) Check for Updates");
        println!("  5) Update to Latest Release");
        println!("  6) View Service Logs");
        println!("  7) Exit");

        print!("\nChoose [1-7]: ");
        stdout.flush().map_err(|e| e.to_string())?;
        let mut choice = String::new();
        stdin.read_line(&mut choice).map_err(|e| e.to_string())?;

        let res = match choice.trim() {
            "1" => run_setup(cfg_path),
            "2" => run_service("start"),
            "3" => run_service("stop"),
            "4" => run_update(true),
            "5" => run_update(false),
            "6" => run_service("logs"),
            "7" | "q" | "quit" | "" => break,
            other => {
                println!("Invalid choice: {other}");
                Ok(())
            }
        };
        if let Err(e) = res {
            eprintln!("Error: {e}");
        }
    }
    Ok(())
}
