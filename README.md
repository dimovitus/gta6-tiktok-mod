# GTA VI Tik-Tok Phone Mod (VODKA + VISE)

Adds a working **Tik-Tok** app icon to the in-game GTA VI smartphone home screen and renders the real, live TikTok web app (`https://www.tiktok.com/foryou`) **directly onto the 3D phone screen** (`512×1024` D3D12 texture) with **zero camera drift**, 60 FPS playback, audio, and Google/TikTok login.

---

## Quick Install (For Beginners — No Coding Required)

### Requirements
- **VODKA + VISE v0.5.0** (with `plugins\vise-luau.asi` enabled)
- **Windows 10 / 11** (Microsoft Edge WebView2 Runtime is already built into Windows)

### Step-by-Step Installation
1. **Download the ZIP:**
   Go to [**Releases**](https://github.com/dimovitus/gta6-tiktok-mod/releases/latest) and download **`gta6-tiktok-mod-v0.5.0.zip`**.
2. **Close the game** if it is running.
3. **Extract the ZIP into your VODKA folder** (the folder that contains `vodka.exe`, e.g. `...\vodka\target\release\`):
   - Make sure the folders merge so you end up with:
     - `mods\vodka_tiktok.dll`
     - `scripts\tiktok.luau`
     - `scripts\tiktok\icon.png`
4. **Launch the game**, open your in-game phone, and select the **Tik-Tok** icon!

---

## Controls

### In-Phone 3D Mode (Default)
- **Up / Down Arrow** — Next / Previous video
- **Space** — Play / Pause
- **M** — Mute / Unmute audio
- **Backspace** — Close Tik-Tok and return to the phone home screen

### Interactive Mouse & Keyboard Mode (Login, Search, Comments)
- **F11** — Toggle mouse & keyboard control
  - Hover over the top-center pill (`←`, `↻`, `Войти`, `🔇`, `✕`) and click **`Войти`** to open the TikTok / Google login page.
  - Your login session is saved automatically in `%LOCALAPPDATA%\VodkaTikTok\WebView2`.
- **Esc** or **F11** — Return to 3D phone mode

---

## Troubleshooting
- **Tik-Tok icon does not appear on the phone:**
  Check that `scripts\tiktok.luau` and `scripts\tiktok\icon.png` are inside your `scripts\` folder and that `plugins\vise-luau.asi` is loaded in `vise.log`.
- **No sound or login doesn't save:**
  Make sure `mods\vodka_tiktok.dll` is inside the `mods\` folder next to `vodka.exe` and check `%LOCALAPPDATA%\VodkaTikTok\debug.log`.

---

## How It Works (Technical Overview)
1. **In-Game Phone Shortcut ([`luau/tiktok.luau`](luau/tiktok.luau) + [`assets/icon.png`](assets/icon.png)):** Registers the `Tik-Tok` app on the native GTA VI phone grid (`vise.gameui.phone.app_add`) and sends open/close IPC events.
2. **Off-Screen WebView2 + WGC SharedRing ([`src/webview.rs`](src/webview.rs), [`src/capture.rs`](src/capture.rs)):** Hosts Edge WebView2 (`540×960`, `9:16`) in a non-activating `HWND_BOTTOM` window and captures frames via `Windows.Graphics.Capture` into an 8-slot D3D11→D3D12 `SharedRing`.
3. **In-Engine D3D12 `phone_rt` Hook ([`src/d3d12_hook.rs`](src/d3d12_hook.rs)):** Hooks `ID3D12Device` / `ID3D12CommandQueue` / `ID3D12GraphicsCommandList` (Agility SDK `1.620.2`, `LARP_DEFER_LISTS=1`, Streamline DLSS-G compatible) and blits WebView2 frames straight into GTA VI's `phone_rt` texture at 60+ FPS.

## Build from Source
```powershell
cargo test
cargo build --release
powershell -NoProfile -ExecutionPolicy Bypass -File .\install.ps1
```
Edit `$VodkaRelease` in [`install.ps1`](install.ps1) if your VODKA `target\release` folder is in a different location.
