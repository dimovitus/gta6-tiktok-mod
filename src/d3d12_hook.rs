use std::cell::Cell;
use std::collections::{HashMap, HashSet};
use std::ffi::c_void;
use std::mem::ManuallyDrop;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, AtomicUsize, Ordering};
use std::sync::{Mutex, OnceLock, RwLock};
use std::time::{Duration, Instant};

use windows::Win32::Foundation::{HANDLE, RECT};
use windows::Win32::Graphics::Direct3D::D3D_FEATURE_LEVEL_12_0;
use windows::Win32::Graphics::Direct3D12::{
    D3D12_BARRIER_ACCESS, D3D12_BARRIER_ACCESS_COMMON, D3D12_BARRIER_ACCESS_COPY_DEST,
    D3D12_BARRIER_ACCESS_RENDER_TARGET, D3D12_BARRIER_ACCESS_SHADER_RESOURCE, D3D12_BARRIER_GROUP,
    D3D12_BARRIER_GROUP_0, D3D12_BARRIER_LAYOUT, D3D12_BARRIER_LAYOUT_COMMON,
    D3D12_BARRIER_LAYOUT_COPY_DEST, D3D12_BARRIER_LAYOUT_DIRECT_QUEUE_COMMON,
    D3D12_BARRIER_LAYOUT_DIRECT_QUEUE_GENERIC_READ,
    D3D12_BARRIER_LAYOUT_DIRECT_QUEUE_SHADER_RESOURCE, D3D12_BARRIER_LAYOUT_GENERIC_READ,
    D3D12_BARRIER_LAYOUT_RENDER_TARGET, D3D12_BARRIER_LAYOUT_SHADER_RESOURCE,
    D3D12_BARRIER_SUBRESOURCE_RANGE, D3D12_BARRIER_SYNC, D3D12_BARRIER_SYNC_ALL,
    D3D12_BARRIER_SYNC_ALL_SHADING, D3D12_BARRIER_SYNC_COPY, D3D12_BARRIER_SYNC_RENDER_TARGET,
    D3D12_BARRIER_TYPE_TEXTURE, D3D12_COMMAND_LIST_FLAGS, D3D12_COMMAND_LIST_TYPE,
    D3D12_COMMAND_LIST_TYPE_DIRECT, D3D12_COMMAND_QUEUE_DESC, D3D12_CPU_DESCRIPTOR_HANDLE,
    D3D12_FENCE_FLAG_NONE, D3D12_RENDER_TARGET_VIEW_DESC, D3D12_RESOURCE_BARRIER,
    D3D12_RESOURCE_DIMENSION_TEXTURE2D, D3D12_RTV_DIMENSION_TEXTURE1D,
    D3D12_RTV_DIMENSION_TEXTURE1DARRAY, D3D12_RTV_DIMENSION_TEXTURE2D,
    D3D12_RTV_DIMENSION_TEXTURE2DARRAY, D3D12_RTV_DIMENSION_TEXTURE2DMSARRAY,
    D3D12_RTV_DIMENSION_TEXTURE3D, D3D12_TEXTURE_BARRIER, D3D12_TEXTURE_BARRIER_FLAG_NONE,
    D3D12_TEXTURE_COPY_LOCATION, D3D12_TEXTURE_COPY_LOCATION_0,
    D3D12_TEXTURE_COPY_TYPE_SUBRESOURCE_INDEX, D3D12CreateDevice, ID3D12CommandAllocator,
    ID3D12CommandQueue, ID3D12CommandQueue_Vtbl, ID3D12Device, ID3D12Device_Vtbl, ID3D12Device4,
    ID3D12Device4_Vtbl, ID3D12Fence, ID3D12GraphicsCommandList, ID3D12GraphicsCommandList_Vtbl,
    ID3D12GraphicsCommandList7, ID3D12GraphicsCommandList7_Vtbl, ID3D12Resource,
};
use windows::Win32::Graphics::Dxgi::Common::{
    DXGI_FORMAT, DXGI_FORMAT_B8G8R8A8_TYPELESS, DXGI_FORMAT_B8G8R8A8_UNORM,
    DXGI_FORMAT_B8G8R8A8_UNORM_SRGB, DXGI_FORMAT_R10G10B10A2_TYPELESS,
    DXGI_FORMAT_R10G10B10A2_UNORM, DXGI_FORMAT_R11G11B10_FLOAT, DXGI_FORMAT_R16G16B16A16_FLOAT,
    DXGI_FORMAT_R16G16B16A16_TYPELESS, DXGI_FORMAT_R8G8B8A8_TYPELESS, DXGI_FORMAT_R8G8B8A8_UNORM,
    DXGI_FORMAT_R8G8B8A8_UNORM_SRGB,
};
use windows::Win32::System::Diagnostics::Debug::FlushInstructionCache;
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::System::Memory::{
    MEM_COMMIT, MEM_RESERVE, MEMORY_BASIC_INFORMATION, PAGE_EXECUTE_READWRITE, PAGE_GUARD,
    PAGE_NOACCESS, PAGE_READWRITE, VirtualAlloc, VirtualProtect, VirtualQuery,
};
use windows::Win32::System::Threading::GetCurrentProcess;
use windows_core::{BOOL, GUID, HRESULT, Interface, w};

use crate::capture::{RING_SLOTS, global_bridge, log_line};

const RVA_RENDER_PHASE_INVOKE: usize = 0x043C_3890;
const PHASE_ID_OFFSET: usize = 0x1C;
const PHASE_PHONE_ID: u32 = 29;
const EXPECTED_IMAGE_SIZE: u32 = 184_995_840;
const EXPECTED_TIMESTAMP: u32 = 0x6AF7_83D4;
const EXPECTED_INVOKE_BYTES: [u8; 14] = [
    0x8B, 0x51, 0x18, 0x48, 0x8B, 0x41, 0x08, 0x48, 0x8B, 0x49, 0x10, 0x48, 0xFF, 0xE0,
];
const LAYOUT_UNSET: u32 = u32::MAX;

const _: () = assert!(
    size_of::<ManuallyDrop<Option<ID3D12Resource>>>() == size_of::<usize>(),
    "ID3D12Resource ABI layout must match single pointer"
);

type PhaseInvokeFn = unsafe extern "system" fn(usize) -> u64;
type CreateRtvFn = unsafe extern "system" fn(
    *mut c_void,
    *mut c_void,
    *const D3D12_RENDER_TARGET_VIEW_DESC,
    D3D12_CPU_DESCRIPTOR_HANDLE,
);
type CreateCommandListFn = unsafe extern "system" fn(
    *mut c_void,
    u32,
    D3D12_COMMAND_LIST_TYPE,
    *mut c_void,
    *mut c_void,
    *const GUID,
    *mut *mut c_void,
) -> HRESULT;
type CreateCommandList1Fn = unsafe extern "system" fn(
    *mut c_void,
    u32,
    D3D12_COMMAND_LIST_TYPE,
    D3D12_COMMAND_LIST_FLAGS,
    *const GUID,
    *mut *mut c_void,
) -> HRESULT;
type OmSetRenderTargetsFn = unsafe extern "system" fn(
    *mut c_void,
    u32,
    *const D3D12_CPU_DESCRIPTOR_HANDLE,
    BOOL,
    *const D3D12_CPU_DESCRIPTOR_HANDLE,
);
type CloseFn = unsafe extern "system" fn(*mut c_void) -> HRESULT;
type ResetFn = unsafe extern "system" fn(*mut c_void, *mut c_void, *mut c_void) -> HRESULT;
type BarrierFn = unsafe extern "system" fn(*mut c_void, u32, *const D3D12_BARRIER_GROUP);
type ResourceBarrierFn = unsafe extern "system" fn(*mut c_void, u32, *const D3D12_RESOURCE_BARRIER);
type ClearRtvFn = unsafe extern "system" fn(
    *mut c_void,
    D3D12_CPU_DESCRIPTOR_HANDLE,
    *const f32,
    u32,
    *const RECT,
);
type ExecuteCommandListsFn = unsafe extern "system" fn(*mut c_void, u32, *const *mut c_void);

#[derive(Clone, Copy)]
struct OrigListVtbl {
    om_set_rts: usize,
    close: usize,
    reset: usize,
    barrier: usize,
    resource_barrier: usize,
    clear_rtv: usize,
}

static ORIG_PHASE_INVOKE: AtomicUsize = AtomicUsize::new(0);
static ORIG_CREATE_RTV: AtomicUsize = AtomicUsize::new(0);
static ORIG_CREATE_CMD_LIST: AtomicUsize = AtomicUsize::new(0);
static ORIG_CREATE_CMD_LIST1: AtomicUsize = AtomicUsize::new(0);
static ORIG_EXECUTE_CMD_LISTS: AtomicUsize = AtomicUsize::new(0);

static FAST_LIST_VTBL: AtomicUsize = AtomicUsize::new(0);
static ORIG_OM_SET_RTS: AtomicUsize = AtomicUsize::new(0);
static ORIG_CLOSE: AtomicUsize = AtomicUsize::new(0);
static ORIG_RESET: AtomicUsize = AtomicUsize::new(0);
static ORIG_BARRIER: AtomicUsize = AtomicUsize::new(0);
static ORIG_RESOURCE_BARRIER: AtomicUsize = AtomicUsize::new(0);
static ORIG_CLEAR_RTV: AtomicUsize = AtomicUsize::new(0);
static REPATCHED_VTBL_COUNT: AtomicU64 = AtomicU64::new(0);

static HOOKS_INSTALLED: AtomicBool = AtomicBool::new(false);
static D3D12_VTABLE_HOOKED: AtomicBool = AtomicBool::new(false);
static PHONE_OPEN: AtomicBool = AtomicBool::new(false);
static TIKTOK_OPEN: AtomicBool = AtomicBool::new(false);
static BLIT_EVER_ACTIVE: AtomicBool = AtomicBool::new(false);
static LAST_BLIT_MS: AtomicU64 = AtomicU64::new(0);
static LAST_TIME_A_MS: AtomicU64 = AtomicU64::new(0);
static LAST_60FPS_BLIT_MS: AtomicU64 = AtomicU64::new(0);
static LAST_PRESENT_BLIT_MS: AtomicU64 = AtomicU64::new(0);
static BLIT_FRAME_COUNT: AtomicU64 = AtomicU64::new(0);
static OM_PHONE_BINDS: AtomicU64 = AtomicU64::new(0);
static BARRIER_BLITS: AtomicU64 = AtomicU64::new(0);
static OM_BLITS: AtomicU64 = AtomicU64::new(0);
static PRESENT_BLITS: AtomicU64 = AtomicU64::new(0);
static TIME_B_BLITS: AtomicU64 = AtomicU64::new(0);
static LOGGED_FIRST_PRESENT_BLIT: AtomicBool = AtomicBool::new(false);

static ACTIVE_PHONE_RT_PTR: AtomicUsize = AtomicUsize::new(0);
static PHONE_RT_REST_LAYOUT: AtomicU32 = AtomicU32::new(LAYOUT_UNSET);

static LOGGED_PHASE_29: AtomicBool = AtomicBool::new(false);
static LOGGED_CREATE_RTV: AtomicBool = AtomicBool::new(false);
static LOGGED_OM_SET_RTS: AtomicBool = AtomicBool::new(false);
static LOGGED_BARRIER_TRANSITIONS: AtomicU32 = AtomicU32::new(0);

static EPOCH: OnceLock<Instant> = OnceLock::new();

fn monotonic_ms() -> u64 {
    EPOCH.get_or_init(Instant::now).elapsed().as_millis() as u64
}

pub fn set_phone_open(open: bool) {
    let prev = PHONE_OPEN.swap(open, Ordering::Release);
    if prev != open {
        log_line(&format!("phone_open -> {open}"));
    }
    if !open {
        BLIT_EVER_ACTIVE.store(false, Ordering::Release);
        // Keep ACTIVE_PHONE_RT_PTR / ACTIVE_PHONE_RT / PHONE_RT_REST_LAYOUT cached:
        // GTA VI reuses the persistent 512x1024 phone_rt texture across phone open/close
        // cycles, so keeping it avoids falling back to the 2D overlay on 2nd+ opens.
        clear_all_pending_blits();
    }
}

pub fn set_tiktok_open(open: bool) {
    let prev = TIKTOK_OPEN.swap(open, Ordering::Release);
    if open {
        set_phone_open(true);
    } else {
        BLIT_EVER_ACTIVE.store(false, Ordering::Release);
        LAST_TIME_A_MS.store(0, Ordering::Release);
        clear_all_pending_blits();
    }
    if prev != open {
        log_line(&format!("tiktok_open -> {open}"));
    }
}

pub fn reset_state_for_test() {
    set_tiktok_open(false);
    set_phone_open(false);
    ACTIVE_PHONE_RT_PTR.store(0, Ordering::Release);
    PHONE_RT_REST_LAYOUT.store(LAYOUT_UNSET, Ordering::Release);
    if let Ok(mut guard) = active_phone_rt().write() {
        *guard = None;
    }
    if let Ok(mut meta) = list_meta_map().lock() {
        meta.clear();
    }
    if let Ok(mut qs) = direct_queue_state().lock() {
        qs.live_layout = None;
        qs.pool = None;
    }
}

pub fn debug_counters() -> (u64, u64, u64, u64, usize) {
    let pending_len = pending_by_list().lock().map(|m| m.len()).unwrap_or(0);
    (
        OM_PHONE_BINDS.load(Ordering::Acquire),
        OM_BLITS.load(Ordering::Acquire),
        BARRIER_BLITS.load(Ordering::Acquire),
        PRESENT_BLITS.load(Ordering::Acquire),
        pending_len,
    )
}

pub fn is_blit_active() -> bool {
    if !TIKTOK_OPEN.load(Ordering::Acquire) || !BLIT_EVER_ACTIVE.load(Ordering::Acquire) {
        return false;
    }
    let last = LAST_BLIT_MS.load(Ordering::Acquire);
    last != 0 && monotonic_ms().saturating_sub(last) < 4000
}

pub fn has_phone_rt() -> bool {
    ACTIVE_PHONE_RT_PTR.load(Ordering::Acquire) != 0
}

#[derive(Clone, Copy)]
struct RtvInfo {
    resource: usize,
    subresource: u32,
    width: u32,
    height: u32,
    res_format: DXGI_FORMAT,
    rtv_format: DXGI_FORMAT,
}

#[derive(Clone)]
struct ActivePhoneRt {
    resource: ID3D12Resource,
    raw_ptr: usize,
    subresource: u32,
    width: u32,
    height: u32,
    res_format: DXGI_FORMAT,
}

unsafe impl Send for ActivePhoneRt {}
unsafe impl Sync for ActivePhoneRt {}

#[derive(Clone, Copy)]
struct PendingBlit {
    cmd_list: usize,
    resource: usize,
    subresource: u32,
    width: u32,
    height: u32,
    res_format: DXGI_FORMAT,
}

static PATCHED_LIST_VTBLS: OnceLock<RwLock<HashMap<usize, OrigListVtbl>>> = OnceLock::new();
static RTV_MAP: OnceLock<RwLock<HashMap<usize, RtvInfo>>> = OnceLock::new();
static ACTIVE_PHONE_RT: OnceLock<RwLock<Option<ActivePhoneRt>>> = OnceLock::new();
static SEEN_OM_SHAPES: OnceLock<Mutex<HashSet<(u32, u32, i32, i32, bool)>>> = OnceLock::new();
static SEEN_RTV_SHAPES: OnceLock<Mutex<HashSet<(u32, u32, u32, i32, u32, bool)>>> =
    OnceLock::new();

fn patched_list_vtbls() -> &'static RwLock<HashMap<usize, OrigListVtbl>> {
    PATCHED_LIST_VTBLS.get_or_init(|| RwLock::new(HashMap::with_capacity(16)))
}

fn rtv_map() -> &'static RwLock<HashMap<usize, RtvInfo>> {
    RTV_MAP.get_or_init(|| RwLock::new(HashMap::with_capacity(128)))
}

fn active_phone_rt() -> &'static RwLock<Option<ActivePhoneRt>> {
    ACTIVE_PHONE_RT.get_or_init(|| RwLock::new(None))
}

fn seen_om_shapes() -> &'static Mutex<HashSet<(u32, u32, i32, i32, bool)>> {
    SEEN_OM_SHAPES.get_or_init(|| Mutex::new(HashSet::new()))
}

fn seen_rtv_shapes() -> &'static Mutex<HashSet<(u32, u32, u32, i32, u32, bool)>> {
    SEEN_RTV_SHAPES.get_or_init(|| Mutex::new(HashSet::new()))
}

struct CachedDeviceResources {
    device_ptr: usize,
    generation: u64,
    resources: Vec<ID3D12Resource>,
}

unsafe impl Send for CachedDeviceResources {}

struct D3D12SharedCache {
    current: Option<CachedDeviceResources>,
    retired: Vec<ID3D12Resource>,
}

static SHARED_D3D12_CACHE: OnceLock<Mutex<D3D12SharedCache>> = OnceLock::new();

fn shared_d3d12_cache() -> &'static Mutex<D3D12SharedCache> {
    SHARED_D3D12_CACHE.get_or_init(|| {
        Mutex::new(D3D12SharedCache {
            current: None,
            retired: Vec::new(),
        })
    })
}

static PENDING_BY_LIST: OnceLock<Mutex<HashMap<usize, PendingBlit>>> = OnceLock::new();
static OM_ACTIVE_LISTS: OnceLock<Mutex<HashSet<usize>>> = OnceLock::new();
static LIST_META: OnceLock<Mutex<HashMap<usize, ListMeta>>> = OnceLock::new();
static QUEUE_TYPES: OnceLock<RwLock<HashMap<usize, D3D12_COMMAND_LIST_TYPE>>> = OnceLock::new();
static DIRECT_QUEUE_STATE: OnceLock<Mutex<DirectQueueState>> = OnceLock::new();

#[derive(Clone, Copy, Default)]
struct ListMeta {
    last_phone_layout: Option<D3D12_BARRIER_LAYOUT>,
    dirty_phone_rt: bool,
}

struct QueueBlitSlot {
    alloc: ID3D12CommandAllocator,
    list: ID3D12GraphicsCommandList,
    orig_barrier: usize,
    fence_val: u64,
}

unsafe impl Send for QueueBlitSlot {}

struct QueueBlitPool {
    device_ptr: usize,
    fence: ID3D12Fence,
    next_fence_val: u64,
    slots: Vec<QueueBlitSlot>,
}

unsafe impl Send for QueueBlitPool {}

#[derive(Default)]
struct DirectQueueState {
    live_layout: Option<D3D12_BARRIER_LAYOUT>,
    pool: Option<QueueBlitPool>,
}

fn pending_by_list() -> &'static Mutex<HashMap<usize, PendingBlit>> {
    PENDING_BY_LIST.get_or_init(|| Mutex::new(HashMap::with_capacity(32)))
}

fn om_active_lists() -> &'static Mutex<HashSet<usize>> {
    OM_ACTIVE_LISTS.get_or_init(|| Mutex::new(HashSet::with_capacity(32)))
}

fn list_meta_map() -> &'static Mutex<HashMap<usize, ListMeta>> {
    LIST_META.get_or_init(|| Mutex::new(HashMap::with_capacity(64)))
}

fn queue_types() -> &'static RwLock<HashMap<usize, D3D12_COMMAND_LIST_TYPE>> {
    QUEUE_TYPES.get_or_init(|| RwLock::new(HashMap::with_capacity(8)))
}

fn direct_queue_state() -> &'static Mutex<DirectQueueState> {
    DIRECT_QUEUE_STATE.get_or_init(|| Mutex::new(DirectQueueState::default()))
}

thread_local! {
    static LOGGED_FIRST_BLIT: Cell<bool> = const { Cell::new(false) };
    static LOGGED_FIRST_60FPS: Cell<bool> = const { Cell::new(false) };
    static IN_QUEUE_BLIT: Cell<bool> = const { Cell::new(false) };
}

fn mark_list_phone_dirty(cmd_list: usize, dirty: bool) {
    if let Ok(mut map) = list_meta_map().lock() {
        map.entry(cmd_list).or_default().dirty_phone_rt = dirty;
    }
}

fn mark_list_phone_layout(cmd_list: usize, layout: D3D12_BARRIER_LAYOUT) {
    if let Ok(mut map) = list_meta_map().lock() {
        map.entry(cmd_list).or_default().last_phone_layout = Some(layout);
    }
}

fn clear_list_meta(cmd_list: usize) {
    if let Ok(mut map) = list_meta_map().lock() {
        map.remove(&cmd_list);
    }
}

fn take_list_meta(cmd_list: usize) -> ListMeta {
    list_meta_map()
        .lock()
        .ok()
        .and_then(|mut map| map.remove(&cmd_list))
        .unwrap_or_default()
}

fn set_pending_blit(next: PendingBlit) {
    if let Ok(mut map) = pending_by_list().lock() {
        map.insert(next.cmd_list, next);
    }
}

fn peek_pending_blit(cmd_list: usize) -> Option<PendingBlit> {
    pending_by_list()
        .lock()
        .ok()
        .and_then(|map| map.get(&cmd_list).copied())
}

fn take_pending_blit(cmd_list: usize) -> Option<PendingBlit> {
    pending_by_list()
        .lock()
        .ok()
        .and_then(|mut map| map.remove(&cmd_list))
}

fn clear_all_pending_blits() {
    if let Ok(mut map) = pending_by_list().lock() {
        map.clear();
    }
    if let Ok(mut meta) = list_meta_map().lock() {
        for v in meta.values_mut() {
            v.dirty_phone_rt = false;
        }
    }
}

fn is_supported_color_format(fmt: DXGI_FORMAT) -> bool {
    fmt == DXGI_FORMAT_B8G8R8A8_UNORM
        || fmt == DXGI_FORMAT_B8G8R8A8_TYPELESS
        || fmt == DXGI_FORMAT_B8G8R8A8_UNORM_SRGB
        || fmt == DXGI_FORMAT_R8G8B8A8_UNORM
        || fmt == DXGI_FORMAT_R8G8B8A8_TYPELESS
        || fmt == DXGI_FORMAT_R8G8B8A8_UNORM_SRGB
        || fmt == DXGI_FORMAT_R10G10B10A2_UNORM
        || fmt == DXGI_FORMAT_R10G10B10A2_TYPELESS
        || fmt == DXGI_FORMAT_R16G16B16A16_FLOAT
        || fmt == DXGI_FORMAT_R16G16B16A16_TYPELESS
        || fmt == DXGI_FORMAT_R11G11B10_FLOAT
}

fn sync_access_for_layout(
    layout: D3D12_BARRIER_LAYOUT,
) -> (D3D12_BARRIER_SYNC, D3D12_BARRIER_ACCESS) {
    if layout == D3D12_BARRIER_LAYOUT_RENDER_TARGET {
        (
            D3D12_BARRIER_SYNC_RENDER_TARGET,
            D3D12_BARRIER_ACCESS_RENDER_TARGET,
        )
    } else if layout == D3D12_BARRIER_LAYOUT_GENERIC_READ
        || layout == D3D12_BARRIER_LAYOUT_SHADER_RESOURCE
        || layout == D3D12_BARRIER_LAYOUT_DIRECT_QUEUE_GENERIC_READ
        || layout == D3D12_BARRIER_LAYOUT_DIRECT_QUEUE_SHADER_RESOURCE
    {
        (
            D3D12_BARRIER_SYNC_ALL_SHADING,
            D3D12_BARRIER_ACCESS_SHADER_RESOURCE,
        )
    } else if layout == D3D12_BARRIER_LAYOUT_COMMON
        || layout == D3D12_BARRIER_LAYOUT_DIRECT_QUEUE_COMMON
    {
        (D3D12_BARRIER_SYNC_ALL, D3D12_BARRIER_ACCESS_COMMON)
    } else {
        (D3D12_BARRIER_SYNC_ALL, D3D12_BARRIER_ACCESS_COMMON)
    }
}

pub fn install_async() {
    if HOOKS_INSTALLED.swap(true, Ordering::AcqRel) {
        return;
    }
    let _ = std::thread::Builder::new()
        .name("vodka-tiktok-d3d12-init".into())
        .spawn(|| {
            let mut phase_hooked = false;
            let mut d3d12_hooked = false;

            for _ in 0..12000 {
                if !phase_hooked
                    && let Some(base) = find_game_image_base()
                {
                    match unsafe { install_phase_invoke_hook(base) } {
                        Ok(()) => {
                            phase_hooked = true;
                            log_line(&format!(
                                "Hooked frame_render_phase_invoke at {base:#x}+{RVA_RENDER_PHASE_INVOKE:#x}"
                            ));
                        }
                        Err(msg) => {
                            log_line(&format!("phase_invoke hook failed: {msg}"));
                            phase_hooked = true;
                        }
                    }
                }

                if !d3d12_hooked && is_d3d12_loaded() {
                    std::thread::sleep(Duration::from_millis(50));
                    match install_sync_for_test() {
                        Ok(()) => {
                            d3d12_hooked = true;
                        }
                        Err(msg) => {
                            log_line(&format!("D3D12 vtable hook deferred/failed: {msg}"));
                        }
                    }
                }

                if phase_hooked && d3d12_hooked {
                    break;
                }
                std::thread::sleep(Duration::from_millis(5));
            }
        });
}

pub fn install_sync_for_test() -> Result<(), String> {
    if D3D12_VTABLE_HOOKED.load(Ordering::Acquire) {
        return Ok(());
    }
    let res = unsafe { install_d3d12_vtable_hooks() };
    if res.is_ok() {
        D3D12_VTABLE_HOOKED.store(true, Ordering::Release);
    }
    res
}

fn is_d3d12_loaded() -> bool {
    unsafe {
        GetModuleHandleW(w!("D3D12Core.dll")).is_ok() || GetModuleHandleW(w!("d3d12.dll")).is_ok()
    }
}

fn read_game_base_from_vise_log() -> Option<usize> {
    let exe = std::env::current_exe().ok()?;
    let log_path: PathBuf = exe.parent()?.join("vise.log");
    let text = std::fs::read_to_string(log_path).ok()?;
    for line in text.lines() {
        if line.contains("matched target image:")
            && let Some(idx) = line.find("base=0x")
        {
            let rest = &line[idx + 7..];
            let hex: String = rest.chars().take_while(|c| c.is_ascii_hexdigit()).collect();
            if let Ok(addr) = usize::from_str_radix(&hex, 16)
                && verify_game_image_at(addr)
            {
                return Some(addr);
            }
        }
    }
    None
}

fn find_game_image_base() -> Option<usize> {
    if let Some(base) = read_game_base_from_vise_log() {
        return Some(base);
    }

    let mut addr = 0x0001_0000usize;
    let mut mbi = MEMORY_BASIC_INFORMATION::default();
    while addr < 0x7FFF_FFFF_0000usize {
        let queried = unsafe {
            VirtualQuery(
                Some(addr as *const c_void),
                &mut mbi,
                size_of::<MEMORY_BASIC_INFORMATION>(),
            )
        };
        if queried == 0 {
            break;
        }
        let region_base = mbi.BaseAddress as usize;
        let region_size = mbi.RegionSize;
        if mbi.State == MEM_COMMIT
            && (mbi.Protect.0 & PAGE_GUARD.0) == 0
            && (mbi.Protect.0 & PAGE_NOACCESS.0) == 0
            && region_size >= 0x1000
            && verify_game_image_at(region_base)
        {
            return Some(region_base);
        }
        let next = region_base.saturating_add(region_size);
        if next <= addr {
            break;
        }
        addr = next;
    }
    None
}

fn verify_game_image_at(base: usize) -> bool {
    let mut mbi = MEMORY_BASIC_INFORMATION::default();
    if unsafe {
        VirtualQuery(
            Some(base as *const c_void),
            &mut mbi,
            size_of::<MEMORY_BASIC_INFORMATION>(),
        )
    } == 0
    {
        return false;
    }
    if mbi.State != MEM_COMMIT
        || (mbi.Protect.0 & PAGE_GUARD.0) != 0
        || (mbi.Protect.0 & PAGE_NOACCESS.0) != 0
        || mbi.RegionSize < 0x400
    {
        return false;
    }

    unsafe {
        let dos = base as *const u8;
        if *dos != b'M' || *dos.add(1) != b'Z' {
            return false;
        }
        let e_lfanew = (dos.add(0x3C) as *const u32).read_unaligned() as usize;
        if e_lfanew > 0x400 || e_lfanew < 0x40 {
            return false;
        }
        let nt = dos.add(e_lfanew);
        if (nt as *const u32).read_unaligned() != 0x0000_4550 {
            return false;
        }
        let timestamp = (nt.add(8) as *const u32).read_unaligned();
        let size_of_image = (nt.add(24 + 56) as *const u32).read_unaligned();
        if timestamp != EXPECTED_TIMESTAMP || size_of_image != EXPECTED_IMAGE_SIZE {
            return false;
        }
        let invoke_ptr = (base + RVA_RENDER_PHASE_INVOKE) as *const u8;
        let bytes = std::slice::from_raw_parts(invoke_ptr, 14);
        bytes == EXPECTED_INVOKE_BYTES
    }
}

unsafe fn install_phase_invoke_hook(base: usize) -> Result<(), String> {
    let target = base + RVA_RENDER_PHASE_INVOKE;
    let current = unsafe { std::slice::from_raw_parts(target as *const u8, 14) };
    if current != EXPECTED_INVOKE_BYTES {
        return Err(format!("unexpected bytes at phase_invoke: {:02x?}", current));
    }

    let tramp = unsafe { VirtualAlloc(None, 64, MEM_COMMIT | MEM_RESERVE, PAGE_EXECUTE_READWRITE) };
    if tramp.is_null() {
        return Err("VirtualAlloc failed for trampoline".into());
    }
    unsafe {
        std::ptr::copy_nonoverlapping(EXPECTED_INVOKE_BYTES.as_ptr(), tramp.cast(), 14);
    }
    ORIG_PHASE_INVOKE.store(tramp as usize, Ordering::Release);

    let hook_addr = phase_invoke_hook as *const () as usize;
    let mut old = Default::default();
    if unsafe { VirtualProtect(target as *const c_void, 16, PAGE_EXECUTE_READWRITE, &mut old) }
        .is_err()
    {
        return Err("VirtualProtect(RWX) failed on phase_invoke".into());
    }

    unsafe {
        let dst = target as *mut u8;
        *dst.add(0) = 0xFF;
        *dst.add(1) = 0x25;
        (dst.add(2) as *mut u32).write_unaligned(0);
        (dst.add(6) as *mut u64).write_unaligned(hook_addr as u64);
        let _ = FlushInstructionCache(GetCurrentProcess(), Some(target as *const c_void), 14);
        let _ = VirtualProtect(target as *const c_void, 16, old, &mut old);
    }
    Ok(())
}

unsafe fn install_d3d12_vtable_hooks() -> Result<(), String> {
    let mut dev_opt: Option<ID3D12Device> = None;
    unsafe { D3D12CreateDevice(None, D3D_FEATURE_LEVEL_12_0, &mut dev_opt) }
        .map_err(|e| format!("probe D3D12CreateDevice failed: {e:?}"))?;
    let dev = dev_opt.ok_or_else(|| "probe device null".to_string())?;
    let dev4: ID3D12Device4 = dev
        .cast()
        .map_err(|e| format!("probe cast ID3D12Device4 failed: {e:?}"))?;
    if dev4.as_raw() != dev.as_raw() {
        return Err("probe dev4 vtable is separate wrapper object".into());
    }

    let probe_queue: ID3D12CommandQueue = unsafe {
        dev.CreateCommandQueue(&D3D12_COMMAND_QUEUE_DESC {
            Type: D3D12_COMMAND_LIST_TYPE_DIRECT,
            ..Default::default()
        })
    }
    .map_err(|e| format!("probe CreateCommandQueue failed: {e:?}"))?;

    let dev_vtbl_ptr = unsafe { *(dev.as_raw() as *const *mut ID3D12Device_Vtbl) };
    let dev4_vtbl_ptr = unsafe { *(dev4.as_raw() as *const *mut ID3D12Device4_Vtbl) };
    let queue_vtbl_ptr = unsafe { *(probe_queue.as_raw() as *const *mut ID3D12CommandQueue_Vtbl) };

    unsafe {
        let dev_vtbl = &*dev_vtbl_ptr;
        ORIG_CREATE_RTV.store(dev_vtbl.CreateRenderTargetView as usize, Ordering::Release);
        ORIG_CREATE_CMD_LIST.store(dev_vtbl.CreateCommandList as usize, Ordering::Release);

        let dev4_vtbl = &*dev4_vtbl_ptr;
        ORIG_CREATE_CMD_LIST1.store(dev4_vtbl.CreateCommandList1 as usize, Ordering::Release);

        let queue_vtbl = &*queue_vtbl_ptr;
        let cur_exec = queue_vtbl.ExecuteCommandLists as usize;
        if cur_exec != (hook_execute_command_lists as *const () as usize) {
            ORIG_EXECUTE_CMD_LISTS.store(cur_exec, Ordering::Release);
            patch_slot(
                &raw mut (*queue_vtbl_ptr).ExecuteCommandLists as *mut usize,
                hook_execute_command_lists as *const () as usize,
            )?;
        }

        patch_slot(
            &raw mut (*dev_vtbl_ptr).CreateRenderTargetView as *mut usize,
            hook_create_rtv as *const () as usize,
        )?;
        patch_slot(
            &raw mut (*dev_vtbl_ptr).CreateCommandList as *mut usize,
            hook_create_command_list as *const () as usize,
        )?;
        patch_slot(
            &raw mut (*dev4_vtbl_ptr).CreateCommandList1 as *mut usize,
            hook_create_command_list1 as *const () as usize,
        )?;
    }

    log_line(&format!(
        "D3D12 vtable hooks installed: dev_vtbl={:#x} queue_vtbl={:#x}",
        dev_vtbl_ptr as usize, queue_vtbl_ptr as usize
    ));
    Ok(())
}

unsafe fn patch_slot(slot: *mut usize, hook_fn: usize) -> Result<(), String> {
    let mut old = Default::default();
    unsafe { VirtualProtect(slot.cast(), size_of::<usize>(), PAGE_READWRITE, &mut old) }
        .map_err(|e| format!("VirtualProtect vtable slot failed: {e:?}"))?;
    unsafe {
        slot.write_volatile(hook_fn);
        let _ = VirtualProtect(slot.cast(), size_of::<usize>(), old, &mut old);
    }
    Ok(())
}

pub fn ensure_list_vtbl_patched_for_test(list_raw: *mut c_void) {
    ensure_list_vtbl_patched(list_raw);
}

fn ensure_closed_reset_patched(list_raw: *mut c_void) {
    if list_raw.is_null() {
        return;
    }
    let vtbl_addr = unsafe { *(list_raw as *const usize) };
    if vtbl_addr == 0 {
        return;
    }
    let want_reset = hook_reset as *const () as usize;
    let list_vtbl_ptr = vtbl_addr as *mut ID3D12GraphicsCommandList_Vtbl;
    let cur_reset = unsafe { (*list_vtbl_ptr).Reset as usize };
    if cur_reset == want_reset || cur_reset == 0 {
        return;
    }

    let Ok(mut map) = patched_list_vtbls().write() else {
        return;
    };
    let cur_reset = unsafe { (*list_vtbl_ptr).Reset as usize };
    if cur_reset == want_reset || cur_reset == 0 {
        return;
    }
    if ORIG_RESET.load(Ordering::Acquire) == 0 {
        ORIG_RESET.store(cur_reset, Ordering::Release);
    }
    let mut entry = map.get(&vtbl_addr).copied().unwrap_or_else(|| OrigListVtbl {
        om_set_rts: ORIG_OM_SET_RTS.load(Ordering::Acquire),
        close: ORIG_CLOSE.load(Ordering::Acquire),
        reset: cur_reset,
        barrier: ORIG_BARRIER.load(Ordering::Acquire),
        resource_barrier: ORIG_RESOURCE_BARRIER.load(Ordering::Acquire),
        clear_rtv: ORIG_CLEAR_RTV.load(Ordering::Acquire),
    });
    entry.reset = cur_reset;
    unsafe {
        let _ = patch_slot(&raw mut (*list_vtbl_ptr).Reset as *mut usize, want_reset);
    }
    map.insert(vtbl_addr, entry);
}

fn ensure_list_vtbl_patched(list_raw: *mut c_void) {
    if list_raw.is_null() {
        return;
    }
    let vtbl_addr = unsafe { *(list_raw as *const usize) };
    if vtbl_addr == 0 {
        return;
    }

    let list_vtbl_ptr = vtbl_addr as *mut ID3D12GraphicsCommandList_Vtbl;
    let list7_vtbl_ptr = vtbl_addr as *mut ID3D12GraphicsCommandList7_Vtbl;

    let want_om = hook_om_set_render_targets as *const () as usize;
    let want_close = hook_close as *const () as usize;
    let want_reset = hook_reset as *const () as usize;
    let want_bar = hook_barrier as *const () as usize;
    let want_res_bar = hook_resource_barrier as *const () as usize;
    let want_clear = hook_clear_rtv as *const () as usize;

    // Lock-free live-slot check: NEVER assume a cached heap vtbl_addr is still patched!
    // When mimalloc / Windows Heap recycles a freed HostList's heap block for a new HostList,
    // D3D12Core.dll overwrites the heap vtable at the exact same vtbl_addr with unpatched slots.
    let already_known = patched_list_vtbls()
        .read()
        .ok()
        .is_some_and(|m| m.contains_key(&vtbl_addr));

    if already_known {
        let (cur_om, cur_close, cur_reset, cur_bar, cur_res_bar, cur_clear) = unsafe {
            let l0 = &*list_vtbl_ptr;
            let l7 = &*list7_vtbl_ptr;
            (
                l0.OMSetRenderTargets as usize,
                l0.Close as usize,
                l0.Reset as usize,
                l7.Barrier as usize,
                l0.ResourceBarrier as usize,
                l0.ClearRenderTargetView as usize,
            )
        };
        if cur_om == want_om
            && cur_close == want_close
            && cur_reset == want_reset
            && cur_bar == want_bar
            && cur_res_bar == want_res_bar
            && cur_clear == want_clear
        {
            return;
        }
    } else {
        let raw_copy = list_raw;
        let Some(list_borrow) = (unsafe { ID3D12GraphicsCommandList::from_raw_borrowed(&raw_copy) })
        else {
            return;
        };
        let Ok(list7) = list_borrow.cast::<ID3D12GraphicsCommandList7>() else {
            return;
        };
        if list7.as_raw() != list_raw {
            return;
        }
    }

    let Ok(mut map) = patched_list_vtbls().write() else {
        return;
    };

    let (om_set_rts, close, reset, barrier, resource_barrier, clear_rtv) = unsafe {
        let l0 = &*list_vtbl_ptr;
        let l7 = &*list7_vtbl_ptr;
        (
            l0.OMSetRenderTargets as usize,
            l0.Close as usize,
            l0.Reset as usize,
            l7.Barrier as usize,
            l0.ResourceBarrier as usize,
            l0.ClearRenderTargetView as usize,
        )
    };

    if om_set_rts == want_om
        && close == want_close
        && reset == want_reset
        && barrier == want_bar
        && resource_barrier == want_res_bar
        && clear_rtv == want_clear
    {
        return;
    }

    let prev = map.get(&vtbl_addr).copied();
    let pick = |cur: usize, want: usize, old: Option<usize>, global: &AtomicUsize| -> usize {
        if cur != want && cur != 0 {
            cur
        } else {
            old.filter(|&v| v != 0 && v != want)
                .unwrap_or_else(|| global.load(Ordering::Acquire))
        }
    };

    let orig = OrigListVtbl {
        om_set_rts: pick(
            om_set_rts,
            want_om,
            prev.map(|p| p.om_set_rts),
            &ORIG_OM_SET_RTS,
        ),
        close: pick(close, want_close, prev.map(|p| p.close), &ORIG_CLOSE),
        reset: pick(reset, want_reset, prev.map(|p| p.reset), &ORIG_RESET),
        barrier: pick(barrier, want_bar, prev.map(|p| p.barrier), &ORIG_BARRIER),
        resource_barrier: pick(
            resource_barrier,
            want_res_bar,
            prev.map(|p| p.resource_barrier),
            &ORIG_RESOURCE_BARRIER,
        ),
        clear_rtv: pick(
            clear_rtv,
            want_clear,
            prev.map(|p| p.clear_rtv),
            &ORIG_CLEAR_RTV,
        ),
    };

    if FAST_LIST_VTBL.load(Ordering::Acquire) == 0 {
        ORIG_OM_SET_RTS.store(orig.om_set_rts, Ordering::Release);
        ORIG_CLOSE.store(orig.close, Ordering::Release);
        ORIG_RESET.store(orig.reset, Ordering::Release);
        ORIG_BARRIER.store(orig.barrier, Ordering::Release);
        ORIG_RESOURCE_BARRIER.store(orig.resource_barrier, Ordering::Release);
        ORIG_CLEAR_RTV.store(orig.clear_rtv, Ordering::Release);
        FAST_LIST_VTBL.store(vtbl_addr, Ordering::Release);
    }

    unsafe {
        if om_set_rts != want_om
            && let Err(e) = patch_slot(
                &raw mut (*list_vtbl_ptr).OMSetRenderTargets as *mut usize,
                want_om,
            )
        {
            log_line(&format!("patch OMSetRenderTargets failed on {vtbl_addr:#x}: {e}"));
            return;
        }
        if close != want_close {
            let _ = patch_slot(&raw mut (*list_vtbl_ptr).Close as *mut usize, want_close);
        }
        if reset != want_reset {
            let _ = patch_slot(&raw mut (*list_vtbl_ptr).Reset as *mut usize, want_reset);
        }
        if barrier != want_bar {
            let _ = patch_slot(&raw mut (*list7_vtbl_ptr).Barrier as *mut usize, want_bar);
        }
        if resource_barrier != want_res_bar {
            let _ = patch_slot(
                &raw mut (*list_vtbl_ptr).ResourceBarrier as *mut usize,
                want_res_bar,
            );
        }
        if clear_rtv != want_clear {
            let _ = patch_slot(
                &raw mut (*list_vtbl_ptr).ClearRenderTargetView as *mut usize,
                want_clear,
            );
        }
    }

    let was_recycled = map.insert(vtbl_addr, orig).is_some();
    if was_recycled {
        let rc = REPATCHED_VTBL_COUNT.fetch_add(1, Ordering::Relaxed) + 1;
        if rc <= 16 {
            log_line(&format!(
                "Re-patched recycled HostList vtable {vtbl_addr:#x} (repatch_count={rc})"
            ));
        }
    } else {
        let count = map.len();
        if count <= 16 {
            log_line(&format!("Patched HostList vtable {vtbl_addr:#x} (count={count})"));
        }
    }
}

#[inline]
fn orig_list_fns(this: *mut c_void) -> OrigListVtbl {
    let vtbl_addr = unsafe { *(this as *const usize) };
    if vtbl_addr == FAST_LIST_VTBL.load(Ordering::Acquire) {
        return OrigListVtbl {
            om_set_rts: ORIG_OM_SET_RTS.load(Ordering::Acquire),
            close: ORIG_CLOSE.load(Ordering::Acquire),
            reset: ORIG_RESET.load(Ordering::Acquire),
            barrier: ORIG_BARRIER.load(Ordering::Acquire),
            resource_barrier: ORIG_RESOURCE_BARRIER.load(Ordering::Acquire),
            clear_rtv: ORIG_CLEAR_RTV.load(Ordering::Acquire),
        };
    }
    if let Ok(map) = patched_list_vtbls().read()
        && let Some(&orig) = map.get(&vtbl_addr)
    {
        return orig;
    }
    OrigListVtbl {
        om_set_rts: ORIG_OM_SET_RTS.load(Ordering::Acquire),
        close: ORIG_CLOSE.load(Ordering::Acquire),
        reset: ORIG_RESET.load(Ordering::Acquire),
        barrier: ORIG_BARRIER.load(Ordering::Acquire),
        resource_barrier: ORIG_RESOURCE_BARRIER.load(Ordering::Acquire),
        clear_rtv: ORIG_CLEAR_RTV.load(Ordering::Acquire),
    }
}

unsafe extern "system" fn hook_create_command_list(
    this: *mut c_void,
    node_mask: u32,
    cmd_type: D3D12_COMMAND_LIST_TYPE,
    p_allocator: *mut c_void,
    p_initial_state: *mut c_void,
    riid: *const GUID,
    pp_command_list: *mut *mut c_void,
) -> HRESULT {
    let orig: CreateCommandListFn =
        unsafe { std::mem::transmute(ORIG_CREATE_CMD_LIST.load(Ordering::Acquire)) };
    let hr = unsafe {
        orig(
            this,
            node_mask,
            cmd_type,
            p_allocator,
            p_initial_state,
            riid,
            pp_command_list,
        )
    };
    if hr.is_ok() && cmd_type == D3D12_COMMAND_LIST_TYPE_DIRECT && !pp_command_list.is_null() {
        let created = unsafe { *pp_command_list };
        ensure_list_vtbl_patched(created);
    }
    hr
}

unsafe extern "system" fn hook_create_command_list1(
    this: *mut c_void,
    node_mask: u32,
    cmd_type: D3D12_COMMAND_LIST_TYPE,
    flags: D3D12_COMMAND_LIST_FLAGS,
    riid: *const GUID,
    pp_command_list: *mut *mut c_void,
) -> HRESULT {
    let orig: CreateCommandList1Fn =
        unsafe { std::mem::transmute(ORIG_CREATE_CMD_LIST1.load(Ordering::Acquire)) };
    let hr = unsafe { orig(this, node_mask, cmd_type, flags, riid, pp_command_list) };
    if hr.is_ok() && cmd_type == D3D12_COMMAND_LIST_TYPE_DIRECT && !pp_command_list.is_null() {
        let created = unsafe { *pp_command_list };
        ensure_list_vtbl_patched(created);
    }
    hr
}

unsafe extern "system" fn hook_reset(
    this: *mut c_void,
    p_allocator: *mut c_void,
    p_initial_state: *mut c_void,
) -> HRESULT {
    let cmd_key = this as usize;
    let _ = take_pending_blit(cmd_key);
    clear_list_meta(cmd_key);
    if let Ok(mut set) = om_active_lists().lock() {
        set.remove(&cmd_key);
    }
    let orig: ResetFn = unsafe { std::mem::transmute(orig_list_fns(this).reset) };
    let hr = unsafe { orig(this, p_allocator, p_initial_state) };
    if hr.is_ok() {
        ensure_list_vtbl_patched(this);
    }
    hr
}

unsafe extern "system" fn phase_invoke_hook(phase: usize) -> u64 {
    let orig_addr = ORIG_PHASE_INVOKE.load(Ordering::Acquire);
    let orig: PhaseInvokeFn = unsafe { std::mem::transmute(orig_addr) };
    let id = unsafe { ((phase + PHASE_ID_OFFSET) as *const u32).read_unaligned() };
    if id == PHASE_PHONE_ID && !LOGGED_PHASE_29.swap(true, Ordering::Relaxed) {
        log_line("phase 29 ('phone') observed on title render thread");
    }
    unsafe { orig(phase) }
}

unsafe extern "system" fn hook_create_rtv(
    this: *mut c_void,
    p_resource: *mut c_void,
    p_desc: *const D3D12_RENDER_TARGET_VIEW_DESC,
    dest_descriptor: D3D12_CPU_DESCRIPTOR_HANDLE,
) {
    if !LOGGED_CREATE_RTV.swap(true, Ordering::Relaxed) {
        log_line("hook_create_rtv active (first call)");
    }
    let orig: CreateRtvFn =
        unsafe { std::mem::transmute(ORIG_CREATE_RTV.load(Ordering::Acquire)) };
    unsafe { orig(this, p_resource, p_desc, dest_descriptor) };

    if p_resource.is_null() {
        if let Ok(mut map) = rtv_map().write() {
            map.remove(&dest_descriptor.ptr);
        }
        return;
    }

    let raw_res = p_resource;
    let Some(res_borrow) = (unsafe { ID3D12Resource::from_raw_borrowed(&raw_res) }) else {
        return;
    };
    let desc = unsafe { res_borrow.GetDesc() };
    let w = desc.Width as u32;
    let h = desc.Height;
    let samples = desc.SampleDesc.Count;
    let phone_open = PHONE_OPEN.load(Ordering::Relaxed);

    if desc.Dimension == D3D12_RESOURCE_DIMENSION_TEXTURE2D
        && w >= 128
        && h >= 128
        && (phone_open || (!(w == 3840 && h == 2160) && !(w == 1920 && h == 1080)))
        && let Ok(mut seen) = seen_rtv_shapes().lock()
    {
        let key = (desc.Dimension.0 as u32, w, h, desc.Format.0, samples, phone_open);
        if seen.len() < 256 && seen.insert(key) {
            log_line(&format!(
                "RTV created: {}x{} fmt={} samples={} mips={} arr={} phone_open={phone_open}",
                w, h, desc.Format.0, samples, desc.MipLevels, desc.DepthOrArraySize
            ));
        }
    }

    let eligible = desc.Dimension == D3D12_RESOURCE_DIMENSION_TEXTURE2D
        && samples == 1
        && is_supported_color_format(desc.Format)
        && w >= 128
        && h >= 128
        && w <= 2048
        && h <= 2560
        && !(w == 1920 && h == 1080);

    if !eligible {
        let should_remove = rtv_map()
            .read()
            .ok()
            .is_some_and(|m| m.contains_key(&dest_descriptor.ptr));
        if should_remove && let Ok(mut map) = rtv_map().write() {
            map.remove(&dest_descriptor.ptr);
        }
        return;
    }

    let (mip_slice, first_array_slice, plane_slice, rtv_format, is_array) =
        if !p_desc.is_null() {
            let d = unsafe { &*p_desc };
            unsafe {
                match d.ViewDimension {
                    D3D12_RTV_DIMENSION_TEXTURE2D => (
                        d.Anonymous.Texture2D.MipSlice,
                        0,
                        d.Anonymous.Texture2D.PlaneSlice,
                        d.Format,
                        false,
                    ),
                    D3D12_RTV_DIMENSION_TEXTURE2DARRAY => (
                        d.Anonymous.Texture2DArray.MipSlice,
                        d.Anonymous.Texture2DArray.FirstArraySlice,
                        d.Anonymous.Texture2DArray.PlaneSlice,
                        d.Format,
                        true,
                    ),
                    D3D12_RTV_DIMENSION_TEXTURE2DMSARRAY => (
                        0,
                        d.Anonymous.Texture2DMSArray.FirstArraySlice,
                        0,
                        d.Format,
                        true,
                    ),
                    D3D12_RTV_DIMENSION_TEXTURE1D => {
                        (d.Anonymous.Texture1D.MipSlice, 0, 0, d.Format, false)
                    }
                    D3D12_RTV_DIMENSION_TEXTURE1DARRAY => (
                        d.Anonymous.Texture1DArray.MipSlice,
                        d.Anonymous.Texture1DArray.FirstArraySlice,
                        0,
                        d.Format,
                        true,
                    ),
                    D3D12_RTV_DIMENSION_TEXTURE3D => (
                        d.Anonymous.Texture3D.MipSlice,
                        d.Anonymous.Texture3D.FirstWSlice,
                        0,
                        d.Format,
                        false,
                    ),
                    _ => (0, 0, 0, d.Format, false),
                }
            }
        } else {
            (0, 0, 0, DXGI_FORMAT(0), false)
        };

    let subresource = if is_array {
        let mips = (desc.MipLevels as u32).max(1);
        let arr = (desc.DepthOrArraySize as u32).max(1);
        mip_slice + first_array_slice * mips + plane_slice * mips * arr
    } else {
        let mips = (desc.MipLevels as u32).max(1);
        mip_slice + plane_slice * mips
    };

    if let Ok(mut map) = rtv_map().write() {
        if map.len() > 4096 {
            map.clear();
        }
        map.insert(
            dest_descriptor.ptr,
            RtvInfo {
                resource: p_resource as usize,
                subresource,
                width: w,
                height: h,
                res_format: desc.Format,
                rtv_format,
            },
        );
    }
}

fn is_portrait_phone_rt(info: &RtvInfo) -> bool {
    info.height > info.width
        && info.width >= 256
        && info.height >= 512
        && info.width <= 1600
        && info.height <= 2560
}

fn register_active_phone_rt(info: &RtvInfo) {
    if ACTIVE_PHONE_RT_PTR.load(Ordering::Acquire) != info.resource {
        let raw_res = info.resource as *mut c_void;
        if let Some(res_borrow) = (unsafe { ID3D12Resource::from_raw_borrowed(&raw_res) })
            && let Ok(mut guard) = active_phone_rt().write()
        {
            *guard = Some(ActivePhoneRt {
                resource: res_borrow.clone(),
                raw_ptr: info.resource,
                subresource: info.subresource,
                width: info.width,
                height: info.height,
                res_format: info.res_format,
            });
            ACTIVE_PHONE_RT_PTR.store(info.resource, Ordering::Release);
            log_line(&format!(
                "Active phone_rt registered: ptr={:#x} {}x{} fmt={} sub={}",
                info.resource, info.width, info.height, info.res_format.0, info.subresource
            ));
        }
    }
    global_bridge().request_target(info.width, info.height, info.res_format);
}

unsafe extern "system" fn hook_clear_rtv(
    this: *mut c_void,
    rtv_handle: D3D12_CPU_DESCRIPTOR_HANDLE,
    color_rgba: *const f32,
    num_rects: u32,
    p_rects: *const RECT,
) {
    let orig_fns = orig_list_fns(this);
    let orig: ClearRtvFn = unsafe { std::mem::transmute(orig_fns.clear_rtv) };
    unsafe { orig(this, rtv_handle, color_rgba, num_rects, p_rects) };

    if rtv_handle.ptr == 0 {
        return;
    }
    let Some(info) = rtv_map().read().ok().and_then(|m| m.get(&rtv_handle.ptr).copied()) else {
        return;
    };
    if !is_portrait_phone_rt(&info) {
        return;
    }
    register_active_phone_rt(&info);
    if PHONE_OPEN.load(Ordering::Acquire) && TIKTOK_OPEN.load(Ordering::Acquire) {
        mark_list_phone_dirty(this as usize, true);
        set_pending_blit(PendingBlit {
            cmd_list: this as usize,
            resource: info.resource,
            subresource: info.subresource,
            width: info.width,
            height: info.height,
            res_format: info.res_format,
        });
    }
}

unsafe extern "system" fn hook_om_set_render_targets(
    this: *mut c_void,
    num_rtvs: u32,
    p_rtvs: *const D3D12_CPU_DESCRIPTOR_HANDLE,
    rts_single_handle: BOOL,
    p_dsv: *const D3D12_CPU_DESCRIPTOR_HANDLE,
) {
    if !LOGGED_OM_SET_RTS.swap(true, Ordering::Relaxed) {
        log_line("hook_om_set_render_targets active (first call)");
    }

    let orig_fns = orig_list_fns(this);
    let orig: OmSetRenderTargetsFn = unsafe { std::mem::transmute(orig_fns.om_set_rts) };
    let cmd_key = this as usize;

    if num_rtvs > 0
        && let Ok(mut set) = om_active_lists().lock()
    {
        set.insert(cmd_key);
    }

    let mut next_info: Option<RtvInfo> = None;
    if num_rtvs > 0 && !p_rtvs.is_null() {
        let count = if rts_single_handle.as_bool() {
            1usize
        } else {
            (num_rtvs as usize).min(8)
        };
        let handles = unsafe { std::slice::from_raw_parts(p_rtvs, count) };
        if let Ok(map) = rtv_map().read() {
            let active_ptr = ACTIVE_PHONE_RT_PTR.load(Ordering::Acquire);
            for h in handles {
                if h.ptr != 0
                    && let Some(&ri) = map.get(&h.ptr)
                {
                    if next_info.is_none() {
                        next_info = Some(ri);
                    }
                    if (active_ptr != 0 && ri.resource == active_ptr) || is_portrait_phone_rt(&ri) {
                        next_info = Some(ri);
                        break;
                    }
                }
            }
        }
    }

    if let Some(pending) = peek_pending_blit(cmd_key) {
        let switching = match next_info {
            Some(ni) => ni.resource != pending.resource,
            None => true,
        };
        if switching && let Some(p) = take_pending_blit(cmd_key) {
            unsafe { flush_time_a_blit(p, orig_fns.barrier) };
        }
    }

    unsafe { orig(this, num_rtvs, p_rtvs, rts_single_handle, p_dsv) };

    let Some(info) = next_info else {
        return;
    };

    let phone_open = PHONE_OPEN.load(Ordering::Acquire);

    if let Ok(mut seen) = seen_om_shapes().lock() {
        let key = (
            info.width,
            info.height,
            info.res_format.0,
            info.rtv_format.0,
            phone_open,
        );
        if seen.len() < 128 && seen.insert(key) {
            log_line(&format!(
                "OMSetRT candidate: {}x{} res_fmt={} rtv_fmt={} sub={} phone_open={phone_open}",
                info.width, info.height, info.res_format.0, info.rtv_format.0, info.subresource
            ));
        }
    }

    if !is_portrait_phone_rt(&info) {
        return;
    }

    register_active_phone_rt(&info);

    if !phone_open {
        return;
    }

    if TIKTOK_OPEN.load(Ordering::Acquire) {
        OM_PHONE_BINDS.fetch_add(1, Ordering::Relaxed);
        mark_list_phone_dirty(cmd_key, true);
        set_pending_blit(PendingBlit {
            cmd_list: cmd_key,
            resource: info.resource,
            subresource: info.subresource,
            width: info.width,
            height: info.height,
            res_format: info.res_format,
        });
    }
}

unsafe extern "system" fn hook_resource_barrier(
    this: *mut c_void,
    num_barriers: u32,
    p_barriers: *const D3D12_RESOURCE_BARRIER,
) {
    let orig_fns = orig_list_fns(this);
    let orig: ResourceBarrierFn = unsafe { std::mem::transmute(orig_fns.resource_barrier) };
    unsafe { orig(this, num_barriers, p_barriers) };
}

unsafe extern "system" fn hook_barrier(
    this: *mut c_void,
    num_groups: u32,
    p_groups: *const D3D12_BARRIER_GROUP,
) {
    let orig_fns = orig_list_fns(this);
    let orig: BarrierFn = unsafe { std::mem::transmute(orig_fns.barrier) };
    let cmd_key = this as usize;

    let active_ptr = ACTIVE_PHONE_RT_PTR.load(Ordering::Acquire);
    let pending_opt = peek_pending_blit(cmd_key);

    if (active_ptr != 0 || pending_opt.is_some()) && num_groups > 0 && !p_groups.is_null() {
        let target_ptr = if active_ptr != 0 {
            active_ptr
        } else {
            pending_opt.map_or(0, |p| p.resource)
        };
        let groups = unsafe { std::slice::from_raw_parts(p_groups, num_groups as usize) };
        let mut leaving_rt = false;
        let mut final_after: Option<D3D12_BARRIER_LAYOUT> = None;

        for g in groups {
            if g.Type == D3D12_BARRIER_TYPE_TEXTURE && g.NumBarriers > 0 {
                let tex_ptr = unsafe { g.Anonymous.pTextureBarriers };
                if !tex_ptr.is_null() {
                    let tbs = unsafe { std::slice::from_raw_parts(tex_ptr, g.NumBarriers as usize) };
                    for tb in tbs {
                        let res_ptr = (&*tb.pResource)
                            .as_ref()
                            .map_or(0usize, |r| r.as_raw() as usize);
                        if res_ptr == target_ptr {
                            let logged = LOGGED_BARRIER_TRANSITIONS.load(Ordering::Relaxed);
                            if logged < 16 {
                                LOGGED_BARRIER_TRANSITIONS.fetch_add(1, Ordering::Relaxed);
                                log_line(&format!(
                                    "phone_rt barrier: sync={:#x}->{:#x} access={:#x}->{:#x} layout={}->{}",
                                    tb.SyncBefore.0,
                                    tb.SyncAfter.0,
                                    tb.AccessBefore.0,
                                    tb.AccessAfter.0,
                                    tb.LayoutBefore.0,
                                    tb.LayoutAfter.0,
                                ));
                            }

                            final_after = Some(tb.LayoutAfter);
                            if tb.LayoutBefore == D3D12_BARRIER_LAYOUT_RENDER_TARGET
                                && tb.LayoutAfter != D3D12_BARRIER_LAYOUT_RENDER_TARGET
                            {
                                PHONE_RT_REST_LAYOUT
                                    .store(tb.LayoutAfter.0 as u32, Ordering::Release);
                                leaving_rt = true;
                            }
                        }
                    }
                }
            }
        }

        if leaving_rt {
            let _ = take_pending_blit(cmd_key);
            if TIKTOK_OPEN.load(Ordering::Acquire) {
                let active_opt = active_phone_rt().read().ok().and_then(|g| g.clone());
                if let Some(active) = active_opt {
                    if unsafe {
                        blit_into_phone_rt(
                            this,
                            orig_fns.barrier,
                            &active.resource,
                            active.subresource,
                            active.width,
                            active.height,
                            active.res_format,
                            D3D12_BARRIER_LAYOUT_RENDER_TARGET,
                            BlitSource::Barrier,
                        )
                    } && !LOGGED_FIRST_BLIT.replace(true)
                    {
                        log_line(&format!(
                            "First Time-A Barrier phone_rt blit succeeded into {}x{} fmt={} sub={}",
                            active.width, active.height, active.res_format.0, active.subresource
                        ));
                    }
                }
            }
        }

        if let Some(after) = final_after {
            mark_list_phone_layout(cmd_key, after);
        }
    }

    unsafe { orig(this, num_groups, p_groups) };
}

unsafe extern "system" fn hook_close(this: *mut c_void) -> HRESULT {
    let orig_fns = orig_list_fns(this);
    let cmd_key = this as usize;
    let had_om = om_active_lists()
        .lock()
        .ok()
        .is_some_and(|mut set| set.remove(&cmd_key));

    if let Some(p) = take_pending_blit(cmd_key) {
        unsafe { flush_time_a_blit(p, orig_fns.barrier) };
    } else if had_om
        && TIKTOK_OPEN.load(Ordering::Acquire)
        && PHONE_OPEN.load(Ordering::Acquire)
        && ACTIVE_PHONE_RT_PTR.load(Ordering::Acquire) != 0
        && PRESENT_BLITS.load(Ordering::Acquire) == 0
    {
        let rest_raw = PHONE_RT_REST_LAYOUT.load(Ordering::Acquire);
        if rest_raw != LAYOUT_UNSET {
            let now = monotonic_ms();
            let last_a = LAST_TIME_A_MS.load(Ordering::Acquire);
            let prev = LAST_60FPS_BLIT_MS.load(Ordering::Relaxed);
            if now.saturating_sub(last_a) >= 500
                && now.saturating_sub(prev) >= 15
                && LAST_60FPS_BLIT_MS
                    .compare_exchange(prev, now, Ordering::AcqRel, Ordering::Relaxed)
                    .is_ok()
                && let Ok(guard) = active_phone_rt().read()
                && let Some(active) = guard.as_ref().cloned()
                && ACTIVE_PHONE_RT_PTR.load(Ordering::Acquire) == active.raw_ptr
            {
                let rest_layout = D3D12_BARRIER_LAYOUT(rest_raw as i32);
                if unsafe {
                    blit_into_phone_rt(
                        this,
                        orig_fns.barrier,
                        &active.resource,
                        active.subresource,
                        active.width,
                        active.height,
                        active.res_format,
                        rest_layout,
                        BlitSource::TimeB,
                    )
                } && !LOGGED_FIRST_60FPS.replace(true)
                {
                    log_line(&format!(
                        "First Time-B 60FPS phone_rt refresh succeeded ({}x{} fmt={} rest_layout={})",
                        active.width, active.height, active.res_format.0, rest_raw
                    ));
                }
            }
        }
    }

    let orig: CloseFn = unsafe { std::mem::transmute(orig_fns.close) };
    let hr = unsafe { orig(this) };
    if hr.is_ok() {
        // Agility SDK 1.620.2 swaps closed command lists to a static closed-state vtable;
        // ensure its Reset slot is patched too so every subsequent Reset hits hook_reset!
        ensure_closed_reset_patched(this);
    }
    hr
}

fn get_queue_type(queue_raw: *mut c_void) -> Option<D3D12_COMMAND_LIST_TYPE> {
    let key = queue_raw as usize;
    if let Ok(map) = queue_types().read()
        && let Some(&ty) = map.get(&key)
    {
        return Some(ty);
    }
    let raw_copy = queue_raw;
    let q_borrow = unsafe { ID3D12CommandQueue::from_raw_borrowed(&raw_copy) }?;
    let ty = unsafe { q_borrow.GetDesc().Type };
    if let Ok(mut map) = queue_types().write() {
        map.insert(key, ty);
    }
    Some(ty)
}

unsafe fn submit_queue_refresh_blit(
    qs: &mut DirectQueueState,
    queue_raw: *mut c_void,
    orig_exec: ExecuteCommandListsFn,
    rest_layout: D3D12_BARRIER_LAYOUT,
) -> bool {
    let Some(active) = active_phone_rt().read().ok().and_then(|g| g.clone()) else {
        return false;
    };
    if ACTIVE_PHONE_RT_PTR.load(Ordering::Acquire) != active.raw_ptr {
        return false;
    }
    let q_copy = queue_raw;
    let Some(queue_borrow) = (unsafe { ID3D12CommandQueue::from_raw_borrowed(&q_copy) }) else {
        return false;
    };
    let mut dev_opt: Option<ID3D12Device> = None;
    if unsafe { queue_borrow.GetDevice(&mut dev_opt) }.is_err() {
        return false;
    }
    let Some(device) = dev_opt else {
        return false;
    };
    let dev_ptr = device.as_raw() as usize;

    if qs.pool.as_ref().is_some_and(|p| p.device_ptr != dev_ptr) {
        qs.pool = None;
    }
    if qs.pool.is_none() {
        let Ok(fence) = (unsafe { device.CreateFence::<ID3D12Fence>(0, D3D12_FENCE_FLAG_NONE) })
        else {
            return false;
        };
        qs.pool = Some(QueueBlitPool {
            device_ptr: dev_ptr,
            fence,
            next_fence_val: 0,
            slots: Vec::with_capacity(6),
        });
    }
    let Some(pool) = qs.pool.as_mut() else {
        return false;
    };

    let completed = unsafe { pool.fence.GetCompletedValue() };
    let slot_idx = if let Some(i) = pool.slots.iter().position(|s| s.fence_val <= completed) {
        i
    } else if pool.slots.len() < 8 {
        let Ok(alloc) = (unsafe {
            device.CreateCommandAllocator::<ID3D12CommandAllocator>(D3D12_COMMAND_LIST_TYPE_DIRECT)
        }) else {
            return false;
        };
        let Ok(list) = (unsafe {
            device.CreateCommandList::<_, _, ID3D12GraphicsCommandList>(
                0,
                D3D12_COMMAND_LIST_TYPE_DIRECT,
                &alloc,
                None,
            )
        }) else {
            return false;
        };
        let orig_barrier = orig_list_fns(list.as_raw()).barrier;
        if unsafe { list.Close() }.is_err() {
            return false;
        }
        pool.slots.push(QueueBlitSlot {
            alloc,
            list,
            orig_barrier,
            fence_val: 0,
        });
        pool.slots.len() - 1
    } else {
        return false;
    };

    let slot = &mut pool.slots[slot_idx];
    if unsafe { slot.alloc.Reset() }.is_err() {
        return false;
    }
    if unsafe { slot.list.Reset(&slot.alloc, None) }.is_err() {
        return false;
    }
    let orig_barrier = orig_list_fns(slot.list.as_raw()).barrier;
    slot.orig_barrier = orig_barrier;

    let blitted = unsafe {
        blit_into_phone_rt(
            slot.list.as_raw(),
            orig_barrier,
            &active.resource,
            active.subresource,
            active.width,
            active.height,
            active.res_format,
            rest_layout,
            BlitSource::Present,
        )
    };
    if unsafe { slot.list.Close() }.is_err() || !blitted {
        return false;
    }

    let raw_cmd = slot.list.as_raw();
    unsafe { orig_exec(queue_raw, 1, &raw const raw_cmd) };
    pool.next_fence_val += 1;
    let fv = pool.next_fence_val;
    if unsafe { queue_borrow.Signal(&pool.fence, fv) }.is_ok() {
        slot.fence_val = fv;
    }
    if !LOGGED_FIRST_PRESENT_BLIT.swap(true, Ordering::Relaxed) {
        log_line(&format!(
            "First Queue-serialized 60FPS phone_rt refresh succeeded ({}x{} fmt={} live_layout={})",
            active.width, active.height, active.res_format.0, rest_layout.0
        ));
    }
    true
}

unsafe extern "system" fn hook_execute_command_lists(
    this: *mut c_void,
    num_cmd_lists: u32,
    pp_cmd_lists: *const *mut c_void,
) {
    let orig_addr = ORIG_EXECUTE_CMD_LISTS.load(Ordering::Acquire);
    if orig_addr == 0 {
        return;
    }
    let orig_exec: ExecuteCommandListsFn = unsafe { std::mem::transmute(orig_addr) };

    if IN_QUEUE_BLIT.get() || num_cmd_lists == 0 || pp_cmd_lists.is_null() {
        unsafe { orig_exec(this, num_cmd_lists, pp_cmd_lists) };
        return;
    }

    if get_queue_type(this) != Some(D3D12_COMMAND_LIST_TYPE_DIRECT) {
        unsafe { orig_exec(this, num_cmd_lists, pp_cmd_lists) };
        return;
    }

    IN_QUEUE_BLIT.set(true);
    {
        let mut qs = direct_queue_state()
            .lock()
            .unwrap_or_else(|e| e.into_inner());
        let lists = unsafe { std::slice::from_raw_parts(pp_cmd_lists, num_cmd_lists as usize) };
        let tiktok_on =
            TIKTOK_OPEN.load(Ordering::Acquire) && PHONE_OPEN.load(Ordering::Acquire);
        let has_rt = ACTIVE_PHONE_RT_PTR.load(Ordering::Acquire) != 0;

        let mut start = 0usize;
        let mut dirty_unblitted = false;

        for (idx, &cmd_ptr) in lists.iter().enumerate() {
            if !cmd_ptr.is_null() {
                ensure_closed_reset_patched(cmd_ptr);
                if has_rt {
                    let meta = take_list_meta(cmd_ptr as usize);
                    if meta.dirty_phone_rt {
                        dirty_unblitted = true;
                    }
                    if let Some(lay) = meta.last_phone_layout {
                        qs.live_layout = Some(lay);
                        if lay != D3D12_BARRIER_LAYOUT_RENDER_TARGET {
                            PHONE_RT_REST_LAYOUT.store(lay.0 as u32, Ordering::Release);
                        }
                    }
                }
            }

            // Split-batch safety net: if an earlier list in this batch left phone_rt dirty
            // and this list transitioned phone_rt out of RENDER_TARGET ahead of more lists,
            // flush [start..=idx] and inject a queue blit before lists[idx + 1..] run!
            if tiktok_on
                && has_rt
                && dirty_unblitted
                && idx + 1 < lists.len()
                && let Some(lay) = qs.live_layout
                && lay != D3D12_BARRIER_LAYOUT_RENDER_TARGET
            {
                let count = (idx + 1 - start) as u32;
                unsafe { orig_exec(this, count, lists[start..].as_ptr()) };
                let _ = unsafe { submit_queue_refresh_blit(&mut qs, this, orig_exec, lay) };
                dirty_unblitted = false;
                start = idx + 1;
            }
        }

        if start < lists.len() {
            let count = (lists.len() - start) as u32;
            unsafe { orig_exec(this, count, lists[start..].as_ptr()) };
        }

        if tiktok_on && has_rt {
            let live_opt = qs.live_layout.or_else(|| {
                let r = PHONE_RT_REST_LAYOUT.load(Ordering::Acquire);
                (r != LAYOUT_UNSET).then_some(D3D12_BARRIER_LAYOUT(r as i32))
            });
            if let Some(lay) = live_opt
                && lay != D3D12_BARRIER_LAYOUT_RENDER_TARGET
            {
                let now = monotonic_ms();
                let prev = LAST_PRESENT_BLIT_MS.load(Ordering::Relaxed);
                let last_any = LAST_BLIT_MS.load(Ordering::Acquire);
                if dirty_unblitted
                    || (now.saturating_sub(last_any) >= 8 && now.saturating_sub(prev) >= 8)
                {
                    LAST_PRESENT_BLIT_MS.store(now, Ordering::Release);
                    let _ = unsafe { submit_queue_refresh_blit(&mut qs, this, orig_exec, lay) };
                }
            }
        }
    }
    IN_QUEUE_BLIT.set(false);
}

unsafe fn flush_time_a_blit(pending: PendingBlit, orig_barrier_addr: usize) {
    let raw_res = pending.resource as *mut c_void;
    let Some(res_borrow) = (unsafe { ID3D12Resource::from_raw_borrowed(&raw_res) }) else {
        return;
    };
    let ok = unsafe {
        blit_into_phone_rt(
            pending.cmd_list as *mut c_void,
            orig_barrier_addr,
            res_borrow,
            pending.subresource,
            pending.width,
            pending.height,
            pending.res_format,
            D3D12_BARRIER_LAYOUT_RENDER_TARGET,
            BlitSource::OmFallback,
        )
    };
    if ok && !LOGGED_FIRST_BLIT.replace(true) {
        log_line(&format!(
            "First Time-A phone_rt blit succeeded into {}x{} fmt={} sub={}",
            pending.width, pending.height, pending.res_format.0, pending.subresource
        ));
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum BlitSource {
    Barrier,
    OmFallback,
    Present,
    TimeB,
}

#[allow(clippy::too_many_arguments)]
unsafe fn blit_into_phone_rt(
    cmd_list_raw: *mut c_void,
    orig_barrier_addr: usize,
    dst_resource: &ID3D12Resource,
    subresource: u32,
    width: u32,
    height: u32,
    _res_format: DXGI_FORMAT,
    current_layout: D3D12_BARRIER_LAYOUT,
    source: BlitSource,
) -> bool {
    if !TIKTOK_OPEN.load(Ordering::Acquire) {
        return false;
    }
    let Some(snap) = global_bridge().latest_snapshot() else {
        return false;
    };
    if snap.width != width || snap.height != height {
        return false;
    }

    let Some(list_borrow) = (unsafe { ID3D12GraphicsCommandList::from_raw_borrowed(&cmd_list_raw) })
    else {
        return false;
    };

    let mut device_opt: Option<ID3D12Device> = None;
    if unsafe { list_borrow.GetDevice(&mut device_opt) }.is_err() {
        return false;
    }
    let Some(device) = device_opt else {
        return false;
    };

    let src_resource: Option<ID3D12Resource> = {
        let mut cache = shared_d3d12_cache()
            .lock()
            .unwrap_or_else(|e| e.into_inner());
        let dev_ptr = device.as_raw() as usize;
        let need_reopen = match &cache.current {
            Some(c) => c.device_ptr != dev_ptr || c.generation != snap.generation,
            None => true,
        };
        if need_reopen {
            if let Some(old) = cache.current.take() {
                for r in old.resources {
                    cache.retired.push(r);
                }
                while cache.retired.len() > 16 {
                    cache.retired.remove(0);
                }
            }
            let open_one = |raw: isize| -> windows_core::Result<ID3D12Resource> {
                let mut res: Option<ID3D12Resource> = None;
                unsafe {
                    device.OpenSharedHandle(HANDLE(raw as *mut c_void), &mut res)?;
                }
                res.ok_or_else(|| windows_core::Error::from(windows::Win32::Foundation::E_FAIL))
            };
            let mut opened = Vec::with_capacity(RING_SLOTS);
            for &h in &snap.handles {
                match open_one(h) {
                    Ok(r) => opened.push(r),
                    Err(e) => {
                        log_line(&format!("D3D12 OpenSharedHandle failed: {e:?}"));
                        return false;
                    }
                }
            }
            log_line(&format!(
                "D3D12 OpenSharedHandle succeeded gen={} {}x{} fmt={} slots={}",
                snap.generation,
                snap.width,
                snap.height,
                snap.format.0,
                opened.len()
            ));
            cache.current = Some(CachedDeviceResources {
                device_ptr: dev_ptr,
                generation: snap.generation,
                resources: opened,
            });
        }
        cache
            .current
            .as_ref()
            .and_then(|c| c.resources.get(snap.published_slot).cloned())
    };
    let Some(src_res) = src_resource else {
        return false;
    };

    let orig_barrier: BarrierFn = unsafe { std::mem::transmute(orig_barrier_addr) };
    let (sync_rest, access_rest) = sync_access_for_layout(current_layout);

    let sub_range = D3D12_BARRIER_SUBRESOURCE_RANGE {
        IndexOrFirstMipLevel: subresource,
        NumMipLevels: 0,
        FirstArraySlice: 0,
        NumArraySlices: 0,
        FirstPlane: 0,
        NumPlanes: 0,
    };

    let dst_raw = dst_resource.as_raw();
    let pre_tb = D3D12_TEXTURE_BARRIER {
        SyncBefore: sync_rest,
        SyncAfter: D3D12_BARRIER_SYNC_COPY,
        AccessBefore: access_rest,
        AccessAfter: D3D12_BARRIER_ACCESS_COPY_DEST,
        LayoutBefore: current_layout,
        LayoutAfter: D3D12_BARRIER_LAYOUT_COPY_DEST,
        pResource: unsafe {
            core::mem::transmute::<*mut c_void, ManuallyDrop<Option<ID3D12Resource>>>(dst_raw)
        },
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
    unsafe { orig_barrier(cmd_list_raw, 1, &pre_group) };

    let dst_loc = D3D12_TEXTURE_COPY_LOCATION {
        pResource: unsafe {
            core::mem::transmute::<*mut c_void, ManuallyDrop<Option<ID3D12Resource>>>(dst_raw)
        },
        Type: D3D12_TEXTURE_COPY_TYPE_SUBRESOURCE_INDEX,
        Anonymous: D3D12_TEXTURE_COPY_LOCATION_0 {
            SubresourceIndex: subresource,
        },
    };
    let src_loc = D3D12_TEXTURE_COPY_LOCATION {
        pResource: unsafe {
            core::mem::transmute::<*mut c_void, ManuallyDrop<Option<ID3D12Resource>>>(
                src_res.as_raw(),
            )
        },
        Type: D3D12_TEXTURE_COPY_TYPE_SUBRESOURCE_INDEX,
        Anonymous: D3D12_TEXTURE_COPY_LOCATION_0 { SubresourceIndex: 0 },
    };

    unsafe {
        list_borrow.CopyTextureRegion(&dst_loc, 0, 0, 0, &src_loc, None);
    }

    let post_tb = D3D12_TEXTURE_BARRIER {
        SyncBefore: D3D12_BARRIER_SYNC_COPY,
        SyncAfter: sync_rest,
        AccessBefore: D3D12_BARRIER_ACCESS_COPY_DEST,
        AccessAfter: access_rest,
        LayoutBefore: D3D12_BARRIER_LAYOUT_COPY_DEST,
        LayoutAfter: current_layout,
        pResource: unsafe {
            core::mem::transmute::<*mut c_void, ManuallyDrop<Option<ID3D12Resource>>>(dst_raw)
        },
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
    unsafe { orig_barrier(cmd_list_raw, 1, &post_group) };

    let now_ms = monotonic_ms();
    mark_list_phone_dirty(cmd_list_raw as usize, false);
    BLIT_EVER_ACTIVE.store(true, Ordering::Release);
    LAST_BLIT_MS.store(now_ms, Ordering::Release);
    match source {
        BlitSource::Barrier => {
            BARRIER_BLITS.fetch_add(1, Ordering::Relaxed);
            LAST_TIME_A_MS.store(now_ms, Ordering::Release);
        }
        BlitSource::OmFallback => {
            OM_BLITS.fetch_add(1, Ordering::Relaxed);
            LAST_TIME_A_MS.store(now_ms, Ordering::Release);
        }
        BlitSource::Present => {
            PRESENT_BLITS.fetch_add(1, Ordering::Relaxed);
        }
        BlitSource::TimeB => {
            TIME_B_BLITS.fetch_add(1, Ordering::Relaxed);
        }
    }
    let total = BLIT_FRAME_COUNT.fetch_add(1, Ordering::Relaxed) + 1;
    if total == 10 || total == 60 || total == 180 || total == 400 {
        let ob = OM_PHONE_BINDS.load(Ordering::Relaxed);
        let b = BARRIER_BLITS.load(Ordering::Relaxed);
        let o = OM_BLITS.load(Ordering::Relaxed);
        let p = PRESENT_BLITS.load(Ordering::Relaxed);
        let tb = TIME_B_BLITS.load(Ordering::Relaxed);
        let wf = global_bridge().frames_captured();
        log_line(&format!(
            "phone_rt blit stats: total={total} om_binds={ob} om_blits={o} barrier={b} present={p} time_b={tb} wgc_frames={wf} slot={}",
            snap.published_slot
        ));
    }
    true
}
