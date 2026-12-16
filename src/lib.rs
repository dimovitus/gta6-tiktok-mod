pub mod capture;
pub mod d3d12_hook;
pub mod homography;
mod ipc;
mod webview;
pub mod window;

use std::ffi::c_void;

use windows::Win32::Foundation::HMODULE;
use windows::Win32::System::LibraryLoader::DisableThreadLibraryCalls;
use windows::Win32::System::SystemServices::DLL_PROCESS_ATTACH;
use windows_core::BOOL;

#[unsafe(no_mangle)]
#[allow(non_snake_case)]
pub extern "system" fn DllMain(
    hinst: HMODULE,
    reason: u32,
    _reserved: *mut c_void,
) -> BOOL {
    if reason == DLL_PROCESS_ATTACH {
        unsafe {
            let _ = DisableThreadLibraryCalls(hinst);
        }
        capture::init_log();
        d3d12_hook::install_async();
        let _ = std::thread::Builder::new()
            .name("vodka-tiktok-ui".into())
            .spawn(|| window::run_host(window::HostMode::Injected));
    }
    BOOL(1)
}
