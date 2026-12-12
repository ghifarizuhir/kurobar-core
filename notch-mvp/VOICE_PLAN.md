# Voice-First Pipeline Plan (`VectorBot` Native Audio)

Rencana terstruktur untuk mengubah **AI Companion (`VectorBot`)** dari input teks/browser STT menjadi **voice-first native** di Linux & Windows menggunakan **1 OpenRouter API Key**.

---

## 1. Apa yang Dibutuhkan (Requirements & Environment)

### Kondisi Sistem Terdeteksi (Linux)
- Tersedia: `pw-record` (PipeWire native), `arecord` (ALSA), `spd-say` (Speech Dispatcher).
- Belum terpasang: `libasound2-dev` (dibutuhkan jika memakai crate Rust `cpal`/`rodio` langsung).

### Kebutuhan Teknis
1. **Input Audio (Mic Capture → WAV 16kHz Mono):**
   - **Linux:** Rekam via `pw-record` (fallback `arecord`) ke buffer/file WAV sementara + hitung RMS amplitude untuk animasi `VectorBot`.
   - **Windows (`#[cfg(target_os = "windows")]`):** `cpal` / PowerShell / WASAPI capture.
   - *(Opsional ke depan: jika `libasound2-dev` dipasang di Linux, backend bisa dipindah ke `cpal` penuh tanpa subprocess).*
2. **Speech-to-Response via OpenRouter (`input_audio`):**
   - Mengirim audio WAV (base64) ke endpoint `https://openrouter.ai/api/v1/chat/completions` dengan format `input_audio` menggunakan model audio-capable di OpenRouter (default: `google/gemini-2.0-flash-001` atau `openai/gpt-4o-audio-preview`, bisa dipilih di Settings).
   - System prompt mengarahkan model agar mengembalikan JSON terstruktur `{ "transcript": "...", "intent": "reminder|note|chat", "argument": "...", "reply": "..." }` sehingga suara Anda bisa langsung mengeksekusi aksi lokal (Notes / Reminders) atau menjawab singkat.
3. **Output Suara (TTS Playback + Barge-in):**
   - **TTS Engine:** `spd-say` (sudah ada di sistem) / `pw-play` (untuk audio file jika memakai `piper` / `edge-tts` di masa depan).
   - **Barge-in:** Handle proses playback disimpan di `VoiceRuntime` (`Arc<Mutex<Option<Child>>>`), sehingga tombol **Stop (Barge-in)** langsung menjalankan `child.kill()` secara instan.

---

## 2. Apa yang Akan Disolved (Problems Solved)

1. **WebKitGTK `SpeechRecognition` Tidak Jalan di Linux:** Diganti oleh perekaman mic OS native (`pw-record` / `arecord`).
2. **WebKitGTK `speechSynthesis` Sering Bisu:** Diganti oleh output suara OS native dari Rust (`spd-say` / `pw-play`).
3. **Animasi `VectorBot` Belum Terhubung ke Suara Asli:** Event `voice-level` dan `voice-state` menggerakkan `Listening` → `Thinking` → `Speaking` secara sinkron dengan proses rekam & playback.
4. **Barge-in Kurang Responsif:** Proses audio output dapat diputus seketika dari backend saat user menekan **Stop (Barge-in)**.

---

## 3. Parameter Keberhasilan (Acceptance Criteria)

| # | Kriteria Keberhasilan | Cara Mengukur / Verifikasi |
|---|---|---|
| **1** | **Hold-to-Talk & Click-to-Talk merekam audio valid** | Menahan tombol bicara 2–5 detik menghasilkan WAV 16kHz mono non-kosong; melepas tombol otomatis mengirim ke `Thinking`. |
| **2** | **Audio dikirim ke OpenRouter & dieksekusi** | Unit test `build_openrouter_audio_payload` lulus; tes bicara *"Remind me 10 min stretch"* berhasil menambah reminder ke SQLite + membalas singkat. |
| **3** | **Suara balasan keluar dari speaker** | Saat state `Speaking`, audio balasan terdengar jelas lewat speaker OS (tidak hanya teks). |
| **4** | **Barge-in memotong suara `< 150ms`** | Menekan **Stop (Barge-in)** saat `Speaking` langsung menghentikan suara dan mengembalikan `VectorBot` ke `Idle`. |
| **5** | **Zero regression** | `npm run check` (`0 errors`), `npm run build`, dan `cargo test --offline` seluruhnya lulus. |
