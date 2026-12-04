use crate::audio::which;
use crate::config::SttConfig;
use reqwest::blocking::{multipart, Client};
use serde_json::Value;
use std::env;
use std::path::Path;
use std::process::Command;
use std::time::Duration;

pub fn transcribe(audio_path: &Path, cfg: &SttConfig) -> Result<String, String> {
    if !audio_path.exists() {
        return Err(format!("Audio file not found: {}", audio_path.display()));
    }

    match cfg.backend.as_str() {
        "whisper-cpp" => transcribe_whisper_cpp(audio_path, cfg),
        "faster-whisper" => transcribe_faster_whisper(audio_path, cfg),
        "openai-api" => transcribe_openai_api(audio_path, cfg),
        other => Err(format!(
            "Unknown STT backend '{other}'. Expected one of: whisper-cpp, faster-whisper, openai-api."
        )),
    }
}

fn transcribe_whisper_cpp(audio_path: &Path, cfg: &SttConfig) -> Result<String, String> {
    if which(&cfg.whisper_cpp_bin).is_none() {
        return Err(format!(
            "whisper.cpp binary '{}' not found in PATH.",
            cfg.whisper_cpp_bin
        ));
    }
    if cfg.whisper_cpp_model.is_empty() || !Path::new(&cfg.whisper_cpp_model).exists() {
        return Err(format!(
            "whisper.cpp model not found: '{}'.",
            cfg.whisper_cpp_model
        ));
    }

    let mut cmd = Command::new(&cfg.whisper_cpp_bin);
    cmd.arg("-m")
        .arg(&cfg.whisper_cpp_model)
        .arg("-f")
        .arg(audio_path)
        .arg("--no-timestamps");
    if !cfg.language.is_empty() {
        cmd.arg("-l").arg(&cfg.language);
    }

    let out = cmd
        .output()
        .map_err(|e| format!("Failed to run {}: {e}", cfg.whisper_cpp_bin))?;
    if !out.status.success() {
        return Err(format!(
            "whisper.cpp failed ({}): {}",
            out.status,
            String::from_utf8_lossy(&out.stderr).trim()
        ));
    }
    let text = String::from_utf8_lossy(&out.stdout)
        .lines()
        .map(str::trim)
        .filter(|l| !l.is_empty())
        .collect::<Vec<_>>()
        .join(" ");
    Ok(text.trim().to_string())
}

fn transcribe_faster_whisper(audio_path: &Path, cfg: &SttConfig) -> Result<String, String> {
    if which("python3").is_none() {
        return Err("python3 not found for faster-whisper backend.".to_string());
    }
    let script = r#"
import sys
from faster_whisper import WhisperModel
audio, model_name, device, compute_type, lang = sys.argv[1:6]
model = WhisperModel(model_name, device=device, compute_type=compute_type)
segs, _ = model.transcribe(audio, language=lang or None, vad_filter=True)
print(" ".join(s.text.strip() for s in segs if s.text.strip()).strip())
"#;
    let out = Command::new("python3")
        .arg("-c")
        .arg(script)
        .arg(audio_path)
        .arg(&cfg.local_model)
        .arg(&cfg.device)
        .arg(&cfg.compute_type)
        .arg(&cfg.language)
        .output()
        .map_err(|e| format!("Failed to invoke python3 for faster-whisper: {e}"))?;

    if !out.status.success() {
        return Err(format!(
            "faster-whisper failed: {}",
            String::from_utf8_lossy(&out.stderr).trim()
        ));
    }
    Ok(String::from_utf8_lossy(&out.stdout).trim().to_string())
}

fn transcribe_openai_api(audio_path: &Path, cfg: &SttConfig) -> Result<String, String> {
    let api_key = if cfg.api_key_env.is_empty() {
        String::new()
    } else {
        env::var(&cfg.api_key_env).unwrap_or_default()
    };

    let is_local = cfg.api_base_url.contains("127.0.0.1") || cfg.api_base_url.contains("localhost");
    if !cfg.api_key_env.is_empty() && api_key.is_empty() && !is_local {
        return Err(format!(
            "Environment variable '{}' is not set for STT API.",
            cfg.api_key_env
        ));
    }

    let mut form = multipart::Form::new()
        .text("model", cfg.api_model.clone())
        .text("response_format", "json")
        .file("file", audio_path)
        .map_err(|e| format!("Failed to attach audio file: {e}"))?;

    if !cfg.language.is_empty() {
        form = form.text("language", cfg.language.clone());
    }

    let url = format!(
        "{}/audio/transcriptions",
        cfg.api_base_url.trim_end_matches('/')
    );
    let client = Client::builder()
        .timeout(Duration::from_secs(60))
        .build()
        .map_err(|e| format!("HTTP client error: {e}"))?;

    let mut req = client.post(&url).multipart(form);
    if !api_key.is_empty() {
        req = req.bearer_auth(api_key);
    }

    let resp = req
        .send()
        .map_err(|e| format!("STT API connection error: {e}"))?;
    let status = resp.status();
    let body = resp.text().unwrap_or_default();
    if !status.is_success() {
        return Err(format!("STT API HTTP {}: {}", status.as_u16(), body));
    }

    let parsed: Value =
        serde_json::from_str(&body).map_err(|e| format!("Invalid JSON from STT API: {e}"))?;
    Ok(parsed
        .get("text")
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .trim()
        .to_string())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    #[test]
    fn test_missing_file_returns_error() {
        let cfg = SttConfig::default();
        let err = transcribe(&PathBuf::from("/nonexistent/audio.wav"), &cfg).unwrap_err();
        assert!(err.contains("Audio file not found"));
    }
}
