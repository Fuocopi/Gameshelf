# Gameshelf

A fast, GPU-accelerated Windows game launcher built with Rust and [`iced`](https://github.com/iced-rs/iced), designed for controller, keyboard, and mouse navigation with a clean **Night Purple** interface.

---

## About This Project (AI-Built)

- **100% AI-Generated Code:** Every line of code in Gameshelf is written by an AI coding assistant rather than hand-coded.
- **My Role (Creator, Designer & Tester):** I direct the project—defining features and UX, reviewing and choosing visual mockups, testing builds (controller feel, layouts, Italian/English localization), spotting bugs, and guiding every iteration.

---

## Quick Start (For Testers)

> **No Rust installation required:** If you download `Gameshelf.exe` from GitHub Releases, just unzip/place the `.exe` in a folder and launch it directly.

1. Go to [**Releases**](https://github.com/Fuocopi/Gameshelf/releases) and download **`Gameshelf.exe`**.
2. Place `Gameshelf.exe` in any folder (for example `D:\Gameshelf\`) and double-click it.
   - Gameshelf is **portable**: it creates a local `data/` folder right beside `Gameshelf.exe` for your settings and cached artwork—nothing is written to `%AppData%` or installed system-wide.
3. On first launch, the **3-step Setup Wizard** will ask for your language (**English** / **Italiano**), let you enable & link your launchers (**Steam**, **Epic Games**, **GOG**, **Ubisoft**, **EA App**, **Xbox**, and **Emulators**), and run the **Smart PC & Emulator Scan**. You can re-run it anytime from **Settings › Setup & Data › Setup Wizard**.

---

## Giving Feedback & Reporting Bugs

- Click the **`Feedback`** button in the **bottom-left corner** of any screen inside Gameshelf—or press **`R3`** (Right Stick click) on a controller—then pick **Report a Bug** or **Share Idea / Opinion**.
- It opens a pre-filled [**GitHub Issue**](https://github.com/Fuocopi/Gameshelf/issues) in your browser containing the app version, active screen, window size, and language (zero personal files or game paths are shared).
- You can also browse or open issues directly on the [Issues tab](https://github.com/Fuocopi/Gameshelf/issues).

---

## Feature Status

### Available Now
- **First-Run Setup Wizard (3 Steps):** Choose language, link Steam/PC stores, and scan your PC & emulators with a checkbox importer on first launch.
- **Smart PC Scanner & Standalone Games:** Auto-detects standalone PC launchers & games (**osu!**, **osu!lazer**, **HoYoPlay** / Genshin Impact / Honkai: Star Rail / ZZZ / HI3, **Riot Client**, **Battle.net**, Minecraft), Steam non-Steam `shortcuts.vdf`, Start Menu / Desktop `.lnk` shortcuts, and Windows Uninstall Registry via Onboarding Step 3 and Settings.
- **16-Console Emulator Recognition & Custom `.exe` / `.lnk` Importer:** Pick any emulator `.exe` to auto-detect its console (`Switch`, `Wii U`, `3DS`, `GameCube`/`Wii`, `PS1`/`PS2`/`PSP`/`PS3`, `Xbox 360`, `GBA`, `DS`, `N64`, `RetroArch`, and more), parse emulator configs for ROM folders (prompting for the folder if none are found), and add custom executables or shortcuts to any target shelf or category.
- **Automatic Online Metadata, Covers & D1 Default Art:** Fetches game info, covers, and wallpapers for non-Steam & emulated games, extracts palettes from `.exe` icons or artwork, and renders **D1 · Editorial Collector Spine** procedural covers & wallpapers when art is unavailable—with fast parallel startup local cover decoding and zero default-art flash on games with existing local/custom covers.
- **Full-Screen Settings Studio (13 Organized Categories):** Controller-first 3-column opaque settings menu with fixed-size option boxes, zero visible scrollbars, yellow **`WIP`** badges on planned items, **BOLD ALL CAPS** callouts for real pressable buttons, animated spinner loaders + completion badges on action buttons (**`RESCAN LIBRARY`**, **`SCAN PC`**, **`IMPORT STEAM TAGS`**, **`CONNECT STEAM`**, **`CONNECT EPIC`**, **`RESTORE ALL`**), scoped per-submenu resets, and custom **M1** live visual previews (cover scale, zoomed corner radius loupe, spacing caliper, selection pop-out, cover shape & titles, accent cluster, animated theme viewport, display motion & fullscreen corner brackets, clock + corner radar, and wallpaper quality frame).
- **Shelves & Sort Management:** Dedicated **Shelf & Category Order** 2-column grid (`+ Create`, **`IMPORT STEAM TAGS`**, visibility toggles, reorder arrows) plus unified **Single Category Settings** (Sort, Quick Filter, Top Bar visibility, Auto-Hide **Uncategorized** when empty, and Rename/Delete for custom categories).
- **Steam & Collections Integration:** Imports locally installed Steam games, playtime, Steam Web API owned library (with optional key), and local Steam Collections as top-bar shelves, plus a built-in non-deletable **Uncategorized** shelf.
- **Game Details (`Info`, `Achievements`, `Manage game`):**
  - Localized Steam achievements viewer & rarity sorting.
  - Cover framing presets (`Cover`, `Top`, `Contain`), **Cover Zoom & Pan** (`X` or **`ZOOM / PAN`** unlocks direct mouse drag/scroll plus controller stick zoom, D-Pad pan, and `Y` reset—strictly locked when inactive), custom cover import, and clickable **Restore store box art**.
  - Per-game Wallpaper gallery (max 5 stored per game, resolution badges, active pinned on the left, chronological append, un-resized Steam CDN artwork probe, non-Steam web wallpaper search, customizable resolution/aspect filters, and per-game **Muted Game Alerts** manager).
- **Top Bar & Universal Search:** **Settings** (`Start`) pinned on the left and **Search** (`View` / `Select`) on the right; instant search across installed and owned titles with cached covers.
- **Large Controller Keyboard (`Y` = Space):** Responsive, larger on-screen keyboard (`Y`/`△` for Space, `X`/`□` for Backspace, `B`/`○` for Back); moving down into the bottom action row always focuses **`DONE`** first.
- **Performance & Plain-Language Steam Launch Modes:** Toggle **True Sleep Mode**, startup animation duration (`0` / `180` / `350 ms`), ambient backdrop waves, neighbor cover preload depth, and background achievement polling, plus human-readable Steam launch presets (**Fastest & Quiet**, **Quiet Only**, **Normal Steam**).
- **Clock Customization (6 Styles):** Choose between **6 HUD clock styles** (`Plain`, `Pill`, `Glass Card`, `Mono Tech`, `Editorial Split`, `Accent Pulse`), toggle 24-hour format, reliable 1-second seconds display, date format, clock size, and any screen corner.
- **Controller, Keyboard & Mouse Support:** Auto-detects Xbox, PlayStation, Switch Pro, and generic gamepads (`gilrs`) with color-coded text prompts and smooth-pitched navigation sounds.
- **Bilingual UI:** Switch live between **English** and idiomatic **Italiano**.

### In Progress / Partial
- **Non-Steam Stores (`Epic Games`, `GOG`, `Ubisoft`, `EA App`, `Xbox`):** Currently scan **locally installed** games only (without achievements or unowned cloud library sync).
- **Store Account Helpers:** `Connect Epic (Legendary)` uses an experimental CLI console flow; `Connect Steam (browser)` opens the Steam account page (full owned-library sync uses the optional **Steam Web API key**).
- **Release Date Sort:** Basic fallback sorting currently.
- **In-Game `Hold L3 + R3` Quit Combo:** Works for custom executables and emulators only; Steam and third-party store titles are not force-closed.
- **3D Real-Library Environment:** Interactive diorama preview is ready; the live 3D room shelf view is currently in building (`WIP`).

### Planned / Currently in Building (`WIP`)
- **Real-Time Downloads Progress & Section:** Live download progress indicator and dedicated **Downloads** section.
- **Startup Shelf Selection:** Choose which shelf/category opens automatically when starting Gameshelf.
- **Per-Option Performance Impact Labels:** Optional system toggle under **Settings › Performance & Launch** displaying a Low / Medium / High GPU, CPU, and RAM impact badge on every setting option.
- **Automatic Library Scan Schedule:** Background/scheduled library rescans.
- **Controller Overrides, Deadzone & Rumble / Haptics:** Force Xbox/PlayStation/Switch button prompts, tune stick deadzone, enable controller vibration, and add remapping.
- **UI Sound Packs:** Switchable controller/UI sound themes (plus optional audio visualizer).
- **In-Game Achievement Pop-Ups:** Live corner notifications when unlocking achievements while playing.
- **Library Backup & Save Game Manager:** Export/restore Gameshelf settings, custom categories, artwork, and game save folders.
- **Alternative Home Layouts (`ContinueHero`, `QuickPills`):** Selectable home views under Display (`Carousel` is active today).
- **Full Non-Steam Owned Library & Achievement Sync:** Cloud library and achievements across Epic, GOG, Ubisoft, EA App, and Xbox.
- **Auto-Sync Store Collections & Smart Filter Presets.**

---

## Building from Source (Developers Only)

### Installing Rust on Windows
1. **Easy script:** Double-click [`install-rust.bat`](install-rust.bat) in this repo—it checks for Cargo, installs Rustup via `winget` (or opens the official `rustup-init.exe` download), and prompts you cleanly.
2. **Or via PowerShell / terminal:**
   ```powershell
   winget install --id Rustlang.Rustup -e --source winget
   ```
   Or download `rustup-init.exe` directly from [rustup.rs](https://rustup.rs/).
3. **C++ Build Tools (required on Windows):** Install [Visual Studio Build Tools](https://visualstudio.microsoft.com/visual-cpp-build-tools/) and check **"Desktop development with C++"**.

### Running Tests & Building
Open a new terminal in the repository folder and run:

```powershell
cargo test
cargo build --release
```

The release executable will be built at `target\release\gameshelf.exe`.
