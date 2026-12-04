mod audio;
mod cleanup;
mod config;
mod control;
mod gui;
mod paste;
mod setup;
mod stt;
mod update;

use audio::{is_recording, play_chime, start_recording, stop_recording, which};
use clap::{Parser, Subcommand};
use cleanup::{apply_dictionary, clean_transcript};
use config::{default_config_path, init_config, load_config, AppConfig};
use evdev::{Device, EventType, Key};
use paste::{deliver_text, notify};
use std::env;
use std::os::fd::AsRawFd;
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::str::FromStr;
use std::thread;
use std::time::Duration;
use stt::transcribe;

#[derive(Parser)]
#[command(name = "tode-voice", version, about = "Wispr Flow for Linux Wayland")]
struct Cli {
    #[arg(long, global = true, help = "Path to config.toml")]
    config: Option<PathBuf>,

    #[command(subcommand)]
    command: Option<Commands>,
}

#[derive(Subcommand)]
enum Commands {
    /// Start or stop dictation and paste result
    Toggle {
        #[arg(long, help = "Skip LLM cleanup")]
        raw: bool,
    },
    /// Transcribe an existing WAV file
    Transcribe {
        audio: PathBuf,
        #[arg(long, help = "Skip LLM cleanup")]
        raw: bool,
        #[arg(long, help = "Print text only")]
        no_paste: bool,
    },
    /// Interactive setup wizard
    Setup,
    /// Interactive app control center
    Menu,
    /// Open the graphical control center
    Gui,
    /// Show current status, active backends, and service state
    Status,
    /// Control the hold-to-talk systemd user service (start|stop|restart|enable|disable|status|logs)
    Service { action: String },
    /// Check for or install updates from GitHub Releases
    Update {
        #[arg(long, help = "Only check if an update is available")]
        check: bool,
    },
    /// Write default config.toml
    InitConfig {
        #[arg(long, help = "Overwrite existing config")]
        force: bool,
    },
    /// Check audio, STT, LLM, and Wayland paste dependencies
    Doctor,
    /// Hold-to-talk evdev daemon
    Daemon {
        #[arg(
            long,
            default_value = "KEY_RIGHTALT",
            help = "evdev key name (e.g. KEY_RIGHTALT, KEY_F9)"
        )]
        key: String,
        #[arg(long, help = "Skip LLM cleanup")]
        raw: bool,
    },
}

fn process_audio(wav_path: &Path, cfg: &AppConfig, raw: bool) -> Result<String, String> {
    let raw_text = transcribe(wav_path, &cfg.stt)?;
    if raw_text.trim().is_empty() {
        return Ok(String::new());
    }
    if raw {
        Ok(apply_dictionary(&raw_text, &cfg.dictionary))
    } else {
        clean_transcript(&raw_text, &cfg.cleanup, &cfg.dictionary)
    }
}

fn cmd_toggle(cfg_path: Option<&Path>, raw: bool) -> Result<(), String> {
    let cfg = load_config(cfg_path)?;
    if is_recording().is_none() {
        let wav_path = start_recording(&cfg.audio)?;
        if cfg.audio.play_chime {
            play_chime("start");
        }
        if cfg.paste.notify {
            notify(
                "Tode Voice",
                "Listening… run toggle again to stop.",
                "normal",
            );
        }
        println!("Recording started -> {}", wav_path.display());
        return Ok(());
    }

    let wav_path = stop_recording(Duration::from_secs(3))?;
    if cfg.audio.play_chime {
        play_chime("stop");
    }
    if cfg.paste.notify {
        notify("Tode Voice", "Transcribing…", "normal");
    }
    let final_text = process_audio(&wav_path, &cfg, raw)?;
    let status = deliver_text(&final_text, &cfg.paste)?;
    println!("[{status}] {final_text}");
    Ok(())
}

fn cmd_transcribe(
    cfg_path: Option<&Path>,
    audio: &Path,
    raw: bool,
    no_paste: bool,
) -> Result<(), String> {
    let mut cfg = load_config(cfg_path)?;
    let final_text = process_audio(audio, &cfg, raw)?;
    if no_paste {
        println!("{final_text}");
    } else {
        cfg.paste.auto_paste = cfg.paste.auto_paste && !no_paste;
        let status = deliver_text(&final_text, &cfg.paste)?;
        println!("[{status}] {final_text}");
    }
    Ok(())
}

fn cmd_init_config(cfg_path: Option<&Path>, force: bool) -> Result<(), String> {
    let path = init_config(cfg_path, force)?;
    println!("Config ready at: {}", path.display());
    Ok(())
}

fn cmd_doctor(cfg_path: Option<&Path>) -> Result<(), String> {
    let cfg = load_config(cfg_path)?;
    let resolved = cfg_path
        .map(PathBuf::from)
        .unwrap_or_else(default_config_path);
    println!(
        "Config path: {} ({})",
        resolved.display(),
        if resolved.exists() {
            "exists"
        } else {
            "using defaults"
        }
    );
    println!(
        "Audio backend: {} -> {}",
        cfg.audio.backend,
        if which(&cfg.audio.backend).is_some() {
            "OK"
        } else {
            "MISSING"
        }
    );
    println!("STT backend: {}", cfg.stt.backend);
    println!("Cleanup backend: {}", cfg.cleanup.backend);
    println!(
        "Clipboard (wl-copy): {}",
        if which("wl-copy").is_some() {
            "OK"
        } else {
            "MISSING"
        }
    );
    println!(
        "Auto-paste: ydotool={}, wtype={}",
        if which("ydotool").is_some() {
            "OK"
        } else {
            "no"
        },
        if which("wtype").is_some() { "OK" } else { "no" }
    );
    println!(
        "whisper-cli: {}",
        if which(&cfg.stt.whisper_cpp_bin).is_some() {
            "OK"
        } else {
            "no"
        }
    );
    if !cfg.stt.api_key_env.is_empty() {
        println!(
            "STT API key ({}): {}",
            cfg.stt.api_key_env,
            if env::var(&cfg.stt.api_key_env)
                .map(|v| !v.is_empty())
                .unwrap_or(false)
            {
                "set"
            } else {
                "not set"
            }
        );
    }
    if !cfg.cleanup.api_key_env.is_empty() {
        println!(
            "Cleanup API key ({}): {}",
            cfg.cleanup.api_key_env,
            if env::var(&cfg.cleanup.api_key_env)
                .map(|v| !v.is_empty())
                .unwrap_or(false)
            {
                "set"
            } else {
                "not set"
            }
        );
    }
    Ok(())
}

fn cmd_daemon(cfg_path: Option<&Path>, key_name: &str, raw: bool) -> Result<(), String> {
    let target_key = Key::from_str(key_name).map_err(|_| {
        format!("Unknown evdev key name: {key_name} (example: KEY_RIGHTALT, KEY_F9)")
    })?;

    let mut keyboards: Vec<Device> = evdev::enumerate()
        .map(|(_, dev)| dev)
        .filter(|dev| {
            dev.supported_keys()
                .map(|k| k.contains(target_key))
                .unwrap_or(false)
        })
        .collect();

    if keyboards.is_empty() {
        return Err(
            "No readable keyboard devices found. Ensure your user is in the 'input' group."
                .to_string(),
        );
    }

    for kb in &keyboards {
        let fd = kb.as_raw_fd();
        unsafe {
            let flags = libc::fcntl(fd, libc::F_GETFL);
            if flags >= 0 {
                libc::fcntl(fd, libc::F_SETFL, flags | libc::O_NONBLOCK);
            }
        }
    }

    let cfg = load_config(cfg_path)?;
    println!(
        "Listening for hold-to-talk on {key_name} across {} device(s)…",
        keyboards.len()
    );

    let mut active = false;
    loop {
        for kb in &mut keyboards {
            if let Ok(events) = kb.fetch_events() {
                for ev in events {
                    if ev.event_type() == EventType::KEY && ev.code() == target_key.code() {
                        if ev.value() == 1 && !active {
                            active = true;
                            if let Err(e) = start_recording(&cfg.audio) {
                                eprintln!("Record start error: {e}");
                                active = false;
                                continue;
                            }
                            if cfg.audio.play_chime {
                                play_chime("start");
                            }
                            if cfg.paste.notify {
                                notify("Tode Voice", "Listening…", "normal");
                            }
                        } else if ev.value() == 0 && active {
                            active = false;
                            match stop_recording(Duration::from_secs(3)) {
                                Ok(wav) => {
                                    if cfg.audio.play_chime {
                                        play_chime("stop");
                                    }
                                    match process_audio(&wav, &cfg, raw)
                                        .and_then(|t| deliver_text(&t, &cfg.paste).map(|_| ()))
                                    {
                                        Ok(()) => {}
                                        Err(e) => {
                                            notify("Tode Voice — Error", &e, "critical");
                                            eprintln!("Error: {e}");
                                        }
                                    }
                                }
                                Err(e) => eprintln!("Record stop error: {e}"),
                            }
                        }
                    }
                }
            }
        }
        thread::sleep(Duration::from_millis(15));
    }
}

fn main() -> ExitCode {
    let cli = Cli::parse();
    let cfg_path = cli.config.as_deref();

    let res = match cli.command.unwrap_or(Commands::Gui) {
        Commands::Toggle { raw } => cmd_toggle(cfg_path, raw),
        Commands::Transcribe {
            audio,
            raw,
            no_paste,
        } => cmd_transcribe(cfg_path, &audio, raw, no_paste),
        Commands::Setup => setup::run_setup(cfg_path),
        Commands::Menu => control::run_menu(cfg_path),
        Commands::Gui => gui::run(cfg_path),
        Commands::Status => control::run_status(cfg_path),
        Commands::Service { action } => control::run_service(&action),
        Commands::Update { check } => update::run_update(check),
        Commands::InitConfig { force } => cmd_init_config(cfg_path, force),
        Commands::Doctor => cmd_doctor(cfg_path),
        Commands::Daemon { key, raw } => cmd_daemon(cfg_path, &key, raw),
    };

    match res {
        Ok(()) => ExitCode::SUCCESS,
        Err(err) => {
            notify("Tode Voice — Error", &err, "critical");
            eprintln!("Error: {err}");
            ExitCode::FAILURE
        }
    }
}
