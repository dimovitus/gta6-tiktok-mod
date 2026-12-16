use std::cell::RefCell;
use std::path::PathBuf;
use std::rc::Rc;

use webview2_com::Microsoft::Web::WebView2::Win32::{
    COREWEBVIEW2_COLOR, COREWEBVIEW2_MOUSE_EVENT_KIND, COREWEBVIEW2_MOUSE_EVENT_VIRTUAL_KEYS,
    COREWEBVIEW2_MOVE_FOCUS_REASON_PROGRAMMATIC, CreateCoreWebView2EnvironmentWithOptions,
    ICoreWebView2, ICoreWebView2CompositionController, ICoreWebView2Controller,
    ICoreWebView2Controller2, ICoreWebView2Environment, ICoreWebView2Environment3,
    ICoreWebView2EnvironmentOptions, ICoreWebView2Settings2, ICoreWebView2_8,
};
use webview2_com::{
    AddScriptToExecuteOnDocumentCreatedCompletedHandler, CoreWebView2EnvironmentOptions,
    CreateCoreWebView2CompositionControllerCompletedHandler,
    CreateCoreWebView2EnvironmentCompletedHandler, ExecuteScriptCompletedHandler,
    NewWindowRequestedEventHandler, WebMessageReceivedEventHandler, take_pwstr,
};
use windows::System::DispatcherQueueController;
use windows::UI::Composition::Desktop::DesktopWindowTarget;
use windows::UI::Composition::{Compositor, ContainerVisual, Visual};
use windows::Win32::Foundation::{HWND, LPARAM, POINT, RECT, WPARAM};
use windows::Win32::System::WinRT::Composition::ICompositorDesktopInterop;
use windows::Win32::System::WinRT::{
    CreateDispatcherQueueController, DQTAT_COM_NONE, DQTYPE_THREAD_CURRENT, DispatcherQueueOptions,
};
use windows::Win32::UI::WindowsAndMessaging::{HCURSOR, PostMessageW, WM_APP};
use windows_core::{HSTRING, Interface, IUnknown, PCWSTR, w};
use windows_numerics::Vector2;

use crate::capture::{global_bridge, log_line};
use crate::homography::{Homography, LOGICAL_H, LOGICAL_W};

pub const WM_APP_WEB_CLOSE: u32 = WM_APP + 102;

const TIKTOK_URL: PCWSTR = w!("https://www.tiktok.com/foryou");
const DESKTOP_USER_AGENT: PCWSTR = w!(
    "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/134.0.0.0 Safari/537.36 Edg/134.0.0.0"
);

const MOBILE_TIKTOK_SCRIPT: &str = r#"
(() => {
  if (!location.hostname.includes('tiktok.com')) return;
  if (window.__vodkaTikTokInjected) return;
  window.__vodkaTikTokInjected = true;

  const style = document.createElement('style');
  style.id = 'vodka-tiktok-phone-css';
  style.textContent = `
    html, body {
      margin: 0 !important;
      padding: 0 !important;
      width: 100vw !important;
      max-width: 100vw !important;
      overflow-x: hidden !important;
      background: #000 !important;
      scrollbar-width: none !important;
    }
    ::-webkit-scrollbar { display: none !important; width: 0 !important; height: 0 !important; }
    [data-e2e="nav-sidebar"],
    [class*="DivSideNavContainer"],
    [class*="SideNavContainer"],
    [class*="StyledSideNav"],
    [class*="SideNav"],
    [class*="SideBar"],
    [class*="NavWrapper"],
    [class*="DivLeftContainer"],
    [class*="DivHeaderContainer"],
    [class*="DivGetAppButton"],
    [id="app-header"],
    header[role="banner"],
    aside,
    nav {
      display: none !important;
      width: 0 !important;
      min-width: 0 !important;
      flex: 0 0 0 !important;
    }
    [id="app"],
    [class*="DivBodyContainer"],
    [class*="DivMainContainer"],
    [class*="DivMainContent"],
    [class*="DivColumnListContainer"],
    [class*="DivOneColumnContainer"],
    main {
      margin: 0 !important;
      padding: 0 !important;
      left: 0 !important;
      width: 100vw !important;
      max-width: 100vw !important;
      min-width: 100vw !important;
      gap: 0 !important;
      border-radius: 0 !important;
      background: #000 !important;
    }
    [class*="DivVideoContainer"],
    [data-e2e="feed-video"],
    [class*="DivMediaCard"],
    [class*="DivBasicPlayerWrapper"],
    [class*="DivPlayerContainer"] {
      margin-left: 0 !important;
      padding-left: 0 !important;
      left: 0 !important;
      border-radius: 0 !important;
    }
    video {
      object-fit: cover !important;
      left: 0 !important;
    }
    #vodka-tt-pill-zone {
      position: fixed;
      top: 0;
      left: 50%;
      transform: translateX(-50%);
      width: 290px;
      height: 44px;
      z-index: 2147483647;
      display: flex;
      justify-content: center;
      align-items: flex-start;
      padding-top: 8px;
    }
    #vodka-tt-pill {
      display: flex;
      align-items: center;
      gap: 4px;
      padding: 4px 10px;
      border-radius: 999px;
      background: rgba(15, 15, 20, 0.34);
      backdrop-filter: blur(8px);
      border: 1px solid rgba(255, 255, 255, 0.16);
      opacity: 0.28;
      transition: opacity 0.18s ease, background 0.18s ease, transform 0.18s ease;
    }
    #vodka-tt-pill-zone:hover #vodka-tt-pill {
      opacity: 0.96;
      background: rgba(12, 12, 18, 0.90);
      transform: translateY(1px);
    }
    #vodka-tt-pill button {
      border: none;
      background: transparent;
      color: #f4f4f6;
      font: 600 13px/1 "Segoe UI", sans-serif;
      padding: 5px 8px;
      border-radius: 7px;
      cursor: pointer;
      white-space: nowrap;
    }
    #vodka-tt-pill button:hover {
      background: rgba(255, 255, 255, 0.16);
    }
    #vodka-tt-pill button.login {
      background: rgba(254, 44, 85, 0.22);
      color: #fff;
    }
    #vodka-tt-pill button.login:hover {
      background: #fe2c55;
    }
    #vodka-tt-pill button.close:hover {
      background: #fe2c55;
      color: #fff;
    }
  `;

  const attachOverlay = () => {
    const root = document.documentElement || document.body;
    if (!root) return;
    if (!document.getElementById('vodka-tt-phone-css') && document.head) {
      document.head.appendChild(style);
    } else if (!document.getElementById('vodka-tt-phone-css')) {
      root.appendChild(style);
    }

    if (!document.body) return;
    if (!document.getElementById('vodka-tt-pill-zone')) {
      const zone = document.createElement('div');
      zone.id = 'vodka-tt-pill-zone';
      const pill = document.createElement('div');
      pill.id = 'vodka-tt-pill';

      const mkBtn = (label, title, msg, cls) => {
        const b = document.createElement('button');
        b.textContent = label;
        b.title = title;
        if (cls) b.className = cls;
        b.addEventListener('click', (e) => {
          e.stopPropagation();
          if (window.chrome && window.chrome.webview) {
            window.chrome.webview.postMessage(msg);
          }
        });
        return b;
      };

      pill.appendChild(mkBtn('←', 'Назад', 'back'));
      pill.appendChild(mkBtn('↻', 'Обновить', 'reload'));
      pill.appendChild(mkBtn('Войти', 'Перейти на страницу входа (логин / Google)', 'login', 'login'));
      pill.appendChild(mkBtn('🔇', 'Звук', 'mute'));
      pill.appendChild(mkBtn('✕', 'Закрыть (Esc)', 'close', 'close'));
      zone.appendChild(pill);
      document.body.appendChild(zone);
    }
  };

  const isProtected = (el) => {
    if (!el || !el.matches) return false;
    return el.matches('[role="dialog"], [id="loginContainer"], [data-e2e*="comment"], #vodka-tt-pill-zone')
      || !!el.querySelector('[role="dialog"], [id="loginContainer"], [data-e2e*="comment"]');
  };

  const fixTikTokLayout = () => {
    try {
      if (location.pathname.startsWith('/login')) return;
      if (document.documentElement) document.documentElement.scrollLeft = 0;
      if (document.body) document.body.scrollLeft = 0;

      const target = document.querySelector('video')
        || document.querySelector('[data-e2e="recommend-list-item-container"]')
        || document.querySelector('main');
      if (!target) return;

      let el = target;
      while (el && el !== document.documentElement) {
        if (el !== document.body && !el.matches('[role="dialog"], [id="loginContainer"]')) {
          if (el.scrollLeft) el.scrollLeft = 0;
          const cs = getComputedStyle(el);

          // Hide ANY left-rail spacer / collapsed sidebar siblings that sit on the left without a video.
          if (el.parentElement) {
            for (const sib of el.parentElement.children) {
              if (sib === el || sib.id === 'vodka-tt-pill-zone') continue;
              if (sib.tagName === 'STYLE' || sib.tagName === 'SCRIPT') continue;
              if (sib.querySelector && sib.querySelector('video')) continue;
              if (isProtected(sib)) continue;
              const sr = sib.getBoundingClientRect();
              if (sr.left <= 32 && sr.width >= 8 && sr.width < window.innerWidth * 0.55 && sr.height > 100) {
                sib.style.setProperty('display', 'none', 'important');
                sib.style.setProperty('width', '0px', 'important');
                sib.style.setProperty('min-width', '0px', 'important');
                sib.style.setProperty('flex', '0 0 0px', 'important');
              }
            }
          }

          if (parseFloat(cs.marginLeft) !== 0) {
            el.style.setProperty('margin-left', '0px', 'important');
            el.style.setProperty('margin-inline-start', '0px', 'important');
          }
          if (parseFloat(cs.paddingLeft) !== 0) {
            el.style.setProperty('padding-left', '0px', 'important');
            el.style.setProperty('padding-inline-start', '0px', 'important');
          }
          if (parseFloat(cs.paddingRight) !== 0) {
            el.style.setProperty('padding-right', '0px', 'important');
            el.style.setProperty('padding-inline-end', '0px', 'important');
          }
          if (parseFloat(cs.borderRadius) > 0) {
            el.style.setProperty('border-radius', '0px', 'important');
          }
          if (cs.position !== 'static' && Math.abs(parseFloat(cs.left)) > 0.5) {
            el.style.setProperty('left', '0px', 'important');
          }
          if (cs.display.includes('grid') && cs.gridTemplateColumns.trim().includes(' ')) {
            el.style.setProperty('grid-template-columns', '1fr', 'important');
          }
          if (cs.transform && cs.transform !== 'none') {
            const m = cs.transform.match(/matrix\(([^)]+)\)/);
            if (m) {
              const parts = m[1].split(',').map((v) => parseFloat(v.trim()));
              if (parts.length === 6 && Math.abs(parts[4]) > 0.5) {
                el.style.setProperty('transform', `translateY(${parts[5]}px)`, 'important');
              }
            }
          }

          const updatedRect = el.getBoundingClientRect();
          if (updatedRect.left > 0.5 || updatedRect.right < window.innerWidth - 0.5) {
            el.style.setProperty('width', '100vw', 'important');
            el.style.setProperty('max-width', '100vw', 'important');
            el.style.setProperty('min-width', '100vw', 'important');
            el.style.setProperty('box-sizing', 'border-box', 'important');
          }
        }
        el = el.parentElement;
      }

      // Ensure every <video> fills the viewport width with cover crop and zero horizontal offset.
      document.querySelectorAll('video').forEach((v) => {
        const vr = v.getBoundingClientRect();
        v.style.setProperty('object-fit', 'cover', 'important');
        if (vr.left > 0.5 || vr.right < window.innerWidth - 0.5 || vr.width < window.innerWidth - 1) {
          v.style.setProperty('width', '100vw', 'important');
          v.style.setProperty('min-width', '100vw', 'important');
          v.style.setProperty('left', '0px', 'important');
          v.style.setProperty('margin-left', '0px', 'important');
        }
        if (vr.top > 0.5 && vr.height < window.innerHeight * 0.92 && vr.height > window.innerHeight * 0.65) {
          v.style.setProperty('height', '100vh', 'important');
          v.style.setProperty('top', '0px', 'important');
        }
      });
    } catch (_) {}
  };

  let fixTimer = null;
  const scheduleFix = () => {
    if (fixTimer) return;
    fixTimer = setTimeout(() => {
      fixTimer = null;
      fixTikTokLayout();
    }, 50);
  };

  if (document.readyState === 'loading') {
    document.addEventListener('DOMContentLoaded', () => {
      attachOverlay();
      fixTikTokLayout();
    }, { once: true });
  } else {
    attachOverlay();
    fixTikTokLayout();
  }
  window.addEventListener('resize', scheduleFix);
  setInterval(fixTikTokLayout, 400);
  const obs = new MutationObserver(() => {
    if (!document.getElementById('vodka-tt-pill-zone')) attachOverlay();
    scheduleFix();
  });
  obs.observe(document.documentElement, { childList: true, subtree: true });
})();
"#;

fn is_oauth_popup_uri(uri_lower: &str) -> bool {
    uri_lower.is_empty()
        || uri_lower == "about:blank"
        || uri_lower.contains("accounts.google.com")
        || uri_lower.contains("oauth")
        || uri_lower.contains("appleid.apple.com")
        || uri_lower.contains("facebook.com/login")
        || uri_lower.contains("facebook.com/v")
        || uri_lower.contains("tiktok.com/login")
        || uri_lower.contains("tiktok.com/passport")
}

struct WinRtCompPipeline {
    _dq_controller: DispatcherQueueController,
    _compositor: Compositor,
    _target: DesktopWindowTarget,
    root_visual: ContainerVisual,
    webview_visual: ContainerVisual,
}

impl WinRtCompPipeline {
    fn create(hwnd: HWND, homography: &Homography) -> windows_core::Result<Self> {
        let dq_opts = DispatcherQueueOptions {
            dwSize: size_of::<DispatcherQueueOptions>() as u32,
            threadType: DQTYPE_THREAD_CURRENT,
            apartmentType: DQTAT_COM_NONE,
        };
        let dq_controller = unsafe { CreateDispatcherQueueController(dq_opts)? };
        let compositor = Compositor::new()?;
        let desktop_interop: ICompositorDesktopInterop = compositor.cast()?;
        let target = unsafe { desktop_interop.CreateDesktopWindowTarget(hwnd, true)? };

        let root_visual = compositor.CreateContainerVisual()?;
        let webview_visual = compositor.CreateContainerVisual()?;
        webview_visual.SetSize(Vector2 {
            X: LOGICAL_W,
            Y: LOGICAL_H,
        })?;
        let clip = compositor.CreateInsetClip()?;
        webview_visual.SetClip(&clip)?;

        root_visual.Children()?.InsertAtTop(&webview_visual)?;
        root_visual.SetTransformMatrix(homography.to_dcomp_matrix())?;
        target.SetRoot(&root_visual)?;

        Ok(Self {
            _dq_controller: dq_controller,
            _compositor: compositor,
            _target: target,
            root_visual,
            webview_visual,
        })
    }

    fn set_homography(&self, homography: &Homography) {
        let _ = self
            .root_visual
            .SetTransformMatrix(homography.to_dcomp_matrix());
    }

    fn set_visual_visible_on_overlay(&self, show_on_overlay: bool) {
        let _ = self
            .root_visual
            .SetOpacity(if show_on_overlay { 1.0 } else { 0.0 });
    }
}

#[derive(Default)]
struct WebViewState {
    initializing: bool,
    comp: Option<WinRtCompPipeline>,
    comp_controller: Option<ICoreWebView2CompositionController>,
    controller: Option<ICoreWebView2Controller>,
    webview: Option<ICoreWebView2>,
    homography: Homography,
    pending_visible: bool,
    pending_muted: bool,
    pending_focus: bool,
    overlay_rendered: bool,
    capture_started: bool,
}

#[derive(Clone)]
pub struct WebViewHost {
    state: Rc<RefCell<WebViewState>>,
}

impl WebViewHost {
    pub fn new() -> Self {
        Self {
            state: Rc::new(RefCell::new(WebViewState {
                overlay_rendered: true,
                ..Default::default()
            })),
        }
    }

    pub fn update_quad(&self, corners_local: [(f32, f32); 4]) {
        let Some(homo) = Homography::from_quad(corners_local, LOGICAL_W, LOGICAL_H) else {
            return;
        };
        let mut st = self.state.borrow_mut();
        st.homography = homo;
        if let Some(comp) = &st.comp {
            comp.set_homography(&homo);
        }
    }

    pub fn set_render_on_overlay(&self, show_on_overlay: bool) {
        let mut st = self.state.borrow_mut();
        if st.overlay_rendered == show_on_overlay {
            return;
        }
        st.overlay_rendered = show_on_overlay;
        if let Some(comp) = &st.comp {
            comp.set_visual_visible_on_overlay(show_on_overlay);
            log_line(&format!(
                "Overlay visual mode changed: show_on_overlay={show_on_overlay}"
            ));
        }
    }

    pub fn hit_test(&self, lx: f32, ly: f32) -> bool {
        self.state
            .borrow()
            .homography
            .map_screen_to_webview(lx, ly)
            .is_some()
    }

    pub fn ensure_initialized(
        &self,
        hwnd: HWND,
        visible: bool,
        muted: bool,
        start_wgc_capture: bool,
        focus: bool,
    ) {
        {
            let mut st = self.state.borrow_mut();
            st.pending_visible = visible;
            st.pending_muted = muted;
            st.pending_focus = focus;
            if st.comp.is_none() {
                match WinRtCompPipeline::create(hwnd, &st.homography) {
                    Ok(pipeline) => {
                        pipeline.set_visual_visible_on_overlay(st.overlay_rendered);
                        st.comp = Some(pipeline);
                        log_line("WinRT Compositor pipeline created");
                    }
                    Err(e) => {
                        log_line(&format!("WinRT Compositor init failed: {e:?}"));
                    }
                }
            }
            if start_wgc_capture
                && !st.capture_started
                && let Some(comp) = &st.comp
                && let Ok(visual) = comp.webview_visual.cast::<Visual>()
            {
                st.capture_started = true;
                if let Err(e) = global_bridge().start_capture(&visual, hwnd) {
                    log_line(&format!("start_capture failed: {e:?}"));
                }
            }
            if st.initializing || st.controller.is_some() {
                return;
            }
            st.initializing = true;
        }

        let user_data_dir = user_data_folder();
        if let Some(dir) = &user_data_dir {
            let _ = std::fs::create_dir_all(dir);
        }
        let user_data_h = user_data_dir
            .map(|p| HSTRING::from(p.as_os_str()))
            .unwrap_or_default();

        let opts = CoreWebView2EnvironmentOptions::default();
        unsafe {
            opts.set_additional_browser_arguments(
                "--autoplay-policy=no-user-gesture-required --disable-renderer-backgrounding --disable-backgrounding-occluded-windows --disable-background-timer-throttling --disable-features=CalculateNativeWinOcclusion,IntensiveWakeUpThrottling".to_string(),
            );
        }
        let env_opts: ICoreWebView2EnvironmentOptions = opts.into();

        let host = self.clone();
        let hwnd_raw = hwnd.0 as isize;

        let env_handler = CreateCoreWebView2EnvironmentCompletedHandler::create(Box::new(
            move |res, env_opt| {
                if res.is_err() {
                    host.state.borrow_mut().initializing = false;
                    return Ok(());
                }
                let Some(env): Option<ICoreWebView2Environment> = env_opt else {
                    host.state.borrow_mut().initializing = false;
                    return Ok(());
                };
                let Ok(env3) = env.cast::<ICoreWebView2Environment3>() else {
                    host.state.borrow_mut().initializing = false;
                    return Ok(());
                };

                let host2 = host.clone();
                let parent = HWND(hwnd_raw as *mut core::ffi::c_void);
                let ctrl_handler =
                    CreateCoreWebView2CompositionControllerCompletedHandler::create(Box::new(
                        move |cres, comp_opt| {
                            let mut st = host2.state.borrow_mut();
                            st.initializing = false;
                            if cres.is_err() {
                                return Ok(());
                            }
                            let Some(comp_ctrl): Option<ICoreWebView2CompositionController> =
                                comp_opt
                            else {
                                return Ok(());
                            };
                            let Ok(controller) = comp_ctrl.cast::<ICoreWebView2Controller>() else {
                                return Ok(());
                            };

                            unsafe {
                                if let Some(comp) = &st.comp
                                    && let Ok(unk) = comp.webview_visual.cast::<IUnknown>()
                                {
                                    let r = comp_ctrl.SetRootVisualTarget(&unk);
                                    log_line(&format!(
                                        "WebView2 SetRootVisualTarget -> {r:?}"
                                    ));
                                    if r.is_ok() {
                                        global_bridge().mark_webview_attached();
                                    }
                                }
                                if let Ok(ctrl2) = controller.cast::<ICoreWebView2Controller2>() {
                                    let _ = ctrl2.SetDefaultBackgroundColor(COREWEBVIEW2_COLOR {
                                        A: 255,
                                        R: 0,
                                        G: 0,
                                        B: 0,
                                    });
                                }
                                let logical_bounds = RECT {
                                    left: 0,
                                    top: 0,
                                    right: LOGICAL_W as i32,
                                    bottom: LOGICAL_H as i32,
                                };
                                let _ = controller.SetBounds(logical_bounds);
                                let _ = controller.SetIsVisible(st.pending_visible);
                                if st.pending_visible && st.pending_focus {
                                    let _ = controller
                                        .MoveFocus(COREWEBVIEW2_MOVE_FOCUS_REASON_PROGRAMMATIC);
                                }

                                if let Ok(wv) = controller.CoreWebView2() {
                                    if let Ok(settings) = wv.Settings() {
                                        let _ = settings.SetAreDevToolsEnabled(false);
                                        let _ = settings.SetIsStatusBarEnabled(false);
                                        let _ = settings.SetIsZoomControlEnabled(false);
                                        let _ = settings.SetIsWebMessageEnabled(true);
                                        if let Ok(settings2) =
                                            settings.cast::<ICoreWebView2Settings2>()
                                        {
                                            let _ = settings2.SetUserAgent(DESKTOP_USER_AGENT);
                                        }
                                    }

                                    let script_h = HSTRING::from(MOBILE_TIKTOK_SCRIPT);
                                    let script_done =
                                        AddScriptToExecuteOnDocumentCreatedCompletedHandler::create(
                                            Box::new(|_, _| Ok(())),
                                        );
                                    let _ = wv.AddScriptToExecuteOnDocumentCreated(
                                        PCWSTR(script_h.as_ptr()),
                                        &script_done,
                                    );

                                    let host_msg = host2.clone();
                                    let mut msg_token = 0i64;
                                    let msg_handler = WebMessageReceivedEventHandler::create(
                                        Box::new(move |_sender, args_opt| {
                                            if let Some(args) = args_opt {
                                                let mut raw = windows_core::PWSTR::null();
                                                if args.TryGetWebMessageAsString(&mut raw).is_ok() {
                                                    let msg = take_pwstr(raw);
                                                    match msg.as_str() {
                                                        "back" => host_msg.go_back(),
                                                        "reload" => host_msg.reload(),
                                                        "login" => host_msg.open_login(),
                                                        "mute" => {
                                                            let next_muted = !host_msg
                                                                .state
                                                                .borrow()
                                                                .pending_muted;
                                                            host_msg.set_muted(next_muted);
                                                        }
                                                        "close" => {
                                                            let target_hwnd = HWND(
                                                                hwnd_raw as *mut core::ffi::c_void,
                                                            );
                                                            let _ = PostMessageW(
                                                                Some(target_hwnd),
                                                                WM_APP_WEB_CLOSE,
                                                                WPARAM(0),
                                                                LPARAM(0),
                                                            );
                                                        }
                                                        _ => {}
                                                    }
                                                }
                                            }
                                            Ok(())
                                        }),
                                    );
                                    let _ = wv.add_WebMessageReceived(&msg_handler, &mut msg_token);

                                    let wv_for_new = wv.clone();
                                    let mut token = 0i64;
                                    let new_win_handler = NewWindowRequestedEventHandler::create(
                                        Box::new(move |_sender, args_opt| {
                                            if let Some(args) = args_opt {
                                                let mut uri = windows_core::PWSTR::null();
                                                if args.Uri(&mut uri).is_ok() {
                                                    let raw_uri = take_pwstr(uri);
                                                    let lower = raw_uri.to_ascii_lowercase();
                                                    if is_oauth_popup_uri(&lower) {
                                                        let _ = args.SetHandled(false);
                                                    } else if !raw_uri.is_empty() {
                                                        let _ = args.SetHandled(true);
                                                        let wide_uri =
                                                            HSTRING::from(raw_uri.as_str());
                                                        let _ = wv_for_new.Navigate(PCWSTR(
                                                            wide_uri.as_ptr(),
                                                        ));
                                                    }
                                                }
                                            }
                                            Ok(())
                                        }),
                                    );
                                    let _ = wv.add_NewWindowRequested(&new_win_handler, &mut token);

                                    if let Ok(wv8) = wv.cast::<ICoreWebView2_8>() {
                                        let _ = wv8.SetIsMuted(st.pending_muted);
                                    }
                                    let _ = wv.Navigate(TIKTOK_URL);
                                    st.webview = Some(wv);
                                }
                            }

                            st.comp_controller = Some(comp_ctrl);
                            st.controller = Some(controller);
                            Ok(())
                        },
                    ));

                unsafe {
                    let _ = env3.CreateCoreWebView2CompositionController(parent, &ctrl_handler);
                }
                Ok(())
            },
        ));

        unsafe {
            let user_data_ptr = if user_data_h.is_empty() {
                PCWSTR::null()
            } else {
                PCWSTR(user_data_h.as_ptr())
            };
            let _ = CreateCoreWebView2EnvironmentWithOptions(
                PCWSTR::null(),
                user_data_ptr,
                &env_opts,
                &env_handler,
            );
        }
    }

    pub fn set_visible(&self, visible: bool, focus: bool) {
        let mut st = self.state.borrow_mut();
        st.pending_visible = visible;
        st.pending_focus = focus;
        if let Some(ctrl) = &st.controller {
            unsafe {
                let _ = ctrl.SetIsVisible(visible);
                if visible && focus {
                    let _ = ctrl.MoveFocus(COREWEBVIEW2_MOVE_FOCUS_REASON_PROGRAMMATIC);
                }
            }
        }
    }

    pub fn focus(&self) {
        let st = self.state.borrow();
        if let Some(ctrl) = &st.controller {
            unsafe {
                let _ = ctrl.MoveFocus(COREWEBVIEW2_MOVE_FOCUS_REASON_PROGRAMMATIC);
            }
        }
    }

    pub fn set_muted(&self, muted: bool) {
        let mut st = self.state.borrow_mut();
        st.pending_muted = muted;
        if let Some(wv) = &st.webview
            && let Ok(wv8) = wv.cast::<ICoreWebView2_8>()
        {
            unsafe {
                let _ = wv8.SetIsMuted(muted);
            }
        }
    }

    pub fn is_muted(&self) -> bool {
        self.state.borrow().pending_muted
    }

    pub fn go_back(&self) {
        let st = self.state.borrow();
        if let Some(wv) = &st.webview {
            unsafe {
                let mut can = windows::core::BOOL(0);
                if wv.CanGoBack(&mut can).is_ok() && can.as_bool() {
                    let _ = wv.GoBack();
                }
            }
        }
    }

    pub fn reload(&self) {
        let st = self.state.borrow();
        if let Some(wv) = &st.webview {
            unsafe {
                let _ = wv.Reload();
            }
        }
    }

    pub fn open_login(&self) {
        let st = self.state.borrow();
        if let Some(wv) = &st.webview {
            unsafe {
                let _ = wv.Navigate(w!("https://www.tiktok.com/login"));
            }
        }
    }

    pub fn send_mouse(
        &self,
        kind: COREWEBVIEW2_MOUSE_EVENT_KIND,
        vkeys: COREWEBVIEW2_MOUSE_EVENT_VIRTUAL_KEYS,
        mouse_data: u32,
        lx: f32,
        ly: f32,
        clamp: bool,
    ) {
        let st = self.state.borrow();
        let Some(comp) = &st.comp_controller else {
            return;
        };
        let mapped = if clamp {
            st.homography.map_screen_to_webview_clamped(lx, ly)
        } else {
            st.homography.map_screen_to_webview(lx, ly)
        };
        if let Some((u, v)) = mapped {
            unsafe {
                let _ = comp.SendMouseInput(
                    kind,
                    vkeys,
                    mouse_data,
                    POINT {
                        x: u.round() as i32,
                        y: v.round() as i32,
                    },
                );
            }
        }
    }

    pub fn send_mouse_leave(&self) {
        let st = self.state.borrow();
        let Some(comp) = &st.comp_controller else {
            return;
        };
        unsafe {
            let _ = comp.SendMouseInput(
                webview2_com::Microsoft::Web::WebView2::Win32::COREWEBVIEW2_MOUSE_EVENT_KIND_LEAVE,
                webview2_com::Microsoft::Web::WebView2::Win32::COREWEBVIEW2_MOUSE_EVENT_VIRTUAL_KEYS_NONE,
                0,
                POINT { x: 0, y: 0 },
            );
        }
    }

    pub fn cursor(&self) -> Option<HCURSOR> {
        let st = self.state.borrow();
        let comp = st.comp_controller.as_ref()?;
        let mut cur = HCURSOR::default();
        unsafe {
            if comp.Cursor(&mut cur).is_ok() && !cur.is_invalid() {
                return Some(cur);
            }
        }
        None
    }

    pub fn pause_videos(&self) {
        self.exec_script(w!(
            "document.querySelectorAll('video').forEach(v=>{try{v.pause();}catch(e){}});"
        ));
    }

    pub fn resume_active_video(&self) {
        self.exec_script(w!(
            "(() => { const v = document.querySelector('video'); if (v && v.paused) { v.play().catch(()=>{}); } })();"
        ));
    }

    pub fn next_video(&self) {
        self.send_center_wheel(-240);
    }

    pub fn prev_video(&self) {
        self.send_center_wheel(240);
    }

    fn send_center_wheel(&self, delta: i32) {
        let sent_wheel = {
            let st = self.state.borrow();
            if let Some(comp) = &st.comp_controller {
                let pt = POINT {
                    x: (LOGICAL_W * 0.5) as i32,
                    y: (LOGICAL_H * 0.5) as i32,
                };
                unsafe {
                    let _ = comp.SendMouseInput(
                        webview2_com::Microsoft::Web::WebView2::Win32::COREWEBVIEW2_MOUSE_EVENT_KIND_MOVE,
                        webview2_com::Microsoft::Web::WebView2::Win32::COREWEBVIEW2_MOUSE_EVENT_VIRTUAL_KEYS_NONE,
                        0,
                        pt,
                    );
                    comp.SendMouseInput(
                        webview2_com::Microsoft::Web::WebView2::Win32::COREWEBVIEW2_MOUSE_EVENT_KIND_WHEEL,
                        webview2_com::Microsoft::Web::WebView2::Win32::COREWEBVIEW2_MOUSE_EVENT_VIRTUAL_KEYS_NONE,
                        delta as u32,
                        pt,
                    )
                    .is_ok()
                }
            } else {
                false
            }
        };
        if !sent_wheel {
            if delta < 0 {
                self.exec_script(w!(
                    "(() => { const btn = document.querySelector('[data-e2e=\"arrow-right\"]'); if (btn) { btn.click(); return; } const sc = document.scrollingElement || document.documentElement; if (sc) sc.scrollBy({ top: window.innerHeight, behavior: 'smooth' }); })();"
                ));
            } else {
                self.exec_script(w!(
                    "(() => { const btn = document.querySelector('[data-e2e=\"arrow-left\"]'); if (btn) { btn.click(); return; } const sc = document.scrollingElement || document.documentElement; if (sc) sc.scrollBy({ top: -window.innerHeight, behavior: 'smooth' }); })();"
                ));
            }
        }
    }

    pub fn toggle_play_pause(&self) {
        self.exec_script(w!(
            "(() => { const vids = Array.from(document.querySelectorAll('video')); if (!vids.length) return; let best = vids[0]; let bestArea = -1; for (const v of vids) { const r = v.getBoundingClientRect(); const w = Math.max(0, Math.min(r.right, window.innerWidth) - Math.max(r.left, 0)); const h = Math.max(0, Math.min(r.bottom, window.innerHeight) - Math.max(r.top, 0)); const area = w * h; if (area > bestArea) { bestArea = area; best = v; } } if (best.paused) { best.play().catch(()=>{}); } else { best.pause(); } })();"
        ));
    }

    fn exec_script(&self, js: PCWSTR) {
        let st = self.state.borrow();
        if let Some(wv) = &st.webview {
            let done = ExecuteScriptCompletedHandler::create(Box::new(|_, _| Ok(())));
            unsafe {
                let _ = wv.ExecuteScript(js, &done);
            }
        }
    }
}

fn user_data_folder() -> Option<PathBuf> {
    let base = std::env::var_os("LOCALAPPDATA")?;
    Some(PathBuf::from(base).join("VodkaTikTok").join("WebView2"))
}
