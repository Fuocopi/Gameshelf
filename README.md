# Gameshelf

A fast, GPU-accelerated Windows game launcher built with Rust and [`iced`](https://github.com/iced-rs/iced), designed for controller, keyboard, and mouse navigation with a clean **Night Purple** interface.

---

## Quick Start (For Testers)

> **No Rust installation required:** If you download `Gameshelf.exe` from GitHub Releases, just unzip/place the `.exe` in a folder and launch it directly.

1. Go to [**Releases**](https://github.com/Fuocopi/Gameshelf/releases) and download **`Gameshelf.exe`**.
2. Place `Gameshelf.exe` in any folder (for example `D:\Gameshelf\`) and double-click it.
   - Gameshelf is **portable**: it creates a local `data/` folder right beside `Gameshelf.exe` for your settings and cached artwork—nothing is written to `%AppData%` or installed system-wide.
3. On first launch, the **2-step Setup Wizard** will ask for your language (**English** / **Italiano**) and let you enable & link your launchers (**Steam**, **Epic Games**, **GOG**, **Ubisoft**, **EA App**, **Xbox**, and **Emulators**). You can re-run it anytime from **Settings › Setup & Data › Setup Wizard**.

---

## Giving Feedback & Reporting Bugs

- Click the **`Feedback`** button in the **bottom-left corner** of any screen inside Gameshelf—or press **`R3`** (Right Stick click) on a controller—then pick **Report a Bug** or **Share Idea / Opinion**.
- It opens a pre-filled [**GitHub Issue**](https://github.com/Fuocopi/Gameshelf/issues) in your browser containing the app version, active screen, window size, and language (zero personal files or game paths are shared).
- You can also browse or open issues directly on the [Issues tab](https://github.com/Fuocopi/Gameshelf/issues).

---

## Feature Status

### Available Now
- **First-Run Setup Wizard:** Choose language and link Steam, PC stores, or emulator auto-detection on first launch.
- **Full-Screen Settings Studio (13 Organized Categories):** Controller-first 3-column opaque settings menu with fixed-size option boxes, zero visible scrollbars, yellow **`WIP`** badges on planned items, **BOLD ALL CAPS** callouts for real pressable buttons, scoped per-submenu resets, and custom **M1** live visual previews (cover scale, zoomed corner radius loupe, spacing caliper, selection pop-out, cover shape & titles, accent cluster, animated theme viewport, display motion & fullscreen corner brackets, clock + corner radar, and wallpaper quality frame).
- **Shelves & Sort Management:** Dedicated **Shelf & Category Order** 2-column grid (`+ Create`, **`IMPORT STEAM TAGS`**, visibility toggles, reorder arrows) plus unified **Single Category Settings** (Sort, Quick Filter, Top Bar visibility, Auto-Hide **Uncategorized** when empty, and Rename/Delete for custom categories).
- **Steam & Collections Integration:** Imports locally installed Steam games, playtime, Steam Web API owned library (with optional key), and local Steam Collections as top-bar shelves, plus a built-in non-deletable **Uncategorized** shelf.
- **Game Details (`Info`, `Achievements`, `Manage game`):**
  - Localized Steam achievements viewer & rarity sorting.
  - Cover framing options (`Cover`, `Top`, `Contain`), custom cover import, and clickable **Restore store box art**.
  - Per-game Wallpaper gallery (max 5 stored per game, resolution badges, active pinned on the left, chronological append, un-resized Steam CDN artwork probe, non-Steam web wallpaper search, customizable resolution/aspect filters, and per-game **Muted Game Alerts** manager).
- **Top Bar & Universal Search:** **Settings** (`Start`) pinned on the left and **Search** (`View` / `Select`) on the right; instant search across installed and owned titles with cached covers.
- **Large Controller Keyboard (`Y` = Space):** Responsive, larger on-screen keyboard (`Y`/`△` for Space, `X`/`□` for Backspace, `B`/`○` for Back).
- **Performance & Plain-Language Steam Launch Modes:** Toggle **True Sleep Mode**, startup animation duration (`0` / `180` / `350 ms`), ambient backdrop waves, neighbor cover preload depth, and background achievement polling, plus human-readable Steam launch presets (**Fastest & Quiet**, **Quiet Only**, **Normal Steam**).
- **Clock Customization:** Toggle 24-hour format, seconds display, and choose any screen corner.
- **Controller, Keyboard & Mouse Support:** Auto-detects Xbox, PlayStation, Switch Pro, and generic gamepads (`gilrs`) with color-coded text prompts and smooth-pitched navigation sounds.
- **Bilingual UI:** Switch live between **English** and idiomatic **Italiano**.

### In Progress / Partial
- **Non-Steam Stores (`Epic Games`, `GOG`, `Ubisoft`, `EA App`, `Xbox`):** Currently scan **locally installed** games only (without achievements or unowned cloud library sync).
- **Store Account Helpers:** `Connect Epic (Legendary)` uses an experimental CLI console flow; `Connect Steam (browser)` opens the Steam account page (full owned-library sync uses the optional **Steam Web API key**).
- **Add Custom / Switch Game:** Basic shortcut adder places custom executables onto the Switch shelf (full target shelf picker & advanced launcher arguments UI planned).
- **Release Date Sort:** Basic fallback sorting currently.
- **In-Game `Hold L3 + R3` Quit Combo:** Works for custom executables and emulators only; Steam and third-party store titles are not force-closed.
- **Live Download Progress:** Triggering store installs works; a real-time **Downloads** tab/overlay is planned next (`WIP`).
- **3D Library Environment:** Interactive diorama preview is ready; the live 3D room shelf view is marked `WIP`.

### Planned / Not Yet Implemented
- **Alternative Home Layouts (`ContinueHero`, `QuickPills`):** Marked `WIP` under Display (`Carousel` is active today).
- **Controller Rumble / Haptics & Remapping.**
- **In-Game Achievement Unlock Notifications.**
- **Full Non-Steam Owned Library & Achievement Sync.**
- **Auto-Sync Store Collections & Smart Filter Presets.**
- **Save Game Backup Manager UI & Audio Visualizer.**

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
