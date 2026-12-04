# Configuration Reference

`tode-voice` reads its configuration from `$XDG_CONFIG_HOME/tode-voice/config.toml` (by default `~/.config/tode-voice/config.toml`). Generate the default file with:

```bash
tode-voice init-config
```

You can also pass a custom path on any command:

```bash
tode-voice --config /path/to/config.toml toggle
```

---

## Sections

### `[audio]`
| Key | Default | Description |
| --- | --- | --- |
| `backend` | `"pw-record"` | `"auto"`, `"pw-record"` (PipeWire), `"parecord"` (PulseAudio), or `"arecord"` (ALSA) |
| `sample_rate` | `16000` | Recording sample rate in Hz |
| `device` | `""` | Optional input device name/ID; empty uses system default |
| `play_chime` | `true` | Play a subtle start/stop tone via `pw-play`, `paplay`, or `aplay` |

### `[stt]` (Speech-to-Text)
| Key | Default | Description |
| --- | --- | --- |
| `backend` | `"openai-api"` | `"whisper-cpp"`, `"faster-whisper"`, or `"openai-api"` |
| `language` | `"en"` | ISO-639-1 language code (empty string auto-detects) |
| `whisper_cpp_bin` | `"whisper-cli"` | Binary name/path for `whisper.cpp` |
| `whisper_cpp_model` | `""` | Path to a `ggml-*.bin` model file |
| `local_model` | `"small.en"` | `faster-whisper` model (`tiny.en`, `base.en`, `small.en`, `large-v3-turbo`, etc.) |
| `device` | `"auto"` | `faster-whisper` device (`"auto"`, `"cpu"`, `"cuda"`) |
| `compute_type` | `"int8"` | `faster-whisper` quantization (`"int8"`, `"float16"`, `"float32"`) |
| `api_base_url` | `"https://api.groq.com/openai/v1"` | Any OpenAI-compatible `/audio/transcriptions` base URL |
| `api_key_env` | `"GROQ_API_KEY"` | Environment variable holding the API key |
| `api_model` | `"whisper-large-v3-turbo"` | Model name sent to the STT API |

### `[cleanup]` (LLM Post-Processing)
| Key | Default | Description |
| --- | --- | --- |
| `backend` | `"ollama"` | `"ollama"`, `"openai-api"`, or `"none"` (raw transcript) |
| `system_prompt` | `""` | Custom cleanup prompt; empty uses the built-in dictation cleanup prompt |
| `ollama_base_url` | `"http://127.0.0.1:11434"` | Local Ollama server URL |
| `ollama_model` | `"qwen2.5:3b"` | Local Ollama model name |
| `api_base_url` | `"https://openrouter.ai/api/v1"` | Any OpenAI-compatible `/chat/completions` base URL |
| `api_key_env` | `"OPENROUTER_API_KEY"` | Environment variable holding the API key |
| `api_model` | `"openai/gpt-4o-mini"` | Model name sent to the cleanup API |

### `[paste]`
| Key | Default | Description |
| --- | --- | --- |
| `auto_paste` | `true` | Simulate paste after copying to Wayland clipboard |
| `tool` | `"auto"` | `"auto"`, `"ydotool"`, `"wtype"`, or `"none"` |
| `paste_shortcut` | `"auto"` | `"auto"` (detects Hyprland terminals for `Ctrl+Shift+V`), `"ctrl+v"`, or `"ctrl+shift+v"` |
| `terminal_classes` | `["kitty", "alacritty", ...]` | Window classes treated as terminals when `paste_shortcut = "auto"` |
| `restore_clipboard` | `false` | Restore previous clipboard contents after pasting |
| `notify` | `true` | Send desktop notifications via `notify-send` |

### `[dictionary]`
Case-insensitive whole-phrase replacements applied after transcription and cleanup (longest phrases matched first):

```toml
[dictionary]
"tode voice" = "Tode Voice"
"toren linux" = "Toren Linux"
```

---

## Example Setups

### 1. 100% Local Open-Source (`whisper.cpp` + `ollama`)
```toml
[stt]
backend = "whisper-cpp"
whisper_cpp_bin = "whisper-cli"
whisper_cpp_model = "/home/user/.local/share/whisper/ggml-small.en.bin"

[cleanup]
backend = "ollama"
ollama_model = "qwen2.5:3b"
```

### 2. Fast Cloud API (Groq Whisper + OpenRouter)
```toml
[stt]
backend = "openai-api"
api_base_url = "https://api.groq.com/openai/v1"
api_key_env = "GROQ_API_KEY"
api_model = "whisper-large-v3-turbo"

[cleanup]
backend = "openai-api"
api_base_url = "https://openrouter.ai/api/v1"
api_key_env = "OPENROUTER_API_KEY"
api_model = "openai/gpt-4o-mini"
```
