use crate::audio::which;
use crate::config::PasteConfig;
use serde_json::Value;
use std::io::Write;
use std::process::{Command, Stdio};
use std::thread;
use std::time::Duration;

pub fn notify(title: &str, body: &str, urgency: &str) {
    if which("notify-send").is_none() {
        return;
    }
    let mut cmd = Command::new("notify-send");
    cmd.args(["-u", urgency, "-a", "Tode Voice", title]);
    if !body.is_empty() {
        cmd.arg(body);
    }
    let _ = cmd
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status();
}

fn read_clipboard() -> Option<String> {
    which("wl-paste")?;
    let out = Command::new("wl-paste").arg("--no-newline").output().ok()?;
    if out.status.success() {
        Some(String::from_utf8_lossy(&out.stdout).to_string())
    } else {
        None
    }
}

fn write_clipboard(text: &str) -> Result<(), String> {
    if which("wl-copy").is_none() {
        return Err("wl-copy not found. Install wl-clipboard.".to_string());
    }
    let mut child = Command::new("wl-copy")
        .stdin(Stdio::piped())
        .spawn()
        .map_err(|e| format!("Failed to start wl-copy: {e}"))?;
    if let Some(mut stdin) = child.stdin.take() {
        stdin
            .write_all(text.as_bytes())
            .map_err(|e| format!("Failed to write to wl-copy: {e}"))?;
    }
    let status = child
        .wait()
        .map_err(|e| format!("wl-copy wait failed: {e}"))?;
    if !status.success() {
        return Err(format!("wl-copy exited with {status}"));
    }
    Ok(())
}

fn resolve_paste_tool(preferred: &str) -> Option<&'static str> {
    match preferred {
        "none" => None,
        "ydotool" => which("ydotool").map(|_| "ydotool"),
        "wtype" => which("wtype").map(|_| "wtype"),
        _ => ["ydotool", "wtype"]
            .into_iter()
            .find(|t| which(t).is_some()),
    }
}

fn is_terminal_focused(terminal_classes: &[String]) -> bool {
    if which("hyprctl").is_none() {
        return false;
    }
    let Ok(out) = Command::new("hyprctl")
        .args(["activewindow", "-j"])
        .output()
    else {
        return false;
    };
    if !out.status.success() {
        return false;
    }
    let Ok(val) = serde_json::from_slice::<Value>(&out.stdout) else {
        return false;
    };
    let win_class = val
        .get("class")
        .or_else(|| val.get("initialClass"))
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .to_lowercase();

    terminal_classes
        .iter()
        .any(|t| win_class.contains(&t.to_lowercase()))
}

fn should_use_shift_paste(cfg: &PasteConfig) -> bool {
    match cfg.paste_shortcut.as_str() {
        "ctrl+shift+v" => true,
        "ctrl+v" => false,
        _ => is_terminal_focused(&cfg.terminal_classes),
    }
}

fn trigger_paste(tool: &str, shift: bool) -> bool {
    match tool {
        "ydotool" => {
            // 29 = KEY_LEFTCTRL, 42 = KEY_LEFTSHIFT, 47 = KEY_V
            let keys: &[&str] = if shift {
                &["29:1", "42:1", "47:1", "47:0", "42:0", "29:0"]
            } else {
                &["29:1", "47:1", "47:0", "29:0"]
            };
            Command::new("ydotool")
                .arg("key")
                .args(keys)
                .output()
                .map(|o| o.status.success())
                .unwrap_or(false)
        }
        "wtype" => {
            let args: &[&str] = if shift {
                &[
                    "-M", "ctrl", "-M", "shift", "v", "-m", "shift", "-m", "ctrl",
                ]
            } else {
                &["-M", "ctrl", "v", "-m", "ctrl"]
            };
            Command::new("wtype")
                .args(args)
                .output()
                .map(|o| o.status.success())
                .unwrap_or(false)
        }
        _ => false,
    }
}

pub fn deliver_text(text: &str, cfg: &PasteConfig) -> Result<&'static str, String> {
    if text.trim().is_empty() {
        if cfg.notify {
            notify("Tode Voice", "No speech detected.", "normal");
        }
        return Ok("empty");
    }

    let prev = if cfg.restore_clipboard {
        read_clipboard()
    } else {
        None
    };

    write_clipboard(text)?;

    let mut pasted = false;
    if cfg.auto_paste {
        if let Some(tool) = resolve_paste_tool(&cfg.tool) {
            thread::sleep(Duration::from_millis(80));
            pasted = trigger_paste(tool, should_use_shift_paste(cfg));
        }
    }

    if cfg.restore_clipboard && pasted {
        if let Some(prev_text) = prev {
            thread::sleep(Duration::from_millis(250));
            let _ = write_clipboard(&prev_text);
        }
    }

    let preview: String = if text.chars().count() <= 80 {
        text.to_string()
    } else {
        let prefix: String = text.chars().take(77).collect();
        format!("{prefix}...")
    };

    if cfg.notify {
        if pasted {
            notify("Tode Voice — Pasted", &preview, "normal");
        } else if cfg.auto_paste {
            notify("Tode Voice — Copied (paste manually)", &preview, "normal");
        } else {
            notify("Tode Voice — Copied", &preview, "normal");
        }
    }

    Ok(if pasted { "pasted" } else { "copied" })
}
