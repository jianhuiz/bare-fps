#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use std::collections::{HashMap, VecDeque};
use std::ffi::c_void;
use std::mem::{size_of, zeroed};
use std::path::PathBuf;
use std::ptr::null_mut;
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, Ordering};
use std::sync::{Mutex, OnceLock};
use std::thread::JoinHandle;

use windows::core::{w, GUID, PCWSTR, PWSTR};
use windows::Win32::Foundation::{
    BOOLEAN, CloseHandle, GetLastError, BOOL, COLORREF, ERROR_ALREADY_EXISTS, ERROR_SUCCESS, HINSTANCE,
    FILETIME, HWND, LPARAM, LRESULT, POINT, RECT, SIZE, WPARAM,
};
use windows::Win32::Graphics::Gdi::{
    CreateCompatibleDC, CreateDIBSection, CreateFontW, DeleteDC, DeleteObject, GetDC,
    GetMonitorInfoW, GetTextExtentPoint32W, MonitorFromWindow, ReleaseDC, SelectObject, SetBkMode,
    SetTextColor, TextOutW, AC_SRC_ALPHA, AC_SRC_OVER, ANTIALIASED_QUALITY, BITMAPINFO,
    BITMAPINFOHEADER, BLENDFUNCTION, CLIP_DEFAULT_PRECIS, DEFAULT_CHARSET, DEFAULT_PITCH,
    DIB_RGB_COLORS, FF_DONTCARE, HBITMAP, HDC, HFONT, MONITORINFO, MONITOR_DEFAULTTONEAREST,
    OUT_DEFAULT_PRECIS, TRANSPARENT,
};
use windows::Win32::System::Diagnostics::Etw::{
    CloseTrace, ControlTraceW, EnableTraceEx2, OpenTraceW, ProcessTrace, StartTraceW,
    CONTROLTRACE_HANDLE, ENABLE_TRACE_PARAMETERS, EVENT_CONTROL_CODE_ENABLE_PROVIDER,
    EVENT_FILTER_DESCRIPTOR, EVENT_FILTER_EVENT_ID, EVENT_FILTER_TYPE_EVENT_ID, EVENT_RECORD,
    EVENT_TRACE_CONTROL_STOP, EVENT_TRACE_LOGFILEW, EVENT_TRACE_NO_PER_PROCESSOR_BUFFERING,
    EVENT_TRACE_PROPERTIES, EVENT_TRACE_REAL_TIME_MODE, PROCESS_TRACE_MODE_EVENT_RECORD,
    PROPERTY_DATA_DESCRIPTOR, TdhGetProperty,
    PROCESS_TRACE_MODE_RAW_TIMESTAMP, PROCESS_TRACE_MODE_REAL_TIME, PROCESSTRACE_HANDLE,
    TRACE_LEVEL_INFORMATION, TRACE_LEVEL_VERBOSE, WNODE_FLAG_TRACED_GUID,
};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::System::Performance::{
    PdhAddEnglishCounterW, PdhCollectQueryData, PdhGetFormattedCounterArrayW, PdhOpenQueryW,
    QueryPerformanceCounter, QueryPerformanceFrequency, PDH_FMT_COUNTERVALUE_ITEM_W, PDH_FMT_DOUBLE,
};
use windows::Win32::System::Threading::{CreateMutexW, GetCurrentProcessId, GetSystemTimes};
use windows::Win32::UI::HiDpi::{
    SetProcessDpiAwarenessContext, DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2,
};
use windows::Win32::UI::Input::KeyboardAndMouse::{
    RegisterHotKey, UnregisterHotKey, MOD_ALT, MOD_CONTROL, MOD_NOREPEAT,
};
use windows::Win32::UI::Shell::{
    IsUserAnAdmin, Shell_NotifyIconW, ShellExecuteW, NIF_ICON, NIF_MESSAGE, NIF_TIP, NIM_ADD,
    NIM_DELETE, NOTIFYICONDATAW,
};
use windows::Win32::UI::WindowsAndMessaging::{
    AppendMenuW, CreatePopupMenu, CreateWindowExW, DefWindowProcW, DestroyMenu, DestroyWindow,
    DispatchMessageW, GetCursorPos, GetForegroundWindow, GetMessageW, GetSystemMetrics,
    GetWindowRect, GetWindowThreadProcessId, KillTimer, LoadIconW, MessageBoxW, PostQuitMessage,
    RegisterClassW, SetForegroundWindow, SetTimer, SetWindowPos, ShowWindow, TrackPopupMenu,
    TranslateMessage, UpdateLayeredWindow, CS_HREDRAW, CS_VREDRAW, HMENU, HWND_TOPMOST,
    MB_ICONERROR, MB_OK, MF_SEPARATOR, MF_STRING, MSG, SM_CXSCREEN, SM_CYSCREEN,
    SWP_NOACTIVATE, SWP_NOSIZE, SWP_SHOWWINDOW, SW_HIDE, SW_SHOWNORMAL, TPM_BOTTOMALIGN,
    TPM_LEFTALIGN, TPM_RIGHTBUTTON, ULW_ALPHA, WINDOW_EX_STYLE, WM_COMMAND, WM_DESTROY, WM_HOTKEY,
    WM_LBUTTONDBLCLK, WM_RBUTTONUP, WM_TIMER, WNDCLASSW, WS_EX_LAYERED, WS_EX_NOACTIVATE,
    WS_EX_TOOLWINDOW, WS_EX_TOPMOST, WS_EX_TRANSPARENT, WS_POPUP, WS_VISIBLE,
};

const WM_TRAY: u32 = 0x8001;
const TIMER_ID: usize = 1;
const HOTKEY_TOGGLE: i32 = 1;
const HOTKEY_EXIT: i32 = 2;
const MENU_TOGGLE: usize = 1001;
const MENU_RELOAD: usize = 1002;
const MENU_OPEN_CONFIG: usize = 1003;
const MENU_EXIT: usize = 1004;

const DXGI_PROVIDER: GUID = GUID::from_u128(0xca11c036_0102_4a2d_a6ad_f03cfed5d3c9);
const D3D9_PROVIDER: GUID = GUID::from_u128(0x783aca0a_790e_4d7f_8451_aa850511c6b9);
const DXGKRNL_PROVIDER: GUID = GUID::from_u128(0x802ec45a_1e99_4b83_9920_87c98277ba9d);
const DXGI_PRESENT: u16 = 42;
const D3D9_PRESENT: u16 = 1;
const KRNL_PRESENT_HISTORY: u16 = 0x00ab;
const KRNL_PRESENT_INFO: u16 = 0x00b8;
const KRNL_PRESENT_HISTORY_EX: u16 = 0x00d7;
const KRNL_KEYWORDS: u64 = 0x1 | 0x8000000 | 0x4000000000000000;

#[derive(Clone, Debug)]
struct Config {
    font_family: String,
    font_size: i32,
    font_weight: i32,
    color: (u8, u8, u8),
    panel_color: (u8, u8, u8),
    panel_alpha: u8,
    panel_radius: i32,
    panel_padding_x: i32,
    panel_padding_y: i32,
    update_interval_ms: u32,
    opacity: u8,
    text_alpha: u8,
    corner: String,
    offset_x: i32,
    offset_y: i32,
    only_borderless_fullscreen: bool,
    show_dash: bool,
    show_cpu: bool,
    show_gpu: bool,
    separator: String,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            font_family: "Cascadia Mono".to_string(),
            font_size: 20,
            font_weight: 700,
            color: (255, 255, 255),
            panel_color: (0, 0, 0),
            panel_alpha: 140,
            panel_radius: 10,
            panel_padding_x: 12,
            panel_padding_y: 8,
            update_interval_ms: 250,
            opacity: 255,
            text_alpha: 190,
            corner: "top-right".to_string(),
            offset_x: 10,
            offset_y: 8,
            only_borderless_fullscreen: false,
            show_dash: true,
            show_cpu: true,
            show_gpu: true,
            separator: "/".to_string(),
        }
    }
}

fn config_path() -> PathBuf {
    if let Ok(exe) = std::env::current_exe() {
        if let Some(dir) = exe.parent() {
            return dir.join("bare-fps.ini");
        }
    }
    PathBuf::from("bare-fps.ini")
}

fn parse_color(s: &str) -> Option<(u8, u8, u8)> {
    let s = s.trim().trim_start_matches('#');
    if s.len() != 6 { return None; }
    let v = u32::from_str_radix(s, 16).ok()?;
    Some((((v >> 16) & 0xff) as u8, ((v >> 8) & 0xff) as u8, (v & 0xff) as u8))
}

fn parse_bool(s: &str) -> Option<bool> {
    match s.trim().to_ascii_lowercase().as_str() {
        "1" | "true" | "yes" | "on" => Some(true),
        "0" | "false" | "no" | "off" => Some(false),
        _ => None,
    }
}

fn default_config_text() -> &'static str {
    include_str!("../bare-fps.ini")
}

fn load_config() -> Config {
    let mut cfg = Config::default();
    let path = config_path();
    let Ok(text) = std::fs::read_to_string(&path) else {
        let _ = std::fs::write(&path, default_config_text());
        return cfg;
    };
    for line in text.lines() {
        let line = line.trim();
        if line.is_empty() || line.starts_with(';') || line.starts_with('#') || line.starts_with('[') { continue; }
        let Some((key, value)) = line.split_once('=') else { continue };
        let key = key.trim().to_ascii_lowercase();
        // Strip inline "; comment"; separator may itself be ";" so only
        // cut it at " ;".
        let value = if key == "separator" {
            value.split(" ;").next().unwrap_or(value)
        } else {
            value.split(';').next().unwrap_or(value)
        };
        let value = value.trim();
        match key.as_str() {
            "font_family" => cfg.font_family = value.to_string(),
            "font_size" => if let Ok(v) = value.parse() { cfg.font_size = v; },
            "font_weight" => if let Ok(v) = value.parse() { cfg.font_weight = v; },
            "color" => if let Some(v) = parse_color(value) { cfg.color = v; },
            "panel_color" => if let Some(v) = parse_color(value) { cfg.panel_color = v; },
            "panel_alpha" => if let Ok(v) = value.parse() { cfg.panel_alpha = v; },
            "panel_radius" => if let Ok(v) = value.parse() { cfg.panel_radius = v; },
            "panel_padding_x" => if let Ok(v) = value.parse() { cfg.panel_padding_x = v; },
            "panel_padding_y" => if let Ok(v) = value.parse() { cfg.panel_padding_y = v; },
            "update_interval_ms" => if let Ok(v) = value.parse() { cfg.update_interval_ms = v; },
            "opacity" => if let Ok(v) = value.parse() { cfg.opacity = v; },
            "text_alpha" => if let Ok(v) = value.parse() { cfg.text_alpha = v; },
            "corner" => cfg.corner = value.to_ascii_lowercase(),
            "offset_x" => if let Ok(v) = value.parse() { cfg.offset_x = v; },
            "offset_y" => if let Ok(v) = value.parse() { cfg.offset_y = v; },
            "only_borderless_fullscreen" => if let Some(v) = parse_bool(value) { cfg.only_borderless_fullscreen = v; },
            "show_dash" => if let Some(v) = parse_bool(value) { cfg.show_dash = v; },
            "show_cpu" => if let Some(v) = parse_bool(value) { cfg.show_cpu = v; },
            "show_gpu" => if let Some(v) = parse_bool(value) { cfg.show_gpu = v; },
            "separator" => cfg.separator = value.to_string(),
            _ => {}
        }
    }
    cfg.font_size = cfg.font_size.clamp(8, 256);
    cfg.font_weight = cfg.font_weight.clamp(100, 900);
    cfg.panel_radius = cfg.panel_radius.clamp(0, 64);
    cfg.update_interval_ms = cfg.update_interval_ms.clamp(100, 2000);
    cfg.offset_x = cfg.offset_x.clamp(0, 2000);
    cfg.offset_y = cfg.offset_y.clamp(0, 2000);
    cfg
}

fn config() -> &'static Mutex<Config> {
    static CONFIG: OnceLock<Mutex<Config>> = OnceLock::new();
    CONFIG.get_or_init(|| Mutex::new(load_config()))
}

static TARGET_PID: AtomicU32 = AtomicU32::new(0);
static FPS_TENTHS: AtomicU32 = AtomicU32::new(0);
static LAST_FRAME_QPC: AtomicU64 = AtomicU64::new(0);
static QPC_FREQ: AtomicU64 = AtomicU64::new(0);
static VISIBLE: AtomicBool = AtomicBool::new(true);
static LAST_RENDER_KEY: Mutex<String> = Mutex::new(String::new());
static LAST_RECT: Mutex<(i32, i32, i32, i32)> = Mutex::new((i32::MIN, i32::MIN, 0, 0));
static WINDOW_SHOWN: AtomicBool = AtomicBool::new(false);

#[derive(Default)]
struct DisplayState {
    text: String,
    smooth_fps10: f32,
    last_change_qpc: u64,
}
static DISPLAY_STATE: Mutex<DisplayState> = Mutex::new(DisplayState { text: String::new(), smooth_fps10: 0.0, last_change_qpc: 0 });

fn qpc_now() -> u64 {
    let mut v = 0i64;
    unsafe { let _ = QueryPerformanceCounter(&mut v); }
    v.max(0) as u64
}

fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

#[derive(Default)]
struct Counter {
    pid: u32,
    mode: u8,
    krnl_id: u16,
    // Present timestamps grouped by swapchain address (0 = unknown /
    // DxgKrnl fallback). Games presenting through several swapchains
    // (main view plus a UI/video layer) would otherwise sum every
    // chain's presents and overstate FPS; only the busiest chain counts.
    chains: HashMap<u64, VecDeque<u64>>,
}

fn swapchain_key(record: *mut EVENT_RECORD, provider_is_dxgi: bool) -> u64 {
    // Read the swapchain pointer by property name via TDH, the same way
    // PresentMon does, instead of assuming a payload layout.
    let name = if provider_is_dxgi { w!("pIDXGISwapChain") } else { w!("pSwapchain") };
    let desc = PROPERTY_DATA_DESCRIPTOR {
        PropertyName: name.as_ptr() as u64,
        ArrayIndex: u32::MAX,
        Reserved: 0,
    };
    let mut buf = [0u8; 8];
    let status = unsafe { TdhGetProperty(record, None, &[desc], &mut buf) };
    if status == ERROR_SUCCESS.0 { u64::from_le_bytes(buf) } else { 0 }
}

fn counter() -> &'static Mutex<Counter> {
    static COUNTER: OnceLock<Mutex<Counter>> = OnceLock::new();
    COUNTER.get_or_init(|| Mutex::new(Counter::default()))
}

unsafe extern "system" fn on_event(record: *mut EVENT_RECORD) {
    if record.is_null() { return; }
    let header = unsafe { &(*record).EventHeader };
    let target = TARGET_PID.load(Ordering::Relaxed);
    if target == 0 || header.ProcessId != target { return; }
    let id = header.EventDescriptor.Id;
    let source = if (id == DXGI_PRESENT && header.ProviderId == DXGI_PROVIDER)
        || (id == D3D9_PRESENT && header.ProviderId == D3D9_PROVIDER)
    {
        1
    } else if header.ProviderId == DXGKRNL_PROVIDER
        && matches!(id, KRNL_PRESENT_HISTORY_EX | KRNL_PRESENT_HISTORY | KRNL_PRESENT_INFO)
    {
        2
    } else {
        return;
    };
    let ts = header.TimeStamp.max(0) as u64;
    let freq = QPC_FREQ.load(Ordering::Relaxed);
    if ts == 0 || freq == 0 { return; }

    let key = if source == 1 {
        swapchain_key(record, header.ProviderId == DXGI_PROVIDER)
    } else {
        0
    };

    if let Ok(mut c) = counter().lock() {
        if c.pid != target {
            c.pid = target;
            c.mode = 0;
            c.krnl_id = 0;
            c.chains.clear();
        }
        if source == 1 {
            if c.mode != 1 {
                c.mode = 1;
                c.chains.clear();
            }
        } else {
            if c.mode == 1 { return; }
            if c.mode == 0 {
                c.mode = 2;
                c.krnl_id = id;
                c.chains.clear();
            } else if id != c.krnl_id {
                return;
            }
        }
        {
            let stamps = c.chains.entry(key).or_default();
            if let Some(&last) = stamps.back() {
                if ts <= last { return; }
                if ts - last > freq * 2 { stamps.clear(); }
            }
            stamps.push_back(ts);
        }
        // Prune every chain to the last second and publish the busiest
        // chain's FPS (the main view; extra UI/video chains run slower
        // or at the same rate, never faster than the main view for long).
        let mut best_fps10: u32 = 0;
        c.chains.retain(|_, stamps| {
            while let Some(&front) = stamps.front() {
                if ts.saturating_sub(front) > freq {
                    stamps.pop_front();
                } else {
                    break;
                }
            }
            if stamps.len() >= 2 {
                let first = *stamps.front().unwrap();
                let span = ts - first;
                if span >= freq / 4 {
                    let fps10 = ((stamps.len() as u128 - 1) * freq as u128 * 10 / span as u128) as u32;
                    if fps10 > best_fps10 { best_fps10 = fps10; }
                }
            }
            !stamps.is_empty()
        });
        if best_fps10 > 0 {
            FPS_TENTHS.store(best_fps10.min(100_000), Ordering::Relaxed);
            LAST_FRAME_QPC.store(qpc_now(), Ordering::Relaxed);
        }
    }
}

#[repr(C)]
struct TraceProps {
    props: EVENT_TRACE_PROPERTIES,
    name: [u16; 64],
}

fn init_props(name: &[u16]) -> TraceProps {
    let mut tp: TraceProps = unsafe { zeroed() };
    tp.props.Wnode.BufferSize = size_of::<TraceProps>() as u32;
    tp.props.Wnode.Flags = WNODE_FLAG_TRACED_GUID;
    tp.props.Wnode.ClientContext = 1;
    tp.props.LogFileMode = EVENT_TRACE_REAL_TIME_MODE | EVENT_TRACE_NO_PER_PROCESSOR_BUFFERING;
    tp.props.BufferSize = 64;
    tp.props.MinimumBuffers = 8;
    tp.props.MaximumBuffers = 32;
    tp.props.FlushTimer = 1;
    tp.props.LoggerNameOffset = size_of::<EVENT_TRACE_PROPERTIES>() as u32;
    let n = name.len().min(tp.name.len());
    tp.name[..n].copy_from_slice(&name[..n]);
    tp
}

fn enable_provider(session: CONTROLTRACE_HANDLE, provider: &GUID, ids: &[u16], level: u32, keywords: u64) {
    #[repr(C)]
    struct Filter {
        f: EVENT_FILTER_EVENT_ID,
        more: [u16; 4],
    }
    let mut filter: Filter = unsafe { zeroed() };
    filter.f.FilterIn = BOOLEAN(1);
    filter.f.Count = ids.len() as u16;
    for (i, id) in ids.iter().enumerate() {
        if i == 0 {
            filter.f.Events[0] = *id;
        } else if i - 1 < filter.more.len() {
            filter.more[i - 1] = *id;
        }
    }
    let mut fd = EVENT_FILTER_DESCRIPTOR {
        Ptr: &mut filter as *mut Filter as u64,
        Size: (4 + size_of::<u16>() * ids.len()) as u32,
        Type: EVENT_FILTER_TYPE_EVENT_ID,
    };
    let params = ENABLE_TRACE_PARAMETERS {
        Version: 2,
        EnableProperty: 0,
        ControlFlags: 0,
        SourceId: GUID::zeroed(),
        EnableFilterDesc: &mut fd,
        FilterDescCount: 1,
    };
    let status = unsafe {
        EnableTraceEx2(session, provider, EVENT_CONTROL_CODE_ENABLE_PROVIDER.0, level as u8, keywords, 0, 0, Some(&params))
    };
    if status != ERROR_SUCCESS {
        unsafe {
            let _ = EnableTraceEx2(session, provider, EVENT_CONTROL_CODE_ENABLE_PROVIDER.0, level as u8, keywords, 0, 0, None);
        }
    }
}

struct EtwSession {
    session: CONTROLTRACE_HANDLE,
    trace: PROCESSTRACE_HANDLE,
    name: Vec<u16>,
    thread: Option<JoinHandle<()>>,
}

impl EtwSession {
    fn start() -> Result<Self, u32> {
        let session_name = format!("BareFps-{}", unsafe { GetCurrentProcessId() });
        let name = wide(&session_name);
        let mut props = init_props(&name);
        unsafe {
            let _ = ControlTraceW(CONTROLTRACE_HANDLE { Value: 0 }, PCWSTR(name.as_ptr()), &mut props.props, EVENT_TRACE_CONTROL_STOP);
        }
        let mut props = init_props(&name);
        let mut session = CONTROLTRACE_HANDLE { Value: 0 };
        let mut status = unsafe { StartTraceW(&mut session, PCWSTR(name.as_ptr()), &mut props.props) };
        if status.0 == 87 {
            let mut props = init_props(&name);
            props.props.LogFileMode = EVENT_TRACE_REAL_TIME_MODE;
            props.props.MinimumBuffers = 0;
            props.props.MaximumBuffers = 0;
            status = unsafe { StartTraceW(&mut session, PCWSTR(name.as_ptr()), &mut props.props) };
        }
        if status != ERROR_SUCCESS { return Err(status.0); }

        let mut log: EVENT_TRACE_LOGFILEW = unsafe { zeroed() };
        log.LoggerName = PWSTR(name.as_ptr() as *mut u16);
        log.Anonymous1.ProcessTraceMode = PROCESS_TRACE_MODE_REAL_TIME
            | PROCESS_TRACE_MODE_EVENT_RECORD
            | PROCESS_TRACE_MODE_RAW_TIMESTAMP;
        log.Anonymous2.EventRecordCallback = Some(on_event);
        let trace = unsafe { OpenTraceW(&mut log) };
        if trace.Value == u64::MAX {
            let err = unsafe { GetLastError().0 };
            let mut props = init_props(&name);
            unsafe {
                let _ = ControlTraceW(session, PCWSTR::null(), &mut props.props, EVENT_TRACE_CONTROL_STOP);
            }
            return Err(if err == 0 { 31 } else { err });
        }
        let thread = std::thread::spawn(move || unsafe {
            let handles = [trace];
            let _ = ProcessTrace(&handles, None, None);
        });
        enable_provider(session, &DXGI_PROVIDER, &[DXGI_PRESENT], TRACE_LEVEL_VERBOSE, u64::MAX);
        enable_provider(session, &D3D9_PROVIDER, &[D3D9_PRESENT], TRACE_LEVEL_VERBOSE, u64::MAX);
        enable_provider(session, &DXGKRNL_PROVIDER, &[KRNL_PRESENT_HISTORY_EX, KRNL_PRESENT_HISTORY, KRNL_PRESENT_INFO], TRACE_LEVEL_INFORMATION, KRNL_KEYWORDS);
        Ok(Self { session, trace, name, thread: Some(thread) })
    }

    fn stop(&mut self) {
        let mut props = init_props(&self.name);
        unsafe {
            let _ = ControlTraceW(self.session, PCWSTR::null(), &mut props.props, EVENT_TRACE_CONTROL_STOP);
            let _ = CloseTrace(self.trace);
        }
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
    }
}

fn etw_session() -> &'static Mutex<Option<EtwSession>> {
    static SESSION: OnceLock<Mutex<Option<EtwSession>>> = OnceLock::new();
    SESSION.get_or_init(|| Mutex::new(None))
}

struct Dib {
    dc: HDC,
    bitmap: HBITMAP,
    old: windows::Win32::Graphics::Gdi::HGDIOBJ,
    bits: *mut u32,
    width: i32,
    height: i32,
}

impl Dib {
    fn new(width: i32, height: i32) -> Option<Self> {
        unsafe {
            let screen = GetDC(HWND::default());
            let dc = CreateCompatibleDC(screen);
            let _ = ReleaseDC(HWND::default(), screen);
            if dc.is_invalid() { return None; }
            let mut bmi: BITMAPINFO = zeroed();
            bmi.bmiHeader.biSize = size_of::<BITMAPINFOHEADER>() as u32;
            bmi.bmiHeader.biWidth = width;
            bmi.bmiHeader.biHeight = -height;
            bmi.bmiHeader.biPlanes = 1;
            bmi.bmiHeader.biBitCount = 32;
            bmi.bmiHeader.biCompression = 0;
            let mut bits: *mut c_void = null_mut();
            let bitmap = CreateDIBSection(dc, &bmi, DIB_RGB_COLORS, &mut bits, None, 0).ok()?;
            let old = SelectObject(dc, bitmap);
            Some(Self { dc, bitmap, old, bits: bits as *mut u32, width, height })
        }
    }
    fn pixels(&self) -> &mut [u32] {
        unsafe { std::slice::from_raw_parts_mut(self.bits, (self.width * self.height) as usize) }
    }
}

impl Drop for Dib {
    fn drop(&mut self) {
        unsafe {
            let _ = SelectObject(self.dc, self.old);
            let _ = DeleteObject(self.bitmap);
            let _ = DeleteDC(self.dc);
        }
    }
}

fn create_font(cfg: &Config, scale: i32) -> HFONT {
    let family = wide(&cfg.font_family);
    unsafe {
        CreateFontW(
            -cfg.font_size * scale, 0, 0, 0, cfg.font_weight, 0, 0, 0,
            DEFAULT_CHARSET.0 as u32,
            OUT_DEFAULT_PRECIS.0 as u32,
            CLIP_DEFAULT_PRECIS.0 as u32,
            ANTIALIASED_QUALITY.0 as u32,
            (DEFAULT_PITCH.0 | FF_DONTCARE.0) as u32,
            PCWSTR(family.as_ptr()),
        )
    }
}

fn measure_text(cfg: &Config, chars: &[(char, bool)]) -> (i32, i32, i32, i32, i32) {
    // Returns (window width, window height, fixed digit advance, pad_x, pad_y), unscaled.
    let font = create_font(cfg, 1);
    if font.is_invalid() {
        return (cfg.font_size, cfg.font_size, cfg.font_size / 2, 0, 0);
    }
    let (advance, height) = unsafe {
        let screen = GetDC(HWND::default());
        let dc = CreateCompatibleDC(screen);
        let _ = ReleaseDC(HWND::default(), screen);
        let old = SelectObject(dc, font);
        let mut max_w = 1;
        let mut max_h = 1;
        for ch in "0123456789-".chars() {
            let wch = [ch as u16];
            let mut size = SIZE::default();
            let _ = GetTextExtentPoint32W(dc, &wch, &mut size);
            max_w = max_w.max(size.cx);
            max_h = max_h.max(size.cy);
        }
        let _ = SelectObject(dc, old);
        let _ = DeleteDC(dc);
        (max_w, max_h)
    };
    unsafe { let _ = DeleteObject(font); }
    let (pad_x, pad_y) = panel_pad(cfg);
    let cells = chars.iter().map(|(c, _)| char_factor(*c)).sum::<f32>().max(5.0);
    ((advance as f32 * cells).ceil() as i32 + pad_x * 2, height + pad_y * 2, advance, pad_x, pad_y)
}

fn panel_pad(cfg: &Config) -> (i32, i32) {
    (cfg.panel_padding_x.max(0), cfg.panel_padding_y.max(0))
}

fn char_factor(ch: char) -> f32 {
    // Separators and their surrounding spaces take less room than a digit.
    match ch {
        ' ' => 0.5,
        '/' | '|' | '·' | '•' | '-' => 0.6,
        _ => 1.0,
    }
}

fn draw_fixed_text(dc: HDC, chars: &[(char, bool)], pad_x: i32, pad_y: i32, advance: i32, separators_only: bool) {
    // Centered in a field at least 5 digit cells wide, so the panel never
    // resizes when the digit count changes.
    let text_cells: f32 = chars.iter().map(|(c, _)| char_factor(*c)).sum();
    let start = pad_x as f32 + (5.0 - text_cells).max(0.0) * advance as f32 / 2.0;
    unsafe {
        let mut cursor = start;
        for (ch, is_sep) in chars.iter().copied() {
            let cell = advance as f32 * char_factor(ch);
            if is_sep == separators_only && ch != ' ' {
                let wch = [ch as u16];
                let mut size = SIZE::default();
                let _ = GetTextExtentPoint32W(dc, &wch, &mut size);
                let x = (cursor + (cell - size.cx as f32) / 2.0).round() as i32;
                let _ = TextOutW(dc, x, pad_y, &wch);
            }
            cursor += cell;
        }
    }
}

fn mask_alpha(dib: &Dib) -> Vec<u32> {
    dib.pixels().iter().map(|p| {
        let r = (p >> 16) & 0xff;
        let g = (p >> 8) & 0xff;
        let b = p & 0xff;
        r.max(g).max(b)
    }).collect()
}

fn expand_separator(text: &str, cfg: &Config) -> Vec<(char, bool)> {
    // U+E001 marks where the configured separator goes; flagged chars are
    // drawn dimmer than the values.
    let mut out = Vec::new();
    for ch in text.chars() {
        if ch == '\u{E001}' {
            if cfg.separator.is_empty() {
                // " <sep> " collapses to a single space.
                if out.last() == Some(&(' ', false)) { out.pop(); }
            } else {
                out.extend(cfg.separator.chars().map(|c| (c, true)));
            }
        } else {
            out.push((ch, false));
        }
    }
    out
}

fn render_text(hwnd: HWND, text: &str, cfg: &Config, x: i32, y: i32) -> Option<(i32, i32)> {
    const SCALE: i32 = 2; // supersample, then downsample for smoother edges
    let chars = expand_separator(text, cfg);
    let (width, height, advance, pad_x, pad_y) = measure_text(cfg, &chars);
    let sw = width * SCALE;
    let sh = height * SCALE;
    let font = create_font(cfg, SCALE);
    if font.is_invalid() { return None; }
    let fill_mask = Dib::new(sw, sh)?;
    let sep_mask = Dib::new(sw, sh)?;

    unsafe {
        for (mask, separators_only) in [(&fill_mask, false), (&sep_mask, true)] {
            let old = SelectObject(mask.dc, font);
            let _ = SetBkMode(mask.dc, TRANSPARENT);
            let _ = SetTextColor(mask.dc, COLORREF(0x00ffffff));
            draw_fixed_text(mask.dc, &chars, pad_x * SCALE, pad_y * SCALE, advance * SCALE, separators_only);
            let _ = SelectObject(mask.dc, old);
        }
    }
    unsafe { let _ = DeleteObject(font); }

    let fill_alpha = mask_alpha(&fill_mask);
    let sep_alpha = mask_alpha(&sep_mask);

    // Composite at supersampled resolution with proper alpha-over blending.
    let mut hi = vec![0u32; (sw * sh) as usize];
    let opacity = cfg.opacity as u32;
    for i in 0..hi.len() {
        let fa = (fill_alpha[i] + sep_alpha[i] * 45 / 100) * cfg.text_alpha as u32 / 255;
        // Rounded black panel under the bare number.
        let panel_a = {
            let px = (i as i32 % sw) as f32 + 0.5;
            let py = (i as i32 / sw) as f32 + 0.5;
            let r = (cfg.panel_radius * SCALE) as f32;
            let cx = (sw as f32 / 2.0 - px).abs() - (sw as f32 / 2.0 - r);
            let cy = (sh as f32 / 2.0 - py).abs() - (sh as f32 / 2.0 - r);
            let ax = cx.max(0.0);
            let ay = cy.max(0.0);
            let dist = (ax * ax + ay * ay).sqrt() + cx.max(cy).min(0.0) - r;
            let coverage = (0.5 - dist).clamp(0.0, 1.0);
            (coverage * cfg.panel_alpha as f32) as u32
        };
        let under_a = panel_a;
        let alpha = fa + under_a * (255 - fa) / 255;
        if alpha == 0 { continue; }
        let under_weight = under_a * (255 - fa) / 255;
        let under_color = cfg.panel_color;
        let premul = |fill: u8, under: u8| -> u32 {
            (fill as u32 * fa + under as u32 * under_weight) / 255 * opacity / 255
        };
        let r = premul(cfg.color.0, under_color.0);
        let g = premul(cfg.color.1, under_color.1);
        let b = premul(cfg.color.2, under_color.2);
        let a = alpha * opacity / 255;
        hi[i] = (a << 24) | (r << 16) | (g << 8) | b;
    }

    // Downsample 2x2 into the layered-window bitmap.
    let out = Dib::new(width, height)?;
    {
        let dst = out.pixels();
        for yy in 0..height {
            for xx in 0..width {
                let mut sums = [0u32; 4];
                for dy in 0..SCALE {
                    for dx in 0..SCALE {
                        let p = hi[((yy * SCALE + dy) * sw + xx * SCALE + dx) as usize];
                        sums[0] += (p >> 24) & 0xff;
                        sums[1] += (p >> 16) & 0xff;
                        sums[2] += (p >> 8) & 0xff;
                        sums[3] += p & 0xff;
                    }
                }
                let n = (SCALE * SCALE) as u32;
                dst[(yy * width + xx) as usize] =
                    ((sums[0] / n) << 24) | ((sums[1] / n) << 16) | ((sums[2] / n) << 8) | (sums[3] / n);
            }
        }
    }

    let mut dst_pos = POINT { x, y };
    let mut size = SIZE { cx: width, cy: height };
    let mut src_pos = POINT { x: 0, y: 0 };
    let blend = BLENDFUNCTION {
        BlendOp: AC_SRC_OVER as u8,
        BlendFlags: 0,
        SourceConstantAlpha: 255,
        AlphaFormat: AC_SRC_ALPHA as u8,
    };
    let ok = unsafe {
        UpdateLayeredWindow(hwnd, HDC::default(), Some(&mut dst_pos), Some(&mut size), out.dc, Some(&mut src_pos), COLORREF(0), Some(&blend), ULW_ALPHA).is_ok()
    };
    if ok { Some((width, height)) } else { None }
}

fn foreground_info() -> (u32, RECT, RECT) {
    unsafe {
        let fg = GetForegroundWindow();
        let mut pid = 0u32;
        if !fg.is_invalid() {
            GetWindowThreadProcessId(fg, Some(&mut pid));
        }
        let mut win = RECT::default();
        if !fg.is_invalid() {
            let _ = GetWindowRect(fg, &mut win);
        }
        let monitor = MonitorFromWindow(fg, MONITOR_DEFAULTTONEAREST);
        let mut mi: MONITORINFO = zeroed();
        mi.cbSize = size_of::<MONITORINFO>() as u32;
        let mon = if GetMonitorInfoW(monitor, &mut mi).as_bool() {
            mi.rcMonitor
        } else {
            RECT { left: 0, top: 0, right: GetSystemMetrics(SM_CXSCREEN), bottom: GetSystemMetrics(SM_CYSCREEN) }
        };
        (pid, win, mon)
    }
}

fn is_borderless_fullscreen(win: RECT, mon: RECT) -> bool {
    let ww = win.right - win.left;
    let wh = win.bottom - win.top;
    let mw = mon.right - mon.left;
    let mh = mon.bottom - mon.top;
    ww >= mw - 2 && wh >= mh - 2 && win.left <= mon.left + 2 && win.top <= mon.top + 2
}

fn anchored_pos(cfg: &Config, mon: RECT, w: i32, h: i32) -> (i32, i32) {
    match cfg.corner.as_str() {
        "top-right" => (mon.right - cfg.offset_x - w, mon.top + cfg.offset_y),
        "bottom-left" => (mon.left + cfg.offset_x, mon.bottom - cfg.offset_y - h),
        "bottom-right" => (mon.right - cfg.offset_x - w, mon.bottom - cfg.offset_y - h),
        _ => (mon.left + cfg.offset_x, mon.top + cfg.offset_y),
    }
}


// ---- CPU / GPU utilization (sampled once a second) ----

struct Metrics {
    last_sample_qpc: u64,
    prev_idle: u64,
    prev_kernel: u64,
    prev_user: u64,
    cpu: Option<u32>,
    gpu_query: isize,
    gpu_counter: isize,
    gpu: Option<u32>,
}

static METRICS: Mutex<Metrics> = Mutex::new(Metrics {
    last_sample_qpc: 0,
    prev_idle: 0,
    prev_kernel: 0,
    prev_user: 0,
    cpu: None,
    gpu_query: 0,
    gpu_counter: 0,
    gpu: None,
});

fn filetime_u64(ft: &FILETIME) -> u64 {
    ((ft.dwHighDateTime as u64) << 32) | ft.dwLowDateTime as u64
}

fn sample_cpu(m: &mut Metrics) {
    let mut idle = FILETIME::default();
    let mut kernel = FILETIME::default();
    let mut user = FILETIME::default();
    let ok = unsafe { GetSystemTimes(Some(&mut idle), Some(&mut kernel), Some(&mut user)) };
    if ok.is_err() {
        return;
    }
    let (idle, kernel, user) = (filetime_u64(&idle), filetime_u64(&kernel), filetime_u64(&user));
    if m.prev_kernel != 0 || m.prev_user != 0 {
        // Kernel time includes idle time.
        let total = (kernel - m.prev_kernel) + (user - m.prev_user);
        let idle_delta = idle - m.prev_idle;
        if total > 0 {
            let busy = total.saturating_sub(idle_delta);
            m.cpu = Some(((busy * 100 + total / 2) / total).min(100) as u32);
        }
    }
    m.prev_idle = idle;
    m.prev_kernel = kernel;
    m.prev_user = user;
}

fn sample_gpu(m: &mut Metrics) {
    unsafe {
        if m.gpu_query == 0 {
            let mut query: isize = 0;
            if PdhOpenQueryW(PCWSTR::null(), 0, &mut query) != 0 {
                return;
            }
            let mut counter: isize = 0;
            let path = wide(r"\GPU Engine(*)\Utilization Percentage");
            if PdhAddEnglishCounterW(query, PCWSTR(path.as_ptr()), 0, &mut counter) != 0 {
                return;
            }
            m.gpu_query = query;
            m.gpu_counter = counter;
            // First collect only primes the counter; values need a second one.
            let _ = PdhCollectQueryData(m.gpu_query);
            return;
        }
        if PdhCollectQueryData(m.gpu_query) != 0 {
            return;
        }
        let mut buf_size: u32 = 0;
        let mut item_count: u32 = 0;
        // PDH_MORE_DATA (0x800007D2) with a null buffer reports the size needed.
        let _ = PdhGetFormattedCounterArrayW(
            m.gpu_counter,
            PDH_FMT_DOUBLE,
            &mut buf_size,
            &mut item_count,
            None,
        );
        if buf_size == 0 || item_count == 0 {
            return;
        }
        let mut buf = vec![0u8; buf_size as usize];
        let items = buf.as_mut_ptr() as *mut PDH_FMT_COUNTERVALUE_ITEM_W;
        if PdhGetFormattedCounterArrayW(
            m.gpu_counter,
            PDH_FMT_DOUBLE,
            &mut buf_size,
            &mut item_count,
            Some(items),
        ) != 0
        {
            return;
        }
        // Instances are per process per engine. Like Task Manager, sum within
        // each engine type (3D, Copy, VideoDecode, ...) and take the busiest.
        let mut by_engine: HashMap<String, f64> = HashMap::new();
        for i in 0..item_count as usize {
            let item = &*items.add(i);
            if item.FmtValue.CStatus != 0 {
                continue;
            }
            let name = item.szName.to_string().unwrap_or_default();
            let engine = name
                .rsplit("engtype_")
                .next()
                .unwrap_or("unknown")
                .to_string();
            *by_engine.entry(engine).or_insert(0.0) += item.FmtValue.Anonymous.doubleValue;
        }
        if let Some(max) = by_engine.values().copied().reduce(f64::max) {
            m.gpu = Some(max.round().clamp(0.0, 100.0) as u32);
        }
    }
}

fn cpu_gpu_text(cfg: &Config, now: u64, freq: u64) -> String {
    if !cfg.show_cpu && !cfg.show_gpu {
        return String::new();
    }
    let mut m = METRICS.lock().unwrap();
    if m.last_sample_qpc == 0 || now.saturating_sub(m.last_sample_qpc) >= freq {
        m.last_sample_qpc = now;
        if cfg.show_cpu {
            sample_cpu(&mut m);
        }
        if cfg.show_gpu {
            sample_gpu(&mut m);
        }
    }
    let mut out = String::new();
    if cfg.show_cpu {
        match m.cpu {
            Some(v) => out.push_str(&format!(" \u{E001} {:>2}%", v)),
            None => out.push_str(" \u{E001} --%"),
        }
    }
    if cfg.show_gpu {
        match m.gpu {
            Some(v) => out.push_str(&format!(" \u{E001} {:>2}%", v)),
            None => out.push_str(" \u{E001} --%"),
        }
    }
    out
}

fn update_overlay(hwnd: HWND) {
    let cfg = config().lock().map(|c| c.clone()).unwrap_or_default();
    let (pid, win, mon) = foreground_info();
    let own = unsafe { GetCurrentProcessId() };
    if pid != 0 && pid != own {
        TARGET_PID.store(pid, Ordering::Relaxed);
    }
    let freq = QPC_FREQ.load(Ordering::Relaxed).max(1);
    let now = qpc_now();
    let last = LAST_FRAME_QPC.load(Ordering::Relaxed);
    let fresh = last != 0 && now.saturating_sub(last) <= freq * 3 / 2;
    let fps10 = FPS_TENTHS.load(Ordering::Relaxed);

    // Smooth lightly and change the displayed value at most every
    // update_interval_ms, so a hovering value does not flicker.
    let text = {
        let mut state = DISPLAY_STATE.lock().unwrap();
        let candidate = if fresh && fps10 > 0 {
            if state.smooth_fps10 <= 0.0 {
                state.smooth_fps10 = fps10 as f32;
            } else {
                state.smooth_fps10 = state.smooth_fps10 * 0.65 + fps10 as f32 * 0.35;
            }
            format!("{:>3}", (state.smooth_fps10 / 10.0).round() as u32)
        } else {
            state.smooth_fps10 = 0.0;
            if cfg.show_dash { "  -".to_string() } else { String::new() }
        };
        let candidate = if candidate.is_empty() {
            candidate
        } else {
            format!("{}{}", candidate, cpu_gpu_text(&cfg, now, freq))
        };
        let interval_ticks = freq * cfg.update_interval_ms as u64 / 1000;
        let dash_transition = state.text.starts_with("  -") || candidate.starts_with("  -") || state.text.is_empty();
        if state.text != candidate
            && (dash_transition || now.saturating_sub(state.last_change_qpc) >= interval_ticks)
        {
            state.text = candidate;
            state.last_change_qpc = now;
        }
        state.text.clone()
    };

    let should_show = VISIBLE.load(Ordering::Relaxed)
        && !text.is_empty()
        && (!cfg.only_borderless_fullscreen || is_borderless_fullscreen(win, mon));
    if !should_show {
        if WINDOW_SHOWN.swap(false, Ordering::Relaxed) {
            unsafe { let _ = ShowWindow(hwnd, SW_HIDE); }
        }
        return;
    }

    let (w, h, _, _, _) = measure_text(&cfg, &expand_separator(&text, &cfg));
    let (x, y) = anchored_pos(&cfg, mon, w, h);
    let render_key = format!("{}|{:?}|{}|{}|{}|{}", text, cfg, x, y, w, h);
    let needs_render = LAST_RENDER_KEY.lock().map(|mut k| {
        if *k == render_key { false } else { *k = render_key; true }
    }).unwrap_or(true);
    if needs_render {
        let _ = render_text(hwnd, &text, &cfg, x, y);
        if let Ok(mut r) = LAST_RECT.lock() { *r = (x, y, w, h); }
    }

    // Only touch the window when it is hidden or actually moved. Calling
    // SetWindowPos(SWP_SHOWWINDOW) every 100 ms can make the layered window
    // flicker in DWM/Moonlight capture even when nothing changed.
    let was_shown = WINDOW_SHOWN.swap(true, Ordering::Relaxed);
    let rect_changed = LAST_RECT.lock().map(|r| r.0 != x || r.1 != y).unwrap_or(true);
    if !was_shown || rect_changed {
        unsafe {
            let _ = SetWindowPos(hwnd, HWND_TOPMOST, x, y, 0, 0, SWP_NOSIZE | SWP_NOACTIVATE | SWP_SHOWWINDOW);
        }
        if let Ok(mut r) = LAST_RECT.lock() { *r = (x, y, w, h); }
    }
}

fn tray_data(hwnd: HWND) -> NOTIFYICONDATAW {
    let mut data: NOTIFYICONDATAW = unsafe { zeroed() };
    data.cbSize = size_of::<NOTIFYICONDATAW>() as u32;
    data.hWnd = hwnd;
    data.uID = 1;
    data.uFlags = NIF_MESSAGE | NIF_ICON | NIF_TIP;
    data.uCallbackMessage = WM_TRAY;
    data.hIcon = unsafe {
        let instance: HINSTANCE = GetModuleHandleW(PCWSTR::null()).unwrap_or_default().into();
        // Resource ID 1 is the embedded app icon (see resource.rc).
        LoadIconW(instance, PCWSTR(1 as *const u16)).unwrap_or_default()
    };
    let tip = wide("Bare FPS");
    let n = tip.len().min(127);
    data.szTip[..n].copy_from_slice(&tip[..n]);
    data
}

fn show_tray_menu(hwnd: HWND) {
    unsafe {
        let menu: HMENU = CreatePopupMenu().unwrap_or_default();
        if menu.is_invalid() { return; }
        let toggle = if VISIBLE.load(Ordering::Relaxed) { w!("Hide overlay") } else { w!("Show overlay") };
        let _ = AppendMenuW(menu, MF_STRING, MENU_TOGGLE, toggle);
        let _ = AppendMenuW(menu, MF_STRING, MENU_RELOAD, w!("Reload config"));
        let _ = AppendMenuW(menu, MF_STRING, MENU_OPEN_CONFIG, w!("Open config"));
        let _ = AppendMenuW(menu, MF_SEPARATOR, 0, PCWSTR::null());
        let _ = AppendMenuW(menu, MF_STRING, MENU_EXIT, w!("Exit"));
        let mut pt = POINT::default();
        let _ = GetCursorPos(&mut pt);
        let _ = SetForegroundWindow(hwnd);
        let _ = TrackPopupMenu(menu, TPM_LEFTALIGN | TPM_BOTTOMALIGN | TPM_RIGHTBUTTON, pt.x, pt.y, 0, hwnd, None);
        let _ = DestroyMenu(menu);
    }
}

fn open_config() {
    let path = config_path();
    let path_w = wide(&path.to_string_lossy());
    unsafe {
        ShellExecuteW(HWND::default(), w!("open"), PCWSTR(path_w.as_ptr()), PCWSTR::null(), PCWSTR::null(), SW_SHOWNORMAL);
    }
}

unsafe extern "system" fn wnd_proc(hwnd: HWND, msg: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    match msg {
        WM_TIMER => {
            update_overlay(hwnd);
            LRESULT(0)
        }
        WM_HOTKEY => {
            match wparam.0 as i32 {
                HOTKEY_TOGGLE => {
                    let v = !VISIBLE.load(Ordering::Relaxed);
                    VISIBLE.store(v, Ordering::Relaxed);
                    if v { update_overlay(hwnd); } else { WINDOW_SHOWN.store(false, Ordering::Relaxed); let _ = ShowWindow(hwnd, SW_HIDE); }
                }
                HOTKEY_EXIT => { let _ = DestroyWindow(hwnd); }
                _ => {}
            }
            LRESULT(0)
        }
        WM_TRAY => {
            let event = (lparam.0 & 0xffff) as u32;
            if event == WM_RBUTTONUP {
                show_tray_menu(hwnd);
            } else if event == WM_LBUTTONDBLCLK {
                let v = !VISIBLE.load(Ordering::Relaxed);
                VISIBLE.store(v, Ordering::Relaxed);
                update_overlay(hwnd);
            }
            LRESULT(0)
        }
        WM_COMMAND => {
            match wparam.0 & 0xffff {
                MENU_TOGGLE => {
                    let v = !VISIBLE.load(Ordering::Relaxed);
                    VISIBLE.store(v, Ordering::Relaxed);
                    update_overlay(hwnd);
                }
                MENU_RELOAD => {
                    if let Ok(mut c) = config().lock() { *c = load_config(); }
                    if let Ok(mut t) = LAST_RENDER_KEY.lock() { t.clear(); }
                    if let Ok(mut p) = LAST_RECT.lock() { *p = (i32::MIN, i32::MIN, 0, 0); }
                    update_overlay(hwnd);
                }
                MENU_OPEN_CONFIG => open_config(),
                MENU_EXIT => { let _ = DestroyWindow(hwnd); }
                _ => {}
            }
            LRESULT(0)
        }
        WM_DESTROY => {
            let _ = KillTimer(hwnd, TIMER_ID);
            let _ = UnregisterHotKey(hwnd, HOTKEY_TOGGLE);
            let _ = UnregisterHotKey(hwnd, HOTKEY_EXIT);
            let data = tray_data(hwnd);
            let _ = Shell_NotifyIconW(NIM_DELETE, &data);
            if let Ok(mut s) = etw_session().lock() {
                if let Some(mut session) = s.take() {
                    session.stop();
                }
            }
            PostQuitMessage(0);
            LRESULT(0)
        }
        _ => DefWindowProcW(hwnd, msg, wparam, lparam),
    }
}

fn relaunch_elevated() -> bool {
    let Ok(exe) = std::env::current_exe() else { return false };
    let exe_w = wide(&exe.to_string_lossy());
    let args: Vec<String> = std::env::args().skip(1).collect();
    let args_w = wide(&args.join(" "));
    let result = unsafe {
        ShellExecuteW(HWND::default(), w!("runas"), PCWSTR(exe_w.as_ptr()), PCWSTR(args_w.as_ptr()), PCWSTR::null(), SW_SHOWNORMAL)
    };
    result.0 as isize > 32
}

fn main() {
    unsafe {
        let _ = SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
    }
    if !unsafe { IsUserAnAdmin().as_bool() } {
        if relaunch_elevated() { return; }
        unsafe {
            MessageBoxW(HWND::default(), w!("Administrator rights are required to read ETW frame events."), w!("Bare FPS"), MB_OK | MB_ICONERROR);
        }
        return;
    }
    let mutex = unsafe { CreateMutexW(None, BOOL(0), w!("Local\\BareFps")) };
    if unsafe { GetLastError() } == ERROR_ALREADY_EXISTS { return; }
    let mutex = mutex.ok();

    let mut freq = 0i64;
    unsafe { let _ = QueryPerformanceFrequency(&mut freq); }
    QPC_FREQ.store(freq.max(1) as u64, Ordering::Relaxed);
    let _ = config();

    match EtwSession::start() {
        Ok(session) => {
            if let Ok(mut s) = etw_session().lock() { *s = Some(session); }
        }
        Err(code) => {
            let msg = wide(&format!("Failed to start ETW session (error {}).", code));
            unsafe {
                MessageBoxW(HWND::default(), PCWSTR(msg.as_ptr()), w!("Bare FPS"), MB_OK | MB_ICONERROR);
            }
            return;
        }
    }

    unsafe {
        let instance: HINSTANCE = GetModuleHandleW(PCWSTR::null()).unwrap_or_default().into();
        let class_name = w!("BareFpsWindow");
        let wc = WNDCLASSW {
            style: CS_HREDRAW | CS_VREDRAW,
            lpfnWndProc: Some(wnd_proc),
            hInstance: instance,
            lpszClassName: class_name,
            ..zeroed()
        };
        RegisterClassW(&wc);
        let ex_style = WINDOW_EX_STYLE(
            WS_EX_LAYERED.0 | WS_EX_TRANSPARENT.0 | WS_EX_TOPMOST.0 | WS_EX_TOOLWINDOW.0 | WS_EX_NOACTIVATE.0,
        );
        let hwnd = CreateWindowExW(
            ex_style,
            class_name,
            w!("Bare FPS"),
            WS_POPUP | WS_VISIBLE,
            24, 18, 160, 80,
            HWND::default(),
            HMENU::default(),
            instance,
            None,
        );
        let Ok(hwnd) = hwnd else { return };
        let data = tray_data(hwnd);
        let _ = Shell_NotifyIconW(NIM_ADD, &data);
        let _ = RegisterHotKey(hwnd, HOTKEY_TOGGLE, MOD_CONTROL | MOD_ALT | MOD_NOREPEAT, 'F' as u32);
        let _ = RegisterHotKey(hwnd, HOTKEY_EXIT, MOD_CONTROL | MOD_ALT | MOD_NOREPEAT, 'Q' as u32);
        let _ = SetTimer(hwnd, TIMER_ID, 100, None);
        update_overlay(hwnd);

        let mut msg = MSG::default();
        while GetMessageW(&mut msg, HWND::default(), 0, 0).as_bool() {
            let _ = TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
        if let Some(handle) = mutex {
            let _ = CloseHandle(handle);
        }
    }
}
