use crate::config::{runtime_dir, AudioConfig};
use std::env;
use std::f32::consts::PI;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::thread;
use std::time::{Duration, Instant};

pub fn which(bin: &str) -> Option<PathBuf> {
    let path_var = env::var_os("PATH")?;
    for dir in env::split_paths(&path_var) {
        let candidate = dir.join(bin);
        if candidate.is_file() {
            return Some(candidate);
        }
    }
    None
}

pub fn pid_file_path() -> PathBuf {
    runtime_dir().join("recorder.pid")
}

pub fn wav_file_path() -> PathBuf {
    runtime_dir().join("recording.wav")
}

pub fn build_record_command(
    cfg: &AudioConfig,
    out_path: &Path,
) -> Result<(String, Vec<String>), String> {
    let backend = if cfg.backend == "auto" {
        ["pw-record", "parecord", "arecord"]
            .into_iter()
            .find(|b| which(b).is_some())
            .ok_or_else(|| {
                "No audio recorder found (pw-record, parecord, or arecord).".to_string()
            })?
            .to_string()
    } else {
        cfg.backend.clone()
    };

    if which(&backend).is_none() {
        return Err(format!(
            "Audio backend '{backend}' is not installed or not in PATH."
        ));
    }

    let out = out_path.to_string_lossy().to_string();
    let args = match backend.as_str() {
        "pw-record" => {
            let mut a = vec![
                "--format".to_string(),
                "s16".to_string(),
                "--rate".to_string(),
                cfg.sample_rate.to_string(),
                "--channels".to_string(),
                "1".to_string(),
            ];
            if !cfg.device.is_empty() {
                a.push("--target".to_string());
                a.push(cfg.device.clone());
            }
            a.push(out);
            a
        }
        "parecord" => {
            let mut a = vec![
                "--file-format=wav".to_string(),
                "--format=s16le".to_string(),
                format!("--rate={}", cfg.sample_rate),
                "--channels=1".to_string(),
            ];
            if !cfg.device.is_empty() {
                a.push(format!("--device={}", cfg.device));
            }
            a.push(out);
            a
        }
        "arecord" => {
            let mut a = vec![
                "-f".to_string(),
                "S16_LE".to_string(),
                "-r".to_string(),
                cfg.sample_rate.to_string(),
                "-c".to_string(),
                "1".to_string(),
                "-t".to_string(),
                "wav".to_string(),
            ];
            if !cfg.device.is_empty() {
                a.push("-D".to_string());
                a.push(cfg.device.clone());
            }
            a.push(out);
            a
        }
        other => return Err(format!("Unsupported audio backend: {other}")),
    };

    Ok((backend, args))
}

fn process_alive(pid: i32) -> bool {
    if pid <= 0 {
        return false;
    }
    let rc = unsafe { libc::kill(pid, 0) };
    if rc == 0 {
        return true;
    }
    matches!(
        std::io::Error::last_os_error().raw_os_error(),
        Some(libc::EPERM)
    )
}

pub fn is_recording() -> Option<i32> {
    let pfile = pid_file_path();
    let raw = fs::read_to_string(&pfile).ok()?;
    match raw.trim().parse::<i32>() {
        Ok(pid) if process_alive(pid) => Some(pid),
        _ => {
            let _ = fs::remove_file(&pfile);
            None
        }
    }
}

pub fn start_recording(cfg: &AudioConfig) -> Result<PathBuf, String> {
    if is_recording().is_some() {
        return Err("Recording is already in progress.".to_string());
    }

    let out_path = wav_file_path();
    let _ = fs::remove_file(&out_path);
    let (bin, args) = build_record_command(cfg, &out_path)?;

    let child = Command::new(&bin)
        .args(&args)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|e| format!("Failed to launch {bin}: {e}"))?;

    fs::write(pid_file_path(), child.id().to_string())
        .map_err(|e| format!("Failed to write PID file: {e}"))?;
    Ok(out_path)
}

pub fn stop_recording(timeout: Duration) -> Result<PathBuf, String> {
    let pid = is_recording().ok_or_else(|| "No active recording found.".to_string())?;
    unsafe {
        libc::kill(pid, libc::SIGINT);
    }

    let deadline = Instant::now() + timeout;
    while Instant::now() < deadline {
        if !process_alive(pid) {
            break;
        }
        thread::sleep(Duration::from_millis(50));
    }
    if process_alive(pid) {
        unsafe {
            libc::kill(pid, libc::SIGKILL);
        }
    }

    let _ = fs::remove_file(pid_file_path());
    let out_path = wav_file_path();
    let meta =
        fs::metadata(&out_path).map_err(|_| "Recorded audio file is missing.".to_string())?;
    if meta.len() == 0 {
        return Err("Recorded audio file is empty.".to_string());
    }
    Ok(out_path)
}

fn write_chime_wav(path: &Path, freq_hz: f32) -> std::io::Result<()> {
    let sample_rate: u32 = 16_000;
    let total_samples: u32 = (sample_rate as f32 * 0.07) as u32;
    let data_bytes = total_samples * 2;
    let riff_size = 36 + data_bytes;

    let mut buf = Vec::with_capacity((44 + data_bytes) as usize);
    buf.extend_from_slice(b"RIFF");
    buf.extend_from_slice(&riff_size.to_le_bytes());
    buf.extend_from_slice(b"WAVE");
    buf.extend_from_slice(b"fmt ");
    buf.extend_from_slice(&16u32.to_le_bytes());
    buf.extend_from_slice(&1u16.to_le_bytes()); // PCM
    buf.extend_from_slice(&1u16.to_le_bytes()); // mono
    buf.extend_from_slice(&sample_rate.to_le_bytes());
    buf.extend_from_slice(&(sample_rate * 2).to_le_bytes());
    buf.extend_from_slice(&2u16.to_le_bytes());
    buf.extend_from_slice(&16u16.to_le_bytes());
    buf.extend_from_slice(b"data");
    buf.extend_from_slice(&data_bytes.to_le_bytes());

    for i in 0..total_samples {
        let env = (PI * i as f32 / total_samples as f32).sin();
        let sample =
            (32767.0 * 0.2 * env * (2.0 * PI * freq_hz * i as f32 / sample_rate as f32).sin())
                as i16;
        buf.extend_from_slice(&sample.to_le_bytes());
    }
    fs::write(path, buf)
}

pub fn play_chime(kind: &str) {
    let Some(player) = ["pw-play", "paplay", "aplay"]
        .into_iter()
        .find(|p| which(p).is_some())
    else {
        return;
    };
    let path = runtime_dir().join(format!("chime-{kind}.wav"));
    if !path.exists() {
        let freq = if kind == "start" { 880.0 } else { 587.33 };
        if write_chime_wav(&path, freq).is_err() {
            return;
        }
    }
    let _ = Command::new(player)
        .arg(&path)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn();
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_write_chime_wav_creates_valid_header() {
        let dir = env::temp_dir().join(format!("tode-voice-chime-test-{}", std::process::id()));
        let _ = fs::create_dir_all(&dir);
        let wav = dir.join("test.wav");
        write_chime_wav(&wav, 880.0).unwrap();
        let data = fs::read(&wav).unwrap();
        assert_eq!(&data[0..4], b"RIFF");
        assert_eq!(&data[8..12], b"WAVE");
        assert!(data.len() > 44);
        let _ = fs::remove_dir_all(&dir);
    }
}
