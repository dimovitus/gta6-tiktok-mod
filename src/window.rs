use std::path::PathBuf;
use std::sync::Arc;
use std::time::{Duration, Instant};

use webview2_com::Microsoft::Web::WebView2::Win32::{
    COREWEBVIEW2_MOUSE_EVENT_KIND_HORIZONTAL_WHEEL,
    COREWEBVIEW2_MOUSE_EVENT_KIND_LEFT_BUTTON_DOUBLE_CLICK,
    COREWEBVIEW2_MOUSE_EVENT_KIND_LEFT_BUTTON_DOWN, COREWEBVIEW2_MOUSE_EVENT_KIND_LEFT_BUTTON_UP,
    COREWEBVIEW2_MOUSE_EVENT_KIND_MIDDLE_BUTTON_DOWN,
    COREWEBVIEW2_MOUSE_EVENT_KIND_MIDDLE_BUTTON_UP, COREWEBVIEW2_MOUSE_EVENT_KIND_MOVE,
    COREWEBVIEW2_MOUSE_EVENT_KIND_RIGHT_BUTTON_DOWN,
    COREWEBVIEW2_MOUSE_EVENT_KIND_RIGHT_BUTTON_UP, COREWEBVIEW2_MOUSE_EVENT_KIND_WHEEL,
    COREWEBVIEW2_MOUSE_EVENT_VIRTUAL_KEYS, COREWEBVIEW2_MOUSE_EVENT_VIRTUAL_KEYS_CONTROL,
    COREWEBVIEW2_MOUSE_EVENT_VIRTUAL_KEYS_LEFT_BUTTON,
    COREWEBVIEW2_MOUSE_EVENT_VIRTUAL_KEYS_MIDDLE_BUTTON,
    COREWEBVIEW2_MOUSE_EVENT_VIRTUAL_KEYS_NONE,
    COREWEBVIEW2_MOUSE_EVENT_VIRTUAL_KEYS_RIGHT_BUTTON,
    COREWEBVIEW2_MOUSE_EVENT_VIRTUAL_KEYS_SHIFT,
};
use windows::Win32::Foundation::{CloseHandle, HANDLE, HINSTANCE, HWND, LPARAM, LRESULT, POINT, RECT, WPARAM};
use windows::Win32::Graphics::Direct3D::D3D_FEATURE_LEVEL_12_0;
use windows::Win32::Graphics::Direct3D12::{
    D3D12_BARRIER_ACCESS_COPY_DEST, D3D12_BARRIER_ACCESS_COPY_SOURCE,
    D3D12_BARRIER_ACCESS_RENDER_TARGET, D3D12_BARRIER_ACCESS_SHADER_RESOURCE, D3D12_BARRIER_GROUP,
    D3D12_BARRIER_GROUP_0, D3D12_BARRIER_LAYOUT_COMMON, D3D12_BARRIER_LAYOUT_COPY_DEST,
    D3D12_BARRIER_LAYOUT_COPY_SOURCE, D3D12_BARRIER_LAYOUT_GENERIC_READ,
    D3D12_BARRIER_LAYOUT_RENDER_TARGET, D3D12_BARRIER_SUBRESOURCE_RANGE,
    D3D12_BARRIER_SYNC_ALL_SHADING, D3D12_BARRIER_SYNC_COPY, D3D12_BARRIER_SYNC_RENDER_TARGET,
    D3D12_BARRIER_TYPE_TEXTURE, D3D12_COMMAND_LIST_TYPE_DIRECT, D3D12_COMMAND_QUEUE_DESC,
    D3D12_CPU_DESCRIPTOR_HANDLE, D3D12_DESCRIPTOR_HEAP_DESC, D3D12_DESCRIPTOR_HEAP_FLAG_NONE,
    D3D12_DESCRIPTOR_HEAP_TYPE_RTV, D3D12_FENCE_FLAG_NONE, D3D12_HEAP_FLAG_NONE,
    D3D12_HEAP_PROPERTIES, D3D12_HEAP_TYPE_DEFAULT, D3D12_HEAP_TYPE_READBACK,
    D3D12_HEAP_TYPE_UPLOAD, D3D12_PLACED_SUBRESOURCE_FOOTPRINT, D3D12_RANGE,
    D3D12_RENDER_TARGET_VIEW_DESC, D3D12_RENDER_TARGET_VIEW_DESC_0, D3D12_RESOURCE_BARRIER,
    D3D12_RESOURCE_BARRIER_0, D3D12_RESOURCE_BARRIER_ALL_SUBRESOURCES,
    D3D12_RESOURCE_BARRIER_FLAG_NONE, D3D12_RESOURCE_BARRIER_TYPE_TRANSITION, D3D12_RESOURCE_DESC,
    D3D12_RESOURCE_DESC1, D3D12_RESOURCE_DIMENSION_BUFFER, D3D12_RESOURCE_DIMENSION_TEXTURE2D,
    D3D12_RESOURCE_FLAG_ALLOW_RENDER_TARGET, D3D12_RESOURCE_FLAG_NONE, D3D12_RESOURCE_STATE_COMMON,
    D3D12_RESOURCE_STATE_COPY_DEST, D3D12_RESOURCE_STATE_GENERIC_READ,
    D3D12_RESOURCE_STATE_PRESENT, D3D12_RESOURCE_TRANSITION_BARRIER, D3D12_RTV_DIMENSION_TEXTURE2D,
    D3D12_SUBRESOURCE_FOOTPRINT, D3D12_TEX2D_RTV, D3D12_TEXTURE_BARRIER,
    D3D12_TEXTURE_BARRIER_FLAG_NONE, D3D12_TEXTURE_COPY_LOCATION, D3D12_TEXTURE_COPY_LOCATION_0,
    D3D12_TEXTURE_COPY_TYPE_PLACED_FOOTPRINT, D3D12_TEXTURE_COPY_TYPE_SUBRESOURCE_INDEX,
    D3D12_TEXTURE_LAYOUT_ROW_MAJOR, D3D12_TEXTURE_LAYOUT_UNKNOWN, D3D12CreateDevice,
    ID3D12CommandAllocator, ID3D12CommandList, ID3D12CommandQueue, ID3D12DescriptorHeap,
    ID3D12Device, ID3D12Device10, ID3D12Fence, ID3D12GraphicsCommandList,
    ID3D12GraphicsCommandList_Vtbl, ID3D12GraphicsCommandList7, ID3D12GraphicsCommandList7_Vtbl,
    ID3D12Resource,
};
use windows::Win32::Graphics::Dxgi::Common::{
    DXGI_FORMAT_R8G8B8A8_UNORM, DXGI_FORMAT_R8G8B8A8_UNORM_SRGB, DXGI_SAMPLE_DESC,
};
use windows::Win32::System::Threading::{CreateEventW, GetCurrentProcessId, INFINITE, WaitForSingleObject};
use windows::Win32::Graphics::Gdi::{
    ClientToScreen, GetMonitorInfoW, MONITOR_DEFAULTTONEAREST, MONITORINFO, MonitorFromWindow,
    ScreenToClient,
};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::System::WinRT::RoUninitialize;
use windows::Win32::UI::Input::KeyboardAndMouse::{
    GetAsyncKeyState, ReleaseCapture, SetCapture, TME_LEAVE, TRACKMOUSEEVENT, TrackMouseEvent,
    VK_BACK, VK_CONTROL, VK_DOWN, VK_ESCAPE, VK_F11, VK_LEFT, VK_OEM_MINUS, VK_OEM_PLUS,
    VK_RIGHT, VK_SHIFT, VK_SPACE, VK_UP,
};
use windows::Win32::UI::WindowsAndMessaging::{
    CS_DBLCLKS, CreateWindowExW, DefWindowProcW, DispatchMessageW, EnumWindows, GWL_EXSTYLE,
    GWLP_USERDATA, GetClientRect, GetForegroundWindow, GetMessageW, GetWindowLongPtrW,
    GetWindowThreadProcessId, HTCLIENT, HTTRANSPARENT, HWND_BOTTOM, HWND_TOPMOST, IDC_ARROW,
    IsChild, IsIconic, IsWindowVisible, LoadCursorW, MSG, PostQuitMessage, RegisterClassW,
    SW_HIDE, SW_SHOW, SW_SHOWNOACTIVATE, SWP_FRAMECHANGED, SWP_NOACTIVATE, SWP_NOMOVE,
    SWP_NOSIZE, SetCursor, SetForegroundWindow, SetTimer, SetWindowLongPtrW, SetWindowPos,
    ShowWindow, TranslateMessage, WM_CREATE, WM_DESTROY, WM_LBUTTONDBLCLK, WM_LBUTTONDOWN,
    WM_LBUTTONUP, WM_MBUTTONDOWN, WM_MBUTTONUP, WM_MOUSEHWHEEL, WM_MOUSEMOVE, WM_MOUSEWHEEL,
    WM_NCHITTEST, WM_RBUTTONDOWN, WM_RBUTTONUP, WM_SETCURSOR, WM_TIMER, WNDCLASSW,
    WS_EX_NOACTIVATE, WS_EX_NOREDIRECTIONBITMAP, WS_EX_TOOLWINDOW, WS_EX_TOPMOST,
    WS_EX_TRANSPARENT, WS_POPUP,
};
use windows_core::{BOOL, Interface, w};

use crate::capture::{global_bridge, init_winrt_sta, log_line};
use crate::d3d12_hook;
use crate::homography::{DEFAULT_PHONE_QUAD, QuadCalibration};
use crate::ipc::{IpcCommand, IpcQueue, WM_APP_IPC_CMD, spawn_log_watcher};
use crate::webview::{WM_APP_WEB_CLOSE, WebViewHost};

const TIMER_TICK_ID: usize = 1;
const WM_MOUSELEAVE: u32 = 0x02A3;

const MK_LBUTTON: usize = 0x0001;
const MK_RBUTTON: usize = 0x0002;
const MK_SHIFT: usize = 0x0004;
const MK_CONTROL: usize = 0x0008;
const MK_MBUTTON: usize = 0x0010;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum HostMode {
    Injected,
    Standalone,
    TestCapture(PathBuf),
}

struct WindowState {
    mode: HostMode,
    hwnd: HWND,
    game_hwnd: Option<HWND>,
    ipc_queue: Arc<IpcQueue>,
    webview: WebViewHost,
    visible: bool,
    interactive_overlay: bool,
    prewarmed: bool,
    user_muted: bool,
    calibration: QuadCalibration,
    prev_f11_down: bool,
    prev_esc_down: bool,
    prev_nav_keys: [bool; 5],
    prev_cal_keys: [bool; 7],
    last_game_bounds: Option<RECT>,
    tracking_leave: bool,
    test_started: Instant,
    test_done: bool,
    test_exit_code: i32,
}

impl WindowState {
    fn new(mode: HostMode, ipc_queue: Arc<IpcQueue>) -> Self {
        Self {
            mode,
            hwnd: HWND::default(),
            game_hwnd: None,
            ipc_queue,
            webview: WebViewHost::new(),
            visible: false,
            interactive_overlay: false,
            prewarmed: false,
            user_muted: false,
            calibration: QuadCalibration::load(),
            prev_f11_down: false,
            prev_esc_down: false,
            prev_nav_keys: [false; 5],
            prev_cal_keys: [false; 7],
            last_game_bounds: None,
            tracking_leave: false,
            test_started: Instant::now(),
            test_done: false,
            test_exit_code: 0,
        }
    }

    fn is_injected(&self) -> bool {
        matches!(self.mode, HostMode::Injected)
    }

    fn is_standalone_like(&self) -> bool {
        !self.is_injected()
    }

    fn refresh_game_hwnd(&mut self) -> Option<HWND> {
        if !self.is_injected() {
            return None;
        }
        if let Some(h) = self.game_hwnd
            && unsafe { IsWindowVisible(h).as_bool() }
        {
            return Some(h);
        }
        self.game_hwnd = find_game_window(self.hwnd);
        self.game_hwnd
    }

    fn compute_screen_quad(&mut self) -> (RECT, [(f32, f32); 4]) {
        let norm_quad = self.calibration.normalized_quad();
        let frame_rc = if self.is_injected()
            && let Some(game) = self.refresh_game_hwnd()
            && let Some(rc) = client_screen_rect(game)
        {
            rc
        } else {
            let work = monitor_work_area(self.hwnd);
            let mw = (work.right - work.left).max(640);
            let mh = (work.bottom - work.top).max(480);
            let fw = mw.min(1920);
            let fh = ((fw as f32) * 9.0 / 16.0).round() as i32;
            let fh = fh.min(mh);
            let fx = work.left + (mw - fw) / 2;
            let fy = work.top + (mh - fh) / 2;
            RECT {
                left: fx,
                top: fy,
                right: fx + fw,
                bottom: fy + fh,
            }
        };

        let fw = (frame_rc.right - frame_rc.left).max(320) as f32;
        let fh = (frame_rc.bottom - frame_rc.top).max(240) as f32;
        let local_quad = norm_quad.map(|(nx, ny)| (nx * fw, ny * fh));
        (frame_rc, local_quad)
    }

    fn apply_phone_geometry(&mut self) {
        let (win_rc, local_quad) = self.compute_screen_quad();
        if self.last_game_bounds != Some(win_rc) {
            self.last_game_bounds = Some(win_rc);
            unsafe {
                let _ = SetWindowPos(
                    self.hwnd,
                    Some(HWND_TOPMOST),
                    win_rc.left,
                    win_rc.top,
                    win_rc.right - win_rc.left,
                    win_rc.bottom - win_rc.top,
                    SWP_NOACTIVATE,
                );
            }
        }
        self.webview.update_quad(local_quad);
    }

    fn set_window_interactive(&mut self, interactive: bool) {
        self.interactive_overlay = interactive;
        unsafe {
            let ex = GetWindowLongPtrW(self.hwnd, GWL_EXSTYLE);
            if interactive {
                let new_ex = (ex & !((WS_EX_NOACTIVATE.0 | WS_EX_TRANSPARENT.0) as isize))
                    | (WS_EX_TOPMOST.0 as isize);
                SetWindowLongPtrW(self.hwnd, GWL_EXSTYLE, new_ex);
                self.last_game_bounds = None;
                self.apply_phone_geometry();
                self.webview.set_render_on_overlay(true);
                let _ = ShowWindow(self.hwnd, SW_SHOW);
                let _ = SetWindowPos(
                    self.hwnd,
                    Some(HWND_TOPMOST),
                    0,
                    0,
                    0,
                    0,
                    SWP_NOMOVE | SWP_NOSIZE | SWP_FRAMECHANGED,
                );
                let _ = SetForegroundWindow(self.hwnd);
                self.webview.focus();
            } else {
                let new_ex = (ex & !(WS_EX_TOPMOST.0 as isize))
                    | (WS_EX_NOACTIVATE.0 as isize)
                    | (WS_EX_TRANSPARENT.0 as isize);
                SetWindowLongPtrW(self.hwnd, GWL_EXSTYLE, new_ex);
                self.webview.set_render_on_overlay(false);
                let _ = ShowWindow(self.hwnd, SW_SHOWNOACTIVATE);
                let _ = SetWindowPos(
                    self.hwnd,
                    Some(HWND_BOTTOM),
                    0,
                    0,
                    540,
                    960,
                    SWP_NOACTIVATE | SWP_FRAMECHANGED,
                );
            }
        }
    }

    fn prewarm_webview(&mut self) {
        if !self.is_injected() || self.prewarmed || self.visible {
            return;
        }
        self.prewarmed = true;
        self.set_window_interactive(false);
        self.webview
            .ensure_initialized(self.hwnd, true, true, true, false);
        log_line("Prewarmed hidden non-activating WebView2 on phone_open");
    }

    fn show_overlay(&mut self) {
        if self.visible && self.is_injected() {
            d3d12_hook::set_tiktok_open(true);
            self.webview.set_muted(self.user_muted);
            self.webview.resume_active_video();
            return;
        }

        self.visible = true;
        self.prewarmed = true;

        let capture_enabled = self.is_injected() || matches!(self.mode, HostMode::TestCapture(_));
        if matches!(self.mode, HostMode::TestCapture(_)) {
            global_bridge().request_target(512, 1024, DXGI_FORMAT_R8G8B8A8_UNORM_SRGB);
        }
        if self.is_injected() {
            d3d12_hook::set_tiktok_open(true);
        }

        let in_engine = matches!(self.mode, HostMode::TestCapture(_))
            || (self.is_injected() && d3d12_hook::has_phone_rt());

        if in_engine {
            self.set_window_interactive(false);
            self.webview
                .ensure_initialized(self.hwnd, true, self.user_muted, capture_enabled, false);
            self.webview.set_muted(self.user_muted);
            self.webview.set_visible(true, false);
            self.webview.resume_active_video();
        } else {
            self.set_window_interactive(true);
            self.webview
                .ensure_initialized(self.hwnd, true, self.user_muted, capture_enabled, true);
            self.webview.set_muted(self.user_muted);
            self.webview.set_visible(true, true);
            self.webview.resume_active_video();
        }
    }

    fn hide_overlay(&mut self, return_focus: bool) {
        if !self.visible {
            return;
        }
        let was_interactive = self.interactive_overlay;
        self.visible = false;
        self.prev_nav_keys = [false; 5];
        if self.is_injected() {
            d3d12_hook::set_tiktok_open(false);
        }
        self.user_muted = self.webview.is_muted();
        self.webview.pause_videos();
        self.webview.set_muted(true);
        self.webview.set_visible(false, false);

        if self.is_injected() && d3d12_hook::has_phone_rt() {
            if was_interactive {
                self.set_window_interactive(false);
            }
            unsafe {
                let _ = ReleaseCapture();
                if return_focus && was_interactive && let Some(game) = self.refresh_game_hwnd() {
                    let _ = SetForegroundWindow(game);
                }
            }
        } else {
            unsafe {
                let _ = ReleaseCapture();
                let _ = ShowWindow(self.hwnd, SW_HIDE);
                if return_focus && let Some(game) = self.refresh_game_hwnd() {
                    let _ = SetForegroundWindow(game);
                }
            }
        }
        if self.is_standalone_like() {
            unsafe {
                PostQuitMessage(0);
            }
        }
    }

    fn toggle_overlay(&mut self) {
        if self.visible {
            self.hide_overlay(true);
        } else {
            self.show_overlay();
        }
    }

    fn handle_ipc(&mut self) {
        let cmds = self.ipc_queue.pop_all();
        for cmd in cmds {
            match cmd {
                IpcCommand::PhoneOpen => {
                    if self.is_injected() {
                        d3d12_hook::set_phone_open(true);
                    }
                    self.prewarm_webview();
                }
                IpcCommand::Open(_) => {
                    if self.is_injected() {
                        d3d12_hook::set_phone_open(true);
                    }
                    self.show_overlay();
                }
                IpcCommand::Rect(_) => {
                    if self.visible && (self.interactive_overlay || !d3d12_hook::has_phone_rt()) {
                        self.apply_phone_geometry();
                    }
                }
                IpcCommand::PhoneClosed | IpcCommand::Close => {
                    if self.is_injected() {
                        d3d12_hook::set_phone_open(false);
                    }
                    if self.visible {
                        self.hide_overlay(true);
                    }
                }
            }
        }
    }

    fn handle_test_capture(&mut self, out_path: &std::path::Path) {
        if self.test_done {
            return;
        }
        let elapsed = self.test_started.elapsed();
        let bridge = global_bridge();

        if let Some(snap) = bridge.latest_snapshot()
            && elapsed >= Duration::from_secs(7)
            && snap.width == 512
            && snap.height == 1024
            && let Ok(stats) = bridge.dump_latest_to_bmp(out_path)
            && stats.frames_captured >= 20
            && stats.non_black_ratio >= 0.05
        {
            // Verify ID3D12Device::OpenSharedHandle + CopyTextureRegion into a real 512x1024 fmt=29 RT,
            // plus a 48-frame multi-threaded VODKA D3D12 hook simulation (worker draw + main close + Present).
            let mut d3d12_ok = false;
            let mut d3d12_copy_ok = false;
            let mut d3d12_non_black = 0.0f32;
            let mut d3d12_avg_luma = 0.0f32;
            let mut sim_ok = false;
            let mut sim_frames = 0u32;
            let mut sim_om = 0u64;
            let mut sim_bar = 0u64;
            let mut sim_pres = 0u64;
            let mut d3d12_err = String::new();
            unsafe {
                let mut dev_opt: Option<ID3D12Device> = None;
                match D3D12CreateDevice(None, D3D_FEATURE_LEVEL_12_0, &mut dev_opt) {
                    Ok(()) => {
                        if let Some(dev) = dev_opt {
                            let mut opened = Vec::with_capacity(snap.handles.len());
                            for (idx, &h) in snap.handles.iter().enumerate() {
                                let mut r: Option<ID3D12Resource> = None;
                                match dev.OpenSharedHandle(
                                    HANDLE(h as *mut core::ffi::c_void),
                                    &mut r,
                                ) {
                                    Ok(()) => {
                                        if let Some(res) = r {
                                            opened.push(res);
                                        } else {
                                            d3d12_err = format!("slot {idx} null");
                                            break;
                                        }
                                    }
                                    Err(e) => {
                                        d3d12_err = format!("open[{idx}]={e:?}");
                                        break;
                                    }
                                }
                            }
                            if opened.len() == snap.handles.len()
                                && let Some(src) = opened.get(snap.published_slot)
                            {
                                d3d12_ok = true;
                                match verify_d3d12_copy_fmt29(&dev, src) {
                                    Ok((nb, luma)) => {
                                        d3d12_copy_ok = true;
                                        d3d12_non_black = nb;
                                        d3d12_avg_luma = luma;
                                    }
                                    Err(e) => d3d12_err = format!("copy={e:?}"),
                                }
                            }
                            if d3d12_copy_ok {
                                match verify_multithreaded_vodka_sim(&dev) {
                                    Ok((frames, om_b, bar_b, pres_b)) => {
                                        sim_ok = true;
                                        sim_frames = frames;
                                        sim_om = om_b;
                                        sim_bar = bar_b;
                                        sim_pres = pres_b;
                                    }
                                    Err(e) => {
                                        d3d12_err = format!("sim={e}");
                                    }
                                }
                            }
                        }
                    }
                    Err(e) => {
                        d3d12_err = format!("D3D12CreateDevice={e:?}");
                    }
                }
            }

            println!(
                "TEST_CAPTURE_OK size={}x{} fmt={} frames={} non_black={:.3} left_luma={:.1} d3d12_shared={} d3d12_copy={} d3d12_non_black={:.3} d3d12_avg_luma={:.1} sim_ok={} sim_frames={} om_blits={} barrier_blits={} present_blits={} err={}",
                stats.width,
                stats.height,
                snap.format.0,
                stats.frames_captured,
                stats.non_black_ratio,
                stats.left_strip_avg_luma,
                d3d12_ok,
                d3d12_copy_ok,
                d3d12_non_black,
                d3d12_avg_luma,
                sim_ok,
                sim_frames,
                sim_om,
                sim_bar,
                sim_pres,
                d3d12_err
            );
            log_line(&format!(
                "TEST_CAPTURE_OK size={}x{} fmt={} non_black={:.3} d3d12_shared={d3d12_ok} d3d12_copy={d3d12_copy_ok} d3d12_non_black={d3d12_non_black:.3} sim_ok={sim_ok} sim_frames={sim_frames} om={sim_om} bar={sim_bar} pres={sim_pres} err={d3d12_err}",
                stats.width, stats.height, snap.format.0, stats.non_black_ratio
            ));
            self.test_done = true;
            self.test_exit_code =
                if d3d12_ok && d3d12_copy_ok && d3d12_non_black > 0.15 && sim_ok {
                    0
                } else {
                    2
                };
            bridge.stop_capture();
            unsafe { PostQuitMessage(0) };
            return;
        }

        if elapsed >= Duration::from_secs(20) {
            if let Ok(stats) = bridge.dump_latest_to_bmp(out_path) {
                eprintln!(
                    "TEST_CAPTURE_TIMEOUT size={}x{} frames={} non_black={:.3} left_luma={:.1}",
                    stats.width,
                    stats.height,
                    stats.frames_captured,
                    stats.non_black_ratio,
                    stats.left_strip_avg_luma
                );
            } else {
                eprintln!("TEST_CAPTURE_TIMEOUT: no captured frame available");
            }
            self.test_done = true;
            self.test_exit_code = 1;
            bridge.stop_capture();
            unsafe { PostQuitMessage(0) };
        }
    }

    fn handle_timer(&mut self) {
        if let HostMode::TestCapture(out_path) = self.mode.clone() {
            self.handle_test_capture(&out_path);
            return;
        }

        if self.is_injected()
            && let Some(game) = self.refresh_game_hwnd()
        {
            if unsafe { IsIconic(game).as_bool() } {
                if self.visible {
                    self.hide_overlay(false);
                }
                return;
            }
            if self.visible && self.interactive_overlay {
                let current = client_screen_rect(game);
                if current != self.last_game_bounds {
                    self.apply_phone_geometry();
                }
            }
        }

        let fg = unsafe { GetForegroundWindow() };
        let ours_active = fg == self.hwnd || unsafe { IsChild(self.hwnd, fg).as_bool() };
        let game_active = self.game_hwnd.is_some_and(|g| fg == g);

        let f11_down = key_down(VK_F11.0 as i32);
        if f11_down && !self.prev_f11_down && (ours_active || game_active) {
            if self.visible && self.is_injected() && d3d12_hook::has_phone_rt() {
                let next = !self.interactive_overlay;
                self.set_window_interactive(next);
                if !next && let Some(game) = self.refresh_game_hwnd() {
                    unsafe {
                        let _ = SetForegroundWindow(game);
                    }
                }
            } else {
                self.toggle_overlay();
            }
        }
        self.prev_f11_down = f11_down;

        let esc_down = key_down(VK_ESCAPE.0 as i32);
        if esc_down && !self.prev_esc_down && self.visible {
            if self.interactive_overlay && (ours_active || game_active) {
                self.set_window_interactive(false);
                if let Some(game) = self.refresh_game_hwnd() {
                    unsafe {
                        let _ = SetForegroundWindow(game);
                    }
                }
            } else if ours_active {
                self.hide_overlay(true);
            }
        }
        self.prev_esc_down = esc_down;

        if self.visible && !self.interactive_overlay && self.is_injected() && game_active {
            let nav_down = [
                key_down(VK_DOWN.0 as i32),
                key_down(VK_UP.0 as i32),
                key_down(VK_SPACE.0 as i32),
                key_down(0x4D),
                key_down(VK_BACK.0 as i32),
            ];
            for (i, &down) in nav_down.iter().enumerate() {
                if down && !self.prev_nav_keys[i] {
                    match i {
                        0 => self.webview.next_video(),
                        1 => self.webview.prev_video(),
                        2 => self.webview.toggle_play_pause(),
                        3 => {
                            self.user_muted = !self.user_muted;
                            self.webview.set_muted(self.user_muted);
                        }
                        4 => self.hide_overlay(false),
                        _ => {}
                    }
                }
                self.prev_nav_keys[i] = down;
            }
        } else {
            self.prev_nav_keys = [false; 5];
        }

        if self.visible && self.interactive_overlay && (ours_active || game_active) {
            self.poll_calibration_hotkeys();
        } else {
            self.prev_cal_keys = [false; 7];
        }
    }

    fn poll_calibration_hotkeys(&mut self) {
        let ctrl_shift = key_down(VK_CONTROL.0 as i32) && key_down(VK_SHIFT.0 as i32);
        if !ctrl_shift {
            self.prev_cal_keys = [false; 7];
            return;
        }
        let vks = [
            VK_LEFT.0 as i32,
            VK_RIGHT.0 as i32,
            VK_UP.0 as i32,
            VK_DOWN.0 as i32,
            VK_OEM_PLUS.0 as i32,
            VK_OEM_MINUS.0 as i32,
            0x52, // 'R'
        ];
        let mut changed = false;
        for (i, &vk) in vks.iter().enumerate() {
            let down = key_down(vk);
            if down && !self.prev_cal_keys[i] {
                match i {
                    0 => self.calibration.dx -= 0.002,
                    1 => self.calibration.dx += 0.002,
                    2 => self.calibration.dy -= 0.002,
                    3 => self.calibration.dy += 0.002,
                    4 => self.calibration.scale = (self.calibration.scale + 0.01).min(1.6),
                    5 => self.calibration.scale = (self.calibration.scale - 0.01).max(0.6),
                    6 => self.calibration = QuadCalibration::default(),
                    _ => {}
                }
                changed = true;
            }
            self.prev_cal_keys[i] = down;
        }
        if changed {
            self.calibration.save();
            self.apply_phone_geometry();
        }
    }
}

fn key_down(vk: i32) -> bool {
    unsafe { (GetAsyncKeyState(vk) as u16 & 0x8000) != 0 }
}

fn to_webview_vkeys(wparam: usize) -> COREWEBVIEW2_MOUSE_EVENT_VIRTUAL_KEYS {
    let mut flags = COREWEBVIEW2_MOUSE_EVENT_VIRTUAL_KEYS_NONE.0;
    if (wparam & MK_LBUTTON) != 0 {
        flags |= COREWEBVIEW2_MOUSE_EVENT_VIRTUAL_KEYS_LEFT_BUTTON.0;
    }
    if (wparam & MK_RBUTTON) != 0 {
        flags |= COREWEBVIEW2_MOUSE_EVENT_VIRTUAL_KEYS_RIGHT_BUTTON.0;
    }
    if (wparam & MK_SHIFT) != 0 {
        flags |= COREWEBVIEW2_MOUSE_EVENT_VIRTUAL_KEYS_SHIFT.0;
    }
    if (wparam & MK_CONTROL) != 0 {
        flags |= COREWEBVIEW2_MOUSE_EVENT_VIRTUAL_KEYS_CONTROL.0;
    }
    if (wparam & MK_MBUTTON) != 0 {
        flags |= COREWEBVIEW2_MOUSE_EVENT_VIRTUAL_KEYS_MIDDLE_BUTTON.0;
    }
    COREWEBVIEW2_MOUSE_EVENT_VIRTUAL_KEYS(flags)
}

fn lparam_xy(lparam: LPARAM) -> (f32, f32) {
    let x = (lparam.0 & 0xFFFF) as i16 as f32;
    let y = ((lparam.0 >> 16) & 0xFFFF) as i16 as f32;
    (x, y)
}

pub fn run_host(mode: HostMode) -> i32 {
    init_winrt_sta();

    let ipc_queue = IpcQueue::new();
    let hinstance = unsafe { GetModuleHandleW(None).unwrap_or_default() };
    let class_name = w!("VodkaTikTok3DOverlayClass");

    let wc = WNDCLASSW {
        style: CS_DBLCLKS,
        lpfnWndProc: Some(wnd_proc),
        hInstance: HINSTANCE(hinstance.0),
        hCursor: unsafe { LoadCursorW(None, IDC_ARROW).unwrap_or_default() },
        lpszClassName: class_name,
        ..Default::default()
    };
    unsafe {
        RegisterClassW(&wc);
    }

    let state = Box::new(WindowState::new(mode.clone(), ipc_queue.clone()));
    let state_ptr = Box::into_raw(state);

    let (ex_style, win_w, win_h, win_x, win_y) = match mode {
        HostMode::Injected | HostMode::TestCapture(_) => (
            WS_EX_NOREDIRECTIONBITMAP | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE | WS_EX_TRANSPARENT,
            540,
            960,
            0,
            0,
        ),
        HostMode::Standalone => (
            WS_EX_NOREDIRECTIONBITMAP | WS_EX_TOOLWINDOW | WS_EX_TOPMOST,
            600,
            980,
            100,
            100,
        ),
    };

    let hwnd = unsafe {
        CreateWindowExW(
            ex_style,
            class_name,
            w!("Tik-Tok"),
            WS_POPUP,
            win_x,
            win_y,
            win_w,
            win_h,
            None,
            None,
            Some(HINSTANCE(hinstance.0)),
            Some(state_ptr as *const core::ffi::c_void),
        )
    };

    let mut exit_code = 0;
    if let Ok(hwnd) = hwnd {
        unsafe {
            let _ = SetTimer(Some(hwnd), TIMER_TICK_ID, 30, None);
        }

        if matches!(mode, HostMode::Injected) {
            spawn_log_watcher(hwnd.0 as usize, ipc_queue);
        } else {
            let st = unsafe { &mut *state_ptr };
            st.show_overlay();
        }

        let mut msg = MSG::default();
        unsafe {
            while GetMessageW(&mut msg, None, 0, 0).as_bool() {
                let _ = TranslateMessage(&msg);
                DispatchMessageW(&msg);
            }
        }
        // WM_DESTROY runs on DestroyWindow if called, otherwise read before exit.
        let ptr_now = unsafe { GetWindowLongPtrW(hwnd, GWLP_USERDATA) } as *mut WindowState;
        if let Some(st) = unsafe { ptr_now.as_ref() } {
            exit_code = st.test_exit_code;
        }
    } else {
        unsafe {
            drop(Box::from_raw(state_ptr));
        }
        exit_code = 1;
    }

    unsafe {
        RoUninitialize();
    }
    let _ = DEFAULT_PHONE_QUAD;
    exit_code
}

unsafe extern "system" fn wnd_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    if msg == WM_CREATE {
        let cs = unsafe {
            &*(lparam.0 as *const windows::Win32::UI::WindowsAndMessaging::CREATESTRUCTW)
        };
        let ptr = cs.lpCreateParams as isize;
        unsafe {
            SetWindowLongPtrW(hwnd, GWLP_USERDATA, ptr);
            if let Some(st) = (ptr as *mut WindowState).as_mut() {
                st.hwnd = hwnd;
            }
        }
        return LRESULT(0);
    }

    let ptr = unsafe { GetWindowLongPtrW(hwnd, GWLP_USERDATA) } as *mut WindowState;
    let Some(st) = (unsafe { ptr.as_mut() }) else {
        return unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) };
    };

    match msg {
        WM_APP_IPC_CMD => {
            st.handle_ipc();
            LRESULT(0)
        }
        WM_APP_WEB_CLOSE => {
            st.hide_overlay(true);
            LRESULT(0)
        }
        WM_TIMER => {
            if wparam.0 == TIMER_TICK_ID {
                st.handle_timer();
            }
            LRESULT(0)
        }
        WM_NCHITTEST => {
            let (sx, sy) = lparam_xy(lparam);
            let mut pt = POINT {
                x: sx as i32,
                y: sy as i32,
            };
            unsafe {
                let _ = ScreenToClient(hwnd, &mut pt);
            }
            if st.visible && st.webview.hit_test(pt.x as f32, pt.y as f32) {
                LRESULT(HTCLIENT as isize)
            } else {
                LRESULT(HTTRANSPARENT as isize)
            }
        }
        WM_SETCURSOR => {
            let hit = (lparam.0 & 0xFFFF) as u32;
            if hit == HTCLIENT
                && let Some(cur) = st.webview.cursor()
            {
                unsafe {
                    SetCursor(Some(cur));
                }
                return LRESULT(1);
            }
            unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) }
        }
        WM_MOUSEMOVE => {
            if !st.tracking_leave {
                st.tracking_leave = true;
                let mut tme = TRACKMOUSEEVENT {
                    cbSize: size_of::<TRACKMOUSEEVENT>() as u32,
                    dwFlags: TME_LEAVE,
                    hwndTrack: hwnd,
                    dwHoverTime: 0,
                };
                unsafe {
                    let _ = TrackMouseEvent(&mut tme);
                }
            }
            let (x, y) = lparam_xy(lparam);
            let clamp = (wparam.0 & (MK_LBUTTON | MK_RBUTTON | MK_MBUTTON)) != 0;
            st.webview.send_mouse(
                COREWEBVIEW2_MOUSE_EVENT_KIND_MOVE,
                to_webview_vkeys(wparam.0),
                0,
                x,
                y,
                clamp,
            );
            LRESULT(0)
        }
        WM_MOUSELEAVE => {
            st.tracking_leave = false;
            st.webview.send_mouse_leave();
            LRESULT(0)
        }
        WM_LBUTTONDOWN => {
            let (x, y) = lparam_xy(lparam);
            unsafe {
                SetCapture(hwnd);
                let _ = SetForegroundWindow(hwnd);
            }
            st.webview.focus();
            st.webview.send_mouse(
                COREWEBVIEW2_MOUSE_EVENT_KIND_LEFT_BUTTON_DOWN,
                to_webview_vkeys(wparam.0),
                0,
                x,
                y,
                true,
            );
            LRESULT(0)
        }
        WM_LBUTTONUP => {
            let (x, y) = lparam_xy(lparam);
            unsafe {
                let _ = ReleaseCapture();
            }
            st.webview.send_mouse(
                COREWEBVIEW2_MOUSE_EVENT_KIND_LEFT_BUTTON_UP,
                to_webview_vkeys(wparam.0),
                0,
                x,
                y,
                true,
            );
            LRESULT(0)
        }
        WM_LBUTTONDBLCLK => {
            let (x, y) = lparam_xy(lparam);
            st.webview.send_mouse(
                COREWEBVIEW2_MOUSE_EVENT_KIND_LEFT_BUTTON_DOUBLE_CLICK,
                to_webview_vkeys(wparam.0),
                0,
                x,
                y,
                true,
            );
            LRESULT(0)
        }
        WM_RBUTTONDOWN => {
            let (x, y) = lparam_xy(lparam);
            st.webview.send_mouse(
                COREWEBVIEW2_MOUSE_EVENT_KIND_RIGHT_BUTTON_DOWN,
                to_webview_vkeys(wparam.0),
                0,
                x,
                y,
                true,
            );
            LRESULT(0)
        }
        WM_RBUTTONUP => {
            let (x, y) = lparam_xy(lparam);
            st.webview.send_mouse(
                COREWEBVIEW2_MOUSE_EVENT_KIND_RIGHT_BUTTON_UP,
                to_webview_vkeys(wparam.0),
                0,
                x,
                y,
                true,
            );
            LRESULT(0)
        }
        WM_MBUTTONDOWN => {
            let (x, y) = lparam_xy(lparam);
            st.webview.send_mouse(
                COREWEBVIEW2_MOUSE_EVENT_KIND_MIDDLE_BUTTON_DOWN,
                to_webview_vkeys(wparam.0),
                0,
                x,
                y,
                true,
            );
            LRESULT(0)
        }
        WM_MBUTTONUP => {
            let (x, y) = lparam_xy(lparam);
            st.webview.send_mouse(
                COREWEBVIEW2_MOUSE_EVENT_KIND_MIDDLE_BUTTON_UP,
                to_webview_vkeys(wparam.0),
                0,
                x,
                y,
                true,
            );
            LRESULT(0)
        }
        WM_MOUSEWHEEL | WM_MOUSEHWHEEL => {
            let (sx, sy) = lparam_xy(lparam);
            let mut pt = POINT {
                x: sx as i32,
                y: sy as i32,
            };
            unsafe {
                let _ = ScreenToClient(hwnd, &mut pt);
            }
            let delta = ((wparam.0 >> 16) & 0xFFFF) as u16 as i16 as i32;
            let keys = (wparam.0 & 0xFFFF) as usize;
            let kind = if msg == WM_MOUSEWHEEL {
                COREWEBVIEW2_MOUSE_EVENT_KIND_WHEEL
            } else {
                COREWEBVIEW2_MOUSE_EVENT_KIND_HORIZONTAL_WHEEL
            };
            st.webview.send_mouse(
                kind,
                to_webview_vkeys(keys),
                delta as u32,
                pt.x as f32,
                pt.y as f32,
                true,
            );
            LRESULT(0)
        }
        WM_DESTROY => {
            let is_standalone = st.is_standalone_like();
            global_bridge().stop_capture();
            unsafe {
                SetWindowLongPtrW(hwnd, GWLP_USERDATA, 0);
                drop(Box::from_raw(ptr));
            }
            if is_standalone {
                unsafe {
                    PostQuitMessage(0);
                }
            }
            LRESULT(0)
        }
        _ => unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) },
    }
}

fn client_screen_rect(hwnd: HWND) -> Option<RECT> {
    let mut rc = RECT::default();
    let mut pt = POINT::default();
    unsafe {
        if GetClientRect(hwnd, &mut rc).is_err() {
            return None;
        }
        if !ClientToScreen(hwnd, &mut pt).as_bool() {
            return None;
        }
    }
    let w = rc.right - rc.left;
    let h = rc.bottom - rc.top;
    if w <= 0 || h <= 0 {
        return None;
    }
    Some(RECT {
        left: pt.x,
        top: pt.y,
        right: pt.x + w,
        bottom: pt.y + h,
    })
}

fn monitor_work_area(hwnd: HWND) -> RECT {
    unsafe {
        let mon = MonitorFromWindow(hwnd, MONITOR_DEFAULTTONEAREST);
        let mut mi = MONITORINFO {
            cbSize: size_of::<MONITORINFO>() as u32,
            ..Default::default()
        };
        if GetMonitorInfoW(mon, &mut mi).as_bool() {
            return mi.rcWork;
        }
    }
    RECT {
        left: 0,
        top: 0,
        right: 1920,
        bottom: 1080,
    }
}

struct FindGameCtx {
    pid: u32,
    exclude: HWND,
    best: Option<(HWND, i64)>,
}

unsafe extern "system" fn enum_game_windows(hwnd: HWND, lparam: LPARAM) -> BOOL {
    let ctx = unsafe { &mut *(lparam.0 as *mut FindGameCtx) };
    if hwnd == ctx.exclude || unsafe { !IsWindowVisible(hwnd).as_bool() } {
        return BOOL(1);
    }
    let mut pid = 0u32;
    unsafe {
        GetWindowThreadProcessId(hwnd, Some(&mut pid));
    }
    if pid != ctx.pid {
        return BOOL(1);
    }
    if let Some(rc) = client_screen_rect(hwnd) {
        let area = (rc.right - rc.left) as i64 * (rc.bottom - rc.top) as i64;
        if area > 100_000 && ctx.best.is_none_or(|(_, best_area)| area > best_area) {
            ctx.best = Some((hwnd, area));
        }
    }
    BOOL(1)
}

fn find_game_window(exclude: HWND) -> Option<HWND> {
    let mut ctx = FindGameCtx {
        pid: unsafe { GetCurrentProcessId() },
        exclude,
        best: None,
    };
    unsafe {
        let _ = EnumWindows(
            Some(enum_game_windows),
            LPARAM(&mut ctx as *mut FindGameCtx as isize),
        );
    }
    ctx.best.map(|(h, _)| h)
}

unsafe fn verify_d3d12_copy_fmt29(
    device: &ID3D12Device,
    src_tex: &ID3D12Resource,
) -> windows_core::Result<(f32, f32)> {
    let q_desc = D3D12_COMMAND_QUEUE_DESC {
        Type: D3D12_COMMAND_LIST_TYPE_DIRECT,
        ..Default::default()
    };
    let queue: ID3D12CommandQueue = unsafe { device.CreateCommandQueue(&q_desc)? };
    let alloc: ID3D12CommandAllocator =
        unsafe { device.CreateCommandAllocator(D3D12_COMMAND_LIST_TYPE_DIRECT)? };
    let list: ID3D12GraphicsCommandList =
        unsafe { device.CreateCommandList(0, D3D12_COMMAND_LIST_TYPE_DIRECT, &alloc, None)? };
    let list7: ID3D12GraphicsCommandList7 = list.cast()?;

    let heap_props = D3D12_HEAP_PROPERTIES {
        Type: D3D12_HEAP_TYPE_DEFAULT,
        ..Default::default()
    };
    let mut dst_opt: Option<ID3D12Resource> = None;
    let initial_layout = if let Ok(dev10) = device.cast::<ID3D12Device10>() {
        let rt_desc1 = D3D12_RESOURCE_DESC1 {
            Dimension: D3D12_RESOURCE_DIMENSION_TEXTURE2D,
            Width: 512,
            Height: 1024,
            DepthOrArraySize: 1,
            MipLevels: 1,
            Format: DXGI_FORMAT_R8G8B8A8_UNORM_SRGB,
            SampleDesc: DXGI_SAMPLE_DESC {
                Count: 1,
                Quality: 0,
            },
            Layout: D3D12_TEXTURE_LAYOUT_UNKNOWN,
            Flags: D3D12_RESOURCE_FLAG_ALLOW_RENDER_TARGET,
            ..Default::default()
        };
        unsafe {
            dev10.CreateCommittedResource3(
                &heap_props,
                D3D12_HEAP_FLAG_NONE,
                &rt_desc1,
                D3D12_BARRIER_LAYOUT_RENDER_TARGET,
                None,
                None,
                None,
                &mut dst_opt,
            )?;
        }
        D3D12_BARRIER_LAYOUT_RENDER_TARGET
    } else {
        let rt_desc = D3D12_RESOURCE_DESC {
            Dimension: D3D12_RESOURCE_DIMENSION_TEXTURE2D,
            Width: 512,
            Height: 1024,
            DepthOrArraySize: 1,
            MipLevels: 1,
            Format: DXGI_FORMAT_R8G8B8A8_UNORM_SRGB,
            SampleDesc: DXGI_SAMPLE_DESC {
                Count: 1,
                Quality: 0,
            },
            Layout: D3D12_TEXTURE_LAYOUT_UNKNOWN,
            Flags: D3D12_RESOURCE_FLAG_ALLOW_RENDER_TARGET,
            ..Default::default()
        };
        unsafe {
            device.CreateCommittedResource(
                &heap_props,
                D3D12_HEAP_FLAG_NONE,
                &rt_desc,
                D3D12_RESOURCE_STATE_COMMON,
                None,
                &mut dst_opt,
            )?;
        }
        D3D12_BARRIER_LAYOUT_COMMON
    };
    let dst_tex = dst_opt
        .ok_or_else(|| windows_core::Error::from(windows::Win32::Foundation::E_FAIL))?;

    let rb_heap = D3D12_HEAP_PROPERTIES {
        Type: D3D12_HEAP_TYPE_READBACK,
        ..Default::default()
    };
    let rb_size = 512u64 * 4u64 * 1024u64;
    let rb_desc = D3D12_RESOURCE_DESC {
        Dimension: D3D12_RESOURCE_DIMENSION_BUFFER,
        Width: rb_size,
        Height: 1,
        DepthOrArraySize: 1,
        MipLevels: 1,
        SampleDesc: DXGI_SAMPLE_DESC {
            Count: 1,
            Quality: 0,
        },
        Layout: D3D12_TEXTURE_LAYOUT_ROW_MAJOR,
        Flags: D3D12_RESOURCE_FLAG_NONE,
        ..Default::default()
    };
    let mut rb_opt: Option<ID3D12Resource> = None;
    unsafe {
        device.CreateCommittedResource(
            &rb_heap,
            D3D12_HEAP_FLAG_NONE,
            &rb_desc,
            D3D12_RESOURCE_STATE_COPY_DEST,
            None,
            &mut rb_opt,
        )?;
    }
    let rb_buf = rb_opt
        .ok_or_else(|| windows_core::Error::from(windows::Win32::Foundation::E_FAIL))?;

    let sub_range = D3D12_BARRIER_SUBRESOURCE_RANGE {
        IndexOrFirstMipLevel: 0,
        NumMipLevels: 0,
        FirstArraySlice: 0,
        NumArraySlices: 0,
        FirstPlane: 0,
        NumPlanes: 0,
    };

    let pre_tb = D3D12_TEXTURE_BARRIER {
        SyncBefore: D3D12_BARRIER_SYNC_RENDER_TARGET,
        SyncAfter: D3D12_BARRIER_SYNC_COPY,
        AccessBefore: if initial_layout == D3D12_BARRIER_LAYOUT_RENDER_TARGET {
            D3D12_BARRIER_ACCESS_RENDER_TARGET
        } else {
            windows::Win32::Graphics::Direct3D12::D3D12_BARRIER_ACCESS_COMMON
        },
        AccessAfter: D3D12_BARRIER_ACCESS_COPY_DEST,
        LayoutBefore: initial_layout,
        LayoutAfter: D3D12_BARRIER_LAYOUT_COPY_DEST,
        pResource: std::mem::ManuallyDrop::new(Some(dst_tex.clone())),
        Subresources: sub_range,
        Flags: D3D12_TEXTURE_BARRIER_FLAG_NONE,
    };
    let pre_group = D3D12_BARRIER_GROUP {
        Type: D3D12_BARRIER_TYPE_TEXTURE,
        NumBarriers: 1,
        Anonymous: D3D12_BARRIER_GROUP_0 {
            pTextureBarriers: &pre_tb,
        },
    };
    unsafe { list7.Barrier(&[pre_group]) };

    let dst_loc = D3D12_TEXTURE_COPY_LOCATION {
        pResource: std::mem::ManuallyDrop::new(Some(dst_tex.clone())),
        Type: D3D12_TEXTURE_COPY_TYPE_SUBRESOURCE_INDEX,
        Anonymous: D3D12_TEXTURE_COPY_LOCATION_0 { SubresourceIndex: 0 },
    };
    let src_loc = D3D12_TEXTURE_COPY_LOCATION {
        pResource: std::mem::ManuallyDrop::new(Some(src_tex.clone())),
        Type: D3D12_TEXTURE_COPY_TYPE_SUBRESOURCE_INDEX,
        Anonymous: D3D12_TEXTURE_COPY_LOCATION_0 { SubresourceIndex: 0 },
    };
    unsafe {
        list.CopyTextureRegion(&dst_loc, 0, 0, 0, &src_loc, None);
    }

    let post_tb = D3D12_TEXTURE_BARRIER {
        SyncBefore: D3D12_BARRIER_SYNC_COPY,
        SyncAfter: D3D12_BARRIER_SYNC_COPY,
        AccessBefore: D3D12_BARRIER_ACCESS_COPY_DEST,
        AccessAfter: D3D12_BARRIER_ACCESS_COPY_SOURCE,
        LayoutBefore: D3D12_BARRIER_LAYOUT_COPY_DEST,
        LayoutAfter: D3D12_BARRIER_LAYOUT_COPY_SOURCE,
        pResource: std::mem::ManuallyDrop::new(Some(dst_tex.clone())),
        Subresources: sub_range,
        Flags: D3D12_TEXTURE_BARRIER_FLAG_NONE,
    };
    let post_group = D3D12_BARRIER_GROUP {
        Type: D3D12_BARRIER_TYPE_TEXTURE,
        NumBarriers: 1,
        Anonymous: D3D12_BARRIER_GROUP_0 {
            pTextureBarriers: &post_tb,
        },
    };
    unsafe { list7.Barrier(&[post_group]) };

    let rb_dst = D3D12_TEXTURE_COPY_LOCATION {
        pResource: std::mem::ManuallyDrop::new(Some(rb_buf.clone())),
        Type: D3D12_TEXTURE_COPY_TYPE_PLACED_FOOTPRINT,
        Anonymous: D3D12_TEXTURE_COPY_LOCATION_0 {
            PlacedFootprint: D3D12_PLACED_SUBRESOURCE_FOOTPRINT {
                Offset: 0,
                Footprint: D3D12_SUBRESOURCE_FOOTPRINT {
                    Format: DXGI_FORMAT_R8G8B8A8_UNORM_SRGB,
                    Width: 512,
                    Height: 1024,
                    Depth: 1,
                    RowPitch: 512 * 4,
                },
            },
        },
    };
    let rb_src = D3D12_TEXTURE_COPY_LOCATION {
        pResource: std::mem::ManuallyDrop::new(Some(dst_tex.clone())),
        Type: D3D12_TEXTURE_COPY_TYPE_SUBRESOURCE_INDEX,
        Anonymous: D3D12_TEXTURE_COPY_LOCATION_0 { SubresourceIndex: 0 },
    };
    unsafe {
        list.CopyTextureRegion(&rb_dst, 0, 0, 0, &rb_src, None);
        list.Close()?;
    }

    let cmd_list: ID3D12CommandList = list.cast()?;
    unsafe {
        queue.ExecuteCommandLists(&[Some(cmd_list)]);
    }

    let fence: ID3D12Fence = unsafe { device.CreateFence(0, D3D12_FENCE_FLAG_NONE)? };
    let ev = unsafe { CreateEventW(None, false, false, None)? };
    unsafe {
        fence.SetEventOnCompletion(1, ev)?;
        queue.Signal(&fence, 1)?;
        WaitForSingleObject(ev, INFINITE);
        let _ = CloseHandle(ev);
        device.GetDeviceRemovedReason()?;
    }

    let read_range = D3D12_RANGE {
        Begin: 0,
        End: rb_size as usize,
    };
    let mut mapped: *mut core::ffi::c_void = core::ptr::null_mut();
    unsafe { rb_buf.Map(0, Some(&read_range), Some(&mut mapped))? };
    let bytes = unsafe { std::slice::from_raw_parts(mapped as *const u8, rb_size as usize) };
    let mut non_black = 0u64;
    let mut luma_sum = 0u64;
    let pixels = 512u64 * 1024u64;
    for px in bytes.chunks_exact(4) {
        let luma = (px[0] as u64 + px[1] as u64 + px[2] as u64) / 3;
        luma_sum += luma;
        if luma > 12 {
            non_black += 1;
        }
    }
    let empty_range = D3D12_RANGE { Begin: 0, End: 0 };
    unsafe { rb_buf.Unmap(0, Some(&empty_range)) };

    let _ = D3D12_RESOURCE_STATE_COMMON;
    Ok((
        (non_black as f32) / (pixels as f32),
        (luma_sum as f32) / (pixels as f32),
    ))
}

unsafe fn verify_multithreaded_vodka_sim(
    device: &ID3D12Device,
) -> Result<(u32, u64, u64, u64), String> {
    // Capture raw unpatched D3D12Core.dll function pointers before installing hooks so Mode 0
    // can simulate mimalloc recycling a freed HostList heap vtable with unpatched pointers.
    let (raw_d3d12_om, raw_d3d12_bar) = unsafe {
        let tmp_alloc: ID3D12CommandAllocator = device
            .CreateCommandAllocator(D3D12_COMMAND_LIST_TYPE_DIRECT)
            .map_err(|e| format!("tmp CreateCommandAllocator: {e:?}"))?;
        let tmp_list: ID3D12GraphicsCommandList = device
            .CreateCommandList(0, D3D12_COMMAND_LIST_TYPE_DIRECT, &tmp_alloc, None)
            .map_err(|e| format!("tmp CreateCommandList: {e:?}"))?;
        let vt = *(tmp_list.as_raw() as *const usize);
        let l0 = &*(vt as *const ID3D12GraphicsCommandList_Vtbl);
        let l7 = &*(vt as *const ID3D12GraphicsCommandList7_Vtbl);
        let pair = (l0.OMSetRenderTargets as usize, l7.Barrier as usize);
        let _ = tmp_list.Close();
        pair
    };

    d3d12_hook::install_sync_for_test()?;
    d3d12_hook::reset_state_for_test();
    d3d12_hook::set_phone_open(true);
    d3d12_hook::set_tiktok_open(true);

    struct CleanupGuard;
    impl Drop for CleanupGuard {
        fn drop(&mut self) {
            d3d12_hook::reset_state_for_test();
        }
    }
    let _cleanup = CleanupGuard;

    let dev10: ID3D12Device10 = device
        .cast()
        .map_err(|e| format!("ID3D12Device10 cast: {e:?}"))?;

    let q_desc = D3D12_COMMAND_QUEUE_DESC {
        Type: D3D12_COMMAND_LIST_TYPE_DIRECT,
        ..Default::default()
    };
    let queue: ID3D12CommandQueue = unsafe {
        device
            .CreateCommandQueue(&q_desc)
            .map_err(|e| format!("CreateCommandQueue: {e:?}"))?
    };

    let rtv_heap_desc = D3D12_DESCRIPTOR_HEAP_DESC {
        Type: D3D12_DESCRIPTOR_HEAP_TYPE_RTV,
        NumDescriptors: 2,
        Flags: D3D12_DESCRIPTOR_HEAP_FLAG_NONE,
        NodeMask: 0,
    };
    let rtv_heap: ID3D12DescriptorHeap = unsafe {
        device
            .CreateDescriptorHeap(&rtv_heap_desc)
            .map_err(|e| format!("CreateDescriptorHeap: {e:?}"))?
    };
    let phone_rtv: D3D12_CPU_DESCRIPTOR_HANDLE =
        unsafe { rtv_heap.GetCPUDescriptorHandleForHeapStart() };

    let default_heap = D3D12_HEAP_PROPERTIES {
        Type: D3D12_HEAP_TYPE_DEFAULT,
        ..Default::default()
    };
    let phone_desc1 = D3D12_RESOURCE_DESC1 {
        Dimension: D3D12_RESOURCE_DIMENSION_TEXTURE2D,
        Width: 512,
        Height: 1024,
        DepthOrArraySize: 1,
        MipLevels: 1,
        Format: DXGI_FORMAT_R8G8B8A8_UNORM_SRGB,
        SampleDesc: DXGI_SAMPLE_DESC {
            Count: 1,
            Quality: 0,
        },
        Layout: D3D12_TEXTURE_LAYOUT_UNKNOWN,
        Flags: D3D12_RESOURCE_FLAG_ALLOW_RENDER_TARGET,
        ..Default::default()
    };
    let mut phone_opt: Option<ID3D12Resource> = None;
    unsafe {
        dev10
            .CreateCommittedResource3(
                &default_heap,
                D3D12_HEAP_FLAG_NONE,
                &phone_desc1,
                D3D12_BARRIER_LAYOUT_GENERIC_READ,
                None,
                None,
                None,
                &mut phone_opt,
            )
            .map_err(|e| format!("CreateCommittedResource3(phone_rt): {e:?}"))?;
    }
    let phone_rt = phone_opt.ok_or_else(|| "phone_rt null".to_string())?;

    // Exact GTA VI RTV setup: res_fmt=29 (R8G8B8A8_UNORM_SRGB), rtv_fmt=28 (R8G8B8A8_UNORM).
    let rtv_desc = D3D12_RENDER_TARGET_VIEW_DESC {
        Format: DXGI_FORMAT_R8G8B8A8_UNORM,
        ViewDimension: D3D12_RTV_DIMENSION_TEXTURE2D,
        Anonymous: D3D12_RENDER_TARGET_VIEW_DESC_0 {
            Texture2D: D3D12_TEX2D_RTV {
                MipSlice: 0,
                PlaneSlice: 0,
            },
        },
    };
    unsafe {
        device.CreateRenderTargetView(&phone_rt, Some(&rtv_desc), phone_rtv);
    }

    // Simulated swapchain backbuffer (1920x1080 ALLOW_RENDER_TARGET in legacy PRESENT state).
    let back_desc = D3D12_RESOURCE_DESC {
        Dimension: D3D12_RESOURCE_DIMENSION_TEXTURE2D,
        Width: 1920,
        Height: 1080,
        DepthOrArraySize: 1,
        MipLevels: 1,
        Format: DXGI_FORMAT_R8G8B8A8_UNORM,
        SampleDesc: DXGI_SAMPLE_DESC {
            Count: 1,
            Quality: 0,
        },
        Layout: D3D12_TEXTURE_LAYOUT_UNKNOWN,
        Flags: D3D12_RESOURCE_FLAG_ALLOW_RENDER_TARGET,
        ..Default::default()
    };
    let mut back_opt: Option<ID3D12Resource> = None;
    unsafe {
        device
            .CreateCommittedResource(
                &default_heap,
                D3D12_HEAP_FLAG_NONE,
                &back_desc,
                D3D12_RESOURCE_STATE_PRESENT,
                None,
                &mut back_opt,
            )
            .map_err(|e| format!("CreateCommittedResource(back_rt): {e:?}"))?;
    }
    let back_rt = back_opt.ok_or_else(|| "back_rt null".to_string())?;

    let buf_bytes = 512u64 * 4u64 * 1024u64;
    let buf_desc = D3D12_RESOURCE_DESC {
        Dimension: D3D12_RESOURCE_DIMENSION_BUFFER,
        Width: buf_bytes,
        Height: 1,
        DepthOrArraySize: 1,
        MipLevels: 1,
        SampleDesc: DXGI_SAMPLE_DESC {
            Count: 1,
            Quality: 0,
        },
        Layout: D3D12_TEXTURE_LAYOUT_ROW_MAJOR,
        Flags: D3D12_RESOURCE_FLAG_NONE,
        ..Default::default()
    };
    let rb_heap = D3D12_HEAP_PROPERTIES {
        Type: D3D12_HEAP_TYPE_READBACK,
        ..Default::default()
    };
    let mut rb_opt: Option<ID3D12Resource> = None;
    unsafe {
        device
            .CreateCommittedResource(
                &rb_heap,
                D3D12_HEAP_FLAG_NONE,
                &buf_desc,
                D3D12_RESOURCE_STATE_COPY_DEST,
                None,
                &mut rb_opt,
            )
            .map_err(|e| format!("CreateCommittedResource(rb_buf): {e:?}"))?;
    }
    let rb_buf = rb_opt.ok_or_else(|| "rb_buf null".to_string())?;

    // Cyan poison upload buffer (#00FFFF) used on idle frames to verify Present-only refresh overwrites it.
    let up_heap = D3D12_HEAP_PROPERTIES {
        Type: D3D12_HEAP_TYPE_UPLOAD,
        ..Default::default()
    };
    let mut cyan_opt: Option<ID3D12Resource> = None;
    unsafe {
        device
            .CreateCommittedResource(
                &up_heap,
                D3D12_HEAP_FLAG_NONE,
                &buf_desc,
                D3D12_RESOURCE_STATE_GENERIC_READ,
                None,
                &mut cyan_opt,
            )
            .map_err(|e| format!("CreateCommittedResource(cyan_buf): {e:?}"))?;
    }
    let cyan_buf = cyan_opt.ok_or_else(|| "cyan_buf null".to_string())?;
    unsafe {
        let mut ptr: *mut core::ffi::c_void = core::ptr::null_mut();
        cyan_buf
            .Map(0, None, Some(&mut ptr))
            .map_err(|e| format!("cyan Map: {e:?}"))?;
        let slice = std::slice::from_raw_parts_mut(ptr as *mut u8, buf_bytes as usize);
        for px in slice.chunks_exact_mut(4) {
            px[0] = 0;
            px[1] = 255;
            px[2] = 255;
            px[3] = 255;
        }
        cyan_buf.Unmap(0, None);
    }

    let mk_list =
        || -> Result<(ID3D12CommandAllocator, ID3D12GraphicsCommandList, usize), String> {
            let alloc: ID3D12CommandAllocator = unsafe {
                device
                    .CreateCommandAllocator(D3D12_COMMAND_LIST_TYPE_DIRECT)
                    .map_err(|e| format!("CreateCommandAllocator: {e:?}"))?
            };
            let list: ID3D12GraphicsCommandList = unsafe {
                device
                    .CreateCommandList(0, D3D12_COMMAND_LIST_TYPE_DIRECT, &alloc, None)
                    .map_err(|e| format!("CreateCommandList: {e:?}"))?
            };
            let open_vtbl = unsafe { *(list.as_raw() as *const usize) };
            unsafe {
                list.Close().map_err(|e| format!("initial Close: {e:?}"))?;
            }
            Ok((alloc, list, open_vtbl))
        };

    let (alloc_phone, list_phone, phone_open_vtbl) = mk_list()?;
    let (alloc_bar, list_bar, _) = mk_list()?;
    let (alloc_present, list_present, _) = mk_list()?;
    let (alloc_rb, list_rb, _) = mk_list()?;

    let fence: ID3D12Fence = unsafe {
        device
            .CreateFence(0, D3D12_FENCE_FLAG_NONE)
            .map_err(|e| format!("CreateFence: {e:?}"))?
    };
    let ev = unsafe {
        CreateEventW(None, false, false, None).map_err(|e| format!("CreateEventW: {e:?}"))?
    };
    let mut fence_val = 0u64;

    let sub_range = D3D12_BARRIER_SUBRESOURCE_RANGE {
        IndexOrFirstMipLevel: 0,
        NumMipLevels: 0,
        FirstArraySlice: 0,
        NumArraySlices: 0,
        FirstPlane: 0,
        NumPlanes: 0,
    };

    let record_worker_draw = |alloc_raw: usize,
                              list_raw: usize,
                              phone_raw: usize,
                              rtv_ptr: usize|
     -> Result<(), String> {
        std::thread::spawn(move || unsafe {
            let a_ptr = alloc_raw as *mut core::ffi::c_void;
            let l_ptr = list_raw as *mut core::ffi::c_void;
            let p_ptr = phone_raw as *mut core::ffi::c_void;
            let alloc_b = ID3D12CommandAllocator::from_raw_borrowed(&a_ptr)
                .ok_or_else(|| "worker alloc borrow".to_string())?;
            let list_b = ID3D12GraphicsCommandList::from_raw_borrowed(&l_ptr)
                .ok_or_else(|| "worker list borrow".to_string())?;
            let phone_b = ID3D12Resource::from_raw_borrowed(&p_ptr)
                .ok_or_else(|| "worker phone borrow".to_string())?;
            let list7: ID3D12GraphicsCommandList7 = list_b
                .cast()
                .map_err(|e| format!("worker list7 cast: {e:?}"))?;

            alloc_b
                .Reset()
                .map_err(|e| format!("worker alloc Reset: {e:?}"))?;
            list_b
                .Reset(alloc_b, None)
                .map_err(|e| format!("worker list Reset: {e:?}"))?;

            let to_rt = D3D12_TEXTURE_BARRIER {
                SyncBefore: D3D12_BARRIER_SYNC_ALL_SHADING,
                SyncAfter: D3D12_BARRIER_SYNC_RENDER_TARGET,
                AccessBefore: D3D12_BARRIER_ACCESS_SHADER_RESOURCE,
                AccessAfter: D3D12_BARRIER_ACCESS_RENDER_TARGET,
                LayoutBefore: D3D12_BARRIER_LAYOUT_GENERIC_READ,
                LayoutAfter: D3D12_BARRIER_LAYOUT_RENDER_TARGET,
                pResource: std::mem::ManuallyDrop::new(Some(phone_b.clone())),
                Subresources: D3D12_BARRIER_SUBRESOURCE_RANGE {
                    IndexOrFirstMipLevel: 0,
                    NumMipLevels: 0,
                    FirstArraySlice: 0,
                    NumArraySlices: 0,
                    FirstPlane: 0,
                    NumPlanes: 0,
                },
                Flags: D3D12_TEXTURE_BARRIER_FLAG_NONE,
            };
            let grp = D3D12_BARRIER_GROUP {
                Type: D3D12_BARRIER_TYPE_TEXTURE,
                NumBarriers: 1,
                Anonymous: D3D12_BARRIER_GROUP_0 {
                    pTextureBarriers: &to_rt,
                },
            };
            list7.Barrier(&[grp]);

            let rtv = D3D12_CPU_DESCRIPTOR_HANDLE { ptr: rtv_ptr };
            list_b.OMSetRenderTargets(1, Some(&rtv), false, None);
            // Bright magenta (#FF00FF) simulating GTA VI phone home screen redraw!
            let magenta = [1.0f32, 0.0, 1.0, 1.0];
            list_b.ClearRenderTargetView(rtv, &magenta, None);
            // Crucial VODKA LARP_DEFER_LISTS=1 behavior: DO NOT close on worker thread!
            Ok::<(), String>(())
        })
        .join()
        .map_err(|_| "worker thread panicked".to_string())?
    };

    let record_present_list = || -> Result<ID3D12CommandList, String> {
        unsafe {
            alloc_present
                .Reset()
                .map_err(|e| format!("alloc_present Reset: {e:?}"))?;
            list_present
                .Reset(&alloc_present, None)
                .map_err(|e| format!("list_present Reset: {e:?}"))?;
            let b1 = D3D12_RESOURCE_BARRIER {
                Type: D3D12_RESOURCE_BARRIER_TYPE_TRANSITION,
                Flags: D3D12_RESOURCE_BARRIER_FLAG_NONE,
                Anonymous: D3D12_RESOURCE_BARRIER_0 {
                    Transition: std::mem::ManuallyDrop::new(D3D12_RESOURCE_TRANSITION_BARRIER {
                        pResource: std::mem::ManuallyDrop::new(Some(back_rt.clone())),
                        Subresource: D3D12_RESOURCE_BARRIER_ALL_SUBRESOURCES,
                        StateBefore: D3D12_RESOURCE_STATE_PRESENT,
                        StateAfter: D3D12_RESOURCE_STATE_COPY_DEST,
                    }),
                },
            };
            let b2 = D3D12_RESOURCE_BARRIER {
                Type: D3D12_RESOURCE_BARRIER_TYPE_TRANSITION,
                Flags: D3D12_RESOURCE_BARRIER_FLAG_NONE,
                Anonymous: D3D12_RESOURCE_BARRIER_0 {
                    Transition: std::mem::ManuallyDrop::new(D3D12_RESOURCE_TRANSITION_BARRIER {
                        pResource: std::mem::ManuallyDrop::new(Some(back_rt.clone())),
                        Subresource: D3D12_RESOURCE_BARRIER_ALL_SUBRESOURCES,
                        StateBefore: D3D12_RESOURCE_STATE_COPY_DEST,
                        StateAfter: D3D12_RESOURCE_STATE_PRESENT,
                    }),
                },
            };
            list_present.ResourceBarrier(&[b1]);
            list_present.ResourceBarrier(&[b2]);
            list_present
                .Close()
                .map_err(|e| format!("list_present Close: {e:?}"))?;
            list_present
                .cast()
                .map_err(|e| format!("list_present cast: {e:?}"))
        }
    };

    let total_frames = 48u32;
    let (_, om0, bar0, pres0, _) = d3d12_hook::debug_counters();

    for frame in 0..total_frames {
        std::thread::sleep(Duration::from_millis(10));
        let mode = frame % 4;
        let mut restore_tiktok = false;

        match mode {
            0 => {
                // Mode 0: Simulate mimalloc recycling phone_open_vtbl with raw unpatched D3D12Core
                // pointers while list_phone is closed, then verify closed-vtable Reset + re-patching
                // + cross-thread worker draw -> main thread Barrier(2->1) + Close!
                unsafe {
                    use windows::Win32::System::Memory::{PAGE_READWRITE, VirtualProtect};
                    let l0 = phone_open_vtbl as *mut ID3D12GraphicsCommandList_Vtbl;
                    let l7 = phone_open_vtbl as *mut ID3D12GraphicsCommandList7_Vtbl;
                    let slot_om = (&raw mut (*l0).OMSetRenderTargets).cast::<usize>();
                    let slot_bar = (&raw mut (*l7).Barrier).cast::<usize>();
                    let mut old = Default::default();
                    if VirtualProtect(slot_om.cast(), 8, PAGE_READWRITE, &mut old).is_ok() {
                        slot_om.write_volatile(raw_d3d12_om);
                        let _ = VirtualProtect(slot_om.cast(), 8, old, &mut old);
                    }
                    if VirtualProtect(slot_bar.cast(), 8, PAGE_READWRITE, &mut old).is_ok() {
                        slot_bar.write_volatile(raw_d3d12_bar);
                        let _ = VirtualProtect(slot_bar.cast(), 8, old, &mut old);
                    }
                }
                record_worker_draw(
                    alloc_phone.as_raw() as usize,
                    list_phone.as_raw() as usize,
                    phone_rt.as_raw() as usize,
                    phone_rtv.ptr,
                )?;
                let list_phone7: ID3D12GraphicsCommandList7 = list_phone
                    .cast()
                    .map_err(|e| format!("list_phone7 cast: {e:?}"))?;
                let to_read = D3D12_TEXTURE_BARRIER {
                    SyncBefore: D3D12_BARRIER_SYNC_RENDER_TARGET,
                    SyncAfter: D3D12_BARRIER_SYNC_ALL_SHADING,
                    AccessBefore: D3D12_BARRIER_ACCESS_RENDER_TARGET,
                    AccessAfter: D3D12_BARRIER_ACCESS_SHADER_RESOURCE,
                    LayoutBefore: D3D12_BARRIER_LAYOUT_RENDER_TARGET,
                    LayoutAfter: D3D12_BARRIER_LAYOUT_GENERIC_READ,
                    pResource: std::mem::ManuallyDrop::new(Some(phone_rt.clone())),
                    Subresources: sub_range,
                    Flags: D3D12_TEXTURE_BARRIER_FLAG_NONE,
                };
                let grp = D3D12_BARRIER_GROUP {
                    Type: D3D12_BARRIER_TYPE_TEXTURE,
                    NumBarriers: 1,
                    Anonymous: D3D12_BARRIER_GROUP_0 {
                        pTextureBarriers: &to_read,
                    },
                };
                unsafe {
                    list_phone7.Barrier(&[grp]);
                    list_phone
                        .Close()
                        .map_err(|e| format!("mode0 Close: {e:?}"))?;
                    let c0: ID3D12CommandList = list_phone
                        .cast()
                        .map_err(|e| format!("mode0 cast: {e:?}"))?;
                    queue.ExecuteCommandLists(&[Some(c0)]);
                }
            }
            1 => {
                // Mode 1: Full VODKA pipeline (worker draw -> main Barrier(2->1) + Close + Host::present).
                record_worker_draw(
                    alloc_phone.as_raw() as usize,
                    list_phone.as_raw() as usize,
                    phone_rt.as_raw() as usize,
                    phone_rtv.ptr,
                )?;
                let list_phone7: ID3D12GraphicsCommandList7 = list_phone
                    .cast()
                    .map_err(|e| format!("list_phone7 cast: {e:?}"))?;
                let to_read = D3D12_TEXTURE_BARRIER {
                    SyncBefore: D3D12_BARRIER_SYNC_RENDER_TARGET,
                    SyncAfter: D3D12_BARRIER_SYNC_ALL_SHADING,
                    AccessBefore: D3D12_BARRIER_ACCESS_RENDER_TARGET,
                    AccessAfter: D3D12_BARRIER_ACCESS_SHADER_RESOURCE,
                    LayoutBefore: D3D12_BARRIER_LAYOUT_RENDER_TARGET,
                    LayoutAfter: D3D12_BARRIER_LAYOUT_GENERIC_READ,
                    pResource: std::mem::ManuallyDrop::new(Some(phone_rt.clone())),
                    Subresources: sub_range,
                    Flags: D3D12_TEXTURE_BARRIER_FLAG_NONE,
                };
                let grp = D3D12_BARRIER_GROUP {
                    Type: D3D12_BARRIER_TYPE_TEXTURE,
                    NumBarriers: 1,
                    Anonymous: D3D12_BARRIER_GROUP_0 {
                        pTextureBarriers: &to_read,
                    },
                };
                unsafe {
                    list_phone7.Barrier(&[grp]);
                    list_phone
                        .Close()
                        .map_err(|e| format!("mode1 Close: {e:?}"))?;
                }
                let cp = record_present_list()?;
                unsafe {
                    let c0: ID3D12CommandList = list_phone
                        .cast()
                        .map_err(|e| format!("mode1 cast: {e:?}"))?;
                    queue.ExecuteCommandLists(&[Some(c0), Some(cp)]);
                }
            }
            2 => {
                // Mode 2: Idle frame (no phone_rt draw). Poison phone_rt with solid cyan (#00FFFF),
                // then run ONLY Host::present list to prove Present refresh overwrites phone_rt at 60 FPS!
                unsafe {
                    alloc_bar
                        .Reset()
                        .map_err(|e| format!("mode2 alloc_bar Reset: {e:?}"))?;
                    list_bar
                        .Reset(&alloc_bar, None)
                        .map_err(|e| format!("mode2 list_bar Reset: {e:?}"))?;
                    let list_bar7: ID3D12GraphicsCommandList7 = list_bar
                        .cast()
                        .map_err(|e| format!("list_bar7 cast: {e:?}"))?;
                    let pre = D3D12_TEXTURE_BARRIER {
                        SyncBefore: D3D12_BARRIER_SYNC_ALL_SHADING,
                        SyncAfter: D3D12_BARRIER_SYNC_COPY,
                        AccessBefore: D3D12_BARRIER_ACCESS_SHADER_RESOURCE,
                        AccessAfter: D3D12_BARRIER_ACCESS_COPY_DEST,
                        LayoutBefore: D3D12_BARRIER_LAYOUT_GENERIC_READ,
                        LayoutAfter: D3D12_BARRIER_LAYOUT_COPY_DEST,
                        pResource: std::mem::ManuallyDrop::new(Some(phone_rt.clone())),
                        Subresources: sub_range,
                        Flags: D3D12_TEXTURE_BARRIER_FLAG_NONE,
                    };
                    let pre_g = D3D12_BARRIER_GROUP {
                        Type: D3D12_BARRIER_TYPE_TEXTURE,
                        NumBarriers: 1,
                        Anonymous: D3D12_BARRIER_GROUP_0 {
                            pTextureBarriers: &pre,
                        },
                    };
                    list_bar7.Barrier(&[pre_g]);

                    let dst_loc = D3D12_TEXTURE_COPY_LOCATION {
                        pResource: std::mem::ManuallyDrop::new(Some(phone_rt.clone())),
                        Type: D3D12_TEXTURE_COPY_TYPE_SUBRESOURCE_INDEX,
                        Anonymous: D3D12_TEXTURE_COPY_LOCATION_0 { SubresourceIndex: 0 },
                    };
                    let src_loc = D3D12_TEXTURE_COPY_LOCATION {
                        pResource: std::mem::ManuallyDrop::new(Some(cyan_buf.clone())),
                        Type: D3D12_TEXTURE_COPY_TYPE_PLACED_FOOTPRINT,
                        Anonymous: D3D12_TEXTURE_COPY_LOCATION_0 {
                            PlacedFootprint: D3D12_PLACED_SUBRESOURCE_FOOTPRINT {
                                Offset: 0,
                                Footprint: D3D12_SUBRESOURCE_FOOTPRINT {
                                    Format: DXGI_FORMAT_R8G8B8A8_UNORM_SRGB,
                                    Width: 512,
                                    Height: 1024,
                                    Depth: 1,
                                    RowPitch: 512 * 4,
                                },
                            },
                        },
                    };
                    list_bar.CopyTextureRegion(&dst_loc, 0, 0, 0, &src_loc, None);

                    let post = D3D12_TEXTURE_BARRIER {
                        SyncBefore: D3D12_BARRIER_SYNC_COPY,
                        SyncAfter: D3D12_BARRIER_SYNC_ALL_SHADING,
                        AccessBefore: D3D12_BARRIER_ACCESS_COPY_DEST,
                        AccessAfter: D3D12_BARRIER_ACCESS_SHADER_RESOURCE,
                        LayoutBefore: D3D12_BARRIER_LAYOUT_COPY_DEST,
                        LayoutAfter: D3D12_BARRIER_LAYOUT_GENERIC_READ,
                        pResource: std::mem::ManuallyDrop::new(Some(phone_rt.clone())),
                        Subresources: sub_range,
                        Flags: D3D12_TEXTURE_BARRIER_FLAG_NONE,
                    };
                    let post_g = D3D12_BARRIER_GROUP {
                        Type: D3D12_BARRIER_TYPE_TEXTURE,
                        NumBarriers: 1,
                        Anonymous: D3D12_BARRIER_GROUP_0 {
                            pTextureBarriers: &post,
                        },
                    };
                    list_bar7.Barrier(&[post_g]);
                    list_bar
                        .Close()
                        .map_err(|e| format!("mode2 list_bar Close: {e:?}"))?;
                }
                let cp = record_present_list()?;
                unsafe {
                    let cb: ID3D12CommandList = list_bar
                        .cast()
                        .map_err(|e| format!("mode2 cb cast: {e:?}"))?;
                    queue.ExecuteCommandLists(&[Some(cb), Some(cp)]);
                }
            }
            _ => {
                // Mode 3: Split-list cross-thread OmFallback test!
                // Worker draws magenta on list_phone -> main closes list_phone WITHOUT barrier (must trigger hook_close OmFallback!),
                // then we pause tiktok_open during list_bar's Barrier(2->1) so ONLY hook_close could have overwritten magenta!
                record_worker_draw(
                    alloc_phone.as_raw() as usize,
                    list_phone.as_raw() as usize,
                    phone_rt.as_raw() as usize,
                    phone_rtv.ptr,
                )?;
                unsafe {
                    list_phone
                        .Close()
                        .map_err(|e| format!("mode3 list_phone Close: {e:?}"))?;
                }
                d3d12_hook::set_tiktok_open(false);
                restore_tiktok = true;

                unsafe {
                    alloc_bar
                        .Reset()
                        .map_err(|e| format!("mode3 alloc_bar Reset: {e:?}"))?;
                    list_bar
                        .Reset(&alloc_bar, None)
                        .map_err(|e| format!("mode3 list_bar Reset: {e:?}"))?;
                    let list_bar7: ID3D12GraphicsCommandList7 = list_bar
                        .cast()
                        .map_err(|e| format!("list_bar7 cast: {e:?}"))?;
                    let to_read = D3D12_TEXTURE_BARRIER {
                        SyncBefore: D3D12_BARRIER_SYNC_RENDER_TARGET,
                        SyncAfter: D3D12_BARRIER_SYNC_ALL_SHADING,
                        AccessBefore: D3D12_BARRIER_ACCESS_RENDER_TARGET,
                        AccessAfter: D3D12_BARRIER_ACCESS_SHADER_RESOURCE,
                        LayoutBefore: D3D12_BARRIER_LAYOUT_RENDER_TARGET,
                        LayoutAfter: D3D12_BARRIER_LAYOUT_GENERIC_READ,
                        pResource: std::mem::ManuallyDrop::new(Some(phone_rt.clone())),
                        Subresources: sub_range,
                        Flags: D3D12_TEXTURE_BARRIER_FLAG_NONE,
                    };
                    let grp = D3D12_BARRIER_GROUP {
                        Type: D3D12_BARRIER_TYPE_TEXTURE,
                        NumBarriers: 1,
                        Anonymous: D3D12_BARRIER_GROUP_0 {
                            pTextureBarriers: &to_read,
                        },
                    };
                    list_bar7.Barrier(&[grp]);
                    list_bar
                        .Close()
                        .map_err(|e| format!("mode3 list_bar Close: {e:?}"))?;

                    let c0: ID3D12CommandList = list_phone
                        .cast()
                        .map_err(|e| format!("mode3 c0 cast: {e:?}"))?;
                    let cb: ID3D12CommandList = list_bar
                        .cast()
                        .map_err(|e| format!("mode3 cb cast: {e:?}"))?;
                    queue.ExecuteCommandLists(&[Some(c0), Some(cb)]);
                }
            }
        }

        // Readback phone_rt and assert 0 magenta, 0 cyan, and valid TikTok frame on EVERY frame!
        unsafe {
            alloc_rb
                .Reset()
                .map_err(|e| format!("alloc_rb Reset: {e:?}"))?;
            list_rb
                .Reset(&alloc_rb, None)
                .map_err(|e| format!("list_rb Reset: {e:?}"))?;
            let list_rb7: ID3D12GraphicsCommandList7 = list_rb
                .cast()
                .map_err(|e| format!("list_rb7 cast: {e:?}"))?;

            let pre = D3D12_TEXTURE_BARRIER {
                SyncBefore: D3D12_BARRIER_SYNC_ALL_SHADING,
                SyncAfter: D3D12_BARRIER_SYNC_COPY,
                AccessBefore: D3D12_BARRIER_ACCESS_SHADER_RESOURCE,
                AccessAfter: D3D12_BARRIER_ACCESS_COPY_SOURCE,
                LayoutBefore: D3D12_BARRIER_LAYOUT_GENERIC_READ,
                LayoutAfter: D3D12_BARRIER_LAYOUT_COPY_SOURCE,
                pResource: std::mem::ManuallyDrop::new(Some(phone_rt.clone())),
                Subresources: sub_range,
                Flags: D3D12_TEXTURE_BARRIER_FLAG_NONE,
            };
            let pre_g = D3D12_BARRIER_GROUP {
                Type: D3D12_BARRIER_TYPE_TEXTURE,
                NumBarriers: 1,
                Anonymous: D3D12_BARRIER_GROUP_0 {
                    pTextureBarriers: &pre,
                },
            };
            list_rb7.Barrier(&[pre_g]);

            let rb_dst = D3D12_TEXTURE_COPY_LOCATION {
                pResource: std::mem::ManuallyDrop::new(Some(rb_buf.clone())),
                Type: D3D12_TEXTURE_COPY_TYPE_PLACED_FOOTPRINT,
                Anonymous: D3D12_TEXTURE_COPY_LOCATION_0 {
                    PlacedFootprint: D3D12_PLACED_SUBRESOURCE_FOOTPRINT {
                        Offset: 0,
                        Footprint: D3D12_SUBRESOURCE_FOOTPRINT {
                            Format: DXGI_FORMAT_R8G8B8A8_UNORM_SRGB,
                            Width: 512,
                            Height: 1024,
                            Depth: 1,
                            RowPitch: 512 * 4,
                        },
                    },
                },
            };
            let rb_src = D3D12_TEXTURE_COPY_LOCATION {
                pResource: std::mem::ManuallyDrop::new(Some(phone_rt.clone())),
                Type: D3D12_TEXTURE_COPY_TYPE_SUBRESOURCE_INDEX,
                Anonymous: D3D12_TEXTURE_COPY_LOCATION_0 { SubresourceIndex: 0 },
            };
            list_rb.CopyTextureRegion(&rb_dst, 0, 0, 0, &rb_src, None);

            let post = D3D12_TEXTURE_BARRIER {
                SyncBefore: D3D12_BARRIER_SYNC_COPY,
                SyncAfter: D3D12_BARRIER_SYNC_ALL_SHADING,
                AccessBefore: D3D12_BARRIER_ACCESS_COPY_SOURCE,
                AccessAfter: D3D12_BARRIER_ACCESS_SHADER_RESOURCE,
                LayoutBefore: D3D12_BARRIER_LAYOUT_COPY_SOURCE,
                LayoutAfter: D3D12_BARRIER_LAYOUT_GENERIC_READ,
                pResource: std::mem::ManuallyDrop::new(Some(phone_rt.clone())),
                Subresources: sub_range,
                Flags: D3D12_TEXTURE_BARRIER_FLAG_NONE,
            };
            let post_g = D3D12_BARRIER_GROUP {
                Type: D3D12_BARRIER_TYPE_TEXTURE,
                NumBarriers: 1,
                Anonymous: D3D12_BARRIER_GROUP_0 {
                    pTextureBarriers: &post,
                },
            };
            list_rb7.Barrier(&[post_g]);
            list_rb
                .Close()
                .map_err(|e| format!("list_rb Close: {e:?}"))?;

            let crb: ID3D12CommandList = list_rb
                .cast()
                .map_err(|e| format!("crb cast: {e:?}"))?;
            queue.ExecuteCommandLists(&[Some(crb)]);

            fence_val += 1;
            fence
                .SetEventOnCompletion(fence_val, ev)
                .map_err(|e| format!("SetEventOnCompletion: {e:?}"))?;
            queue
                .Signal(&fence, fence_val)
                .map_err(|e| format!("Signal: {e:?}"))?;
            WaitForSingleObject(ev, INFINITE);
            device
                .GetDeviceRemovedReason()
                .map_err(|e| format!("DeviceRemoved at frame {frame} mode {mode}: {e:?}"))?;

            let read_range = D3D12_RANGE {
                Begin: 0,
                End: buf_bytes as usize,
            };
            let mut mapped: *mut core::ffi::c_void = core::ptr::null_mut();
            rb_buf
                .Map(0, Some(&read_range), Some(&mut mapped))
                .map_err(|e| format!("rb Map: {e:?}"))?;
            let bytes = std::slice::from_raw_parts(mapped as *const u8, buf_bytes as usize);
            let mut magenta_px = 0u64;
            let mut cyan_px = 0u64;
            let mut non_black_px = 0u64;
            let total_px = 512u64 * 1024u64;
            for px in bytes.chunks_exact(4) {
                let r = px[0];
                let g = px[1];
                let b = px[2];
                if r > 220 && g < 30 && b > 220 {
                    magenta_px += 1;
                }
                if r < 25 && g > 230 && b > 230 {
                    cyan_px += 1;
                }
                let luma = (r as u64 + g as u64 + b as u64) / 3;
                if luma > 12 {
                    non_black_px += 1;
                }
            }
            let empty_range = D3D12_RANGE { Begin: 0, End: 0 };
            rb_buf.Unmap(0, Some(&empty_range));

            let mag_ratio = (magenta_px as f32) / (total_px as f32);
            let cyan_ratio = (cyan_px as f32) / (total_px as f32);
            let nb_ratio = (non_black_px as f32) / (total_px as f32);

            if mag_ratio > 0.01 {
                let _ = CloseHandle(ev);
                return Err(format!(
                    "frame {frame} (mode {mode}) leaked phone home screen! magenta={mag_ratio:.3}"
                ));
            }
            if mode == 2 && cyan_ratio > 0.05 {
                let _ = CloseHandle(ev);
                return Err(format!(
                    "frame {frame} (mode 2 Present refresh) failed to overwrite idle phone_rt! cyan={cyan_ratio:.3}"
                ));
            }
            if nb_ratio < 0.15 {
                let _ = CloseHandle(ev);
                return Err(format!(
                    "frame {frame} (mode {mode}) dark/blank TikTok frame! non_black={nb_ratio:.3}"
                ));
            }
        }

        if restore_tiktok {
            d3d12_hook::set_tiktok_open(true);
        }
    }

    // Also verify 2nd phone open cycle without any new OMSetRenderTargets on phone_rt:
    // closing and re-opening the phone must retain ACTIVE_PHONE_RT and immediately resume
    // queue-serialized 3D blitting without falling back to the 2D overlay!
    d3d12_hook::set_tiktok_open(false);
    d3d12_hook::set_phone_open(false);
    std::thread::sleep(Duration::from_millis(12));
    d3d12_hook::set_phone_open(true);
    d3d12_hook::set_tiktok_open(true);
    let cp_reopen = record_present_list()?;
    unsafe {
        queue.ExecuteCommandLists(&[Some(cp_reopen)]);
        fence_val += 1;
        fence
            .SetEventOnCompletion(fence_val, ev)
            .map_err(|e| format!("reopen SetEventOnCompletion: {e:?}"))?;
        queue
            .Signal(&fence, fence_val)
            .map_err(|e| format!("reopen Signal: {e:?}"))?;
        WaitForSingleObject(ev, INFINITE);
    }
    if !d3d12_hook::is_blit_active() {
        unsafe {
            let _ = CloseHandle(ev);
        }
        return Err("2nd phone open lost ACTIVE_PHONE_RT (would fall back to 2D overlay!)".into());
    }

    unsafe {
        let _ = CloseHandle(ev);
    }

    let (om_binds, om1, bar1, pres1, pending_len) = d3d12_hook::debug_counters();
    let om_delta = om1.saturating_sub(om0);
    let bar_delta = bar1.saturating_sub(bar0);
    let pres_delta = pres1.saturating_sub(pres0);

    if pending_len != 0 {
        return Err(format!("leaked pending_len={pending_len}"));
    }
    if om_binds < 30 || om_delta < 12 || bar_delta < 20 || pres_delta < 12 {
        return Err(format!(
            "unexpected counters: binds={om_binds} om={om_delta} bar={bar_delta} pres={pres_delta}"
        ));
    }

    Ok((total_frames, om_delta, bar_delta, pres_delta))
}
