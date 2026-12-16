use std::collections::VecDeque;
use std::fs::File;
use std::io::{Read, Seek, SeekFrom};
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use windows::Win32::Foundation::{HWND, LPARAM, WPARAM};
use windows::Win32::UI::WindowsAndMessaging::{PostMessageW, WM_APP};

pub const WM_APP_IPC_CMD: u32 = WM_APP + 101;

#[allow(dead_code)]
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PhoneRect {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
}

impl Default for PhoneRect {
    fn default() -> Self {
        Self {
            x: 0.775,
            y: 0.445,
            w: 0.175,
            h: 0.485,
        }
    }
}

#[allow(dead_code)]
#[derive(Debug, Clone, Copy)]
pub enum IpcCommand {
    Open(PhoneRect),
    Rect(PhoneRect),
    PhoneOpen,
    PhoneClosed,
    Close,
}

#[derive(Default)]
pub struct IpcQueue {
    inner: Mutex<VecDeque<IpcCommand>>,
}

impl IpcQueue {
    pub fn new() -> Arc<Self> {
        Arc::new(Self::default())
    }

    pub fn push(&self, cmd: IpcCommand) {
        if let Ok(mut q) = self.inner.lock() {
            q.push_back(cmd);
        }
    }

    pub fn pop_all(&self) -> Vec<IpcCommand> {
        match self.inner.lock() {
            Ok(mut q) => q.drain(..).collect(),
            Err(_) => Vec::new(),
        }
    }
}

fn vise_log_path() -> Option<PathBuf> {
    let exe = std::env::current_exe().ok()?;
    let dir = exe.parent()?;
    Some(dir.join("vise.log"))
}

fn parse_rect_fields(rest: &str) -> PhoneRect {
    let mut rect = PhoneRect::default();
    for token in rest.split_whitespace() {
        if let Some((k, v)) = token.split_once('=')
            && let Ok(val) = v.parse::<f32>()
            && val.is_finite()
        {
            match k {
                "x" => rect.x = val.clamp(0.0, 0.95),
                "y" => rect.y = val.clamp(0.0, 0.95),
                "w" => rect.w = val.clamp(0.05, 1.0),
                "h" => rect.h = val.clamp(0.05, 1.0),
                _ => {}
            }
        }
    }
    rect
}

pub fn parse_ipc_line(line: &str) -> Option<IpcCommand> {
    let marker = "__TIKTOK_IPC__ ";
    let idx = line.find(marker)?;
    let payload = line[idx + marker.len()..].trim();
    if let Some(rest) = payload.strip_prefix("OPEN") {
        Some(IpcCommand::Open(parse_rect_fields(rest)))
    } else if let Some(rest) = payload.strip_prefix("RECT") {
        Some(IpcCommand::Rect(parse_rect_fields(rest)))
    } else if payload.starts_with("PHONE_OPEN") {
        Some(IpcCommand::PhoneOpen)
    } else if payload.starts_with("PHONE_CLOSED") {
        Some(IpcCommand::PhoneClosed)
    } else if payload.starts_with("CLOSE") {
        Some(IpcCommand::Close)
    } else {
        None
    }
}

/// Polls `<exe_dir>/vise.log` at low latency (8ms) with a persistent handle and posts IPC commands.
pub fn spawn_log_watcher(hwnd_raw: usize, queue: Arc<IpcQueue>) {
    std::thread::Builder::new()
        .name("vodka-tiktok-ipc".into())
        .spawn(move || {
            let Some(log_path) = vise_log_path() else {
                return;
            };

            let started_at = std::time::SystemTime::now();
            let init_meta = std::fs::metadata(&log_path).ok();
            let mut stale_prev_session = init_meta
                .as_ref()
                .and_then(|m| m.modified().ok())
                .and_then(|mtime| started_at.duration_since(mtime).ok())
                .is_some_and(|age| age > Duration::from_secs(2));
            let mut offset: u64 = init_meta.map(|m| m.len()).unwrap_or(0);
            let mut open_file: Option<File> = None;
            let mut partial = String::new();
            let mut buf = Vec::with_capacity(4096);

            loop {
                std::thread::sleep(Duration::from_millis(8));

                let Ok(meta) = std::fs::metadata(&log_path) else {
                    open_file = None;
                    offset = 0;
                    stale_prev_session = false;
                    partial.clear();
                    continue;
                };

                if stale_prev_session
                    && meta
                        .modified()
                        .ok()
                        .is_some_and(|mtime| mtime >= started_at)
                {
                    stale_prev_session = false;
                    open_file = None;
                    offset = 0;
                    partial.clear();
                }

                let len = meta.len();
                if len < offset {
                    stale_prev_session = false;
                    open_file = None;
                    offset = 0;
                    partial.clear();
                }
                if len == offset {
                    continue;
                }

                if open_file.is_none() {
                    let Ok(f) = File::open(&log_path) else {
                        continue;
                    };
                    open_file = Some(f);
                }

                let Some(file) = open_file.as_mut() else {
                    continue;
                };
                if file.seek(SeekFrom::Start(offset)).is_err() {
                    open_file = None;
                    continue;
                }

                buf.clear();
                if file.read_to_end(&mut buf).is_err() {
                    open_file = None;
                    continue;
                }
                if buf.is_empty() {
                    continue;
                }
                offset += buf.len() as u64;

                let chunk = String::from_utf8_lossy(&buf);
                partial.push_str(&chunk);

                let mut any_cmd = false;
                while let Some(nl) = partial.find('\n') {
                    let line = partial[..nl].trim_end_matches('\r');
                    if let Some(cmd) = parse_ipc_line(line) {
                        queue.push(cmd);
                        any_cmd = true;
                    }
                    partial.drain(..=nl);
                }

                if any_cmd {
                    let hwnd = HWND(hwnd_raw as *mut core::ffi::c_void);
                    unsafe {
                        let _ = PostMessageW(Some(hwnd), WM_APP_IPC_CMD, WPARAM(0), LPARAM(0));
                    }
                }
            }
        })
        .ok();
}
