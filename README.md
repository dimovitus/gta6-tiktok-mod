# GTA VI Tik-Tok Phone Mod (VODKA + VISE)

Adds a **Tik-Tok** app icon to the in-game GTA VI smartphone home screen and renders the real interactive TikTok web app (`https://www.tiktok.com/foryou`) **directly into GTA VI's 3D phone screen D3D12 render target** (`512×1024`, `DXGI_FORMAT_R8G8B8A8_UNORM_SRGB`) with **zero camera drift**, 60 FPS playback, audio, and persistent Google / TikTok login.

## How It Works
1. **In-Game Phone Shortcut ([`luau/tiktok.luau`](luau/tiktok.luau) + [`assets/icon.png`](assets/icon.png))**
   - Loaded automatically by VISE (`vise-luau.asi`).
   - Registers the `Tik-Tok` app icon on the native GTA VI phone grid (`vise.gameui.phone.app_add`) and sends phone open/close/app-launch IPC events.
2. **Off-Screen WebView2 + WGC SharedRing ([`src/webview.rs`](src/webview.rs), [`src/capture.rs`](src/capture.rs))**
   - Hosts Edge WebView2 (`ICoreWebView2CompositionController`) at `540×960` (`9:16`) in a non-activating `HWND_BOTTOM` window with anti-backgrounding/anti-occlusion flags and persistent profile (`%LOCALAPPDATA%\VodkaTikTok\WebView2`).
   - Injects mobile full-bleed CSS/JS and a top floating pill (`←`, `↻`, `Войти`, `🔇`, `✕`).
   - Captures frames via `Windows.Graphics.Capture` into an 8-slot D3D11→D3D12 `SharedRing` (`512×1024`, `DXGI_FORMAT_R8G8B8A8_UNORM_SRGB` with linearize shader).
3. **In-Engine D3D12 `phone_rt` Hook ([`src/d3d12_hook.rs`](src/d3d12_hook.rs))**
   - Hooks `ID3D12Device` / `ID3D12Device4` / `ID3D12CommandQueue` / `ID3D12GraphicsCommandList` vtables (compatible with Agility SDK `1.620.2`, `LARP_DEFER_LISTS=1`, and Streamline DLSS-G).
   - Intercepts `phone_rt` draws (`OMSetRenderTargets` / `ClearRenderTargetView` / `Barrier` / `Close`) and performs queue-serialized `CopyTextureRegion` refreshes at 60+ FPS so the game's 3D phone mesh renders live TikTok with zero flickering and zero drift.

## Controls
- **Open:** Open in-game phone → select **Tik-Tok**.
- **In-phone 3D mode:**
  - `↓` / `↑`: Next / previous video
  - `Space`: Play / pause
  - `M`: Mute / unmute
  - `Backspace`: Close Tik-Tok and return to the phone home screen
- **Interactive mouse/keyboard mode (login, search, comments):**
  - `F11`: Toggle interactive overlay mode (click **Войти** in the top pill to open `tiktok.com/login` / Google OAuth)
  - `Esc` or `F11`: Return to 3D phone mode

## Build & Install
Requires Rust (MSVC toolchain) and a working VODKA + VISE v0.5.0 installation.

```powershell
cargo test
cargo build --release
powershell -NoProfile -ExecutionPolicy Bypass -File .\install.ps1
```

Edit `$VodkaRelease` in [`install.ps1`](install.ps1) if your VODKA `target\release` folder is in a different location.
