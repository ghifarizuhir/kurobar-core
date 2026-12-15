# Design System Framework & Playbook (Inventory → Build → Govern)

Panduan praktis membangun dan menginventaris **Design System** dari nol maupun dari produk yang sudah ada, menggabungkan standar industri (**UI Inventory**, **3-Tier Design Tokens / W3C DTCG**, **Atomic Design**) dengan kapabilitas native **FigCraft**.

---

## Ringkasan Alur (5 Fase)

```mermaid
flowchart LR
    P1["1. UI Inventory & Audit"] --> P2["2. Token Architecture (3-Tier)"]
    P2 --> P3["3. Atomic Component Library"]
    P3 --> P4["4. Documentation & A11y"]
    P4 --> P5["5. Governance & Code Sync"]
```

---

## Fase 1: UI Inventory & Audit (Sebelum Mendesain Ulang)

Jangan langsung membuat komponen baru. Inventaris dulu semua elemen UI yang sudah ada di aplikasi atau file desain agar tahu duplikasi dan inkonsistensi yang harus dirapikan.

### Langkah Kerja
1. **Kumpulkan Semua Elemen Eksisting**
   - Kumpulkan screenshot atau inspeksi file desain/codebase: warna, ukuran font, spacing, border radius, shadow, tombol, input, card, modal, badge, dan icon.
   - Jika sudah ada codebase, gunakan skill `impeccable` (`document` / `extract`) untuk menarik inventaris awal ke `DESIGN.md`.
   - Jika sudah ada file `.figcraft`, gunakan `inspect_document` dan `design.audit` untuk memetakan node, style, dan temuan inkonsistensi.
2. **Konsolidasi & Buang Duplikasi**
   - Kelompokkan elemen sejenis. Contoh klasik: menemukan 14 shade biru yang hampir sama atau 6 nilai `border-radius` berbeda.
   - Tentukan nilai kanonik untuk setiap kategori (misalnya skala spacing kelipatan `4px`: `4, 8, 12, 16, 24, 32`).
3. **Prioritaskan Backlog (High-Frequency / High-Impact)**
   - Mulai dari **Foundations** (color, typography, spacing, radius, elevation) lalu **High-use Atoms** (`Button`, `Input`, `Badge`, `Icon`).
   - Tunda komponen kompleks/jarang dipakai (`DatePicker`, `DataTable` lanjutan) ke iterasi berikutnya.

---

## Fase 2: Arsitektur Design Tokens (3-Layer Hierarchy)

Gunakan hierarki token 3 lapis agar tema (Light/Dark, multi-brand) mudah dikelola dan tidak rapuh saat rebrand:

| Layer | Tujuan | Contoh Penamaan | Di FigCraft |
|---|---|---|---|
| **1. Primitive (Global)** | Nilai mentah tanpa konteks | `color/gray/900: #171717`<br>`color/blue/500: #3b82f6`<br>`space/4: 16` | **Variables** (collection `Primitives`, atau import JSON/DTCG) |
| **2. Semantic (Alias)** | Makna kontekstual; **mereferensikan Primitive** | `text/primary` → `{color/gray/900}`<br>`surface/elevated` → `{color/gray/50}`<br>`interactive/primary` → `{color/blue/500}` | **Variables dengan Modes** (`Light` / `Dark`) yang memakai **alias** ke Primitives + **scopes** |
| **3. Component** *(Opsional)* | Override khusus komponen tertentu | `button/bg/primary-hover` → `{color/blue/600}` | **Variables** scoped ke komponen atau **Component Styles** |

### Aturan Penamaan Token (Best Practice)
- **Namai berdasarkan fungsi, bukan tampilan:** gunakan `text-primary` / `surface-danger`, bukan `dark-gray` / `red-500` di level semantic.
- **Satu konvensi konsisten:** pilih `kebab-case` atau `category/role/state` dan pakai di semua layer.
- **Anti-pattern yang harus dihindari:**
  - *Hardcoded hex/px* langsung di komponen.
  - *Token sprawl* (terlalu banyak token tanpa hierarki jelas).
  - *Missing Dark Mode* (lupa memetakan mode `Dark` di layer Semantic).
  - *Circular references* (token saling merujuk satu sama lain).

---

## Fase 3: Membangun Component Library (Atomic Design + FigCraft)

Bangun komponen secara bertahap: **Atoms → Molecules → Organisms → Templates**.

### Struktur Halaman di `.figcraft`
Pisahkan file atau halaman agar mudah dinavigasi:
1. `00 - Cover & Overview` (versi, status, daftar isi)
2. `01 - Foundations` (Color swatches, Type scale, Spacing, Radii, Elevation/Glass)
3. `02 - Icons & Assets`
4. `03 - Components (Atoms & Molecules)` (Button, Input, Select, Toggle, Badge, Card, Tabs)
5. `04 - Patterns & Organisms` (Navbar, Sidebar, Modal, Form layout, Empty states)
6. `05 - Screens / Playground` (pengujian komponen di konteks nyata)

### Pola Teknis di FigCraft
1. **Strict Auto Layout:** Selalu pakai Auto Layout (`flow`, `wrap`, atau `grid`) dengan `Hug` / `Fill` / `Fixed` yang tepat, serta binding token ke `padding`, `gap`, `radii`, dan `fills`.
2. **Satu Component Set per Jenis Komponen:**
   - Buat varian dengan pola penamaan `Property=Value`, misalnya:
     - `Intent=Primary, Size=Md, State=Default`
     - `Intent=Primary, Size=Md, State=Hover`
     - `Intent=Secondary, Size=Sm, State=Disabled`
   - Gabungkan menjadi satu set menggunakan `component.combineVariants` (dan `component.addVariant` untuk menambah varian baru).
3. **Component Properties (Jaga Library Tetap Ramping):**
   - Daripada membuat puluhan varian untuk teks atau ikon opsional, pakai `component.addProperty` (`text`, `boolean`, `instanceSwap`, `slot`) pada component set, lalu ikat ke layer di tiap varian dengan `component.bindProperty`.
   - Saat memakai komponen di screen, selalu buat dengan `instance.create` dan ubah propertinya via `instance.setProperties` — **jangan duplikasi layer mentah**.
4. **Pastikan Komponen Terintegrasi Penuh (Interactive States):**
   - Setiap komponen interaktif minimal punya state: `Default`, `Hover`, `Focus`, `Active/Pressed`, `Disabled`, dan `Loading/Error` (jika relevan).

---

## Fase 4: Dokumentasi, Aksesibilitas & Quality Gate

Design system gagal bukan karena kurang komponen, melainkan karena tim tidak tahu cara memakainya dengan benar.

### Checklist per Komponen
- **Anatomy & Specs:** Bagian penyusun komponen, ukuran minimum target klik, padding, dan rule truncation teks.
- **Do's & Don'ts:** Contoh penggunaan benar vs salah (mis. *jangan menumpuk dua tombol Primary berdampingan*).
- **Accessibility (a11y):**
  - Rasio kontras teks memenuhi WCAG AA (`>= 4.5:1` teks normal, `>= 3:1` teks besar/ikon UI).
  - Focus ring terlihat jelas dan keyboard navigation (`Tab`, `Enter`, `Escape`) terdokumentasi.
- **Quality Gate Otomatis di FigCraft:**
  - Konfigurasikan aturan file lewat `design.configure` (`preset`, `grid`, `radii`, `brand`).
  - Jalankan `design.audit` secara berkala untuk mendeteksi inkonsistensi spacing, radii, typography, warna, kontras, dan penamaan.
  - Perbaiki temuan otomatis dengan `design.fix` dan jadikan `design.assert` sebagai gate sebelum rilis.

---

## Fase 5: Governance, Versioning & Sinkronisasi ke Kode

Design system adalah **produk yang terus hidup**, bukan proyek sekali jadi.

1. **Semantic Versioning (`MAJOR.MINOR.PATCH`):**
   - `PATCH`: perbaikan bug visual/kontras tanpa mengubah API/nama token.
   - `MINOR`: tambah komponen baru, varian baru, atau token baru yang backwards-compatible.
   - `MAJOR`: hapus/ubah nama token atau struktur properti komponen (*breaking change* — sertakan panduan migrasi).
2. **Sinkronisasi Desain ↔ Kode:**
   - Petakan komponen FigCraft ke komponen kode menggunakan `component_mappings` dan `sync_mappings` agar nama komponen, prop/variant, dan token selalu selaras.
   - Kelola token sebagai *single source of truth* (export/import format JSON / W3C DTCG).
3. **Proses Change Request & Review:**
   - Gunakan komentar di kanvas (`comment.list`) untuk review desain sebelum varian/komponen baru dipromosikan ke library utama.
   - Pantau adopsi: berapa persen screen memakai instance dari library vs layer *detached*/hardcoded.

---

## Referensi Skill Terpasang
- `design-system-patterns` — Arsitektur token 3-layer, theming, dan pola komponen.
- `figcraft` — Operasional native FigCraft (`figcraft-cli`, MCP tools, variables/styles, `component.combineVariants`, `design.audit`).
- `impeccable` — Inventaris (`document`, `extract`) dan audit UI dari codebase.
