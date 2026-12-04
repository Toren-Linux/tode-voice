use crate::audio::which;
use crate::config::{load_config, save_config, AppConfig};
use std::io::{self, BufRead, Write};
use std::path::Path;
use std::process::Command;

fn prompt_line<R: BufRead, W: Write>(
    reader: &mut R,
    writer: &mut W,
    label: &str,
    default: &str,
) -> Result<String, String> {
    if default.is_empty() {
        write!(writer, "{label}: ").map_err(|e| e.to_string())?;
    } else {
        write!(writer, "{label} [{default}]: ").map_err(|e| e.to_string())?;
    }
    writer.flush().map_err(|e| e.to_string())?;

    let mut line = String::new();
    reader.read_line(&mut line).map_err(|e| e.to_string())?;
    let trimmed = line.trim();
    Ok(if trimmed.is_empty() {
        default.to_string()
    } else {
        trimmed.to_string()
    })
}

fn prompt_bool<R: BufRead, W: Write>(
    reader: &mut R,
    writer: &mut W,
    label: &str,
    default: bool,
) -> Result<bool, String> {
    let hint = if default { "Y/n" } else { "y/N" };
    write!(writer, "{label} [{hint}]: ").map_err(|e| e.to_string())?;
    writer.flush().map_err(|e| e.to_string())?;

    let mut line = String::new();
    reader.read_line(&mut line).map_err(|e| e.to_string())?;
    let val = line.trim().to_lowercase();
    if val.is_empty() {
        return Ok(default);
    }
    Ok(matches!(val.as_str(), "y" | "yes" | "true" | "1"))
}

fn prompt_choice<R: BufRead, W: Write>(
    reader: &mut R,
    writer: &mut W,
    title: &str,
    options: &[(&str, &str)],
    default_idx: usize,
) -> Result<usize, String> {
    writeln!(writer, "\n{title}").map_err(|e| e.to_string())?;
    for (i, (name, desc)) in options.iter().enumerate() {
        let marker = if i == default_idx { "*" } else { " " };
        writeln!(writer, "  {marker} {}) {name} — {desc}", i + 1).map_err(|e| e.to_string())?;
    }
    loop {
        let raw = prompt_line(
            reader,
            writer,
            "Select option",
            &(default_idx + 1).to_string(),
        )?;
        if let Ok(num) = raw.parse::<usize>() {
            if num >= 1 && num <= options.len() {
                return Ok(num - 1);
            }
        }
        writeln!(
            writer,
            "Please enter a number between 1 and {}.",
            options.len()
        )
        .map_err(|e| e.to_string())?;
    }
}

pub fn run_wizard_with_io<R: BufRead, W: Write>(
    cfg_path: Option<&Path>,
    reader: &mut R,
    writer: &mut W,
) -> Result<AppConfig, String> {
    let mut cfg = load_config(cfg_path)?;

    writeln!(writer, "=== Tode Voice Interactive Setup ===").map_err(|e| e.to_string())?;
    writeln!(writer, "Press Enter to accept the [default] value.\n").map_err(|e| e.to_string())?;

    // 1. Audio
    let audio_opts = [
        ("pw-record", "PipeWire (recommended on modern Linux)"),
        ("parecord", "PulseAudio"),
        ("arecord", "ALSA"),
        ("auto", "Auto-detect installed recorder"),
    ];
    let default_audio = audio_opts
        .iter()
        .position(|(k, _)| *k == cfg.audio.backend)
        .unwrap_or(0);
    let a_idx = prompt_choice(
        reader,
        writer,
        "1) Audio Recorder",
        &audio_opts,
        default_audio,
    )?;
    cfg.audio.backend = audio_opts[a_idx].0.to_string();
    cfg.audio.play_chime = prompt_bool(
        reader,
        writer,
        "Play start/stop audio chime?",
        cfg.audio.play_chime,
    )?;

    // 2. Speech-to-Text
    let stt_opts = [
        (
            "openai-api",
            "Cloud or OpenAI-compatible API (Groq, OpenAI, Speaches)",
        ),
        (
            "whisper-cpp",
            "Local open-source whisper.cpp binary (offline)",
        ),
        (
            "faster-whisper",
            "Local open-source faster-whisper via Python (offline)",
        ),
    ];
    let default_stt = stt_opts
        .iter()
        .position(|(k, _)| *k == cfg.stt.backend)
        .unwrap_or(0);
    let s_idx = prompt_choice(
        reader,
        writer,
        "2) Speech-to-Text (STT) Backend",
        &stt_opts,
        default_stt,
    )?;
    cfg.stt.backend = stt_opts[s_idx].0.to_string();
    cfg.stt.language = prompt_line(
        reader,
        writer,
        "Language code (blank for auto)",
        &cfg.stt.language,
    )?;

    match cfg.stt.backend.as_str() {
        "openai-api" => {
            cfg.stt.api_base_url =
                prompt_line(reader, writer, "STT API base URL", &cfg.stt.api_base_url)?;
            cfg.stt.api_key_env =
                prompt_line(reader, writer, "STT API key env var", &cfg.stt.api_key_env)?;
            cfg.stt.api_model = prompt_line(reader, writer, "STT API model", &cfg.stt.api_model)?;
        }
        "whisper-cpp" => {
            cfg.stt.whisper_cpp_bin = prompt_line(
                reader,
                writer,
                "whisper.cpp binary",
                &cfg.stt.whisper_cpp_bin,
            )?;
            cfg.stt.whisper_cpp_model = prompt_line(
                reader,
                writer,
                "Path to ggml-*.bin model",
                &cfg.stt.whisper_cpp_model,
            )?;
        }
        "faster-whisper" => {
            cfg.stt.local_model =
                prompt_line(reader, writer, "faster-whisper model", &cfg.stt.local_model)?;
            cfg.stt.device =
                prompt_line(reader, writer, "Device (auto/cpu/cuda)", &cfg.stt.device)?;
            cfg.stt.compute_type = prompt_line(
                reader,
                writer,
                "Compute type (int8/float16/float32)",
                &cfg.stt.compute_type,
            )?;
        }
        _ => {}
    }

    // 3. AI Cleanup
    let cleanup_opts = [
        ("ollama", "Local open-source LLM via Ollama"),
        (
            "openai-api",
            "Cloud or OpenAI-compatible API (OpenRouter, OpenAI, Groq)",
        ),
        ("none", "Disabled (raw verbatim transcript)"),
    ];
    let default_clean = cleanup_opts
        .iter()
        .position(|(k, _)| *k == cfg.cleanup.backend)
        .unwrap_or(0);
    let c_idx = prompt_choice(
        reader,
        writer,
        "3) AI Transcript Cleanup",
        &cleanup_opts,
        default_clean,
    )?;
    cfg.cleanup.backend = cleanup_opts[c_idx].0.to_string();

    match cfg.cleanup.backend.as_str() {
        "ollama" => {
            cfg.cleanup.ollama_base_url = prompt_line(
                reader,
                writer,
                "Ollama base URL",
                &cfg.cleanup.ollama_base_url,
            )?;
            cfg.cleanup.ollama_model =
                prompt_line(reader, writer, "Ollama model", &cfg.cleanup.ollama_model)?;
        }
        "openai-api" => {
            cfg.cleanup.api_base_url = prompt_line(
                reader,
                writer,
                "Cleanup API base URL",
                &cfg.cleanup.api_base_url,
            )?;
            cfg.cleanup.api_key_env = prompt_line(
                reader,
                writer,
                "Cleanup API key env var",
                &cfg.cleanup.api_key_env,
            )?;
            cfg.cleanup.api_model =
                prompt_line(reader, writer, "Cleanup API model", &cfg.cleanup.api_model)?;
        }
        _ => {}
    }

    // 4. Paste & Notifications
    writeln!(writer, "\n4) Clipboard & Auto-Paste").map_err(|e| e.to_string())?;
    cfg.paste.auto_paste = prompt_bool(
        reader,
        writer,
        "Auto-paste after copying to clipboard?",
        cfg.paste.auto_paste,
    )?;
    if cfg.paste.auto_paste {
        cfg.paste.tool = prompt_line(
            reader,
            writer,
            "Paste tool (auto/ydotool/wtype)",
            &cfg.paste.tool,
        )?;
        cfg.paste.paste_shortcut = prompt_line(
            reader,
            writer,
            "Paste shortcut (auto/ctrl+v/ctrl+shift+v)",
            &cfg.paste.paste_shortcut,
        )?;
    }
    cfg.paste.restore_clipboard = prompt_bool(
        reader,
        writer,
        "Restore previous clipboard after pasting?",
        cfg.paste.restore_clipboard,
    )?;
    cfg.paste.notify = prompt_bool(
        reader,
        writer,
        "Show desktop notifications?",
        cfg.paste.notify,
    )?;

    let saved_path = save_config(&cfg, cfg_path)?;
    writeln!(writer, "\nSaved configuration to: {}", saved_path.display())
        .map_err(|e| e.to_string())?;
    Ok(cfg)
}

pub fn run_setup(cfg_path: Option<&Path>) -> Result<(), String> {
    let stdin = io::stdin();
    let stdout = io::stdout();
    let mut reader = stdin.lock();
    let mut writer = stdout.lock();

    run_wizard_with_io(cfg_path, &mut reader, &mut writer)?;

    if which("gsettings").is_some()
        && prompt_bool(
            &mut reader,
            &mut writer,
            "Bind a GNOME shortcut for `tode-voice toggle` now?",
            false,
        )?
    {
        let binding = prompt_line(&mut reader, &mut writer, "GNOME keybinding", "<Super>F9")?;
        let script = Path::new("scripts/setup-gnome-shortcut.sh");
        if script.exists() {
            let status = Command::new("bash")
                .arg(script)
                .arg(&binding)
                .status()
                .map_err(|e| format!("Failed to run shortcut script: {e}"))?;
            if !status.success() {
                writeln!(writer, "Shortcut script exited with {status}.")
                    .map_err(|e| e.to_string())?;
            }
        } else {
            writeln!(
                writer,
                "Run ./scripts/setup-gnome-shortcut.sh '{binding}' from the repo root to bind it."
            )
            .map_err(|e| e.to_string())?;
        }
    }

    writeln!(
        writer,
        "\nSetup complete! Run `tode-voice doctor` to verify tools."
    )
    .map_err(|e| e.to_string())?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Cursor;

    #[test]
    fn test_run_wizard_with_defaults_saves_valid_toml() {
        let dir =
            std::env::temp_dir().join(format!("tode-voice-setup-test-{}", std::process::id()));
        let _ = std::fs::create_dir_all(&dir);
        let cfg_path = dir.join("config.toml");

        // All empty lines accept defaults
        let input = "\n".repeat(20);
        let mut reader = Cursor::new(input.as_bytes());
        let mut output = Vec::new();

        let cfg = run_wizard_with_io(Some(&cfg_path), &mut reader, &mut output).unwrap();
        assert!(cfg_path.exists());
        assert_eq!(cfg.audio.backend, "pw-record");
        assert_eq!(cfg.stt.backend, "openai-api");
        assert_eq!(cfg.cleanup.backend, "ollama");

        let reloaded = load_config(Some(&cfg_path)).unwrap();
        assert_eq!(reloaded.stt.api_model, cfg.stt.api_model);
        let _ = std::fs::remove_dir_all(&dir);
    }
}
