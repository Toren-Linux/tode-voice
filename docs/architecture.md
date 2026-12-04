# Architecture & Troubleshooting

## Pipeline Overview

```text
Trigger (toggle shortcut or evdev hold-to-talk daemon)
  └─▶ audio::start_recording()  ──▶ pw-record / parecord / arecord (16 kHz mono WAV)
  └─▶ audio::play_chime("start")
       ... user speaks ...
  └─▶ audio::stop_recording()   ──▶ SIGINT + wait
  └─▶ audio::play_chime("stop")
  └─▶ stt::transcribe()         ──▶ whisper.cpp | faster-whisper | OpenAI-compatible API
  └─▶ cleanup::clean_transcript()
        ├─▶ LLM cleanup         ──▶ ollama | OpenAI-compatible API | none
        └─▶ apply_dictionary()  ──▶ [dictionary] replacements
  └─▶ paste::deliver_text()     ──▶ wl-copy + ydotool/wtype + notify-send
```

## GUI and Desktop Launcher

`tode-voice gui` opens the standalone GUI control center in its own window, with no terminal attached. It exposes the control-center actions such as setup, service control, and updates.

The launcher shipped with Tode Voice is `desktop/tode-voice.desktop`; `scripts/install.sh` copies it to `~/.local/share/applications/tode-voice.desktop`. It starts the GUI directly:

```ini
Exec=tode-voice gui
Terminal=false
```

Because `Terminal=false` is set, clicking **Tode Voice** in the application menu opens the standalone window instead of spawning a terminal. For a terminal-based workflow, use `tode-voice menu`.

## Module Layout

| File | Responsibility |
| --- | --- |
| `src/main.rs` | CLI (`clap`), subcommand dispatch (including `gui`), `evdev` hold-to-talk daemon loop |
| `src/config.rs` | XDG paths, TOML loading, defaults, `init-config` |
| `src/audio.rs` | Recorder process lifecycle, PID tracking, WAV chime synthesis |
| `src/stt.rs` | `whisper-cpp`, `faster-whisper`, and multipart `openai-api` STT |
| `src/cleanup.rs` | Ollama / OpenAI-compatible LLM cleanup and `[dictionary]` regex pass |
| `src/paste.rs` | `wl-copy`/`wl-paste`, `ydotool`/`wtype`, terminal detection, notifications |

## Troubleshooting

- **The app-menu entry opens a terminal or nothing happens:**
  Re-run the installer, or copy `desktop/tode-voice.desktop` into `~/.local/share/applications/`, so the entry uses `Exec=tode-voice gui` with `Terminal=false`.
- **Run diagnostics first:**
  ```bash
  tode-voice doctor
  ```
- **Auto-paste does not trigger on GNOME Wayland:**
  `wtype` is unsupported on GNOME Mutter. Install `ydotool` and ensure `ydotoold` is running; without it, `tode-voice` still copies the text to your Wayland clipboard.
- **`evdev` daemon reports no readable keyboard devices:**
  Add your user to the `input` group and re-login:
  ```bash
  sudo usermod -aG input "$USER"
  ```
- **Systemd user service cannot access Wayland clipboard or notifications:**
  Import your session environment and restart the service:
  ```bash
  systemctl --user import-environment WAYLAND_DISPLAY XDG_RUNTIME_DIR
  systemctl --user restart tode-voice.service
  ```
