# Design Foundation Blueprint (FigCraft + Tauri v2)

Dokumen ini memandu pembangunan **Design Foundation** di **FigCraft** berdasarkan spesifikasi [DESIGN.md](DESIGN.md), siap untuk fase desain MVP (**Notes, Reminders, Media Play, AI Usage, Battery, Bluetooth, Volume, Caps Lock**).

---

## 1. Struktur Halaman (Pages) di FigCraft

Buat 4 halaman utama di file FigCraft Anda agar rapi seperti sistem desain produksi:

1. **`00 · Foundations`** — Colors, Variables, Typography Styles, Spacing/Radius Grid, Icon Assets.
2. **`01 · Components`** — Reusable Components & Variants (Auto Layout + Variable binding).
3. **`02 · Notch States (Collapsed)`** — Mini, Idle, Media Compact, Volume Peek, Quick Peek (Battery, Bluetooth, Caps Lock), Task Banner (Reminder Due).
4. **`03 · Notch Flows (Expanded)`** — Expanded Home (Media Active & Idle Clock), Notes View, Reminders View, AI Usage Detail View.

---

## 2. Import Variables & Coloring (`tokens/figcraft-variables.dtcg.json`)

File [tokens/figcraft-variables.dtcg.json](tokens/figcraft-variables.dtcg.json) memakai format **W3C DTCG** yang kompatibel dengan fitur **Variables -> Import** di FigCraft.

- **Koleksi `color` (Mode awal: `Classic Dark`)**
  - `color.primitive.*`: `black (#000000)`, `white (#ffffff)`, `charcoal-900..700`, `blue-500 (#0a84ff)`, `green-500 (#30d158)`, `amber-500 (#ff9f0a)`, `red-500 (#ff453a)`, `ai-green (#00ff88)`, `ai-yellow (#f2ff00)`, `ai-red (#ff3f00)`.
  - `color.surface.*`: `notch`, `panel`, `sidebar`, `card (#ffffff14)`, `card-strong (#ffffff1f)`, `hover (#ffffff10)`, `selected (#ffffff26)`, `pill (#ffffff2e)`, `art-fallback`, `scrim`.
  - `color.ink.*`: `primary (#ffffff)`, `dim (#ffffffa6)`, `faint (#ffffff66)`, `on-accent (#ffffff)`.
  - `color.border.*`: `hairline (#ffffff1a)`, `input-rest (#ffffff33)`, `input-focus`.
  - `color.status.*` & `color.control.*`: `success`, `warning`, `danger`, `ai-ample`, `ai-watch`, `ai-critical`, `ai-track`, `slider-track`, `slider-fill`.
  - *(Opsional mode ke-2 setelah fondasi selesai: tambahkan mode `Instrument` dengan `corners = 4px` dan `card = transparent`, atau `Light Paper`.)*
- **Koleksi `dimension`**
  - `dimension.notch.*`: ukuran seluruh state (`96×6` hingga `520×auto`, `base-width: 560`, `ear-max: 10`, `expanded-content-width: 480`).
  - `dimension.radius.*`: `2, 3, 5, 12, 13, 14, 15, 16, 17, 19, 22, 26, 32`.
  - `dimension.space.*`: `2, 4, 6, 8, 10, 12, 14, 16, 18, 20`.
  - `dimension.component.*`: ukuran tombol, cover art (`20px`, `58px`), slider (`4px` / `7px` / `84px`), baterai (`25×12`), AI ring (`18px` / `36px`).

---

## 3. Font Styles (Buat di Panel Text Styles FigCraft)

Gunakan **Inter** untuk UI dan **IBM Plex Mono** untuk angka tabular/timer. Aktifkan *tabular figures* (`tnum`) pada style bertanda `[tnum]`:

| Style Name | Font Family | Weight | Size | Line Height | Kegunaan |
|---|---|---|---|---|---|
| `Display / Clock` | Inter | Light (300) | `40px` | `42px` (`1.05`) | Jam besar saat Expanded Idle `[tnum]` |
| `Title / Media` | Inter | SemiBold (600) | `15px` | `20px` (`1.3`) | Judul lagu / media |
| `Body / Default` | Inter | Regular (400) | `13px` | `18px` (`1.4`) | Isi Notes, input Reminder, nama artis |
| `Body / Strong` | Inter | SemiBold (600) | `13px` | `18px` (`1.35`) | Teks Quick Peek, judul Task Reminder, `ABC`/`abc` Caps Lock |
| `Pill / Action` | Inter | SemiBold (600) | `12px` | `14px` (`1.2`) | Label Pill (`OK`, `+10 min`) & Volume `%` `[tnum]` |
| `Caption / Meta` | Inter | SemiBold (600) | `11px` | `14px` (`1.3`) | Jam closed notch, nama device, timestamp player `[tnum]` |
| `Mono / Readout` | IBM Plex Mono | Medium (500) | `12px` | `16px` (`1.3`) | Sisa kuota AI / timer `[tnum]` |

---

## 4. Assets SVG (`assets/icons/`)

Semua ikon berada di `assets/icons/` dengan kanvas seragam `24×24` (`currentColor`, siap di-import ke FigCraft lalu dijadikan *Icon Component*):

- **Media:** `play.svg`, `pause.svg`, `next.svg`, `prev.svg`, `shuffle.svg`, `repeat.svg`
- **Audio & System:** `volume-high.svg`, `volume-mute.svg`, `bluetooth.svg`, `capslock.svg`, `battery-bolt.svg`
- **Tools & AI:** `notes.svg`, `bell-reminder.svg`, `sparkles-ai.svg`, `settings.svg`
- **Actions:** `check.svg`, `close.svg`

---

## 5. Daftar Reusable Components & Variants di FigCraft

Bangun komponen-komponen berikut di halaman **`01 · Components`** dengan Auto Layout + Variable binding:

1. **`NotchShell`**
   - *Properties:* `state = mini | idle | media | volume | peek | task | expanded`, `showEars = true | false`
   - *Spec:* Frame `560px` container dengan background notch terpusat di tengah atas (`radius` mengikuti `dimension.radius.*`, bahu cekung `10px`).
2. **`NotchButton`**
   - *Variants (`kind × state`):*
     - `kind=icon` (`32×32`, `34×34`, `42×42`, `46×46`; `radius=22px`): `rest` (`transparent`), `hover` (`surface.card-strong`), `pressed` (`scale 86%` + `#ffffff33`).
     - `kind=pill` (`height=26px`, `min-w=54px`, `padding=0 12px`, `radius=13px`): `tone=secondary` (`surface.pill`) vs `tone=primary` (`brand.accent`).
     - `kind=row` (`padding=8px 12px`, `radius=14px`): `rest` (`surface.card`), `hover` (`#ffffff24`).
3. **`MiniSlider`**
   - *Variants:* `mode = interactive | readonly`, `state = rest (4px track) | active (7px track)`, `value = 0..100%`.
   - *Container:* Tinggi area sentuh `16px` vertikal-tengah.
4. **`BatteryGlyph`**
   - *Variants:* `state = normal (#ffffff) | charging (#30d158 + bolt) | low (#ff453a)`
   - *Ukuran:* `25 × 12px` (`21×11` bodi `r=3.2px`, `1.8×4` ujung kanan).
5. **`StatusChip`**
   - *Variants:* `type = host-battery | bluetooth-device`
   - *Isi:* `Icon (14px)` + `[Device Name]` + `BatteryGlyph` + `Percent [tnum]`, gap `6px`.
6. **`UsageRing` (AI Usage)**
   - *Variants:* `size = closed (18px) | open (36px)`, `level = ample (#00ff88) | watch (#f2ff00) | critical (#ff3f00)`, `working = false | true` (inner spinner arc).
7. **`EqualizerBars`**
   - *Variants:* `playing = true | false` — 4 batang `3 × 14px` (`r=1.5px`, gap `2px`).
8. **`QuickPeek`** (untuk Battery, Bluetooth, Caps Lock)
   - *Layout:* `320 × 38px`, `padding=0 16px`, kiri: `[Icon 16px] + Label (13px Semibold)`, kanan: `Value (13px Semibold) + [BatteryGlyph]`.
9. **`TaskBanner`** (untuk Reminder Due)
   - *Layout:* `420 × 60px`, `padding=0 12px`, `r=26px`; kiri: lingkaran `34×34px` (`status.warning` / `brand.accent`), tengah: 2 baris teks (`Title + Subtitle`), kanan: 2 `NotchButton (pill)` (`+10 min`, `OK`).
10. **`MediaPlayerCard`**
    - *Layout:* Cover `58×58px` (`r=12px`) + 3 baris info (`Title 15px`, `Artist 13px`, `App 11px`) + `MiniSlider` dengan timestamp `42px` kiri-kanan + 5 tombol transport (`34, 42, 46, 42, 34px`).
11. **`NotesPanel` & `RemindersPanel`**
    - *Layout:* Caption header (`11px`) + `Input/Textarea` (`r=12px`, `border=input-rest -> input-focus`, `padding=7px 10px`) + daftar baris (`NotchButton kind=row`, max scroll height `168px`).
12. **`AiUsagePanel`**
    - *Layout:* Daftar tool AI (`Claude`, `Codex`, `Gemini CLI`, dll.) masing-masing dengan `UsageRing (36px)`, nama tool, persentase `[tnum]`, waktu reset, dan status sesi aktif.
