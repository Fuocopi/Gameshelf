# Gameshelf

A fast, GPU-accelerated Windows game launcher built with Rust and [`iced`](https://github.com/iced-rs/iced), designed for controller, keyboard, and mouse navigation with a clean **Night Purple** interface.

---

## About This Project (AI-Built)

- **100% AI-Generated Code:** Every line of code in Gameshelf is written by an AI coding assistant rather than hand-coded.
- **My Role (Creator, Designer & Tester):** I direct the project—defining features and UX, reviewing and choosing visual mockups, testing builds (controller feel, layouts, Italian/English localization), spotting bugs, and guiding every iteration.

---

## Quick Start (End Users — No Rust Needed!)

> **No Rust, compilers, or developer tools required:** Download `Gameshelf.exe` directly from [GitHub Releases](https://github.com/Fuocopi/Gameshelf/releases), place it in any folder, and double-click to play. **Only follow the "Building from Source" section at the bottom if you want to modify or compile the source code yourself.**

1. Go to [**Releases**](https://github.com/Fuocopi/Gameshelf/releases) and download **`Gameshelf.exe`**.
2. Place `Gameshelf.exe` in any folder (for example `D:\Gameshelf`) and double-click it.
   - Gameshelf automatically creates and stores your user data (`config.json`, covers, wallpapers, playtime, logs) cleanly in **`%LOCALAPPDATA%\GameshelfData`** so Downloads/Desktop stays clutter-free (pass `--portable` or place an empty `portable.txt` next to `Gameshelf.exe` if you want a local `data/` folder instead).
   - You can cleanly uninstall anytime from **Settings › Setup & Data › `UNINSTALL`**, choosing whether to keep `GameshelfData` or delete everything.
3. On first launch, the **3-step Setup Wizard** will ask for your language (**English** / **Italiano**), let you enable & link your launchers (**Steam**, **Epic Games**, **GOG**, **Ubisoft**, **EA App**, **Xbox**, and **Emulators**), and run the **Smart PC & Emulator Scan**. You can re-run it anytime from **Settings › Setup & Data › Setup Wizard**.

> **Developer Edition (`Gameshelf-Developer.exe`):** Every release also includes **`Gameshelf-Developer.exe`**—no compiling or Rust needed. Download it from [Releases](https://github.com/Fuocopi/Gameshelf/releases) and press **`Ctrl+Shift+D`** anywhere (or open **Settings › Advanced › Developer Mode**) to launch the Developer Tools window (`Event Console`, `Steam Trace`, `Test Explorer`, `Performance`, and `Simulation`). Pass `--developer` or create an empty `Gameshelf.developer` file beside the `.exe` to start with Developer Mode enabled automatically.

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
- **Full-Screen Settings Studio (14 Organized Categories):** Controller-first 3-column opaque settings menu with fixed-size option boxes, zero visible scrollbars, yellow **`WIP`** badges on planned items, **BOLD ALL CAPS** callouts for real pressable buttons, animated spinner loaders + completion badges on action buttons, scoped per-submenu resets, **M1** live visual previews, **Default Startup Shelf**, **Auto-Scan Schedule**, **UI Sound Packs** (`Aero`, `Console`, `Minimal`, `Retro`), and a dedicated **Achievements** category.
- **Library history and launcher detection** keep previously installed games available for lookup. When a supported launcher is missing, Gameshelf offers setup and can remember the pending game. A saved title does not guarantee current account access.
- **Switch Library Opaque Intro & PN3 Patch Notes Timeline:** Solid opaque Night Purple radial Switch-style startup reveal (`1100 ms` default, shields cover warming behind it) plus a structured **Patch Notes** timeline modal shown automatically after version updates or from **Settings › Setup & Data › `PATCH NOTES`**.
- **Dedicated Achievement Controls & Live Sync:** Customize in-game toast corner, display duration (`2s–10s`), rarity glow intensity (`Off / Standard / Bright`), sound chime, rarity/description/progress bar toggles, pinned limit (`1–5`), default Details sort/filter, live RetroAchievements / GOG / Xbox polling in **Now Playing Hub**, and RetroAchievements/OpenXBL credentials under **Settings › Achievements**.
- **Per-Option Performance Impact Badges & GitHub Feedback Inbox:** Optional GPU/RAM cost tags in **Performance & Launch**, plus an interactive GitHub issue tracker & Feedback composer inside Settings.
- **Shelves & Sort Management:** Dedicated **Shelf & Category Order** 2-column grid (`+ Create`, **`IMPORT STEAM TAGS`**, visibility toggles, reorder arrows) plus unified **Single Category Settings** (Sort, Quick Filter, Top Bar visibility, Auto-Hide **Uncategorized** when empty, and Rename/Delete for custom categories).
- **Steam & Collections Integration:** Imports locally installed Steam games, playtime, Steam Web API owned library (with optional key), and local Steam Collections as top-bar shelves, plus a built-in non-deletable **Uncategorized** shelf.
- **Game Details (`Info`, `Achievements`, `Manage game`):**
  - Localized achievements viewer (`Steam`, `GOG`, `Xbox`, `RetroAchievements`) & rarity sorting.
  - Cover framing presets (`Cover`, `Top`, `Contain`), **Cover Zoom & Pan** (`X` or **`ZOOM / PAN`** unlocks direct mouse drag/scroll plus controller stick zoom, D-Pad pan, and `Y` reset—strictly locked when inactive), custom cover import, clickable **Restore store box art**, and **`REMOVE FROM LIBRARY`** for uninstalled entries.
  - Per-game Wallpaper gallery (max 5 stored per game, resolution badges, active pinned on the left, chronological append, un-resized Steam CDN artwork probe, non-Steam web wallpaper search, customizable resolution/aspect filters, and per-game **Muted Game Alerts** manager).
- **Top Bar & Universal Search:** Centered `48 px` bar with **Settings** (`Start`) on the left and **Search** (`View` / `Select`) on the right; instant search across installed and owned titles with cached covers.
- **Large Controller Keyboard (`Y` = Space):** Responsive, larger on-screen keyboard (`Y`/`△` for Space, `X`/`□` for Backspace, `B`/`○` for Back); moving down into the bottom action row always focuses **`DONE`** first.
- **Performance & Plain-Language Steam Launch Modes:** Toggle **True Sleep Mode**, Switch splash duration (`0` / `650` / `1100 ms`), ambient backdrop waves, neighbor cover preload depth, and background achievement polling, plus human-readable Steam launch presets (**Fastest & Quiet**, **Quiet Only**, **Normal Steam**).
- **Clock Customization (6 Styles):** Choose between **6 HUD clock styles** (`Plain`, `Pill`, `Glass Card`, `Mono Tech`, `Editorial Split`, `Accent Pulse`), toggle 24-hour format, reliable 1-second seconds display, date format, clock size, and any screen corner.
- **Controller, Keyboard & Mouse Support:** Auto-detects Xbox, PlayStation, Switch Pro, and generic gamepads (`gilrs`) with color-coded text prompts, customizable deadzone/rumble/remap presets, and Switch/Power exit menu.
- **Bilingual UI:** Switch live between **English** and idiomatic **Italiano**.

### In Progress / Partial
- **Emulator files** can be restored by placing the game back in a configured folder and rescanning. Automatic acquisition is unavailable.
- **3D Real-Library Environment:** Interactive diorama preview is ready; the live 3D room shelf view is currently in building (`WIP`).

### Local library and account protection

Start `Gameshelf.exe --offline` or create an empty `Gameshelf.offline` beside the executable and restart. Search, cached details, local scans and launch selection work offline. Games and storefronts can still need their own connection. Remove the marker and reopen normally for online features.

Gameshelf protects the five settings keys and saved Epic and GOG sessions with Windows DPAPI on first use. Keep the same Windows account when moving a profile. Keep backups private. The local Epic and GOG connector setup also uses a protected `Gameshelf.clients` file beside the executable. This file stays outside Git. See [M2 verification and developer setup](docs/M2.md) for limitations, diagnostics and the request inventory.

Epic installation goes through the registered Epic client. For Epic removal Gameshelf opens the Epic library. For GOG removal it opens Windows Installed apps. Finish removal there, then rescan.

### Library discovery and launcher handoffs

Gameshelf keeps different stores and product IDs separate even when titles match. For local games, select a missing entry to choose a replacement executable. **Remove from Library** removes its registration and leaves the files intact. For emulators, use configured ROM folders or add a folder in Settings. A detected ROM still needs a compatible emulator. Steam catalog DLC appears with its parent game when the local metadata identifies the relationship. Ownership and installation of that DLC are unverified.

When a store offers **Open Launcher**, finish installation and choose the destination there, then rescan. The Downloads reminder can be dismissed without canceling anything in the other launcher. Live per-game progress is available for Steam. See [M3 verification and remaining checks](docs/M3.md).

### Install and track Steam games

Open a game you own, choose a Steam library and shortcuts, then select **INSTALL**. Keep the Steam desktop client signed in. All Steam installations use that client. Linking a Steam library in Gameshelf is optional. Gameshelf asks Steam to install the game in the background. Use **STEAM** if the client needs a separate confirmation or the request remains unconfirmed. Always check the selected location in Steam’s own dialog.

Open **Downloads & Installs** with **F3**, the top-right download button or the left trigger (**LT / L2 / ZL**). Use the directional pad to select a game. The buttons on the card show the actions available in its current state.

- **Live progress** shows downloaded bytes, total transfer size and percentage. Speed, peak and estimated transfer time use changes in Steam’s counters. Unpacking, verification and finishing can continue after the transfer reaches 100%.
- **PAUSE ALL STEAM DOWNLOADS** and **RESUME ALL STEAM DOWNLOADS** affect the Steam desktop queue, including other games. Use **MANAGE IN STEAM** to change an individual download that Steam has already accepted.
- **QUEUE** holds subsequent installs in Gameshelf while it is running. Pause, reorder or cancel waiting games before Steam takes over. Keep Gameshelf running and Steam signed in to start the next waiting install. Exiting Gameshelf clears unsent requests. Steam keeps any downloads it already accepted.
- **PLAY** appears after Steam reports a complete install and the game folder contains files. Gameshelf refreshes the library and creates the requested shortcuts at this point. Keep Gameshelf open for shortcut creation. Recently completed items keep the final download size. When the app reopens, it can recover up to ten entries from the last day of Steam logs if the games are still installed.

Desktop commands depend on the Steam client version. Gameshelf requests per-game progress about once a second during active transfers, including on the shelf and after switching applications. Slow or missing replies cause it to back off. After three seconds without new data it shows **Updating** and clears the speed and time estimate. After ten seconds it reports limited updates. It keeps the last confirmed counters until fresh data arrives. The install size shown before downloading is a storage estimate and can differ from the transfer size.

**UNINSTALL** on a completed Steam download asks for confirmation. Gameshelf asks Steam to remove the selected installation and checks that its manifest disappears before updating the shelf. The game remains in the library.

To measure locally, start the Windows build with `--trace-downloads` in a writable folder, or put an empty `Gameshelf.trace-downloads` beside it for the duration of a test. The optional TSV records numeric Steam app IDs, timings, queue events, counters and window categories. It excludes window titles, account information and raw log lines. See [the Windows test notes](docs/Steam-M1.md).

### Planned / Currently in Building (`WIP`)
- **Library Backup & Save Game Manager:** Export/restore Gameshelf settings, custom categories, artwork, and game save folders.
- **Alternative Home Layouts (`ContinueHero`, `QuickPills`):** Selectable home views under Display (`Carousel` is active today).
- **Auto-Sync Store Collections & Smart Filter Presets.**

---

## Building from Source (Developers / Contributors Only)

> Regular players do **not** need Rust or Visual Studio—download the compiled **`Gameshelf.exe`** from [GitHub Releases](https://github.com/Fuocopi/Gameshelf/releases) above.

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

### Local M4 builds

Open **Settings → Advanced → Troubleshooting** to preview or save a local diagnostic summary. In the optional developer build, enable **Developer Mode** there and press **Ctrl+Shift+D**. Performance shows the selected game's ready, pending and missing achievement icons while Details or Now Playing is open.

Open **Steam trace** in Developer Tools to watch the next download click for the selected Steam game or follow a transfer in progress. **Reunion replay** works offline. It shows the recorded update intervals without starting Steam or changing the download queue.

The standard build includes the game information and achievement fixes. Build the developer edition with `cargo build --release --locked --all-features`. Cargo uses the same executable path for both editions, so keep a copy before switching. See [M4 diagnostics and verification](docs/M4.md) for the Reunion regression replay, automated checks and live-test limits.

### Epic Games on Windows

Select an Epic title and choose Download. If the launcher is missing, GameShelf offers WinGet setup or the official Epic download page. The game stays in Downloads across restarts. After signing in, choose Continue and Open Epic. If Epic shows its library, select the game there. Epic handles the transfer, disk choices and removal. GameShelf checks the classic and preview installation records before showing Play.

See [M5 setup, verification and feature suggestions](docs/M5.md) for what was tested and what remains open.

### Idle power use

GameShelf requests a low-power graphics adapter during startup and keeps GPU acceleration and antialiasing enabled. An explicit `WGPU_POWER_PREF` takes precedence. The temporary preference is removed before Steam prewarming or game launch.

Ambient motion pauses on focus loss or after four seconds without input. Interacting with the launcher resumes it. Downloads and achievement updates continue on their own schedules. Run `./tools/Test-Idle.ps1 -Scenario Library` in PowerShell to sample the standard build with two synthetic games and a separate offline profile. The result uses one logical CPU as 100%.
