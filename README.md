# Gameshelf

A fast, GPU-accelerated Windows game launcher built with Rust and [`iced`](https://github.com/iced-rs/iced), designed for controller, keyboard, and mouse navigation with a clean **Night Purple** interface.

---

## Quick Start (For Testers)

1. Go to [**Releases**](https://github.com/Fuocopi/Gameshelf/releases) and download **`Gameshelf.exe`**.
2. Place `Gameshelf.exe` in any folder (for example `D:\Gameshelf\`) and double-click it.
   - Gameshelf is **portable**: it creates a local `data/` folder right beside `Gameshelf.exe` for your settings and cached artwork—nothing is written to `%AppData%` or installed system-wide.
3. On first launch, the **2-step Setup Wizard** will ask for your language (**English** / **Italiano**) and let you enable & link your launchers (**Steam**, **Epic Games**, **GOG**, **Ubisoft**, **EA App**, **Xbox**, and **Emulators**). You can re-run it anytime from **Settings › System › Run first-time setup**.

---

## Giving Feedback & Reporting Bugs

- Click the **`Feedback`** button in the **bottom-left corner** of any screen inside Gameshelf, then pick **Report a Bug** or **Share Idea / Opinion**.
- It opens a pre-filled [**GitHub Issue**](https://github.com/Fuocopi/Gameshelf/issues) in your browser containing the app version, active screen, window size, and language (zero personal files or game paths are shared).
- You can also browse or open issues directly on the [Issues tab](https://github.com/Fuocopi/Gameshelf/issues).

---

## Feature Status

### Available Now
- **First-Run Setup Wizard:** Choose language and link Steam, PC stores, or emulator auto-detection on first launch.
- **Steam & Collections Integration:** Imports locally installed Steam games, playtime, Steam Web API owned library (with optional key), and local Steam Collections as top-bar shelves, plus a built-in **Uncategorized** shelf (with an optional *Hide when empty* setting).
- **Smooth Cover Carousel & Appearance Studio:** Live-customizable cover size, aspect ratio, spacing, corner radius, focus zoom, accent color presets, and backdrop modes.
- **Game Details (`Info`, `Achievements`, `Manage game`):**
  - Localized Steam achievements viewer & rarity sorting.
  - Cover framing options (`Cover`, `Top`, `Contain`), custom cover import, and one-click restore to store artwork.
  - Per-game Wallpaper gallery (max 5 stored per game, resolution badges, active pinned on the left, chronological append, un-resized Steam CDN artwork probe with customizable resolution/aspect filters, and per-game *"Don't remind me again"* controls).
- **Universal Search:** Filter installed and owned library titles instantly with cached covers.
- **Controller, Keyboard & Mouse Support:** Auto-detects Xbox, PlayStation, Switch Pro, and generic gamepads (`gilrs`) with matching color-coded prompts and subtle navigation sounds.
- **Bilingual UI:** Switch live between **English** and **Italiano**.
- **True Sleep Mode:** Suspends rendering and releases cached textures while a launched game is running.

### In Progress / Partial
- **Non-Steam Stores (`Epic Games`, `GOG`, `Ubisoft`, `EA App`, `Xbox`):** Currently scan **locally installed** games only (without achievements or unowned cloud library sync).
- **Store Account Helpers:** `Connect Epic (Legendary)` uses an experimental CLI console flow; `Connect Steam (browser)` opens the Steam account page (actual full-library sync currently uses the optional **Steam Web API key**).
- **Add Custom / Switch Game:** Basic shortcut adder places custom executables onto the Switch shelf only (custom target shelf selection and launch arguments UI are pending).
- **Release Date Sort:** Basic fallback sorting currently.
- **In-Game `Hold L3 + R3` Quit Combo:** Works for custom executables and emulators only; Steam and third-party store titles are not force-closed.
- **Live Download Progress:** Triggering store installs works, while a real-time download progress indicator/tab is planned next.

### Planned / Not Yet Implemented
- **Alternative Home Layouts:** `ContinueHero` and `QuickPills` modes in Settings › Display (`Carousel` is active today).
- **Controller Rumble / Haptics.**
- **Full Non-Steam Owned Library & Achievement Sync.**
- **Save Game Backup Manager UI.**

---

## Building from Source

Requires the [Rust toolchain](https://rustup.rs/) (and optionally GNU/MinGW `windres` if embedding `assets/gameshelf.rc` icon on Windows):

```powershell
cargo test
cargo build --release
```
