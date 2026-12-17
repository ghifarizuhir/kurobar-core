#![allow(clippy::items_after_test_module)]

use crate::ai_usage;
use crate::platform::PlatformState;
use crate::pomodoro::{self, PomodoroAction, PomodoroCompletion, PomodoroSnapshot};
use crate::storage::{self, StorageState};
use base64::{engine::general_purpose::STANDARD as BASE64, Engine as _};
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use tauri::{AppHandle, Emitter, Manager};

pub const OPENROUTER_API_URL: &str = "https://openrouter.ai/api/v1/chat/completions";
pub const DEFAULT_MODEL: &str = "openai/gpt-4o-mini";
pub const DEFAULT_AUDIO_MODEL: &str = "google/gemini-2.5-flash-lite";

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum VoiceState {
    Idle,
    Listening,
    Thinking,
    Speaking,
    Proactive,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct VoiceReply {
    pub state: VoiceState,
    pub transcript: String,
    pub reply: String,
    pub action_taken: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub enum VoiceIntent {
    AddReminder(String),
    SaveNote(String),
    Chat(String),
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct AgentJsonResponse {
    pub transcript: String,
    pub intent: String,
    pub argument: Option<String>,
    pub reply: String,
}

pub struct VoiceRuntime {
    pub cancelled: Arc<AtomicBool>,
    pub busy: Arc<AtomicBool>,
    pub config_dir: PathBuf,
    pub rec_process: Arc<Mutex<Option<Child>>>,
    pub rec_path: Arc<Mutex<Option<PathBuf>>>,
    pub tts_process: Arc<Mutex<Option<Child>>>,
}

impl VoiceRuntime {
    pub fn new(config_dir: PathBuf) -> Self {
        Self {
            cancelled: Arc::new(AtomicBool::new(false)),
            busy: Arc::new(AtomicBool::new(false)),
            config_dir,
            rec_process: Arc::new(Mutex::new(None)),
            rec_path: Arc::new(Mutex::new(None)),
            tts_process: Arc::new(Mutex::new(None)),
        }
    }

    pub fn is_busy(&self) -> bool {
        self.busy.load(Ordering::SeqCst)
            || self.rec_path.lock().map_or(false, |guard| guard.is_some())
            || self
                .rec_process
                .lock()
                .map_or(false, |guard| guard.is_some())
            || self
                .tts_process
                .lock()
                .map_or(false, |guard| guard.is_some())
    }
}

struct VoiceBusyGuard {
    busy: Option<Arc<AtomicBool>>,
}

impl VoiceBusyGuard {
    fn arm(busy: &Arc<AtomicBool>) -> Self {
        busy.store(true, Ordering::SeqCst);
        Self {
            busy: Some(Arc::clone(busy)),
        }
    }

    fn hold(busy: Arc<AtomicBool>) -> Self {
        Self { busy: Some(busy) }
    }

    fn disarm(&mut self) {
        self.busy = None;
    }
}

impl Drop for VoiceBusyGuard {
    fn drop(&mut self) {
        if let Some(busy) = self.busy.take() {
            busy.store(false, Ordering::SeqCst);
        }
    }
}

pub fn parse_voice_intent(transcript: &str) -> VoiceIntent {
    let trimmed = transcript.trim();
    let lower = trimmed.to_lowercase();

    for prefix in ["remind me to ", "remind me ", "ingatkan saya ", "ingatkan "] {
        if lower.starts_with(prefix) {
            let rest = trimmed[prefix.len()..].trim();
            if !rest.is_empty() {
                return VoiceIntent::AddReminder(rest.to_string());
            }
        }
    }

    for prefix in ["note ", "save note ", "catat "] {
        if lower.starts_with(prefix) {
            let rest = trimmed[prefix.len()..].trim();
            if !rest.is_empty() {
                return VoiceIntent::SaveNote(rest.to_string());
            }
        }
    }

    VoiceIntent::Chat(trimmed.to_string())
}

pub fn build_openrouter_payload(model: &str, user_prompt: &str) -> serde_json::Value {
    serde_json::json!({
        "model": model,
        "messages": [
            {
                "role": "system",
                "content": "You are VectorBot, a concise, helpful desktop companion living in a Dynamic Island notch on Linux/Windows. Keep replies under 2 short sentences suitable for text-to-speech."
            },
            {
                "role": "user",
                "content": user_prompt
            }
        ],
        "max_tokens": 120
    })
}

pub fn build_openrouter_audio_payload(model: &str, wav_base64: &str) -> serde_json::Value {
    serde_json::json!({
        "model": model,
        "messages": [
            {
                "role": "system",
                "content": "You are VectorBot, a voice-first desktop assistant. Transcribe the user's audio and return ONLY valid JSON with keys: transcript (string), intent (\"reminder\" | \"note\" | \"media_control\" | \"volume_control\" | \"pomodoro_control\" | \"query_context\" | \"chat\"), argument (string or null), reply (1-2 short spoken sentences in the same language as the user). Rules for argument: reminder -> \"20 min stretch\" or \"14:30 dentist\"; note -> text to save; media_control -> \"play_pause\" | \"next\" | \"prev\" | \"shuffle\" | \"repeat\"; volume_control -> \"mute\" | \"unmute\" | \"up\" | \"down\" | \"0\"..\"100\"; pomodoro_control -> \"start\" | \"start <minutes>\" | \"pause\" | \"resume\" | \"toggle\" | \"reset\" | \"skip\" | \"status\" | \"set_preset <minutes>\" | \"set_task <label>\"; query_context -> \"reminders\" | \"notes\" | \"battery\" | \"ai_usage\" | \"media\" | \"all\"."
            },
            {
                "role": "user",
                "content": [
                    { "type": "text", "text": "Listen to this voice command and respond in JSON." },
                    { "type": "input_audio", "input_audio": { "data": wav_base64, "format": "wav" } }
                ]
            }
        ],
        "max_tokens": 240
    })
}

pub fn parse_agent_json(raw: &str) -> Option<AgentJsonResponse> {
    let trimmed = raw.trim();
    let stripped = trimmed
        .strip_prefix("```json")
        .or_else(|| trimmed.strip_prefix("```"))
        .map(|s| s.trim().trim_end_matches("```").trim())
        .unwrap_or(trimmed);
    serde_json::from_str::<AgentJsonResponse>(stripped).ok()
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PomodoroVoiceCommand {
    Start { minutes: Option<u32> },
    Pause,
    Toggle,
    Reset,
    Skip,
    SetPreset { minutes: u32 },
    SetTask { label: String },
    Status,
}

fn parse_minutes(text: &str) -> Option<u32> {
    text.split_whitespace().find_map(|token| {
        let digits: String = token.chars().take_while(|c| c.is_ascii_digit()).collect();
        if digits.is_empty() {
            None
        } else {
            digits.parse().ok()
        }
    })
}

pub fn parse_pomodoro_command(arg: &str) -> Option<PomodoroVoiceCommand> {
    let trimmed = arg.trim();
    if trimmed.is_empty() {
        return None;
    }
    let mut parts = trimmed.splitn(2, char::is_whitespace);
    let head = parts.next().unwrap_or("").to_lowercase();
    let rest = parts.next().unwrap_or("").trim();
    match head.as_str() {
        "start" | "begin" | "focus" => Some(PomodoroVoiceCommand::Start {
            minutes: parse_minutes(rest),
        }),
        "resume" | "continue" => Some(PomodoroVoiceCommand::Start { minutes: None }),
        "pause" | "stop" => Some(PomodoroVoiceCommand::Pause),
        "toggle" => Some(PomodoroVoiceCommand::Toggle),
        "reset" | "restart" => Some(PomodoroVoiceCommand::Reset),
        "skip" | "next" => Some(PomodoroVoiceCommand::Skip),
        "status" | "remaining" | "time" => Some(PomodoroVoiceCommand::Status),
        "set_preset" | "preset" => parse_minutes(rest)
            .map(|minutes| PomodoroVoiceCommand::SetPreset { minutes }),
        "set_task" | "task" | "label" => {
            if rest.is_empty() {
                None
            } else {
                Some(PomodoroVoiceCommand::SetTask {
                    label: rest.to_string(),
                })
            }
        }
        _ => None,
    }
}

pub fn pomodoro_actions_for_command(command: PomodoroVoiceCommand) -> Vec<PomodoroAction> {
    match command {
        PomodoroVoiceCommand::Start {
            minutes: Some(minutes),
        } => vec![
            PomodoroAction::SetPreset { minutes },
            PomodoroAction::Start,
        ],
        PomodoroVoiceCommand::Start { minutes: None } => vec![PomodoroAction::Start],
        PomodoroVoiceCommand::Pause => vec![PomodoroAction::Pause],
        PomodoroVoiceCommand::Toggle => vec![PomodoroAction::Toggle],
        PomodoroVoiceCommand::Reset => vec![PomodoroAction::Reset],
        PomodoroVoiceCommand::Skip => vec![PomodoroAction::Skip],
        PomodoroVoiceCommand::SetPreset { minutes } => {
            vec![PomodoroAction::SetPreset { minutes }]
        }
        PomodoroVoiceCommand::SetTask { label } => vec![PomodoroAction::SetTask { label }],
        PomodoroVoiceCommand::Status => Vec::new(),
    }
}

pub fn format_pomodoro_status(snapshot: &PomodoroSnapshot, indonesian: bool) -> String {
    use crate::pomodoro::{PomodoroPhase, PomodoroStatus};
    let phase_en = match snapshot.phase {
        PomodoroPhase::Focus => "Focus",
        PomodoroPhase::ShortBreak => "Short break",
        PomodoroPhase::LongBreak => "Long break",
    };
    let phase_id = match snapshot.phase {
        PomodoroPhase::Focus => "Fokus",
        PomodoroPhase::ShortBreak => "Istirahat pendek",
        PomodoroPhase::LongBreak => "Istirahat panjang",
    };
    if indonesian {
        match snapshot.status {
            PomodoroStatus::Running => {
                format!("{phase_id} sedang berjalan, sisa {}.", snapshot.formatted)
            }
            PomodoroStatus::Paused => format!("{phase_id} dijeda di {}.", snapshot.formatted),
            PomodoroStatus::Ready => format!("{phase_id} siap selama {}.", snapshot.formatted),
        }
    } else {
        match snapshot.status {
            PomodoroStatus::Running => {
                format!("{phase_en} is running with {} left.", snapshot.formatted)
            }
            PomodoroStatus::Paused => format!("{phase_en} is paused at {}.", snapshot.formatted),
            PomodoroStatus::Ready => format!("{phase_en} is ready for {}.", snapshot.formatted),
        }
    }
}

pub fn load_openrouter_key(config_dir: &Path) -> Option<String> {
    if let Ok(env_key) = std::env::var("OPENROUTER_API_KEY") {
        let trimmed = env_key.trim().to_string();
        if !trimmed.is_empty() {
            return Some(trimmed);
        }
    }
    let cfg_path = config_dir.join("config.json");
    if let Ok(raw) = std::fs::read_to_string(cfg_path) {
        if let Ok(val) = serde_json::from_str::<serde_json::Value>(&raw) {
            if let Some(key) = val.get("openrouter_api_key").and_then(|v| v.as_str()) {
                let trimmed = key.trim().to_string();
                if !trimmed.is_empty() {
                    return Some(trimmed);
                }
            }
        }
    }
    None
}

async fn post_openrouter(api_key: &str, body: serde_json::Value) -> Result<String, String> {
    let client = reqwest::Client::builder()
        .timeout(std::time::Duration::from_secs(25))
        .build()
        .map_err(|e| e.to_string())?;

    let resp = client
        .post(OPENROUTER_API_URL)
        .header("Authorization", format!("Bearer {api_key}"))
        .header("HTTP-Referer", "https://github.com/ghifarizuhir/kurobar-core")
        .header("X-Title", "KuroBar")
        .json(&body)
        .send()
        .await
        .map_err(|e| e.to_string())?;

    if !resp.status().is_success() {
        let status = resp.status();
        let text = resp.text().await.unwrap_or_default();
        return Err(format!("OpenRouter error {status}: {text}"));
    }

    let json: serde_json::Value = resp.json().await.map_err(|e| e.to_string())?;
    json.pointer("/choices/0/message/content")
        .and_then(|v| v.as_str())
        .map(|s| s.trim().to_string())
        .ok_or_else(|| "Empty response from OpenRouter".to_string())
}

fn kill_child_slot(slot: &Arc<Mutex<Option<Child>>>) {
    if let Ok(mut guard) = slot.lock() {
        if let Some(mut child) = guard.take() {
            let _ = child.kill();
            let _ = child.wait();
        }
    }
}

fn cancel_recording(runtime: &VoiceRuntime) {
    runtime.cancelled.store(true, Ordering::SeqCst);
    runtime.busy.store(false, Ordering::SeqCst);
    kill_child_slot(&runtime.rec_process);
    kill_child_slot(&runtime.tts_process);
    #[cfg(target_os = "windows")]
    {
        let _ = win_mci::cmd("close notchmic");
    }
    #[cfg(target_os = "linux")]
    {
        let _ = Command::new("spd-say").arg("-C").status();
    }
    let capture = runtime
        .rec_path
        .lock()
        .ok()
        .and_then(|mut guard| guard.take());
    if let Some(path) = capture {
        let _ = std::fs::remove_file(path);
    }
}

fn stop_recording_gracefully(slot: &Arc<Mutex<Option<Child>>>) {
    if let Ok(mut guard) = slot.lock() {
        if let Some(mut child) = guard.take() {
            #[cfg(unix)]
            {
                let pid = child.id().to_string();
                let _ = Command::new("kill").args(["-INT", &pid]).status();
                std::thread::sleep(std::time::Duration::from_millis(80));
            }
            #[cfg(not(unix))]
            {
                let _ = child.kill();
            }
            let _ = child.wait();
        }
    }
}

pub fn pick_neural_voice(text: &str) -> &'static str {
    let lower = format!(" {} ", text.to_lowercase());
    let id_markers = [
        " yang ", " untuk ", " saya ", " anda ", " jam ", " menit ", " sudah ",
        " pengingat ", " catatan ", " halo ", " baik ", " bisa ", " dengan ", " tidak ",
    ];
    if id_markers.iter().any(|w| lower.contains(w)) {
        "id-ID-GadisNeural"
    } else {
        "en-US-AriaNeural"
    }
}

#[cfg(target_os = "windows")]
mod win_mci {
    #[link(name = "winmm")]
    extern "system" {
        fn mciSendStringW(
            lpszCommand: *const u16,
            lpszReturnString: *mut u16,
            cchReturn: u32,
            hwndCallback: usize,
        ) -> u32;
    }

    pub fn cmd(command: &str) -> Result<(), String> {
        let wide: Vec<u16> = command.encode_utf16().chain(std::iter::once(0)).collect();
        let rc = unsafe { mciSendStringW(wide.as_ptr(), std::ptr::null_mut(), 0, 0) };
        if rc == 0 {
            Ok(())
        } else {
            Err(format!("mciSendStringW({command}) failed with code {rc}"))
        }
    }

    pub fn save_and_close(wav_path: &std::path::Path) {
        let _ = cmd("stop notchmic");
        let escaped = wav_path.to_string_lossy().replace('"', "");
        let _ = cmd(&format!("save notchmic \"{escaped}\""));
        let _ = cmd("close notchmic");
    }
}

fn wait_child_or_cancel(
    app: &AppHandle,
    tts_slot: &Arc<Mutex<Option<Child>>>,
    cancelled: &Arc<AtomicBool>,
    emits_state: bool,
    child: Child,
) {
    if let Ok(mut guard) = tts_slot.lock() {
        *guard = Some(child);
    }
    loop {
        std::thread::sleep(std::time::Duration::from_millis(80));
        if cancelled.load(Ordering::SeqCst) {
            break;
        }
        let done = {
            let mut guard = match tts_slot.lock() {
                Ok(g) => g,
                Err(_) => break,
            };
            match guard.as_mut() {
                Some(ch) => match ch.try_wait() {
                    Ok(Some(_)) | Err(_) => {
                        *guard = None;
                        true
                    }
                    Ok(None) => false,
                },
                None => true,
            }
        };
        if done {
            if emits_state && !cancelled.load(Ordering::SeqCst) {
                let _ = app.emit("voice-state", VoiceState::Idle);
            }
            break;
        }
    }
}

fn spawn_tts_playback(
    app: AppHandle,
    tts_slot: Arc<Mutex<Option<Child>>>,
    cancelled: Arc<AtomicBool>,
    busy: Arc<AtomicBool>,
    emits_state: bool,
    text: String,
) {
    kill_child_slot(&tts_slot);
    if text.trim().is_empty() {
        busy.store(false, Ordering::SeqCst);
        if emits_state {
            let _ = app.emit("voice-state", VoiceState::Idle);
        }
        return;
    }

    std::thread::spawn(move || {
        let _busy_guard = VoiceBusyGuard::hold(busy);
        let mp3_path = std::env::temp_dir().join("notch-tts-reply.mp3");
        let _ = std::fs::remove_file(&mp3_path);
        let voice = pick_neural_voice(&text);

        #[cfg(not(target_os = "windows"))]
        let edge_ok = Command::new("python3")
            .args([
                "-m",
                "edge_tts",
                "--voice",
                voice,
                "--text",
                &text,
                "--write-media",
                &mp3_path.to_string_lossy(),
            ])
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status()
            .map(|s| s.success() && mp3_path.exists())
            .unwrap_or(false);

        #[cfg(target_os = "windows")]
        let edge_ok = ["python", "python3", "py"].iter().any(|py| {
            Command::new(py)
                .args([
                    "-m",
                    "edge_tts",
                    "--voice",
                    voice,
                    "--text",
                    &text,
                    "--write-media",
                    &mp3_path.to_string_lossy(),
                ])
                .stdout(Stdio::null())
                .stderr(Stdio::null())
                .status()
                .map(|s| s.success() && mp3_path.exists())
                .unwrap_or(false)
        });

        if cancelled.load(Ordering::SeqCst) {
            let _ = std::fs::remove_file(&mp3_path);
            return;
        }

        if edge_ok {
            let player = Command::new("ffplay")
                .args([
                    "-nodisp",
                    "-autoexit",
                    "-loglevel",
                    "quiet",
                    &mp3_path.to_string_lossy(),
                ])
                .stdout(Stdio::null())
                .stderr(Stdio::null())
                .spawn();

            #[cfg(target_os = "windows")]
            let player = player.or_else(|_| {
                let escaped = mp3_path.to_string_lossy().replace('\'', "''");
                let script = format!(
                    "Add-Type -AssemblyName PresentationCore; \
                     $p = New-Object System.Windows.Media.MediaPlayer; \
                     $p.Open([Uri]::new('{escaped}')); \
                     $p.Play(); \
                     Start-Sleep -Milliseconds 250; \
                     while ($p.Position -lt $p.NaturalDuration.TimeSpan -or -not $p.NaturalDuration.HasTimeSpan) {{ \
                         Start-Sleep -Milliseconds 100; \
                         if ($p.NaturalDuration.HasTimeSpan -and $p.Position -ge $p.NaturalDuration.TimeSpan) {{ break }} \
                     }}; \
                     $p.Close()"
                );
                Command::new("powershell")
                    .args(["-NoProfile", "-Command", &script])
                    .stdout(Stdio::null())
                    .stderr(Stdio::null())
                    .spawn()
            });

            if let Ok(child) = player {
                wait_child_or_cancel(&app, &tts_slot, &cancelled, emits_state, child);
                let _ = std::fs::remove_file(&mp3_path);
                return;
            }
        }
        let _ = std::fs::remove_file(&mp3_path);

        // Fallback to OS built-in TTS if offline or ffplay unavailable
        #[cfg(target_os = "linux")]
        let fallback_res = Command::new("spd-say")
            .args(["--wait", &text])
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn();

        #[cfg(target_os = "windows")]
        let fallback_res = {
            let escaped = text.replace('\'', "''");
            let script = format!(
                "Add-Type -AssemblyName System.Speech; (New-Object System.Speech.Synthesis.SpeechSynthesizer).Speak('{escaped}')"
            );
            Command::new("powershell")
                .args(["-NoProfile", "-Command", &script])
                .stdout(Stdio::null())
                .stderr(Stdio::null())
                .spawn()
        };

        #[cfg(not(any(target_os = "linux", target_os = "windows")))]
        let fallback_res: std::io::Result<Child> = Err(std::io::Error::new(
            std::io::ErrorKind::Unsupported,
            "TTS unsupported",
        ));

        if let Ok(child) = fallback_res {
            wait_child_or_cancel(&app, &tts_slot, &cancelled, emits_state, child);
        } else if emits_state && !cancelled.load(Ordering::SeqCst) {
            let _ = app.emit("voice-state", VoiceState::Idle);
        }
    });
}

#[tauri::command]
pub fn voice_start_listening(
    app: AppHandle,
    runtime: tauri::State<VoiceRuntime>,
) -> Result<(), String> {
    runtime.cancelled.store(false, Ordering::SeqCst);
    kill_child_slot(&runtime.tts_process);
    stop_recording_gracefully(&runtime.rec_process);

    let wav_path = std::env::temp_dir().join("notch-voice-input.wav");
    let _ = std::fs::remove_file(&wav_path);

    #[cfg(target_os = "linux")]
    {
        let child = Command::new("pw-record")
            .args([
                "--rate",
                "16000",
                "--channels",
                "1",
                "--format",
                "s16",
                &wav_path.to_string_lossy(),
            ])
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .or_else(|_| {
                Command::new("arecord")
                    .args([
                        "-f",
                        "S16_LE",
                        "-r",
                        "16000",
                        "-c",
                        "1",
                        "-t",
                        "wav",
                        &wav_path.to_string_lossy(),
                    ])
                    .stdout(Stdio::null())
                    .stderr(Stdio::null())
                    .spawn()
            })
            .map_err(|e| {
                eprintln!("[PERF][VOICE] start_listening failed: {e}");
                "Couldn't start the microphone. Check your input device and try again.".to_string()
            })?;

        eprintln!(
            "[PERF][VOICE] recording_started pid={} path={}",
            child.id(),
            wav_path.display()
        );
        if let Ok(mut guard) = runtime.rec_process.lock() {
            *guard = Some(child);
        }
        if let Ok(mut pguard) = runtime.rec_path.lock() {
            *pguard = Some(wav_path);
        }
    }

    #[cfg(target_os = "windows")]
    {
        let _ = win_mci::cmd("close notchmic");
        win_mci::cmd("open new type waveaudio alias notchmic")?;
        win_mci::cmd("set notchmic time format ms bitspersample 16 channels 1 samplespersec 16000")?;
        win_mci::cmd("record notchmic")?;
        eprintln!(
            "[PERF][VOICE] recording_started mci=notchmic path={}",
            wav_path.display()
        );
        if let Ok(mut pguard) = runtime.rec_path.lock() {
            *pguard = Some(wav_path);
        }
    }

    runtime.busy.store(true, Ordering::SeqCst);
    let _ = app.emit("voice-state", VoiceState::Listening);
    Ok(())
}

#[tauri::command]
pub fn voice_cancel(app: AppHandle, runtime: tauri::State<VoiceRuntime>) -> Result<(), String> {
    cancel_recording(&runtime);
    let _ = app.emit("voice-state", VoiceState::Idle);
    Ok(())
}

#[tauri::command]
pub fn voice_stop_barge_in(
    app: AppHandle,
    runtime: tauri::State<VoiceRuntime>,
) -> Result<(), String> {
    runtime.cancelled.store(true, Ordering::SeqCst);
    kill_child_slot(&runtime.rec_process);
    kill_child_slot(&runtime.tts_process);
    #[cfg(target_os = "linux")]
    {
        let _ = Command::new("spd-say").arg("-C").status();
    }
    #[cfg(target_os = "windows")]
    {
        let _ = win_mci::cmd("close notchmic");
    }
    runtime.busy.store(false, Ordering::SeqCst);
    let _ = app.emit("voice-state", VoiceState::Idle);
    Ok(())
}

#[tauri::command]
pub async fn voice_stop_and_send(app: AppHandle) -> Result<VoiceReply, String> {
    let runtime = app.state::<VoiceRuntime>();
    runtime.cancelled.store(false, Ordering::SeqCst);
    let cancel_flag = Arc::clone(&runtime.cancelled);
    let config_dir = runtime.config_dir.clone();
    let tts_slot = Arc::clone(&runtime.tts_process);
    let busy = Arc::clone(&runtime.busy);
    let mut busy_guard = VoiceBusyGuard::arm(&busy);

    stop_recording_gracefully(&runtime.rec_process);
    let wav_path = runtime
        .rec_path
        .lock()
        .ok()
        .and_then(|mut g| g.take())
        .unwrap_or_else(|| std::env::temp_dir().join("notch-voice-input.wav"));

    #[cfg(target_os = "windows")]
    {
        win_mci::save_and_close(&wav_path);
    }

    let _ = app.emit("voice-state", VoiceState::Thinking);

    let wav_bytes = std::fs::read(&wav_path).unwrap_or_default();
    let _ = std::fs::remove_file(&wav_path);
    eprintln!("[PERF][VOICE] captured_wav_bytes={}", wav_bytes.len());

    if wav_bytes.len() <= 64 {
        let msg = "No audio was recorded. Try again.".to_string();
        eprintln!("[PERF][VOICE] abort: {msg}");
        let _ = app.emit("voice-state", VoiceState::Idle);
        return Ok(VoiceReply {
            state: VoiceState::Idle,
            transcript: String::new(),
            reply: msg,
            action_taken: Some("empty_audio".to_string()),
        });
    }

    let Some(api_key) = load_openrouter_key(&config_dir) else {
        let msg = "Add an OpenRouter API key in Settings to use voice replies.".to_string();
        let _ = app.emit("voice-state", VoiceState::Speaking);
        busy_guard.disarm();
        spawn_tts_playback(app.clone(), tts_slot, cancel_flag, busy, true, msg.clone());
        return Ok(VoiceReply {
            state: VoiceState::Speaking,
            transcript: "Voice message recorded".to_string(),
            reply: msg,
            action_taken: Some("missing_api_key".to_string()),
        });
    };

    let b64 = BASE64.encode(&wav_bytes);
    let body = build_openrouter_audio_payload(DEFAULT_AUDIO_MODEL, &b64);
    let raw_resp = match post_openrouter(&api_key, body).await {
        Ok(r) => {
            eprintln!("[PERF][VOICE] openrouter_ok len={}", r.len());
            r
        }
        Err(err) => {
            let msg = "Voice request failed. Try again.".to_string();
            eprintln!("[PERF][VOICE] openrouter_err: {err}");
            let _ = app.emit("voice-state", VoiceState::Idle);
            return Ok(VoiceReply {
                state: VoiceState::Idle,
                transcript: String::new(),
                reply: msg,
                action_taken: Some("openrouter_error".to_string()),
            });
        }
    };

    if cancel_flag.load(Ordering::SeqCst) {
        let _ = app.emit("voice-state", VoiceState::Idle);
        return Ok(VoiceReply {
            state: VoiceState::Idle,
            transcript: String::new(),
            reply: String::new(),
            action_taken: Some("cancelled".to_string()),
        });
    }

    let (transcript, reply_text, action_taken) = if let Some(parsed) = parse_agent_json(&raw_resp) {
        let (final_reply, action) = execute_agent_intent(&app, &config_dir, &parsed).await;
        (parsed.transcript, final_reply, Some(action))
    } else {
        ("Voice message".to_string(), raw_resp, Some("openrouter_audio_reply".to_string()))
    };

    let _ = app.emit("voice-state", VoiceState::Speaking);
    busy_guard.disarm();
    spawn_tts_playback(app, tts_slot, cancel_flag, busy, true, reply_text.clone());

    Ok(VoiceReply {
        state: VoiceState::Speaking,
        transcript,
        reply: reply_text,
        action_taken,
    })
}

#[tauri::command]
pub async fn voice_submit_prompt(
    app: AppHandle,
    transcript: String,
) -> Result<VoiceReply, String> {
    let runtime = app.state::<VoiceRuntime>();
    runtime.cancelled.store(false, Ordering::SeqCst);
    let cancel_flag = Arc::clone(&runtime.cancelled);
    let config_dir = runtime.config_dir.clone();
    let tts_slot = Arc::clone(&runtime.tts_process);
    let busy = Arc::clone(&runtime.busy);
    let mut busy_guard = VoiceBusyGuard::arm(&busy);

    let _ = app.emit("voice-state", VoiceState::Thinking);

    let intent = parse_voice_intent(&transcript);
    let (reply_text, action_taken) = match intent {
        VoiceIntent::AddReminder(expr) => {
            let storage = app.state::<StorageState>();
            let res = {
                let mut conn = storage.conn.lock().map_err(|e| e.to_string())?;
                storage::add_reminder_db(&mut conn, &expr, storage::now_unix())
            };
            match res {
                Ok(item) => (
                    format!("Reminder set for {}: {}.", item.formatted_due, item.title),
                    Some("reminder_added".to_string()),
                ),
                Err(err) => (
                    format!("I couldn't set that reminder. {err}"),
                    None,
                ),
            }
        }
        VoiceIntent::SaveNote(text) => {
            let storage = app.state::<StorageState>();
            {
                let mut conn = storage.conn.lock().map_err(|e| e.to_string())?;
                storage::add_note_item_db(&mut conn, &text, storage::now_unix())?;
            }
            (
                format!("Saved to your notes: {text}"),
                Some("note_saved".to_string()),
            )
        }
        VoiceIntent::Chat(prompt) => {
            if let Some(api_key) = load_openrouter_key(&config_dir) {
                let body = build_openrouter_payload(DEFAULT_MODEL, &prompt);
                match post_openrouter(&api_key, body).await {
                    Ok(answer) => (answer, Some("openrouter_reply".to_string())),
                    Err(err) => {
                        eprintln!("[PERF][VOICE] openrouter_err: {err}");
                        ("The AI service is unavailable right now. Try again shortly.".to_string(), None)
                    }
                }
            } else {
                (
                    "Add an OpenRouter API key in Settings to enable AI replies.".to_string(),
                    Some("missing_api_key".to_string()),
                )
            }
        }
    };

    if cancel_flag.load(Ordering::SeqCst) {
        let _ = app.emit("voice-state", VoiceState::Idle);
        return Ok(VoiceReply {
            state: VoiceState::Idle,
            transcript,
            reply: String::new(),
            action_taken: Some("cancelled".to_string()),
        });
    }

    let _ = app.emit("voice-state", VoiceState::Speaking);
    busy_guard.disarm();
    spawn_tts_playback(app, tts_slot, cancel_flag, busy, true, reply_text.clone());

    Ok(VoiceReply {
        state: VoiceState::Speaking,
        transcript,
        reply: reply_text,
        action_taken,
    })
}

pub fn pomodoro_completion_message(completion: &PomodoroCompletion) -> String {
    use crate::pomodoro::PomodoroPhase;
    match (completion.completed, completion.next) {
        (PomodoroPhase::Focus, PomodoroPhase::ShortBreak) => {
            "Focus session complete. Time for a short break.".to_string()
        }
        (PomodoroPhase::Focus, PomodoroPhase::LongBreak) => {
            "Focus session complete. Time for a long break.".to_string()
        }
        (PomodoroPhase::ShortBreak, PomodoroPhase::Focus) => {
            "Short break complete. Ready for the next focus session.".to_string()
        }
        (PomodoroPhase::LongBreak, PomodoroPhase::Focus) => {
            "Long break complete. Ready for the next focus session.".to_string()
        }
        _ => "Pomodoro timer complete.".to_string(),
    }
}

fn announce_proactive(app: &AppHandle, text: String) -> bool {
    let Some(runtime) = app.try_state::<VoiceRuntime>() else {
        return false;
    };
    if text.trim().is_empty() || runtime.is_busy() {
        return false;
    }
    runtime.cancelled.store(false, Ordering::SeqCst);
    runtime.busy.store(true, Ordering::SeqCst);
    let tts_slot = Arc::clone(&runtime.tts_process);
    let cancelled = Arc::clone(&runtime.cancelled);
    let busy = Arc::clone(&runtime.busy);
    spawn_tts_playback((*app).clone(), tts_slot, cancelled, busy, false, text);
    true
}

pub fn announce_pomodoro_completion(
    app: &AppHandle,
    completion: &PomodoroCompletion,
) -> bool {
    announce_proactive(app, pomodoro_completion_message(completion))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn routes_voice_intents_accurately() {
        assert_eq!(
            parse_voice_intent("Remind me to 20 min stretch"),
            VoiceIntent::AddReminder("20 min stretch".to_string())
        );
        assert_eq!(
            parse_voice_intent("catat beli kopi"),
            VoiceIntent::SaveNote("beli kopi".to_string())
        );
        assert_eq!(
            parse_voice_intent("What is on my schedule today?"),
            VoiceIntent::Chat("What is on my schedule today?".to_string())
        );
    }

    #[test]
    fn builds_openrouter_chat_and_audio_payloads() {
        let payload = build_openrouter_payload(DEFAULT_MODEL, "Hello");
        assert_eq!(payload["model"], DEFAULT_MODEL);
        assert_eq!(payload["messages"][1]["content"], "Hello");

        let audio = build_openrouter_audio_payload(DEFAULT_AUDIO_MODEL, "UklGRg==");
        assert_eq!(audio["model"], DEFAULT_AUDIO_MODEL);
        assert_eq!(audio["messages"][1]["content"][1]["type"], "input_audio");
        assert_eq!(
            audio["messages"][1]["content"][1]["input_audio"]["format"],
            "wav"
        );
        assert!(audio["messages"][0]["content"]
            .as_str()
            .unwrap()
            .contains("pomodoro_control"));
    }

    #[test]
    fn parses_pomodoro_voice_commands() {
        assert_eq!(
            parse_pomodoro_command("start"),
            Some(PomodoroVoiceCommand::Start { minutes: None })
        );
        assert_eq!(
            parse_pomodoro_command("Start 45 minutes"),
            Some(PomodoroVoiceCommand::Start { minutes: Some(45) })
        );
        assert_eq!(
            parse_pomodoro_command("resume"),
            Some(PomodoroVoiceCommand::Start { minutes: None })
        );
        assert_eq!(
            parse_pomodoro_command("pause"),
            Some(PomodoroVoiceCommand::Pause)
        );
        assert_eq!(
            parse_pomodoro_command("toggle"),
            Some(PomodoroVoiceCommand::Toggle)
        );
        assert_eq!(
            parse_pomodoro_command("reset"),
            Some(PomodoroVoiceCommand::Reset)
        );
        assert_eq!(
            parse_pomodoro_command("skip"),
            Some(PomodoroVoiceCommand::Skip)
        );
        assert_eq!(
            parse_pomodoro_command("status"),
            Some(PomodoroVoiceCommand::Status)
        );
        assert_eq!(
            parse_pomodoro_command("set_preset 50m"),
            Some(PomodoroVoiceCommand::SetPreset { minutes: 50 })
        );
        assert_eq!(
            parse_pomodoro_command("set_task Write report"),
            Some(PomodoroVoiceCommand::SetTask {
                label: "Write report".to_string()
            })
        );
        assert_eq!(parse_pomodoro_command("dance"), None);
    }

    #[test]
    fn maps_pomodoro_commands_to_actions() {
        assert_eq!(
            pomodoro_actions_for_command(PomodoroVoiceCommand::Start {
                minutes: Some(45)
            }),
            vec![
                PomodoroAction::SetPreset { minutes: 45 },
                PomodoroAction::Start
            ]
        );
        assert_eq!(
            pomodoro_actions_for_command(PomodoroVoiceCommand::Start { minutes: None }),
            vec![PomodoroAction::Start]
        );
        assert_eq!(
            pomodoro_actions_for_command(PomodoroVoiceCommand::Pause),
            vec![PomodoroAction::Pause]
        );
        assert_eq!(
            pomodoro_actions_for_command(PomodoroVoiceCommand::SetTask {
                label: "Deep work".to_string()
            }),
            vec![PomodoroAction::SetTask {
                label: "Deep work".to_string()
            }]
        );
        assert_eq!(
            pomodoro_actions_for_command(PomodoroVoiceCommand::Status),
            vec![]
        );
    }

    #[test]
    fn formats_pomodoro_status_in_english_and_indonesian() {
        use crate::pomodoro::{PomodoroPhase, PomodoroSnapshot, PomodoroStatus};

        let mut snap = PomodoroSnapshot {
            phase: PomodoroPhase::Focus,
            status: PomodoroStatus::Running,
            remaining_secs: 1453,
            total_secs: 1500,
            formatted: "24:13".to_string(),
            progress: 0.03,
            session: 1,
            sessions_before_long: 4,
            focus_mins: 25,
            short_break_mins: 5,
            task_label: "Deep work".to_string(),
        };
        assert_eq!(
            format_pomodoro_status(&snap, false),
            "Focus is running with 24:13 left."
        );
        assert_eq!(
            format_pomodoro_status(&snap, true),
            "Fokus sedang berjalan, sisa 24:13."
        );

        snap.phase = PomodoroPhase::ShortBreak;
        snap.status = PomodoroStatus::Ready;
        snap.formatted = "05:00".to_string();
        assert_eq!(
            format_pomodoro_status(&snap, false),
            "Short break is ready for 05:00."
        );
        assert_eq!(
            format_pomodoro_status(&snap, true),
            "Istirahat pendek siap selama 05:00."
        );
    }

    #[test]
    fn parses_fenced_and_raw_agent_json() {
        let raw = "```json\n{\"transcript\":\"remind me 10m tea\",\"intent\":\"reminder\",\"argument\":\"10m tea\",\"reply\":\"Okay, reminder set.\"}\n```";
        let parsed = parse_agent_json(raw).unwrap();
        assert_eq!(parsed.intent, "reminder");
        assert_eq!(parsed.argument.as_deref(), Some("10m tea"));
    }

    #[test]
    fn picks_indonesian_or_english_neural_voice() {
        assert_eq!(
            pick_neural_voice("Baik, pengingat sudah saya simpan untuk jam 16:00."),
            "id-ID-GadisNeural"
        );
        assert_eq!(
            pick_neural_voice("Your reminder is set for 4:00 PM."),
            "en-US-AriaNeural"
        );
    }

    #[test]
    fn computes_volume_targets_and_parses_new_intents() {
        assert_eq!(compute_target_volume(50, "up"), Some(60));
        assert_eq!(compute_target_volume(5, "down"), Some(0));
        assert_eq!(compute_target_volume(50, "80%"), Some(80));
        assert_eq!(compute_target_volume(50, "150"), Some(100));

        let media = parse_agent_json(
            r#"{"transcript":"next song","intent":"media_control","argument":"next","reply":"Skipping."}"#,
        )
        .unwrap();
        assert_eq!(media.intent, "media_control");
        assert_eq!(media.argument.as_deref(), Some("next"));

        let ctx = parse_agent_json(
            r#"{"transcript":"cek baterai","intent":"query_context","argument":"battery","reply":"Checking."}"#,
        )
        .unwrap();
        assert_eq!(ctx.intent, "query_context");
        assert_eq!(ctx.argument.as_deref(), Some("battery"));
    }

    #[test]
    fn formats_pomodoro_completion_messages() {
        use crate::pomodoro::{PomodoroCompletion, PomodoroPhase};

        assert_eq!(
            pomodoro_completion_message(&PomodoroCompletion {
                completed: PomodoroPhase::Focus,
                next: PomodoroPhase::ShortBreak,
            }),
            "Focus session complete. Time for a short break."
        );
        assert_eq!(
            pomodoro_completion_message(&PomodoroCompletion {
                completed: PomodoroPhase::Focus,
                next: PomodoroPhase::LongBreak,
            }),
            "Focus session complete. Time for a long break."
        );
        assert_eq!(
            pomodoro_completion_message(&PomodoroCompletion {
                completed: PomodoroPhase::ShortBreak,
                next: PomodoroPhase::Focus,
            }),
            "Short break complete. Ready for the next focus session."
        );
        assert_eq!(
            pomodoro_completion_message(&PomodoroCompletion {
                completed: PomodoroPhase::LongBreak,
                next: PomodoroPhase::Focus,
            }),
            "Long break complete. Ready for the next focus session."
        );
    }

    #[cfg(unix)]
    #[test]
    fn voice_runtime_reports_busy_while_tts_slot_or_flag_is_active() {
        let runtime = VoiceRuntime::new(std::env::temp_dir());
        assert!(!runtime.is_busy());

        let child = Command::new("sleep").arg("30").spawn().unwrap();
        *runtime.tts_process.lock().unwrap() = Some(child);
        assert!(runtime.is_busy());
        kill_child_slot(&runtime.tts_process);
        assert!(!runtime.is_busy());

        runtime.busy.store(true, Ordering::SeqCst);
        assert!(runtime.is_busy());
        runtime.busy.store(false, Ordering::SeqCst);
        assert!(!runtime.is_busy());

        *runtime.rec_path.lock().unwrap() = Some(std::env::temp_dir().join("busy.wav"));
        assert!(runtime.is_busy());
    }

    #[cfg(unix)]
    #[test]
    fn cancel_recording_kills_the_child_and_removes_the_capture() {
        let runtime = VoiceRuntime::new(std::env::temp_dir());
        let wav_path = std::env::temp_dir().join(format!(
            "kurobar-cancel-test-{}.wav",
            std::process::id()
        ));
        std::fs::write(&wav_path, b"partial capture").unwrap();
        let child = Command::new("sleep").arg("30").spawn().unwrap();
        *runtime.rec_process.lock().unwrap() = Some(child);
        *runtime.rec_path.lock().unwrap() = Some(wav_path.clone());

        cancel_recording(&runtime);

        assert!(runtime.cancelled.load(Ordering::SeqCst));
        assert!(runtime.rec_process.lock().unwrap().is_none());
        assert!(!wav_path.exists(), "partial recording must be deleted");
    }
}

pub fn compute_target_volume(current_pct: u8, arg: &str) -> Option<u8> {
    let lower = arg.trim().to_lowercase();
    if lower == "up" {
        Some(current_pct.saturating_add(10).min(100))
    } else if lower == "down" {
        Some(current_pct.saturating_sub(10))
    } else if let Ok(val) = lower.trim_end_matches('%').parse::<u8>() {
        Some(val.min(100))
    } else {
        None
    }
}

fn is_indonesian_reply(parsed: &AgentJsonResponse) -> bool {
    pick_neural_voice(&parsed.transcript) == "id-ID-GadisNeural"
        || pick_neural_voice(&parsed.reply) == "id-ID-GadisNeural"
}

fn execute_pomodoro_voice(
    app: &AppHandle,
    parsed: &AgentJsonResponse,
    arg_str: &str,
) -> (String, String) {
    let Some(command) = parse_pomodoro_command(arg_str) else {
        let reply = if is_indonesian_reply(parsed) {
            "Saya bisa memulai, menjeda, mereset, atau melewati timer Pomodoro, dan memberi tahu sisa waktunya.".to_string()
        } else {
            "I can start, pause, reset, or skip your Pomodoro timer, and tell you how much time is left.".to_string()
        };
        return (reply, "openrouter_audio_reply".to_string());
    };

    let state = app.state::<pomodoro::PomodoroState>();
    if command == PomodoroVoiceCommand::Status {
        return match pomodoro::snapshot_pomodoro(state.inner()) {
            Ok(snapshot) => (
                format_pomodoro_status(&snapshot, is_indonesian_reply(parsed)),
                "pomodoro_status".to_string(),
            ),
            Err(err) => {
                eprintln!("[PERF][VOICE] pomodoro_status_err: {err}");
                (
                    "I couldn't read the Pomodoro timer.".to_string(),
                    "openrouter_audio_reply".to_string(),
                )
            }
        };
    }

    for action in pomodoro_actions_for_command(command) {
        if let Err(err) = pomodoro::apply_pomodoro_action(app, state.inner(), action) {
            eprintln!("[PERF][VOICE] pomodoro_action_err: {err}");
            return (
                format!("I couldn't update the Pomodoro timer. {err}"),
                "openrouter_audio_reply".to_string(),
            );
        }
    }
    let reply = if parsed.reply.trim().is_empty() {
        "Done.".to_string()
    } else {
        parsed.reply.clone()
    };
    eprintln!("[PERF][VOICE] pomodoro_control arg={arg_str:?}");
    (reply, "pomodoro_controlled".to_string())
}

async fn execute_agent_intent(
    app: &AppHandle,
    config_dir: &Path,
    parsed: &AgentJsonResponse,
) -> (String, String) {
    let arg_str = parsed.argument.as_deref().unwrap_or("").trim();
    match parsed.intent.as_str() {
        "reminder" => {
            if arg_str.is_empty() {
                eprintln!("[PERF][VOICE] reminder_missing_argument");
                return (
                    "Kapan pengingat ini harus berbunyi? Sebutkan waktunya.".to_string(),
                    "openrouter_audio_reply".to_string(),
                );
            }
            let storage = app.state::<StorageState>();
            let lock_res = storage.conn.lock();
            if let Ok(mut conn) = lock_res {
                match storage::add_reminder_db(&mut conn, arg_str, storage::now_unix()) {
                    Ok(item) => {
                        eprintln!(
                            "[PERF][VOICE] reminder_added id={} due={} title={}",
                            item.id, item.formatted_due, item.title
                        );
                        return (parsed.reply.clone(), "reminder_added".to_string());
                    }
                    Err(err) => {
                        eprintln!("[PERF][VOICE] reminder_add_err arg={arg_str:?} err={err}");
                        return (
                            "Pengingat belum bisa disimpan. Coba sebutkan waktu dan kegiatannya, misalnya \"5 menit lagi minum air\".".to_string(),
                            "openrouter_audio_reply".to_string(),
                        );
                    }
                }
            }
            (parsed.reply.clone(), "openrouter_audio_reply".to_string())
        }
        "note" => {
            if !arg_str.is_empty() {
                let storage = app.state::<StorageState>();
                let lock_res = storage.conn.lock();
                if let Ok(mut conn) = lock_res {
                    if let Ok(item) = storage::add_note_item_db(&mut conn, arg_str, storage::now_unix()) {
                        eprintln!("[PERF][VOICE] note_saved id={} len={}", item.id, item.content.len());
                        return (parsed.reply.clone(), "note_saved".to_string());
                    }
                }
            }
            (parsed.reply.clone(), "openrouter_audio_reply".to_string())
        }
        "media_control" => {
            let platform = app.state::<PlatformState>();
            let res = match arg_str {
                "next" => platform.provider.media_next(),
                "prev" | "previous" => platform.provider.media_prev(),
                "shuffle" => platform.provider.media_toggle_shuffle(),
                "repeat" => platform.provider.media_toggle_repeat(),
                _ => platform.provider.media_play_pause(),
            };
            let snap = platform.provider.get_snapshot();
            let _ = app.emit("os-snapshot", &snap);
            if let Err(err) = res {
                eprintln!("[PERF][VOICE] media_err: {err}");
            } else {
                eprintln!("[PERF][VOICE] media_control={arg_str}");
            }
            (parsed.reply.clone(), "media_controlled".to_string())
        }
        "volume_control" => {
            let platform = app.state::<PlatformState>();
            let snap = platform.provider.get_snapshot();
            let lower = arg_str.to_lowercase();
            let res = if lower == "mute" {
                if !snap.volume.muted {
                    platform.provider.toggle_mute()
                } else {
                    Ok(())
                }
            } else if lower == "unmute" {
                if snap.volume.muted {
                    platform.provider.toggle_mute()
                } else {
                    Ok(())
                }
            } else if let Some(target) = compute_target_volume(snap.volume.percent, arg_str) {
                platform.provider.set_volume(target)
            } else {
                platform.provider.toggle_mute()
            };
            let updated = platform.provider.get_snapshot();
            let _ = app.emit("os-snapshot", &updated);
            if let Err(err) = res {
                eprintln!("[PERF][VOICE] volume_err: {err}");
            } else {
                eprintln!("[PERF][VOICE] volume_control={arg_str} new={}%", updated.volume.percent);
            }
            (parsed.reply.clone(), "volume_controlled".to_string())
        }
        "pomodoro_control" | "pomodoro" => execute_pomodoro_voice(app, parsed, arg_str),
        "query_context" => {
            let is_id = is_indonesian_reply(parsed);
            let target = arg_str.to_lowercase();
            let mut parts: Vec<String> = Vec::new();

            if target == "reminders" || target == "all" || target.is_empty() {
                let storage = app.state::<StorageState>();
                let items = storage
                    .conn
                    .lock()
                    .ok()
                    .and_then(|c| storage::list_reminders_db(&c, storage::now_unix()).ok())
                    .unwrap_or_default();
                if items.is_empty() {
                    parts.push(if is_id {
                        "Tidak ada pengingat aktif saat ini.".to_string()
                    } else {
                        "You have no active reminders.".to_string()
                    });
                } else {
                    let preview: Vec<String> = items
                        .iter()
                        .take(3)
                        .map(|r| format!("{} ({})", r.title, r.formatted_due))
                        .collect();
                    parts.push(if is_id {
                        format!("Ada {} pengingat: {}.", items.len(), preview.join(", "))
                    } else {
                        format!("You have {} reminders: {}.", items.len(), preview.join(", "))
                    });
                }
            }

            if target == "battery" || target == "all" {
                let snap = app.state::<PlatformState>().provider.get_snapshot();
                if snap.battery.present {
                    parts.push(if is_id {
                        format!(
                            "Baterai {} persen{}.",
                            snap.battery.percent,
                            if snap.battery.charging { " dan sedang mengisi" } else { "" }
                        )
                    } else {
                        format!(
                            "Battery is at {} percent{}.",
                            snap.battery.percent,
                            if snap.battery.charging { " and charging" } else { "" }
                        )
                    });
                }
            }

            if target == "ai_usage" || target == "all" {
                let usage = ai_usage::collect_all_ai_usage(Some(config_dir)).await;
                if let Some(first) = usage.first() {
                    parts.push(if is_id {
                        format!("Pemakaian {}: {} ({}%).", first.name, first.reset_label, first.used_percent)
                    } else {
                        format!("{} usage: {} ({}%).", first.name, first.reset_label, first.used_percent)
                    });
                }
            }

            if target == "notes" {
                let storage = app.state::<StorageState>();
                let items = storage
                    .conn
                    .lock()
                    .ok()
                    .and_then(|c| storage::list_notes_db(&c).ok())
                    .unwrap_or_default();
                parts.push(if items.is_empty() {
                    if is_id { "Catatan Anda masih kosong.".to_string() } else { "You don't have any notes yet.".to_string() }
                } else {
                    items
                        .iter()
                        .take(3)
                        .map(|n| n.content.as_str())
                        .collect::<Vec<_>>()
                        .join(". ")
                });
            }

            if target == "media" {
                let snap = app.state::<PlatformState>().provider.get_snapshot();
                parts.push(if snap.media.has_media {
                    format!("{} - {}", snap.media.title, snap.media.artist)
                } else if is_id {
                    "Tidak ada media yang sedang diputar.".to_string()
                } else {
                    "Nothing is playing right now.".to_string()
                });
            }

            let summary = if parts.is_empty() {
                parsed.reply.clone()
            } else {
                parts.join(" ")
            };
            (summary, "context_queried".to_string())
        }
        _ => (parsed.reply.clone(), "openrouter_audio_reply".to_string()),
    }
}
