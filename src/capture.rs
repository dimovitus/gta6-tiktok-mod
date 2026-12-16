use std::fs::{File, OpenOptions};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicI32, AtomicU32, AtomicU64, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, OnceLock};
use std::time::Instant;

use windows::Foundation::TypedEventHandler;
use windows::Graphics::Capture::{
    Direct3D11CaptureFramePool, GraphicsCaptureItem, GraphicsCaptureSession,
};
use windows::Graphics::DirectX::DirectXPixelFormat;
use windows::Graphics::DirectX::Direct3D11::IDirect3DDevice;
use windows::UI::Composition::Visual;
use windows::Win32::Foundation::{CloseHandle, E_FAIL, HANDLE, HMODULE, HWND};
use windows::Win32::Graphics::Direct3D::Fxc::D3DCompile;
use windows::Win32::Graphics::Direct3D::{
    D3D_DRIVER_TYPE_HARDWARE, D3D_FEATURE_LEVEL_11_0, D3D_PRIMITIVE_TOPOLOGY_TRIANGLELIST,
    ID3DBlob,
};
use windows::Win32::Graphics::Direct3D11::{
    D3D11_BIND_CONSTANT_BUFFER, D3D11_BIND_RENDER_TARGET, D3D11_BIND_SHADER_RESOURCE,
    D3D11_BOX, D3D11_COMPARISON_NEVER, D3D11_CPU_ACCESS_READ, D3D11_CREATE_DEVICE_BGRA_SUPPORT,
    D3D11_FEATURE_DATA_D3D11_OPTIONS, D3D11_FEATURE_D3D11_OPTIONS, D3D11_FILTER_MIN_MAG_MIP_LINEAR,
    D3D11_MAP_READ, D3D11_MAPPED_SUBRESOURCE, D3D11_RESOURCE_MISC_SHARED,
    D3D11_RESOURCE_MISC_SHARED_NTHANDLE, D3D11_SAMPLER_DESC, D3D11_SDK_VERSION,
    D3D11_TEXTURE_ADDRESS_CLAMP, D3D11_TEXTURE2D_DESC, D3D11_USAGE_DEFAULT, D3D11_USAGE_STAGING,
    D3D11_VIEWPORT, D3D11CreateDevice, ID3D11Buffer, ID3D11Device, ID3D11Device5,
    ID3D11DeviceContext, ID3D11DeviceContext4, ID3D11Fence, ID3D11Multithread,
    ID3D11PixelShader, ID3D11RenderTargetView, ID3D11SamplerState, ID3D11ShaderResourceView,
    ID3D11Texture2D, ID3D11VertexShader,
};
use windows::Win32::Graphics::Dxgi::Common::{
    DXGI_FORMAT, DXGI_FORMAT_B8G8R8A8_TYPELESS, DXGI_FORMAT_B8G8R8A8_UNORM,
    DXGI_FORMAT_B8G8R8A8_UNORM_SRGB, DXGI_FORMAT_R10G10B10A2_TYPELESS,
    DXGI_FORMAT_R10G10B10A2_UNORM, DXGI_FORMAT_R11G11B10_FLOAT, DXGI_FORMAT_R16G16B16A16_FLOAT,
    DXGI_FORMAT_R16G16B16A16_TYPELESS, DXGI_FORMAT_R8G8B8A8_TYPELESS, DXGI_FORMAT_R8G8B8A8_UNORM,
    DXGI_FORMAT_R8G8B8A8_UNORM_SRGB, DXGI_SAMPLE_DESC,
};
use windows::Win32::Graphics::Dxgi::{
    DXGI_SHARED_RESOURCE_READ, DXGI_SHARED_RESOURCE_WRITE, IDXGIDevice, IDXGIResource1,
};
use windows::Win32::System::Threading::{CreateEventW, WaitForSingleObject};
use windows::Win32::System::WinRT::Direct3D11::{
    CreateDirect3D11DeviceFromDXGIDevice, IDirect3DDxgiInterfaceAccess,
};
use windows::Win32::System::WinRT::Graphics::Capture::IGraphicsCaptureItemInterop;
use windows::Win32::System::WinRT::RO_INIT_SINGLETHREADED;
use windows_core::{Interface, PCSTR, PCWSTR};

use crate::homography::{LOGICAL_H, LOGICAL_W};

static LOG_FILE: OnceLock<Mutex<Option<File>>> = OnceLock::new();
static LOG_START: OnceLock<Instant> = OnceLock::new();

pub fn vodka_tiktok_dir() -> Option<PathBuf> {
    let base = std::env::var_os("LOCALAPPDATA")?;
    Some(PathBuf::from(base).join("VodkaTikTok"))
}

pub fn debug_log_path() -> Option<PathBuf> {
    Some(vodka_tiktok_dir()?.join("debug.log"))
}

pub fn init_log() {
    let _ = LOG_START.get_or_init(Instant::now);
    let m = LOG_FILE.get_or_init(|| Mutex::new(None));
    if let Some(path) = debug_log_path() {
        if let Some(dir) = path.parent() {
            let _ = std::fs::create_dir_all(dir);
            if std::fs::metadata(&path).is_ok_and(|meta| meta.len() > 0) {
                let prev = dir.join("debug.prev.log");
                let _ = std::fs::copy(&path, prev);
            }
        }
        if let Ok(file) = File::create(&path)
            && let Ok(mut guard) = m.lock()
        {
            *guard = Some(file);
        }
    }
    log_line("VodkaTikTok v0.5.0 debug log initialized");
}

pub fn log_line(msg: &str) {
    let start = LOG_START.get_or_init(Instant::now);
    let ms = start.elapsed().as_millis();
    let m = LOG_FILE.get_or_init(|| Mutex::new(None));
    let Ok(mut guard) = m.lock() else {
        return;
    };
    if guard.is_none()
        && let Some(path) = debug_log_path()
    {
        if let Some(dir) = path.parent() {
            let _ = std::fs::create_dir_all(dir);
        }
        *guard = OpenOptions::new()
            .create(true)
            .append(true)
            .open(path)
            .ok();
    }
    if let Some(file) = guard.as_mut() {
        let _ = writeln!(file, "[+{ms:06}ms] {msg}");
        let _ = file.flush();
    }
}

const BLIT_HLSL: &str = r#"
Texture2D<float4> SrcTex : register(t0);
SamplerState SrcSamp : register(s0);

cbuffer BlitParams : register(b0) {
    uint Linearize;
    uint FlipY;
    uint Pad0;
    uint Pad1;
};

struct VSOut {
    float4 pos : SV_Position;
    float2 uv  : TEXCOORD0;
};

VSOut VSMain(uint id : SV_VertexID) {
    VSOut o;
    float2 p = float2((id << 1) & 2, id & 2);
    o.pos = float4(p * float2(2.0, -2.0) + float2(-1.0, 1.0), 0.0, 1.0);
    o.uv = p;
    if (FlipY != 0) {
        o.uv.y = 1.0 - o.uv.y;
    }
    return o;
}

float SrgbToLinearChannel(float c) {
    c = saturate(c);
    if (c <= 0.04045) {
        return c / 12.92;
    }
    return pow((c + 0.055) / 1.055, 2.4);
}

float4 PSMain(VSOut i) : SV_Target {
    float3 rgb = SrcTex.SampleLevel(SrcSamp, i.uv, 0).rgb;
    if (Linearize != 0) {
        rgb = float3(
            SrgbToLinearChannel(rgb.r),
            SrgbToLinearChannel(rgb.g),
            SrgbToLinearChannel(rgb.b)
        );
    }
    return float4(rgb, 1.0);
}
"#;

#[repr(C)]
#[derive(Clone, Copy)]
struct BlitParams {
    linearize: u32,
    flip_y: u32,
    pad0: u32,
    pad1: u32,
}

pub fn resolve_compatible_format(target_fmt: DXGI_FORMAT) -> (DXGI_FORMAT, bool) {
    match target_fmt {
        f if f == DXGI_FORMAT_B8G8R8A8_UNORM_SRGB => (DXGI_FORMAT_B8G8R8A8_UNORM_SRGB, true),
        f if f == DXGI_FORMAT_B8G8R8A8_UNORM || f == DXGI_FORMAT_B8G8R8A8_TYPELESS => {
            (DXGI_FORMAT_B8G8R8A8_UNORM, false)
        }
        f if f == DXGI_FORMAT_R8G8B8A8_UNORM_SRGB => (DXGI_FORMAT_R8G8B8A8_UNORM_SRGB, true),
        f if f == DXGI_FORMAT_R8G8B8A8_UNORM || f == DXGI_FORMAT_R8G8B8A8_TYPELESS => {
            (DXGI_FORMAT_R8G8B8A8_UNORM, false)
        }
        f if f == DXGI_FORMAT_R10G10B10A2_UNORM || f == DXGI_FORMAT_R10G10B10A2_TYPELESS => {
            (DXGI_FORMAT_R10G10B10A2_UNORM, false)
        }
        f if f == DXGI_FORMAT_R16G16B16A16_FLOAT || f == DXGI_FORMAT_R16G16B16A16_TYPELESS => {
            (DXGI_FORMAT_R16G16B16A16_FLOAT, true)
        }
        f if f == DXGI_FORMAT_R11G11B10_FLOAT => (DXGI_FORMAT_R11G11B10_FLOAT, true),
        _ => (DXGI_FORMAT_R8G8B8A8_UNORM, false),
    }
}

struct SharedSlot {
    texture: ID3D11Texture2D,
    rtv: ID3D11RenderTargetView,
    shared_handle: HANDLE,
}

impl Drop for SharedSlot {
    fn drop(&mut self) {
        if !self.shared_handle.is_invalid() {
            unsafe {
                let _ = CloseHandle(self.shared_handle);
            }
        }
    }
}

pub const RING_SLOTS: usize = 8;

struct SharedRing {
    generation: u64,
    width: u32,
    height: u32,
    format: DXGI_FORMAT,
    linearize: bool,
    slots: Vec<SharedSlot>,
}

struct D3D11Pipeline {
    device: ID3D11Device,
    context: ID3D11DeviceContext,
    context4: ID3D11DeviceContext4,
    fence: ID3D11Fence,
    fence_event: HANDLE,
    fence_value: u64,
    winrt_device: IDirect3DDevice,
    vs: ID3D11VertexShader,
    ps: ID3D11PixelShader,
    sampler: ID3D11SamplerState,
    cbuffer: ID3D11Buffer,
    staging: Option<(u32, u32, DXGI_FORMAT, ID3D11Texture2D)>,
    ring: Option<SharedRing>,
    frames_captured: u64,
    logged_first_frame: bool,
}

unsafe impl Send for D3D11Pipeline {}

impl Drop for D3D11Pipeline {
    fn drop(&mut self) {
        if !self.fence_event.is_invalid() {
            unsafe {
                let _ = CloseHandle(self.fence_event);
            }
        }
    }
}

struct CaptureSessionHolder {
    frame_pool: Direct3D11CaptureFramePool,
    _session: GraphicsCaptureSession,
    _item: GraphicsCaptureItem,
    token: i64,
}

impl Drop for CaptureSessionHolder {
    fn drop(&mut self) {
        let _ = self.frame_pool.RemoveFrameArrived(self.token);
        let _ = self._session.Close();
        let _ = self.frame_pool.Close();
    }
}

unsafe impl Send for CaptureSessionHolder {}

#[derive(Debug, Clone)]
pub struct CaptureFrameStats {
    pub width: u32,
    pub height: u32,
    pub non_black_ratio: f32,
    pub left_strip_avg_luma: f32,
    pub frames_captured: u64,
}

pub struct SharedSnapshot {
    pub generation: u64,
    pub width: u32,
    pub height: u32,
    pub format: DXGI_FORMAT,
    pub handles: [isize; RING_SLOTS],
    pub published_slot: usize,
}

pub struct GpuCaptureBridge {
    inner: Mutex<Option<D3D11Pipeline>>,
    req_width: AtomicU32,
    req_height: AtomicU32,
    req_format: AtomicI32,
    pub_generation: AtomicU64,
    pub_width: AtomicU32,
    pub_height: AtomicU32,
    pub_format: AtomicI32,
    pub_slot: AtomicUsize,
    pub_handles: [AtomicUsize; RING_SLOTS],
    ready: AtomicBool,
    webview_attached: AtomicBool,
    frames_count: AtomicU64,
    capture_started: AtomicBool,
    session: Mutex<Option<CaptureSessionHolder>>,
}

static GLOBAL_BRIDGE: OnceLock<Arc<GpuCaptureBridge>> = OnceLock::new();

pub fn global_bridge() -> &'static Arc<GpuCaptureBridge> {
    GLOBAL_BRIDGE.get_or_init(|| Arc::new(GpuCaptureBridge::new()))
}

impl GpuCaptureBridge {
    pub fn new() -> Self {
        Self {
            inner: Mutex::new(None),
            req_width: AtomicU32::new(LOGICAL_W as u32),
            req_height: AtomicU32::new(LOGICAL_H as u32),
            req_format: AtomicI32::new(DXGI_FORMAT_B8G8R8A8_UNORM.0),
            pub_generation: AtomicU64::new(0),
            pub_width: AtomicU32::new(0),
            pub_height: AtomicU32::new(0),
            pub_format: AtomicI32::new(0),
            pub_slot: AtomicUsize::new(usize::MAX),
            pub_handles: std::array::from_fn(|_| AtomicUsize::new(0)),
            ready: AtomicBool::new(false),
            webview_attached: AtomicBool::new(false),
            frames_count: AtomicU64::new(0),
            capture_started: AtomicBool::new(false),
            session: Mutex::new(None),
        }
    }

    pub fn mark_webview_attached(&self) {
        self.webview_attached.store(true, Ordering::Release);
    }

    pub fn frames_captured(&self) -> u64 {
        self.frames_count.load(Ordering::Acquire)
    }

    pub fn request_target(&self, width: u32, height: u32, target_format: DXGI_FORMAT) {
        let w = width.clamp(64, 4096);
        let h = height.clamp(64, 4096);
        let (compat_fmt, _) = resolve_compatible_format(target_format);
        let prev_w = self.req_width.swap(w, Ordering::Relaxed);
        let prev_h = self.req_height.swap(h, Ordering::Relaxed);
        let prev_f = self.req_format.swap(compat_fmt.0, Ordering::Relaxed);
        if prev_w != w || prev_h != h || prev_f != compat_fmt.0 {
            log_line(&format!(
                "capture target spec updated: {}x{} fmt={} (from raw {})",
                w, h, compat_fmt.0, target_format.0
            ));
        }
    }

    pub fn latest_snapshot(&self) -> Option<SharedSnapshot> {
        if !self.ready.load(Ordering::Acquire) {
            return None;
        }
        let slot = self.pub_slot.load(Ordering::Acquire);
        if slot >= RING_SLOTS {
            return None;
        }
        let generation = self.pub_generation.load(Ordering::Acquire);
        if generation == 0 {
            return None;
        }
        let mut handles = [0isize; RING_SLOTS];
        for i in 0..RING_SLOTS {
            let h = self.pub_handles[i].load(Ordering::Acquire) as isize;
            if h == 0 {
                return None;
            }
            handles[i] = h;
        }
        Some(SharedSnapshot {
            generation,
            width: self.pub_width.load(Ordering::Relaxed),
            height: self.pub_height.load(Ordering::Relaxed),
            format: DXGI_FORMAT(self.pub_format.load(Ordering::Relaxed)),
            handles,
            published_slot: slot,
        })
    }

    fn ensure_pipeline(&self) -> windows_core::Result<()> {
        let mut guard = self.inner.lock().unwrap_or_else(|e| e.into_inner());
        if guard.is_some() {
            return Ok(());
        }
        let pipeline = unsafe { D3D11Pipeline::create()? };
        *guard = Some(pipeline);
        Ok(())
    }

    pub fn start_capture(
        self: &Arc<Self>,
        visual: &Visual,
        fallback_hwnd: HWND,
    ) -> windows_core::Result<()> {
        if self.capture_started.swap(true, Ordering::AcqRel) {
            return Ok(());
        }

        if let Err(e) = self.ensure_pipeline() {
            self.capture_started.store(false, Ordering::Release);
            log_line(&format!("D3D11 capture pipeline init failed: {e:?}"));
            return Err(e);
        }

        let winrt_device = {
            let guard = self.inner.lock().unwrap_or_else(|e| e.into_inner());
            guard
                .as_ref()
                .ok_or_else(|| windows_core::Error::from(E_FAIL))?
                .winrt_device
                .clone()
        };

        let item = match GraphicsCaptureItem::CreateFromVisual(visual) {
            Ok(it) => {
                log_line("WGC GraphicsCaptureItem::CreateFromVisual succeeded");
                it
            }
            Err(e) => {
                log_line(&format!(
                    "WGC CreateFromVisual failed ({e:?}), falling back to CreateForWindow"
                ));
                let interop: IGraphicsCaptureItemInterop =
                    windows_core::factory::<GraphicsCaptureItem, IGraphicsCaptureItemInterop>()?;
                let it: GraphicsCaptureItem = unsafe { interop.CreateForWindow(fallback_hwnd)? };
                log_line("WGC IGraphicsCaptureItemInterop::CreateForWindow succeeded");
                it
            }
        };

        let size = item.Size()?;
        log_line(&format!("WGC item size = {}x{}", size.Width, size.Height));
        let frame_pool = Direct3D11CaptureFramePool::CreateFreeThreaded(
            &winrt_device,
            DirectXPixelFormat::B8G8R8A8UIntNormalized,
            2,
            size,
        )?;

        let bridge = Arc::clone(self);
        let token = frame_pool.FrameArrived(&TypedEventHandler::<
            Direct3D11CaptureFramePool,
            windows_core::IInspectable,
        >::new(move |pool_opt, _| {
            if let Some(pool) = pool_opt.as_ref()
                && let Ok(frame) = pool.TryGetNextFrame()
                && let Ok(surface) = frame.Surface()
                && let Ok(access) = surface.cast::<IDirect3DDxgiInterfaceAccess>()
                && let Ok(tex) = unsafe { access.GetInterface::<ID3D11Texture2D>() }
            {
                bridge.process_captured_frame(&tex);
            }
            Ok(())
        }))?;

        let session = frame_pool.CreateCaptureSession(&item)?;
        let _ = session.SetIsBorderRequired(false);
        let _ = session.SetIsCursorCaptureEnabled(false);
        session.StartCapture()?;
        log_line("WGC GraphicsCaptureSession started");

        *self.session.lock().unwrap_or_else(|e| e.into_inner()) = Some(CaptureSessionHolder {
            frame_pool,
            _session: session,
            _item: item,
            token,
        });
        Ok(())
    }

    pub fn stop_capture(&self) {
        *self.session.lock().unwrap_or_else(|e| e.into_inner()) = None;
        self.capture_started.store(false, Ordering::Release);
    }

    fn process_captured_frame(&self, src_tex: &ID3D11Texture2D) {
        let req_w = self.req_width.load(Ordering::Relaxed);
        let req_h = self.req_height.load(Ordering::Relaxed);
        let req_fmt = DXGI_FORMAT(self.req_format.load(Ordering::Relaxed));

        let Ok(mut guard) = self.inner.lock() else {
            return;
        };
        let Some(pipe) = guard.as_mut() else {
            return;
        };

        let cur_gen = self.pub_generation.load(Ordering::Relaxed);
        let cur_slot = self.pub_slot.load(Ordering::Relaxed);
        let need_rebuild = match &pipe.ring {
            Some(r) => r.width != req_w || r.height != req_h || r.format != req_fmt,
            None => true,
        };

        if need_rebuild {
            self.ready.store(false, Ordering::Release);
            let next_gen = cur_gen.wrapping_add(1).max(1);
            match unsafe { pipe.create_ring(next_gen, req_w, req_h, req_fmt) } {
                Ok(ring) => {
                    for (i, slot) in ring.slots.iter().enumerate() {
                        self.pub_handles[i].store(slot.shared_handle.0 as usize, Ordering::Release);
                    }
                    self.pub_width.store(ring.width, Ordering::Release);
                    self.pub_height.store(ring.height, Ordering::Release);
                    self.pub_format.store(ring.format.0, Ordering::Release);
                    self.pub_slot.store(usize::MAX, Ordering::Release);
                    self.pub_generation.store(ring.generation, Ordering::Release);
                    log_line(&format!(
                        "SharedRing created gen={} {}x{} fmt={} slots={} handles[0..2]=[{:#x}, {:#x}]",
                        ring.generation,
                        ring.width,
                        ring.height,
                        ring.format.0,
                        ring.slots.len(),
                        ring.slots[0].shared_handle.0 as usize,
                        ring.slots[1].shared_handle.0 as usize,
                    ));
                    pipe.ring = Some(ring);
                }
                Err(e) => {
                    log_line(&format!("create_ring failed ({req_w}x{req_h}): {e:?}"));
                    return;
                }
            }
        }

        let next_slot = if cur_slot >= RING_SLOTS {
            0
        } else {
            (cur_slot + 1) % RING_SLOTS
        };
        if unsafe { pipe.blit_into_slot(src_tex, next_slot) }.is_ok() {
            self.frames_count.fetch_add(1, Ordering::AcqRel);
            self.pub_slot.store(next_slot, Ordering::Release);
            if self.webview_attached.load(Ordering::Acquire) {
                self.ready.store(true, Ordering::Release);
                if !pipe.logged_first_frame {
                    pipe.logged_first_frame = true;
                    log_line(&format!(
                        "First WGC frame blitted into SharedRing slot {next_slot} ({}x{})",
                        req_w, req_h
                    ));
                }
            }
        }
    }

    pub fn dump_latest_to_bmp(&self, out_path: &Path) -> windows_core::Result<CaptureFrameStats> {
        let mut guard = self.inner.lock().unwrap_or_else(|e| e.into_inner());
        let pipe = guard
            .as_mut()
            .ok_or_else(|| windows_core::Error::from(E_FAIL))?;
        let slot = self.pub_slot.load(Ordering::Acquire);
        if slot >= RING_SLOTS {
            return Err(windows_core::Error::from(E_FAIL));
        }
        unsafe { pipe.save_slot_bmp(slot, out_path) }
    }
}

impl D3D11Pipeline {
    unsafe fn create() -> windows_core::Result<Self> {
        let mut device: Option<ID3D11Device> = None;
        let mut context: Option<ID3D11DeviceContext> = None;
        let levels = [D3D_FEATURE_LEVEL_11_0];
        unsafe {
            D3D11CreateDevice(
                None,
                D3D_DRIVER_TYPE_HARDWARE,
                HMODULE::default(),
                D3D11_CREATE_DEVICE_BGRA_SUPPORT,
                Some(&levels),
                D3D11_SDK_VERSION,
                Some(&mut device),
                None,
                Some(&mut context),
            )?;
        }
        let device = device.ok_or_else(|| windows_core::Error::from(E_FAIL))?;
        let context = context.ok_or_else(|| windows_core::Error::from(E_FAIL))?;

        if let Ok(mt) = context.cast::<ID3D11Multithread>() {
            unsafe {
                let _ = mt.SetMultithreadProtected(true);
            }
        }

        let mut opts = D3D11_FEATURE_DATA_D3D11_OPTIONS::default();
        let _ = unsafe {
            device.CheckFeatureSupport(
                D3D11_FEATURE_D3D11_OPTIONS,
                (&raw mut opts).cast(),
                size_of::<D3D11_FEATURE_DATA_D3D11_OPTIONS>() as u32,
            )
        };

        let device5: ID3D11Device5 = device.cast()?;
        let context4: ID3D11DeviceContext4 = context.cast()?;
        let mut fence_opt: Option<ID3D11Fence> = None;
        unsafe { device5.CreateFence(0, Default::default(), &mut fence_opt)? };
        let fence = fence_opt.ok_or_else(|| windows_core::Error::from(E_FAIL))?;
        let fence_event = unsafe { CreateEventW(None, false, false, None)? };

        let dxgi_dev: IDXGIDevice = device.cast()?;
        let insp = unsafe { CreateDirect3D11DeviceFromDXGIDevice(&dxgi_dev)? };
        let winrt_device: IDirect3DDevice = insp.cast()?;

        let vs_blob = unsafe { compile_shader("VSMain", "vs_5_0")? };
        let ps_blob = unsafe { compile_shader("PSMain", "ps_5_0")? };

        let vs_bytes = unsafe {
            std::slice::from_raw_parts(
                vs_blob.GetBufferPointer() as *const u8,
                vs_blob.GetBufferSize(),
            )
        };
        let ps_bytes = unsafe {
            std::slice::from_raw_parts(
                ps_blob.GetBufferPointer() as *const u8,
                ps_blob.GetBufferSize(),
            )
        };

        let mut vs: Option<ID3D11VertexShader> = None;
        let mut ps: Option<ID3D11PixelShader> = None;
        unsafe {
            device.CreateVertexShader(vs_bytes, None, Some(&mut vs))?;
            device.CreatePixelShader(ps_bytes, None, Some(&mut ps))?;
        }
        let vs = vs.ok_or_else(|| windows_core::Error::from(E_FAIL))?;
        let ps = ps.ok_or_else(|| windows_core::Error::from(E_FAIL))?;

        let samp_desc = D3D11_SAMPLER_DESC {
            Filter: D3D11_FILTER_MIN_MAG_MIP_LINEAR,
            AddressU: D3D11_TEXTURE_ADDRESS_CLAMP,
            AddressV: D3D11_TEXTURE_ADDRESS_CLAMP,
            AddressW: D3D11_TEXTURE_ADDRESS_CLAMP,
            ComparisonFunc: D3D11_COMPARISON_NEVER,
            MaxLOD: f32::MAX,
            ..Default::default()
        };
        let mut sampler: Option<ID3D11SamplerState> = None;
        unsafe {
            device.CreateSamplerState(&samp_desc, Some(&mut sampler))?;
        }
        let sampler = sampler.ok_or_else(|| windows_core::Error::from(E_FAIL))?;

        let cb_desc = windows::Win32::Graphics::Direct3D11::D3D11_BUFFER_DESC {
            ByteWidth: size_of::<BlitParams>() as u32,
            Usage: D3D11_USAGE_DEFAULT,
            BindFlags: D3D11_BIND_CONSTANT_BUFFER.0 as u32,
            ..Default::default()
        };
        let mut cbuffer: Option<ID3D11Buffer> = None;
        unsafe {
            device.CreateBuffer(&cb_desc, None, Some(&mut cbuffer))?;
        }
        let cbuffer = cbuffer.ok_or_else(|| windows_core::Error::from(E_FAIL))?;

        Ok(Self {
            device,
            context,
            context4,
            fence,
            fence_event,
            fence_value: 0,
            winrt_device,
            vs,
            ps,
            sampler,
            cbuffer,
            staging: None,
            ring: None,
            frames_captured: 0,
            logged_first_frame: false,
        })
    }

    unsafe fn create_ring(
        &self,
        generation: u64,
        width: u32,
        height: u32,
        target_format: DXGI_FORMAT,
    ) -> windows_core::Result<SharedRing> {
        let (compat_fmt, linearize) = resolve_compatible_format(target_format);
        let desc = D3D11_TEXTURE2D_DESC {
            Width: width,
            Height: height,
            MipLevels: 1,
            ArraySize: 1,
            Format: compat_fmt,
            SampleDesc: DXGI_SAMPLE_DESC {
                Count: 1,
                Quality: 0,
            },
            Usage: D3D11_USAGE_DEFAULT,
            BindFlags: (D3D11_BIND_RENDER_TARGET | D3D11_BIND_SHADER_RESOURCE).0 as u32,
            CPUAccessFlags: 0,
            MiscFlags: (D3D11_RESOURCE_MISC_SHARED | D3D11_RESOURCE_MISC_SHARED_NTHANDLE).0 as u32,
        };

        let make_slot = || -> windows_core::Result<SharedSlot> {
            let mut tex: Option<ID3D11Texture2D> = None;
            unsafe {
                self.device.CreateTexture2D(&desc, None, Some(&mut tex))?;
            }
            let tex = tex.ok_or_else(|| windows_core::Error::from(E_FAIL))?;
            let mut rtv: Option<ID3D11RenderTargetView> = None;
            unsafe {
                self.device.CreateRenderTargetView(&tex, None, Some(&mut rtv))?;
            }
            let rtv = rtv.ok_or_else(|| windows_core::Error::from(E_FAIL))?;
            let dxgi_res: IDXGIResource1 = tex.cast()?;
            let shared_handle = unsafe {
                dxgi_res.CreateSharedHandle(
                    None,
                    (DXGI_SHARED_RESOURCE_READ | DXGI_SHARED_RESOURCE_WRITE).0,
                    PCWSTR::null(),
                )?
            };
            Ok(SharedSlot {
                texture: tex,
                rtv,
                shared_handle,
            })
        };

        let mut slots = Vec::with_capacity(RING_SLOTS);
        for _ in 0..RING_SLOTS {
            slots.push(make_slot()?);
        }
        Ok(SharedRing {
            generation,
            width,
            height,
            format: compat_fmt,
            linearize,
            slots,
        })
    }

    unsafe fn blit_into_slot(
        &mut self,
        src_tex: &ID3D11Texture2D,
        slot_idx: usize,
    ) -> windows_core::Result<()> {
        let Some(ring) = self.ring.as_ref() else {
            return Err(windows_core::Error::from(E_FAIL));
        };
        let slot = &ring.slots[slot_idx];
        let width = ring.width;
        let height = ring.height;
        let linearize = ring.linearize;

        let mut srv: Option<ID3D11ShaderResourceView> = None;
        unsafe {
            self.device
                .CreateShaderResourceView(src_tex, None, Some(&mut srv))?;
        }
        let srv = srv.ok_or_else(|| windows_core::Error::from(E_FAIL))?;

        let params = BlitParams {
            linearize: u32::from(linearize),
            flip_y: 0,
            pad0: 0,
            pad1: 0,
        };
        unsafe {
            self.context
                .UpdateSubresource(&self.cbuffer, 0, None, (&raw const params).cast(), 0, 0);
        }

        let vp = D3D11_VIEWPORT {
            TopLeftX: 0.0,
            TopLeftY: 0.0,
            Width: width as f32,
            Height: height as f32,
            MinDepth: 0.0,
            MaxDepth: 1.0,
        };

        unsafe {
            self.context.ClearState();
            self.context.IASetPrimitiveTopology(D3D_PRIMITIVE_TOPOLOGY_TRIANGLELIST);
            self.context.VSSetShader(&self.vs, None);
            self.context.PSSetShader(&self.ps, None);
            self.context.PSSetConstantBuffers(0, Some(&[Some(self.cbuffer.clone())]));
            self.context.PSSetSamplers(0, Some(&[Some(self.sampler.clone())]));
            self.context.PSSetShaderResources(0, Some(&[Some(srv)]));
            self.context.RSSetViewports(Some(&[vp]));
            self.context
                .OMSetRenderTargets(Some(&[Some(slot.rtv.clone())]), None);
            self.context.Draw(3, 0);
            self.context.OMSetRenderTargets(None, None);
            self.context.PSSetShaderResources(0, Some(&[None]));
        }

        self.fence_value = self.fence_value.wrapping_add(1);
        let fv = self.fence_value;
        unsafe {
            let _ = self.fence.SetEventOnCompletion(fv, self.fence_event);
            self.context4.Signal(&self.fence, fv)?;
            self.context.Flush();
            let _ = WaitForSingleObject(self.fence_event, 20);
        }

        self.frames_captured = self.frames_captured.wrapping_add(1);
        Ok(())
    }

    unsafe fn save_slot_bmp(&mut self, slot_idx: usize, path: &Path) -> windows_core::Result<CaptureFrameStats> {
        let Some(ring) = self.ring.as_ref() else {
            return Err(windows_core::Error::from(E_FAIL));
        };
        let w = ring.width;
        let h = ring.height;
        let fmt = ring.format;
        let src = ring.slots[slot_idx].texture.clone();

        let need_staging = match &self.staging {
            Some((sw, sh, sfmt, _)) => *sw != w || *sh != h || *sfmt != fmt,
            None => true,
        };
        if need_staging {
            let desc = D3D11_TEXTURE2D_DESC {
                Width: w,
                Height: h,
                MipLevels: 1,
                ArraySize: 1,
                Format: fmt,
                SampleDesc: DXGI_SAMPLE_DESC {
                    Count: 1,
                    Quality: 0,
                },
                Usage: D3D11_USAGE_STAGING,
                BindFlags: 0,
                CPUAccessFlags: D3D11_CPU_ACCESS_READ.0 as u32,
                MiscFlags: 0,
            };
            let mut stg: Option<ID3D11Texture2D> = None;
            unsafe {
                self.device.CreateTexture2D(&desc, None, Some(&mut stg))?;
            }
            let stg = stg.ok_or_else(|| windows_core::Error::from(E_FAIL))?;
            self.staging = Some((w, h, fmt, stg));
        }

        let (_, _, _, stg) = self.staging.as_ref().unwrap();
        let src_box = D3D11_BOX {
            left: 0,
            top: 0,
            front: 0,
            right: w,
            bottom: h,
            back: 1,
        };
        unsafe {
            self.context.CopySubresourceRegion(stg, 0, 0, 0, 0, &src, 0, Some(&src_box));
        }

        let mut mapped = D3D11_MAPPED_SUBRESOURCE::default();
        unsafe {
            self.context.Map(stg, 0, D3D11_MAP_READ, 0, Some(&mut mapped))?;
        }

        let row_bytes = (w as usize) * 4;
        let pitch = mapped.RowPitch as usize;
        let ptr = mapped.pData as *const u8;
        let mut pixels = vec![0u8; row_bytes * (h as usize)];
        let is_rgba = fmt == DXGI_FORMAT_R8G8B8A8_UNORM || fmt == DXGI_FORMAT_R8G8B8A8_UNORM_SRGB;

        let mut non_black: u64 = 0;
        let mut left_sum: u64 = 0;
        let mut left_cnt: u64 = 0;

        for y in 0..h as usize {
            let src_row = unsafe { std::slice::from_raw_parts(ptr.add(y * pitch), row_bytes) };
            let dst_row = &mut pixels[y * row_bytes..(y + 1) * row_bytes];
            for x in 0..w as usize {
                let s = x * 4;
                let (r, g, b, a) = if is_rgba {
                    (src_row[s], src_row[s + 1], src_row[s + 2], src_row[s + 3])
                } else {
                    (src_row[s + 2], src_row[s + 1], src_row[s], src_row[s + 3])
                };
                // Write bottom-up BGRA for BMP or reorder below
                dst_row[s] = b;
                dst_row[s + 1] = g;
                dst_row[s + 2] = r;
                dst_row[s + 3] = a;
                let luma = (r as u64 + g as u64 + b as u64) / 3;
                if luma > 12 {
                    non_black += 1;
                }
                if x < 24 && y >= 48 && y < (h as usize).saturating_sub(48) {
                    left_sum += luma;
                    left_cnt += 1;
                }
            }
        }
        unsafe {
            self.context.Unmap(stg, 0);
        }

        write_bgra_bmp(path, w, h, &pixels).map_err(|_| windows_core::Error::from(E_FAIL))?;

        let total = (w as f32) * (h as f32);
        Ok(CaptureFrameStats {
            width: w,
            height: h,
            non_black_ratio: (non_black as f32) / total.max(1.0),
            left_strip_avg_luma: if left_cnt > 0 {
                (left_sum as f32) / (left_cnt as f32)
            } else {
                0.0
            },
            frames_captured: self.frames_captured,
        })
    }
}

fn write_bgra_bmp(path: &Path, width: u32, height: u32, bgra: &[u8]) -> std::io::Result<()> {
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir)?;
    }
    let pixel_size = width * height * 4;
    let file_size = 54 + pixel_size;
    let mut f = File::create(path)?;
    let mut hdr = [0u8; 54];
    hdr[0..2].copy_from_slice(b"BM");
    hdr[2..6].copy_from_slice(&file_size.to_le_bytes());
    hdr[10..14].copy_from_slice(&54u32.to_le_bytes());
    hdr[14..18].copy_from_slice(&40u32.to_le_bytes());
    hdr[18..22].copy_from_slice(&(width as i32).to_le_bytes());
    hdr[22..26].copy_from_slice(&(-(height as i32)).to_le_bytes()); // top-down
    hdr[26..28].copy_from_slice(&1u16.to_le_bytes());
    hdr[28..30].copy_from_slice(&32u16.to_le_bytes());
    hdr[34..38].copy_from_slice(&pixel_size.to_le_bytes());
    f.write_all(&hdr)?;
    f.write_all(bgra)?;
    Ok(())
}

unsafe fn compile_shader(entry: &str, target: &str) -> windows_core::Result<ID3DBlob> {
    let entry_c = std::ffi::CString::new(entry).unwrap();
    let target_c = std::ffi::CString::new(target).unwrap();
    let mut blob: Option<ID3DBlob> = None;
    let mut err: Option<ID3DBlob> = None;
    let res = unsafe {
        D3DCompile(
            BLIT_HLSL.as_ptr().cast(),
            BLIT_HLSL.len(),
            PCSTR::null(),
            None,
            None,
            PCSTR(entry_c.as_ptr().cast()),
            PCSTR(target_c.as_ptr().cast()),
            1 << 15, // D3DCOMPILE_OPTIMIZATION_LEVEL3
            0,
            &mut blob,
            Some(&mut err),
        )
    };
    if let Err(e) = res {
        if let Some(eb) = err {
            let msg = unsafe {
                String::from_utf8_lossy(std::slice::from_raw_parts(
                    eb.GetBufferPointer() as *const u8,
                    eb.GetBufferSize(),
                ))
            };
            log_line(&format!("D3DCompile({entry}) error: {msg}"));
        }
        return Err(e);
    }
    blob.ok_or_else(|| windows_core::Error::from(E_FAIL))
}

pub fn init_winrt_sta() {
    unsafe {
        let _ = windows::Win32::System::WinRT::RoInitialize(RO_INIT_SINGLETHREADED);
    }
}
