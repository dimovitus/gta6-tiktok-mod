#![windows_subsystem = "windows"]

use std::path::PathBuf;

use vodka_tiktok::capture::init_log;
use vodka_tiktok::window::{HostMode, run_host};

#[unsafe(no_mangle)]
#[used]
pub static D3D12SDKVersion: u32 = 620;

#[repr(transparent)]
pub struct AgilitySdkPath(*const u8);
unsafe impl Sync for AgilitySdkPath {}

#[unsafe(no_mangle)]
#[used]
pub static D3D12SDKPath: AgilitySdkPath = AgilitySdkPath(c".\\D3D12\\".as_ptr().cast());

fn main() {
    init_log();
    let mut args = std::env::args().skip(1);
    let mode = match args.next().as_deref() {
        Some("--test-capture") => {
            let path = args
                .next()
                .map(PathBuf::from)
                .unwrap_or_else(|| PathBuf::from("captured_tiktok.bmp"));
            HostMode::TestCapture(path)
        }
        _ => HostMode::Standalone,
    };
    let code = run_host(mode);
    if code != 0 {
        std::process::exit(code);
    }
}
