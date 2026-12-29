#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use std::collections::{HashMap, VecDeque};
use std::ffi::c_void;
use std::mem::{size_of, zeroed};
use std::path::PathBuf;
use std::ptr::null_mut;
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, AtomicUsize, Ordering};
use std::sync::{Mutex, OnceLock};
use std::thread::JoinHandle;

use windows::core::{w, GUID, PCWSTR, PWSTR};
use windows::Win32::Foundation::{
    BOOLEAN, CloseHandle, GetLastError, LocalFree, BOOL, COLORREF, ERROR_ALREADY_EXISTS,
    ERROR_FILE_NOT_FOUND, ERROR_PIPE_BUSY, ERROR_SERVICE_DOES_NOT_EXIST, ERROR_SUCCESS, HANDLE,
    HLOCAL,
    HINSTANCE,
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
use windows::Win32::Security::Authorization::{
    ConvertStringSecurityDescriptorToSecurityDescriptorW, SDDL_REVISION_1,
};
use windows::Win32::Security::{PSECURITY_DESCRIPTOR, SECURITY_ATTRIBUTES};
use windows::Win32::Storage::FileSystem::{
    CreateFileW, ReadFile, WriteFile, FILE_ATTRIBUTE_NORMAL, FILE_GENERIC_READ, FILE_GENERIC_WRITE,
    FILE_SHARE_READ, FILE_SHARE_WRITE, OPEN_EXISTING, PIPE_ACCESS_DUPLEX,
};
use windows::Win32::System::LibraryLoader::{GetModuleHandleW, GetProcAddress, LoadLibraryW};
use windows::Win32::System::Pipes::{
    ConnectNamedPipe, CreateNamedPipeW, DisconnectNamedPipe, WaitNamedPipeW, PIPE_READMODE_BYTE,
    PIPE_TYPE_BYTE, PIPE_UNLIMITED_INSTANCES, PIPE_WAIT,
};
use windows::Win32::System::Services::{
    ChangeServiceConfig2W, ChangeServiceConfigW, CloseServiceHandle, ControlService,
    CreateServiceW, DeleteService, OpenSCManagerW, OpenServiceW, QueryServiceStatus,
    RegisterServiceCtrlHandlerExW, SetServiceStatus, StartServiceCtrlDispatcherW, StartServiceW,
    SC_ACTION, SC_ACTION_RESTART, SC_HANDLE, SC_MANAGER_ALL_ACCESS, SC_MANAGER_CONNECT,
    SERVICE_ACCEPT_SHUTDOWN, SERVICE_ACCEPT_STOP, SERVICE_ALL_ACCESS, SERVICE_AUTO_START,
    SERVICE_CONFIG_DESCRIPTION, SERVICE_CONFIG_FAILURE_ACTIONS, SERVICE_CONTROL_INTERROGATE,
    SERVICE_CONTROL_SHUTDOWN, SERVICE_CONTROL_STOP, SERVICE_DESCRIPTIONW, SERVICE_ERROR_NORMAL,
    SERVICE_FAILURE_ACTIONSW, SERVICE_QUERY_STATUS, SERVICE_RUNNING,
    SERVICE_START_PENDING, SERVICE_STATUS, SERVICE_STATUS_CURRENT_STATE, SERVICE_STATUS_HANDLE,
    SERVICE_STOPPED, SERVICE_STOP_PENDING, SERVICE_TABLE_ENTRYW,
    SERVICE_WIN32_OWN_PROCESS,
};
use windows::Win32::System::Performance::{
    PdhAddEnglishCounterW, PdhCollectQueryData, PdhGetFormattedCounterArrayW, PdhOpenQueryW,
    QueryPerformanceCounter, QueryPerformanceFrequency, PDH_FMT_COUNTERVALUE_ITEM_W, PDH_FMT_DOUBLE,
};
use windows::Win32::System::Registry::{
    RegCloseKey, RegCreateKeyExW, RegDeleteValueW, RegOpenKeyExW, RegQueryValueExW, RegSetValueExW,
    HKEY, HKEY_CURRENT_USER, KEY_READ, KEY_SET_VALUE, REG_BINARY, REG_OPTION_NON_VOLATILE, REG_SAM_FLAGS,
    REG_SZ,
};
use windows::Win32::System::Threading::{
    CreateEventW, CreateMutexW, GetCurrentProcessId, GetExitCodeProcess, GetSystemTimes, SetEvent,
    WaitForSingleObject,
};
use windows::Win32::UI::HiDpi::{
    SetProcessDpiAwarenessContext, DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2,
};
use windows::Win32::UI::Input::KeyboardAndMouse::{
    RegisterHotKey, UnregisterHotKey, MOD_ALT, MOD_CONTROL, MOD_NOREPEAT,
};
use windows::Win32::UI::Shell::{
    IsUserAnAdmin, Shell_NotifyIconW, ShellExecuteExW, ShellExecuteW, NIF_ICON, NIF_MESSAGE,
    NIF_TIP, NIM_ADD, NIM_DELETE, NOTIFYICONDATAW, SEE_MASK_NOCLOSEPROCESS, SHELLEXECUTEINFOW,
};
use windows::Win32::UI::WindowsAndMessaging::{
    AppendMenuW, CreatePopupMenu, CreateWindowExW, DefWindowProcW, DestroyMenu, DestroyWindow,
    DispatchMessageW, GetCursorPos, GetForegroundWindow, GetMessageW, GetSystemMetrics,
    GetWindow, GetWindowRect, GetWindowThreadProcessId, KillTimer, LoadIconW, MessageBoxW, PostQuitMessage,
    RegisterClassW, RegisterWindowMessageW, SetForegroundWindow, SetTimer, SetWindowPos, ShowWindow,
    TrackPopupMenu,
    TranslateMessage, UpdateLayeredWindow, CS_HREDRAW, CS_VREDRAW, GW_HWNDPREV, HMENU, HWND_TOPMOST,
    MB_ICONERROR, MB_OK, MF_SEPARATOR, MF_STRING, MSG, SM_CXSCREEN, SM_CYSCREEN,
    MF_CHECKED, SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOREDRAW, SWP_NOSIZE, SWP_SHOWWINDOW, SW_HIDE, SW_SHOWNORMAL, TPM_BOTTOMALIGN,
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
const MENU_AUTOSTART: usize = 1005;
const MENU_SERVICE: usize = 1006;
// Registered "TaskbarCreated" message, so the tray icon can be re-added
// when Explorer restarts (including right after logon).
static TASKBAR_CREATED: AtomicU32 = AtomicU32::new(0);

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
    show_min: bool,
    show_vram: bool,
    show_gpu_temp: bool,
    show_hotspot_temp: bool,
    show_memory_temp: bool,
    show_throttle: bool,
    show_graph: bool,
    graph_layout: String,
    graph_width: i32,
    fps_warn: u32,
    fps_bad: u32,
    warn_color: (u8, u8, u8),
    bad_color: (u8, u8, u8),
    throttle_color: Option<(u8, u8, u8)>,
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
            show_cpu: false,
            show_gpu: false,
            show_min: true,
            show_vram: false,
            show_gpu_temp: false,
            show_hotspot_temp: false,
            show_memory_temp: false,
            show_throttle: false,
            show_graph: false,
            graph_layout: "below".to_string(),
            graph_width: 180,
            fps_warn: 50,
            fps_bad: 30,
            warn_color: (255, 214, 10),
            bad_color: (255, 69, 58),
            throttle_color: None,
            separator: "/".to_string(),
        }
    }
}

impl Config {
    fn wants_sensors(&self) -> bool {
        self.show_gpu_temp || self.show_hotspot_temp || self.show_memory_temp || self.show_throttle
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
            "show_min" => if let Some(v) = parse_bool(value) { cfg.show_min = v; },
            "show_vram" => if let Some(v) = parse_bool(value) { cfg.show_vram = v; },
            "show_gpu_temp" => if let Some(v) = parse_bool(value) { cfg.show_gpu_temp = v; },
            "show_hotspot_temp" => if let Some(v) = parse_bool(value) { cfg.show_hotspot_temp = v; },
            "show_memory_temp" => if let Some(v) = parse_bool(value) { cfg.show_memory_temp = v; },
            "show_throttle" => if let Some(v) = parse_bool(value) { cfg.show_throttle = v; },
            "show_graph" => if let Some(v) = parse_bool(value) { cfg.show_graph = v; },
            "graph_layout" => cfg.graph_layout = value.to_ascii_lowercase(),
            "graph_width" => if let Ok(v) = value.parse() { cfg.graph_width = v; },
            "fps_warn" => if let Ok(v) = value.parse() { cfg.fps_warn = v; },
            "fps_bad" => if let Ok(v) = value.parse() { cfg.fps_bad = v; },
            "warn_color" => if let Some(v) = parse_color(value) { cfg.warn_color = v; },
            "bad_color" => if let Some(v) = parse_color(value) { cfg.bad_color = v; },
            "throttle_color" => cfg.throttle_color = parse_color(value),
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
    cfg.graph_width = cfg.graph_width.clamp(60, 600);
    cfg
}

fn config() -> &'static Mutex<Config> {
    static CONFIG: OnceLock<Mutex<Config>> = OnceLock::new();
    CONFIG.get_or_init(|| Mutex::new(load_config()))
}

static TARGET_PID: AtomicU32 = AtomicU32::new(0);
static FPS_TENTHS: AtomicU32 = AtomicU32::new(0);
static MIN_TENTHS: AtomicU32 = AtomicU32::new(0);
static LAST_FRAME_QPC: AtomicU64 = AtomicU64::new(0);
static QPC_FREQ: AtomicU64 = AtomicU64::new(0);
static VISIBLE: AtomicBool = AtomicBool::new(true);
static LAST_RENDER_KEY: Mutex<String> = Mutex::new(String::new());
static LAST_RECT: Mutex<(i32, i32, i32, i32)> = Mutex::new((i32::MIN, i32::MIN, 0, 0));
static WINDOW_SHOWN: AtomicBool = AtomicBool::new(false);
static LAST_TOPMOST_QPC: AtomicU64 = AtomicU64::new(0);
// (fps tenths, min tenths) sampled once a second, last 90 s, Steam-style.
static GRAPH_HISTORY: Mutex<(std::collections::VecDeque<(u32, u32)>, u64)> =
    Mutex::new((std::collections::VecDeque::new(), 0));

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
        // Keep 2 s of stamps per chain; FPS and the min come from the
        // last second of the
        // busiest chain (the main view; extra UI/video chains run slower
        // or at the same rate, never faster than the main view for long).
        c.chains.retain(|_, stamps| {
            while let Some(&front) = stamps.front() {
                if ts.saturating_sub(front) > freq * 2 {
                    stamps.pop_front();
                } else {
                    break;
                }
            }
            !stamps.is_empty()
        });
        let mut best: Option<(u32, &VecDeque<u64>)> = None;
        for stamps in c.chains.values() {
            let recent: Vec<u64> = stamps.iter().copied().filter(|&t| ts - t <= freq).collect();
            if recent.len() >= 2 {
                let span = ts - recent[0];
                if span >= freq / 4 {
                    let fps10 = ((recent.len() as u128 - 1) * freq as u128 * 10 / span as u128) as u32;
                    if best.map_or(true, |(b, _)| fps10 > b) {
                        best = Some((fps10, stamps));
                    }
                }
            }
        }
        if let Some((best_fps10, stamps)) = best {
            FPS_TENTHS.store(best_fps10.min(100_000), Ordering::Relaxed);
            LAST_FRAME_QPC.store(qpc_now(), Ordering::Relaxed);
            // Min FPS, Steam-style: the slowest single frame in the
            // sliding last second, expressed as FPS (what the rate
            // would be if every frame were that slow). Recomputed on
            // every present event, so a hitch shows immediately and
            // clears a second later.
            let stamps: Vec<u64> = stamps.iter().copied().collect();
            let worst = stamps.windows(2)
                .filter(|w| ts - w[1] <= freq)
                .map(|w| w[1] - w[0])
                .max();
            if let Some(worst) = worst {
                if worst > 0 {
                    let min10 = (freq as u128 * 10 / worst as u128) as u32;
                    MIN_TENTHS.store(min10.min(100_000), Ordering::Relaxed);
                }
            }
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

fn measure_text(cfg: &Config, chars: &[(char, u8)]) -> (i32, i32, i32, i32, i32) {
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
        '/' | '|' | '·' | '•' | '-' | '[' | ']' => 0.6,
        _ => 1.0,
    }
}

fn draw_fixed_text(dc: HDC, chars: &[(char, u8)], pad_x: i32, pad_y: i32, advance: i32, kind: u8) {
    // Centered in a field at least 5 digit cells wide, so the panel never
    // resizes when the digit count changes.
    let text_cells: f32 = chars.iter().map(|(c, _)| char_factor(*c)).sum();
    let start = pad_x as f32 + (5.0 - text_cells).max(0.0) * advance as f32 / 2.0;
    unsafe {
        let mut cursor = start;
        for (ch, ch_kind) in chars.iter().copied() {
            let cell = advance as f32 * char_factor(ch);
            if ch_kind == kind && ch != ' ' {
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

fn expand_separator(text: &str, cfg: &Config) -> Vec<(char, u8)> {
    // U+E001 marks where the configured separator goes (kind 1, drawn
    // dimmer); U+E002..U+E003 wrap the FPS digits (kind 2, colored by
    // the fps_warn/fps_bad thresholds); U+E004..U+E005 wrap the min FPS
    // bracket (kind 3, drawn dimmer); U+E006..U+E007 wrap the throttle
    // label (kind 4, throttle_color). Everything else is kind 0.
    let mut out = Vec::new();
    let mut in_fps = false;
    let mut in_low = false;
    let mut in_throttle = false;
    for ch in text.chars() {
        match ch {
            '\u{E002}' => in_fps = true,
            '\u{E003}' => in_fps = false,
            '\u{E004}' => in_low = true,
            '\u{E005}' => in_low = false,
            '\u{E006}' => in_throttle = true,
            '\u{E007}' => in_throttle = false,
            '\u{E001}' => {
                if cfg.separator.is_empty() {
                    // " <sep> " collapses to a single space.
                    if out.last() == Some(&(' ', 0)) { out.pop(); }
                } else {
                    out.extend(cfg.separator.chars().map(|c| (c, 1)));
                }
            }
            _ => out.push((ch, if in_fps { 2 } else if in_low { 3 } else if in_throttle { 4 } else { 0 })),
        }
    }
    out
}

fn fps_color(text: &str, cfg: &Config) -> (u8, u8, u8) {
    // The FPS digits sit between the U+E002/U+E003 markers.
    let digits: String = text
        .split('\u{E002}').nth(1)
        .and_then(|rest| rest.split('\u{E003}').next())
        .unwrap_or("")
        .chars().filter(|c| c.is_ascii_digit()).collect();
    if let Ok(fps) = digits.parse::<u32>() {
        if cfg.fps_bad > 0 && fps < cfg.fps_bad {
            return cfg.bad_color;
        }
        if cfg.fps_warn > 0 && fps < cfg.fps_warn {
            return cfg.warn_color;
        }
    }
    cfg.color
}

// Returns (panel width, panel height, graph rect as x/y/w/h unscaled).
// The graph is as tall as the text row; layout "right" puts it beside
// the text on one line, "below" puts it under the text on a second line.
fn panel_size(cfg: &Config, text_w: i32, text_h: i32, pad_x: i32, pad_y: i32) -> (i32, i32, (i32, i32, i32, i32)) {
    let graph_h = (text_h - pad_y * 2).max(8);
    if !cfg.show_graph {
        return (text_w, text_h, (0, 0, 0, 0));
    }
    if cfg.graph_layout == "right" {
        let gx = text_w - pad_x + 12;
        (gx + cfg.graph_width + pad_x, text_h, (gx, pad_y, cfg.graph_width, graph_h))
    } else {
        let gy = text_h - pad_y + 4;
        (text_w, gy + graph_h + pad_y, (pad_x, gy, text_w - pad_x * 2, graph_h))
    }
}

fn blend_px(hi: &mut [u32], sw: i32, sh: i32, x: i32, y: i32, color: (u8, u8, u8), alpha: u32, opacity: u32) {
    if x < 0 || y < 0 || x >= sw || y >= sh || alpha == 0 { return; }
    let i = (y * sw + x) as usize;
    let p = hi[i];
    let (pa, pr, pg, pb) = ((p >> 24) & 0xff, (p >> 16) & 0xff, (p >> 8) & 0xff, p & 0xff);
    let a = alpha * opacity / 255;
    let inv = 255 - a;
    let out_a = a + pa * inv / 255;
    let r = color.0 as u32 * a / 255 + pr * inv / 255;
    let g = color.1 as u32 * a / 255 + pg * inv / 255;
    let b = color.2 as u32 * a / 255 + pb * inv / 255;
    hi[i] = (out_a << 24) | (r << 16) | (g << 8) | b;
}

fn draw_graph(hi: &mut [u32], sw: i32, sh: i32, cfg: &Config, rect: (i32, i32, i32, i32), scale: i32) {
    // Steam-style: one point per second over the last 90 s, green FPS
    // line, red tick down to the min when it falls below half the FPS.
    let history: Vec<(u32, u32)> = GRAPH_HISTORY.lock()
        .map(|h| h.0.iter().copied().collect()).unwrap_or_default();
    if history.len() < 2 { return; }
    let left = rect.0 * scale;
    let right = (rect.0 + rect.2) * scale - 1;
    let gh = rect.3 * scale;
    let bottom = rect.1 * scale + gh - 1;
    let opacity = cfg.opacity as u32;
    let alpha = cfg.text_alpha as u32;
    for x in left..=right {
        blend_px(hi, sw, sh, x, bottom, (255, 255, 255), alpha * 18 / 100, opacity);
    }
    let ymax = (history.iter().map(|h| h.0).max().unwrap_or(0) * 11 / 10).max(300) as f32;
    let px = |i: usize| left as f32 + (right - left) as f32 * i as f32 / 89.0;
    let py = |v: u32| bottom as f32 - (v as f32 / ymax).min(1.0) * (gh - 2) as f32;
    let green = (63, 185, 80);
    for i in 0..history.len() {
        let (fps, min) = history[i];
        if fps == 0 { continue; }
        let x = px(i).round() as i32;
        if min > 0 && min * 2 < fps {
            let (y0, y1) = (py(fps).round() as i32, py(min).round() as i32);
            for y in y0..=y1 {
                for dx in -1..=0 {
                    blend_px(hi, sw, sh, x + dx, y, cfg.bad_color, alpha, opacity);
                }
            }
        }
        if i + 1 < history.len() && history[i + 1].0 > 0 {
            let (x0, y0) = (px(i), py(fps));
            let (x1, y1) = (px(i + 1), py(history[i + 1].0));
            let steps = ((x1 - x0).abs().max((y1 - y0).abs()) * 2.0).ceil() as i32;
            for t in 0..=steps.max(1) {
                let f = t as f32 / steps.max(1) as f32;
                let cx = (x0 + (x1 - x0) * f).round() as i32;
                let cy = (y0 + (y1 - y0) * f).round() as i32;
                for dy in -1..=1 {
                    for dx in -1..=1 {
                        if dx * dx + dy * dy <= 2 {
                            blend_px(hi, sw, sh, cx + dx, cy + dy, green, alpha, opacity);
                        }
                    }
                }
            }
        }
    }
}

fn render_text(hwnd: HWND, text: &str, cfg: &Config, x: i32, y: i32) -> Option<(i32, i32)> {
    const SCALE: i32 = 2; // supersample, then downsample for smoother edges
    let chars = expand_separator(text, cfg);
    let (text_width, text_height, advance, pad_x, pad_y) = measure_text(cfg, &chars);
    let (width, height, graph_rect) = panel_size(cfg, text_width, text_height, pad_x, pad_y);
    let sw = width * SCALE;
    let sh = height * SCALE;
    let font = create_font(cfg, SCALE);
    if font.is_invalid() { return None; }
    let fill_mask = Dib::new(sw, sh)?;
    let sep_mask = Dib::new(sw, sh)?;
    let fps_mask = Dib::new(sw, sh)?;
    let low_mask = Dib::new(sw, sh)?;
    let throttle_mask = Dib::new(sw, sh)?;

    unsafe {
        for (mask, kind) in [(&fill_mask, 0u8), (&sep_mask, 1), (&fps_mask, 2), (&low_mask, 3), (&throttle_mask, 4)] {
            let old = SelectObject(mask.dc, font);
            let _ = SetBkMode(mask.dc, TRANSPARENT);
            let _ = SetTextColor(mask.dc, COLORREF(0x00ffffff));
            draw_fixed_text(mask.dc, &chars, pad_x * SCALE, pad_y * SCALE, advance * SCALE, kind);
            let _ = SelectObject(mask.dc, old);
        }
    }
    unsafe { let _ = DeleteObject(font); }

    let fill_alpha = mask_alpha(&fill_mask);
    let sep_alpha = mask_alpha(&sep_mask);
    let fps_alpha = mask_alpha(&fps_mask);
    let low_alpha = mask_alpha(&low_mask);
    let fps_col = fps_color(text, cfg);
    let throttle_alpha = mask_alpha(&throttle_mask);
    let throttle_col = cfg.throttle_color.unwrap_or(cfg.warn_color);

    // Composite at supersampled resolution with proper alpha-over blending.
    let mut hi = vec![0u32; (sw * sh) as usize];
    let opacity = cfg.opacity as u32;
    for i in 0..hi.len() {
        let fill_a = fill_alpha[i] * cfg.text_alpha as u32 / 255;
        let sep_a = sep_alpha[i] * 45 / 100 * cfg.text_alpha as u32 / 255;
        let fps_a = fps_alpha[i] * cfg.text_alpha as u32 / 255;
        let low_a = low_alpha[i] * 75 / 100 * cfg.text_alpha as u32 / 255;
        let throttle_a = throttle_alpha[i] * cfg.text_alpha as u32 / 255;
        let fa = (fill_a + sep_a + fps_a + low_a + throttle_a).min(255);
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
        let premul = |fill: u8, fps_fill: u8, throttle_fill: u8, under: u8| -> u32 {
            ((fill as u32 * (fill_a + sep_a + low_a) + fps_fill as u32 * fps_a
                + throttle_fill as u32 * throttle_a) / 255
                + under as u32 * under_weight / 255) * opacity / 255
        };
        let r = premul(cfg.color.0, fps_col.0, throttle_col.0, under_color.0);
        let g = premul(cfg.color.1, fps_col.1, throttle_col.1, under_color.1);
        let b = premul(cfg.color.2, fps_col.2, throttle_col.2, under_color.2);
        let a = alpha * opacity / 255;
        hi[i] = (a << 24) | (r << 16) | (g << 8) | b;
    }

    if cfg.show_graph {
        draw_graph(&mut hi, sw, sh, cfg, graph_rect, SCALE);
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
    vram_query: isize,
    vram_counter: isize,
    vram_shared_counter: isize,
    vram_gb: Option<f64>,
    sensors: SensorBackend,
    sensor_reading: SensorReading,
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
    vram_query: 0,
    vram_counter: 0,
    vram_shared_counter: 0,
    vram_gb: None,
    sensors: SensorBackend::Untried,
    sensor_reading: SensorReading { core: None, hotspot: None, memory: None, throttle: None },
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

fn sample_vram(m: &mut Metrics) {
    unsafe {
        if m.vram_query == 0 {
            let mut query: isize = 0;
            if PdhOpenQueryW(PCWSTR::null(), 0, &mut query) != 0 {
                return;
            }
            let mut counter: isize = 0;
            let path = wide(r"\GPU Adapter Memory(*)\Dedicated Usage");
            if PdhAddEnglishCounterW(query, PCWSTR(path.as_ptr()), 0, &mut counter) != 0 {
                return;
            }
            // Integrated GPUs have no dedicated memory; their usage is
            // all shared system memory, used as a fallback below.
            let mut shared: isize = 0;
            let path = wide(r"\GPU Adapter Memory(*)\Shared Usage");
            let _ = PdhAddEnglishCounterW(query, PCWSTR(path.as_ptr()), 0, &mut shared);
            m.vram_query = query;
            m.vram_counter = counter;
            m.vram_shared_counter = shared;
        }
        if PdhCollectQueryData(m.vram_query) != 0 {
            return;
        }
        // One instance per adapter; the busiest adapter is the game GPU.
        let max_of = |counter: isize| -> f64 {
            if counter == 0 {
                return 0.0;
            }
            let mut buf_size: u32 = 0;
            let mut item_count: u32 = 0;
            let _ = PdhGetFormattedCounterArrayW(
                counter,
                PDH_FMT_DOUBLE,
                &mut buf_size,
                &mut item_count,
                None,
            );
            if buf_size == 0 || item_count == 0 {
                return 0.0;
            }
            let mut buf = vec![0u8; buf_size as usize];
            let items = buf.as_mut_ptr() as *mut PDH_FMT_COUNTERVALUE_ITEM_W;
            if PdhGetFormattedCounterArrayW(
                counter,
                PDH_FMT_DOUBLE,
                &mut buf_size,
                &mut item_count,
                Some(items),
            ) != 0
            {
                return 0.0;
            }
            let mut max_bytes = 0.0f64;
            for i in 0..item_count as usize {
                let item = &*items.add(i);
                if item.FmtValue.CStatus == 0 {
                    max_bytes = max_bytes.max(item.FmtValue.Anonymous.doubleValue);
                }
            }
            max_bytes
        };
        let dedicated = max_of(m.vram_counter);
        // No dedicated memory anywhere means an integrated GPU: show
        // its shared-memory usage instead of "--.-G" forever.
        let bytes = if dedicated > 0.0 { dedicated } else { max_of(m.vram_shared_counter) };
        if bytes > 0.0 {
            m.vram_gb = Some(bytes / 1_073_741_824.0);
        }
    }
}


// ---- GPU temperature / throttle sensors (sampled once a second) ----
//
// One vendor backend is picked on first use (NVIDIA, then AMD, then
// Intel): the first whose driver library loads and returns a real
// temperature. Everything is loaded at runtime from the DLLs the GPU
// driver already ships, so there is no extra dependency and a missing
// driver just leaves the values as "--". Struct layouts and sensor
// indices follow LibreHardwareMonitor's interop code (NvApi.cs,
// AtiAdlxx.cs, IntelGcl.cs) and, for Intel, Intel's igcl_api.h.

#[derive(Clone, Copy, Default)]
struct SensorReading {
    core: Option<i32>,
    hotspot: Option<i32>,
    memory: Option<i32>,
    // None = not available on this vendor/driver, Some(None) = no limit
    // active (nothing shown), Some(Some(label)) = throttling for that
    // reason, GPU-Z PerfCap style.
    throttle: Option<Option<&'static str>>,
}

impl SensorReading {
    fn has_temperature(&self) -> bool {
        self.core.is_some() || self.hotspot.is_some() || self.memory.is_some()
    }
}

fn sane_temp(v: f64) -> Option<i32> {
    if v.is_finite() && (1.0..=150.0).contains(&v) {
        Some(v.round() as i32)
    } else {
        None
    }
}

unsafe fn load_dll(name: &str) -> Option<windows::Win32::Foundation::HMODULE> {
    let w = wide(name);
    unsafe { LoadLibraryW(PCWSTR(w.as_ptr())) }.ok()
}

unsafe fn proc<T>(dll: windows::Win32::Foundation::HMODULE, name: &str) -> Option<T> {
    let c = std::ffi::CString::new(name).ok()?;
    let f = unsafe { GetProcAddress(dll, windows::core::PCSTR(c.as_ptr() as *const u8)) }?;
    Some(unsafe { std::mem::transmute_copy(&f) })
}

// -- NVIDIA: NVAPI for temperatures, NVML for throttle reasons --

type NvQueryInterface = unsafe extern "C" fn(u32) -> *mut c_void;
type NvInitialize = unsafe extern "C" fn() -> i32;
type NvEnumGpus = unsafe extern "C" fn(*mut usize, *mut i32) -> i32;
type NvGetFullName = unsafe extern "C" fn(usize, *mut i8) -> i32;
type NvGetThermalSettings = unsafe extern "C" fn(usize, i32, *mut NvThermalSettings) -> i32;
type NvGetThermalSensors = unsafe extern "C" fn(usize, *mut NvThermalSensors) -> i32;
type NvmlInit = unsafe extern "C" fn() -> i32;
type NvmlDeviceByIndex = unsafe extern "C" fn(u32, *mut usize) -> i32;
type NvmlClocksEventReasons = unsafe extern "C" fn(usize, *mut u64) -> i32;

#[repr(C)]
#[derive(Clone, Copy)]
struct NvSensor {
    controller: i32,
    default_min: u32,
    default_max: u32,
    current: u32,
    target: i32,
}

#[repr(C)]
struct NvThermalSettings {
    version: u32,
    count: u32,
    sensor: [NvSensor; 3],
}

#[repr(C)]
struct NvThermalSensors {
    version: u32,
    mask: u32,
    reserved: [i32; 8],
    temperatures: [i32; 32],
}

struct NvidiaSensors {
    gpu: usize,
    get_settings: NvGetThermalSettings,
    get_sensors: Option<NvGetThermalSensors>,
    sensors_mask: u32,
    blackwell: bool,
    rtx40: bool,
    nvml_device: usize,
    nvml_reasons: Option<NvmlClocksEventReasons>,
}

impl NvidiaSensors {
    fn init() -> Option<Self> {
        unsafe {
            let dll = load_dll("nvapi64.dll")?;
            let query: NvQueryInterface = proc(dll, "nvapi_QueryInterface")?;
            let get = |id: u32| -> Option<*mut c_void> {
                let p = query(id);
                if p.is_null() { None } else { Some(p) }
            };
            let initialize: NvInitialize = std::mem::transmute(get(0x0150E828)?);
            if initialize() != 0 {
                return None;
            }
            let enum_gpus: NvEnumGpus = std::mem::transmute(get(0xE5AC921F)?);
            let get_settings: NvGetThermalSettings = std::mem::transmute(get(0xE3640A56)?);
            let get_sensors: Option<NvGetThermalSensors> =
                get(0x65FE3AAD).map(|p| std::mem::transmute(p));
            let mut gpus = [0usize; 64];
            let mut count = 0i32;
            if enum_gpus(gpus.as_mut_ptr(), &mut count) != 0 || count <= 0 || gpus[0] == 0 {
                return None;
            }
            let gpu = gpus[0];
            let mut name = String::new();
            if let Some(p) = get(0xCEEE8E9F) {
                let get_name: NvGetFullName = std::mem::transmute(p);
                let mut buf = [0i8; 64];
                if get_name(gpu, buf.as_mut_ptr()) == 0 {
                    let bytes: Vec<u8> = buf.iter().take_while(|&&c| c != 0).map(|&c| c as u8).collect();
                    name = String::from_utf8_lossy(&bytes).into_owned();
                }
            }
            // Same generation split as LibreHardwareMonitor: Blackwell
            // exposes no hotspot through this call and its memory
            // junction sits at a different index.
            let lower = name.to_ascii_lowercase();
            let blackwell = lower.contains("rtx 50") || lower.contains("blackwell");
            let rtx40 = lower.contains("rtx 40");
            // Probe the widest sensor mask the driver accepts, one bit
            // at a time, exactly like LibreHardwareMonitor does.
            let mut mask = 0u32;
            if let Some(f) = get_sensors {
                for bit in 0..32u32 {
                    let mut s: NvThermalSensors = zeroed();
                    s.version = size_of::<NvThermalSensors>() as u32 | (2 << 16);
                    s.mask = 1u32 << bit;
                    if f(gpu, &mut s) == 0 {
                        mask = (1u32 << bit) | ((1u32 << bit) - 1);
                    } else {
                        break;
                    }
                }
            }
            // NVML for the throttle reason; optional, temperatures
            // still work without it.
            let mut nvml_device = 0usize;
            let mut nvml_reasons = None;
            let nvml_dll = load_dll("nvml.dll").or_else(|| {
                let pf = std::env::var("ProgramFiles").ok()?;
                load_dll(&format!(r"{pf}\NVIDIA Corporation\NVSMI\nvml.dll"))
            });
            if let Some(dll) = nvml_dll {
                if let (Some(init), Some(by_index), Some(reasons)) = (
                    proc::<NvmlInit>(dll, "nvmlInit_v2"),
                    proc::<NvmlDeviceByIndex>(dll, "nvmlDeviceGetHandleByIndex_v2"),
                    proc::<NvmlClocksEventReasons>(dll, "nvmlDeviceGetCurrentClocksEventReasons"),
                ) {
                    if init() == 0 && by_index(0, &mut nvml_device) == 0 && nvml_device != 0 {
                        nvml_reasons = Some(reasons);
                    }
                }
            }
            let me = Self {
                gpu,
                get_settings,
                get_sensors,
                sensors_mask: mask,
                blackwell,
                rtx40,
                nvml_device,
                nvml_reasons,
            };
            if me.read().has_temperature() { Some(me) } else { None }
        }
    }

    fn read(&self) -> SensorReading {
        let mut out = SensorReading::default();
        unsafe {
            let mut settings: NvThermalSettings = zeroed();
            settings.version = size_of::<NvThermalSettings>() as u32 | (2 << 16);
            settings.count = 3;
            // 15 = all thermal targets.
            if (self.get_settings)(self.gpu, 15, &mut settings) == 0 && settings.count > 0 {
                let n = (settings.count as usize).min(3);
                // Prefer the sensor targeting the GPU itself (1).
                let pick = (0..n).find(|&i| settings.sensor[i].target == 1).unwrap_or(0);
                out.core = sane_temp(settings.sensor[pick].current as f64);
            }
            if self.sensors_mask != 0 {
                if let Some(f) = self.get_sensors {
                    let mut s: NvThermalSensors = zeroed();
                    s.version = size_of::<NvThermalSensors>() as u32 | (2 << 16);
                    s.mask = self.sensors_mask;
                    if f(self.gpu, &mut s) == 0 {
                        let t = |i: usize| sane_temp(s.temperatures[i] as f64 / 256.0);
                        if self.blackwell {
                            // No hotspot on Blackwell through NVAPI;
                            // [1] is the core, [2] the memory junction.
                            if out.core.is_none() {
                                out.core = t(1);
                            }
                            out.memory = t(2);
                        } else {
                            out.hotspot = t(1);
                            out.memory = t(if self.rtx40 { 7 } else { 9 });
                        }
                    }
                }
            }
            if let Some(reasons) = self.nvml_reasons {
                let mut bits = 0u64;
                if reasons(self.nvml_device, &mut bits) == 0 {
                    out.throttle = Some(nvml_throttle_label(bits));
                }
            }
        }
        out
    }
}

fn nvml_throttle_label(bits: u64) -> Option<&'static str> {
    // nvmlClocksEventReason bits, most important first.
    if bits & (0x20 | 0x40) != 0 {
        Some("Thrm") // software / hardware thermal slowdown
    } else if bits & (0x4 | 0x200) != 0 {
        Some("Pwr") // software power cap / board limit
    } else if bits & (0x8 | 0x80) != 0 {
        Some("Hw") // hardware slowdown / power brake
    } else if bits & 0x400 != 0 {
        Some("VRel") // reliability (voltage) limit
    } else {
        // GpuIdle (0x1) and no bits both mean "not limited": show nothing.
        None
    }
}

// -- AMD: ADL PMLog (Vega and newer; older cards show "--") --

type AdlAlloc = unsafe extern "C" fn(i32) -> *mut c_void;
type AdlMainCreate = unsafe extern "C" fn(AdlAlloc, i32, *mut usize) -> i32;
type AdlNumAdapters = unsafe extern "C" fn(usize, *mut i32) -> i32;
type AdlAdapterInfoGet = unsafe extern "C" fn(usize, *mut c_void, i32) -> i32;
type AdlGcnInfoGet = unsafe extern "C" fn(usize, i32, *mut AdlGcnInfo) -> i32;
type AdlPmLogDeviceCreate = unsafe extern "C" fn(usize, i32, *mut u32) -> i32;
type AdlPmLogDeviceDestroy = unsafe extern "C" fn(usize, u32) -> i32;
type AdlPmLogSupportGet = unsafe extern "C" fn(usize, i32, *mut AdlPmLogSupportInfo) -> i32;
type AdlPmLogStart =
    unsafe extern "C" fn(usize, i32, *mut AdlPmLogStartInput, *mut AdlPmLogStartOutput, u32) -> i32;
type AdlPmLogStop = unsafe extern "C" fn(usize, i32, u32) -> i32;
type AdlQueryPmLogData = unsafe extern "C" fn(usize, i32, *mut AdlPmLogDataOutput) -> i32;
type ReadProcessMemoryFn =
    unsafe extern "system" fn(isize, usize, *mut c_void, usize, *mut usize) -> i32;

#[repr(C)]
struct AdlAdapterInfo {
    size: i32,
    adapter_index: i32,
    udid: [u8; 256],
    bus: i32,
    device: i32,
    function: i32,
    vendor_id: i32,
    adapter_name: [u8; 256],
    display_name: [u8; 256],
    present: i32,
    exist: i32,
    driver_path: [u8; 256],
    driver_path_ext: [u8; 256],
    pnp_string: [u8; 256],
    os_display_index: i32,
}

#[repr(C)]
#[derive(Default)]
struct AdlGcnInfo {
    cu_count: i32,
    tex_count: i32,
    rop_count: i32,
    asic_family_id: i32,
    asic_revision_id: i32,
}

#[repr(C)]
struct AdlPmLogSupportInfo {
    sensors: [u16; 256],
    reserved: [i32; 16],
}

#[repr(C)]
struct AdlPmLogStartInput {
    sensors: [u16; 256],
    sample_rate: u32,
    reserved: [i32; 15],
}

// The native struct is 64 bytes: the logging pointer followed by
// reserved space the driver may write.
#[repr(C)]
struct AdlPmLogStartOutput {
    logging_address: usize,
    reserved: [u8; 56],
}

#[repr(C)]
struct AdlPmLogData {
    version: u32,
    active_sample_rate: u32,
    last_updated: u64,
    // [sensor, value] pairs, terminated by sensor 0.
    values: [u32; 512],
    reserved: [u32; 256],
}

#[repr(C)]
#[derive(Clone, Copy)]
struct AdlSingleSensorData {
    supported: i32,
    value: i32,
}

#[repr(C)]
struct AdlPmLogDataOutput {
    size: i32,
    sensors: [AdlSingleSensorData; 256],
}

// PMLog sensor ids (ADL_PMLOG_*).
const PMLOG_TEMP_EDGE: u16 = 8;
const PMLOG_TEMP_MEM: u16 = 9;
const PMLOG_TEMP_HOTSPOT: u16 = 27;
const PMLOG_TEMP_GFX: u16 = 28;
const PMLOG_THROTTLER_STATUS: u16 = 35;

unsafe extern "C" fn adl_alloc(size: i32) -> *mut c_void {
    // ADL keeps these allocations for the life of the context and never
    // frees them through us, so leak them like LibreHardwareMonitor's
    // AllocHGlobal callback effectively does.
    let layout = std::alloc::Layout::from_size_align((size.max(1)) as usize, 16).unwrap();
    unsafe { std::alloc::alloc_zeroed(layout) as *mut c_void }
}

struct AmdSensors {
    context: usize,
    adapter: i32,
    device: u32,
    log_address: usize,
    readable: bool,
    started: bool,
    samples_since_restart_try: u32,
    start_input: Box<AdlPmLogStartInput>,
    pm_log_start: AdlPmLogStart,
    pm_log_stop: AdlPmLogStop,
    query_data: Option<AdlQueryPmLogData>,
    read_process_memory: Option<ReadProcessMemoryFn>,
}

impl AmdSensors {
    fn init() -> Option<Self> {
        unsafe {
            let dll = load_dll("atiadlxx.dll")?;
            let main_create: AdlMainCreate = proc(dll, "ADL2_Main_Control_Create")?;
            let num_adapters: AdlNumAdapters = proc(dll, "ADL2_Adapter_NumberOfAdapters_Get")?;
            let adapter_info_get: AdlAdapterInfoGet = proc(dll, "ADL2_Adapter_AdapterInfo_Get")?;
            let gcn_info_get: AdlGcnInfoGet = proc(dll, "ADL2_GcnAsicInfo_Get")?;
            let device_create: AdlPmLogDeviceCreate = proc(dll, "ADL2_Device_PMLog_Device_Create")?;
            let device_destroy: AdlPmLogDeviceDestroy =
                proc(dll, "ADL2_Device_PMLog_Device_Destroy")?;
            let support_get: AdlPmLogSupportGet = proc(dll, "ADL2_Adapter_PMLog_Support_Get")?;
            let pm_log_start: AdlPmLogStart = proc(dll, "ADL2_Adapter_PMLog_Start")?;
            let pm_log_stop: AdlPmLogStop = proc(dll, "ADL2_Adapter_PMLog_Stop")?;
            let query_data: Option<AdlQueryPmLogData> = proc(dll, "ADL2_New_QueryPMLogData_Get");

            let mut context = 0usize;
            // 1 = only adapters with a display attached.
            if main_create(adl_alloc, 1, &mut context) != 0 || context == 0 {
                return None;
            }
            let mut count = 0i32;
            if num_adapters(context, &mut count) != 0 || count <= 0 {
                return None;
            }
            let count = count.min(40) as usize;
            let mut infos: Vec<AdlAdapterInfo> = (0..count).map(|_| zeroed()).collect();
            let bytes = (count * size_of::<AdlAdapterInfo>()) as i32;
            if adapter_info_get(context, infos.as_mut_ptr() as *mut c_void, bytes) != 0 {
                return None;
            }
            // ReadProcessMemory lets a driver-unmapped PMLog block fail
            // cleanly instead of faulting; load it directly so no extra
            // windows-crate feature is needed.
            let read_process_memory = load_dll("kernel32.dll")
                .and_then(|k| proc::<ReadProcessMemoryFn>(k, "ReadProcessMemory"));

            for info in &infos {
                let adapter = info.adapter_index;
                let mut gcn = AdlGcnInfo::default();
                // PMLog exists on Vega (family 141) and newer.
                if gcn_info_get(context, adapter, &mut gcn) != 0 || gcn.asic_family_id < 141 {
                    continue;
                }
                let mut device = 0u32;
                if device_create(context, adapter, &mut device) != 0 || device == 0 {
                    continue;
                }
                let mut support: AdlPmLogSupportInfo = zeroed();
                if support_get(context, adapter, &mut support) != 0 {
                    let _ = device_destroy(context, device);
                    continue;
                }
                let supported: Vec<u16> =
                    support.sensors.iter().copied().take_while(|&s| s != 0).collect();
                let wanted = [PMLOG_TEMP_EDGE, PMLOG_TEMP_GFX, PMLOG_TEMP_HOTSPOT, PMLOG_TEMP_MEM];
                if !wanted.iter().any(|w| supported.contains(w)) {
                    let _ = device_destroy(context, device);
                    continue;
                }
                let mut start_input: Box<AdlPmLogStartInput> = Box::new(zeroed());
                for (i, s) in supported.iter().enumerate() {
                    start_input.sensors[i] = *s;
                }
                start_input.sample_rate = 1000;
                let mut output: AdlPmLogStartOutput = zeroed();
                if pm_log_start(context, adapter, &mut *start_input, &mut output, device) != 0
                    || output.logging_address == 0
                {
                    let _ = device_destroy(context, device);
                    continue;
                }
                let mut me = Self {
                    context,
                    adapter,
                    device,
                    log_address: output.logging_address,
                    readable: true,
                    started: true,
                    samples_since_restart_try: 0,
                    start_input,
                    pm_log_start,
                    pm_log_stop,
                    query_data,
                    read_process_memory,
                };
                if me.read().has_temperature() {
                    return Some(me);
                }
                me.shutdown();
            }
            None
        }
    }

    fn shutdown(&mut self) {
        unsafe {
            if self.started {
                let _ = (self.pm_log_stop)(self.context, self.adapter, self.device);
                self.started = false;
                self.readable = false;
            }
        }
    }

    fn restart(&mut self) {
        unsafe {
            if self.started && (self.pm_log_stop)(self.context, self.adapter, self.device) == 0 {
                self.started = false;
            }
            let mut output: AdlPmLogStartOutput = zeroed();
            if (self.pm_log_start)(
                self.context,
                self.adapter,
                &mut *self.start_input,
                &mut output,
                self.device,
            ) == 0
                && output.logging_address != 0
            {
                self.log_address = output.logging_address;
                self.readable = true;
                self.started = true;
            }
        }
    }

    // Raw PMLog sensor value by id, from the shared logging block when
    // it is readable, else from the older QueryPMLogData call.
    fn sensor_values(&mut self) -> Vec<(u16, u32)> {
        let mut out = Vec::new();
        unsafe {
            if self.readable {
                if let Some(rpm) = self.read_process_memory {
                    let mut data: AdlPmLogData = zeroed();
                    // (HANDLE)-1 is the current-process pseudo-handle.
                    let ok = rpm(
                        -1,
                        self.log_address,
                        &mut data as *mut AdlPmLogData as *mut c_void,
                        size_of::<AdlPmLogData>(),
                        null_mut(),
                    );
                    if ok != 0 {
                        for pair in data.values.chunks_exact(2) {
                            if pair[0] == 0 {
                                break;
                            }
                            out.push((pair[0] as u16, pair[1]));
                        }
                        return out;
                    }
                    // The driver dropped the block (reset/crash); do
                    // not touch that address again. Restart PMLog for
                    // a fresh block, at most every ~10 samples.
                    self.readable = false;
                }
            }
            if !self.readable {
                self.samples_since_restart_try += 1;
                if self.samples_since_restart_try >= 10 {
                    self.samples_since_restart_try = 0;
                    self.restart();
                }
            }
            if let Some(query) = self.query_data {
                let mut od8: AdlPmLogDataOutput = zeroed();
                if query(self.context, self.adapter, &mut od8) == 0 {
                    for (i, s) in od8.sensors.iter().enumerate() {
                        if s.supported != 0 {
                            out.push((i as u16, s.value as u32));
                        }
                    }
                }
            }
        }
        out
    }

    fn read(&mut self) -> SensorReading {
        let values = self.sensor_values();
        let get = |id: u16| values.iter().find(|(s, _)| *s == id).map(|(_, v)| *v);
        let temp = |id: u16| get(id).and_then(|v| sane_temp(v as f64));
        let mut out = SensorReading {
            core: temp(PMLOG_TEMP_EDGE).or_else(|| temp(PMLOG_TEMP_GFX)),
            hotspot: temp(PMLOG_TEMP_HOTSPOT),
            memory: temp(PMLOG_TEMP_MEM),
            throttle: None,
        };
        if let Some(status) = get(PMLOG_THROTTLER_STATUS) {
            out.throttle = Some(amd_throttle_label(status, &get));
        }
        out
    }
}

fn amd_throttle_label(status: u32, get: &dyn Fn(u16) -> Option<u32>) -> Option<&'static str> {
    if status == 0 {
        return None;
    }
    // The throttler-status bit meanings are not documented in the ADL
    // headers, so name the reason from the PMLOG_THROTTLER_*_PERCENTAGE
    // sensors instead: 100% means that limit is the binding one.
    // 52..=63 temperature, 64..=66 TDC (current), 67..=70 PPT (power).
    let at_limit = |ids: std::ops::RangeInclusive<u16>| {
        ids.filter_map(|id| get(id)).any(|v| v >= 100)
    };
    if at_limit(52..=63) {
        Some("Thrm")
    } else if at_limit(67..=70) {
        Some("Pwr")
    } else if at_limit(64..=66) {
        Some("Hw")
    } else {
        // Throttling, but the driver does not say why (older ADL has
        // no percentage sensors).
        Some("Lim")
    }
}

// -- Intel: IGCL power telemetry (no hotspot exists) --

type CtlInit = unsafe extern "C" fn(*mut CtlInitArgs, *mut usize) -> i32;
type CtlEnumerateDevices = unsafe extern "C" fn(usize, *mut u32, *mut usize) -> i32;
type CtlPowerTelemetryGet = unsafe extern "C" fn(usize, *mut CtlPowerTelemetry) -> i32;

#[repr(C)]
struct CtlInitArgs {
    size: u32,
    version: u8,
    app_version: u32,
    flags: u32,
    supported_version: u32,
    application_uid: [u8; 16],
}

// Layout per Intel's igcl_api.h: C bool is one byte. (The C# copy in
// LibreHardwareMonitor marshals bool as four bytes, which only shifts
// fields after the limited flags; the header is authoritative here.)
#[repr(C)]
#[derive(Clone, Copy)]
struct CtlTelemetryItem {
    supported: u8,
    units: i32,
    data_type: i32,
    // The C union is 8-byte aligned; storing it as u64 keeps the
    // field offsets identical to igcl_api.h.
    value: u64,
}

impl CtlTelemetryItem {
    fn as_f64(&self) -> Option<f64> {
        if self.supported == 0 {
            return None;
        }
        // ctl_data_type_t: 8 = float, 9 = double, others integers.
        let bytes = self.value.to_le_bytes();
        let v = match self.data_type {
            8 => f32::from_le_bytes(bytes[..4].try_into().ok()?) as f64,
            9 => f64::from_le_bytes(bytes),
            4 => i32::from_le_bytes(bytes[..4].try_into().ok()?) as f64,
            5 => u32::from_le_bytes(bytes[..4].try_into().ok()?) as f64,
            6 => i64::from_le_bytes(bytes) as f64,
            7 => self.value as f64,
            _ => return None,
        };
        Some(v)
    }
}

#[repr(C)]
struct CtlPsuInfo {
    supported: u8,
    psu_type: i32,
    energy_counter: CtlTelemetryItem,
    voltage: CtlTelemetryItem,
}

#[repr(C)]
struct CtlPowerTelemetry {
    size: u32,
    version: u8,
    time_stamp: CtlTelemetryItem,
    gpu_energy_counter: CtlTelemetryItem,
    gpu_voltage: CtlTelemetryItem,
    gpu_clock: CtlTelemetryItem,
    gpu_temperature: CtlTelemetryItem,
    global_activity: CtlTelemetryItem,
    render_compute_activity: CtlTelemetryItem,
    media_activity: CtlTelemetryItem,
    gpu_power_limited: u8,
    gpu_temperature_limited: u8,
    gpu_current_limited: u8,
    gpu_voltage_limited: u8,
    gpu_utilization_limited: u8,
    vram_energy_counter: CtlTelemetryItem,
    vram_voltage: CtlTelemetryItem,
    vram_clock: CtlTelemetryItem,
    vram_effective_clock: CtlTelemetryItem,
    vram_read_bandwidth_counter: CtlTelemetryItem,
    vram_write_bandwidth_counter: CtlTelemetryItem,
    vram_temperature: CtlTelemetryItem,
    vram_power_limited: u8,
    vram_temperature_limited: u8,
    vram_current_limited: u8,
    vram_voltage_limited: u8,
    vram_utilization_limited: u8,
    total_card_energy_counter: CtlTelemetryItem,
    psu: [CtlPsuInfo; 5],
    fan_speed: [CtlTelemetryItem; 5],
    gpu_vr_temp: CtlTelemetryItem,
    vram_vr_temp: CtlTelemetryItem,
    sa_vr_temp: CtlTelemetryItem,
    gpu_effective_clock: CtlTelemetryItem,
    gpu_over_voltage_percent: CtlTelemetryItem,
    gpu_power_percent: CtlTelemetryItem,
    gpu_temperature_percent: CtlTelemetryItem,
    vram_read_bandwidth: CtlTelemetryItem,
    vram_write_bandwidth: CtlTelemetryItem,
}

struct IntelSensors {
    device: usize,
    telemetry_get: CtlPowerTelemetryGet,
}

impl IntelSensors {
    fn init() -> Option<Self> {
        unsafe {
            let dll = load_dll("ControlLib.dll")?;
            let ctl_init: CtlInit = proc(dll, "ctlInit")?;
            let enumerate: CtlEnumerateDevices = proc(dll, "ctlEnumerateDevices")?;
            let telemetry_get: CtlPowerTelemetryGet = proc(dll, "ctlPowerTelemetryGet")?;
            let mut args: CtlInitArgs = zeroed();
            args.size = size_of::<CtlInitArgs>() as u32;
            args.version = 0;
            args.app_version = (1 << 16) | 1; // IGCL 1.1
            args.flags = 1; // CTL_INIT_FLAG_USE_LEVEL_ZERO, needed for telemetry
            let mut api = 0usize;
            if ctl_init(&mut args, &mut api) != 0 || api == 0 {
                return None;
            }
            let mut count = 0u32;
            if enumerate(api, &mut count, null_mut()) != 0 || count == 0 {
                return None;
            }
            let mut devices = vec![0usize; count.min(64) as usize];
            count = devices.len() as u32;
            if enumerate(api, &mut count, devices.as_mut_ptr()) != 0 {
                return None;
            }
            for device in devices.into_iter().take(count as usize) {
                if device == 0 {
                    continue;
                }
                let me = Self { device, telemetry_get };
                if me.read().has_temperature() {
                    return Some(me);
                }
            }
            None
        }
    }

    fn read(&self) -> SensorReading {
        let mut out = SensorReading::default();
        unsafe {
            let mut t: CtlPowerTelemetry = zeroed();
            t.size = size_of::<CtlPowerTelemetry>() as u32;
            t.version = 1;
            if (self.telemetry_get)(self.device, &mut t) != 0 {
                return out;
            }
            out.core = t.gpu_temperature.as_f64().and_then(sane_temp);
            out.memory = t.vram_temperature.as_f64().and_then(sane_temp);
            // Intel exposes no hotspot temperature.
            out.throttle = Some(if t.gpu_temperature_limited != 0 || t.vram_temperature_limited != 0 {
                Some("Thrm")
            } else if t.gpu_power_limited != 0 || t.vram_power_limited != 0 {
                Some("Pwr")
            } else if t.gpu_current_limited != 0 || t.vram_current_limited != 0 {
                Some("Hw")
            } else if t.gpu_voltage_limited != 0 || t.vram_voltage_limited != 0 {
                Some("VRel")
            } else {
                // Utilization-limited is just idle: show nothing.
                None
            });
        }
        out
    }
}

enum SensorBackend {
    Untried,
    Unavailable,
    Nvidia(NvidiaSensors),
    Amd(Box<AmdSensors>),
    Intel(IntelSensors),
}

impl SensorBackend {
    fn read(&mut self) -> SensorReading {
        match self {
            SensorBackend::Nvidia(s) => s.read(),
            SensorBackend::Amd(s) => s.read(),
            SensorBackend::Intel(s) => s.read(),
            _ => SensorReading::default(),
        }
    }

    fn shutdown(&mut self) {
        if let SensorBackend::Amd(s) = self {
            s.shutdown();
        }
    }
}

fn init_sensor_backend() -> SensorBackend {
    if let Some(s) = NvidiaSensors::init() {
        return SensorBackend::Nvidia(s);
    }
    if let Some(s) = AmdSensors::init() {
        return SensorBackend::Amd(Box::new(s));
    }
    if let Some(s) = IntelSensors::init() {
        return SensorBackend::Intel(s);
    }
    SensorBackend::Unavailable
}

fn sample_sensors(m: &mut Metrics) {
    if matches!(m.sensors, SensorBackend::Untried) {
        m.sensors = init_sensor_backend();
    }
    m.sensor_reading = m.sensors.read();
}

fn shutdown_sensors() {
    if let Ok(mut m) = METRICS.lock() {
        m.sensors.shutdown();
    }
}

// After a config reload, let a failed backend probe retry (driver
// installed, GPU appeared) instead of staying "--" until restart.
fn retry_sensors() {
    if let Ok(mut m) = METRICS.lock() {
        if matches!(m.sensors, SensorBackend::Unavailable) {
            m.sensors = SensorBackend::Untried;
        }
    }
}

// Layouts cross-checked against LibreHardwareMonitor's interop structs
// and Intel's igcl_api.h (compiled sizes: telemetry 1024 bytes, GPU
// temperature at offset 104, VRAM temperature at 352).
const _: () = {
    assert!(size_of::<NvThermalSettings>() == 68);
    assert!(size_of::<NvThermalSensors>() == 168);
    assert!(size_of::<AdlAdapterInfo>() == 1572);
    assert!(size_of::<AdlPmLogData>() == 16 + 2048 + 1024);
    assert!(size_of::<AdlPmLogDataOutput>() == 4 + 256 * 8);
    assert!(size_of::<CtlInitArgs>() == 36);
    assert!(size_of::<CtlTelemetryItem>() == 24);
    assert!(size_of::<CtlPsuInfo>() == 56);
    assert!(size_of::<CtlPowerTelemetry>() == 1024);
    assert!(std::mem::offset_of!(CtlPowerTelemetry, gpu_temperature) == 104);
    assert!(std::mem::offset_of!(CtlPowerTelemetry, vram_temperature) == 352);
    assert!(std::mem::offset_of!(CtlPowerTelemetry, gpu_power_limited) == 200);
};

fn ensure_sampled(cfg: &Config, now: u64, freq: u64) {
    let mut m = METRICS.lock().unwrap();
    if m.last_sample_qpc == 0 || now.saturating_sub(m.last_sample_qpc) >= freq {
        m.last_sample_qpc = now;
        if cfg.show_cpu {
            sample_cpu(&mut m);
        }
        if cfg.show_gpu {
            sample_gpu(&mut m);
        }
        if cfg.show_vram {
            sample_vram(&mut m);
        }
        if cfg.wants_sensors() {
            sample_sensors(&mut m);
        }
    }
}

fn vram_text(cfg: &Config, now: u64, freq: u64) -> String {
    if !cfg.show_vram {
        return String::new();
    }
    ensure_sampled(cfg, now, freq);
    let m = METRICS.lock().unwrap();
    match m.vram_gb {
        Some(v) => format!(" \u{E001} {:.1}G", v),
        None => " \u{E001} --.-G".to_string(),
    }
}

fn gpu_cpu_text(cfg: &Config, now: u64, freq: u64) -> String {
    if !cfg.show_cpu && !cfg.show_gpu && !cfg.wants_sensors() {
        return String::new();
    }
    ensure_sampled(cfg, now, freq);
    let m = METRICS.lock().unwrap();
    let mut out = String::new();
    if cfg.show_gpu {
        match m.gpu {
            Some(v) => out.push_str(&format!(" \u{E001} {:>2}%", v)),
            None => out.push_str(" \u{E001} --%"),
        }
    }
    // Temperatures and throttle reason sit between GPU% and CPU%. The
    // temperatures form one space-separated group (62° ↑71° 84°); the
    // hotspot carries an up arrow, mirroring the min FPS down arrow.
    let r = m.sensor_reading;
    let mut first_temp = true;
    for (show, value, arrow) in [
        (cfg.show_gpu_temp, r.core, ""),
        (cfg.show_hotspot_temp, r.hotspot, "\u{2191}"),
        (cfg.show_memory_temp, r.memory, ""),
    ] {
        if show {
            let lead = if first_temp { " \u{E001} " } else { " " };
            first_temp = false;
            match value {
                Some(v) => out.push_str(&format!("{lead}{arrow}{:>2}\u{00B0}", v)),
                None => out.push_str(&format!("{lead}{arrow}--\u{00B0}")),
            }
        }
    }
    if cfg.show_throttle {
        match r.throttle {
            // No limit active: show nothing at all.
            Some(None) => {}
            Some(Some(label)) => out.push_str(&format!(" \u{E001} \u{E006}{label}\u{E007}")),
            None => out.push_str(" \u{E001} \u{E006}--\u{E007}"),
        }
    }
    if cfg.show_cpu {
        match m.cpu {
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
    let mut graph_version = 0u64;
    if cfg.show_graph {
        if let Ok(mut h) = GRAPH_HISTORY.lock() {
            if h.1 == 0 || now.saturating_sub(h.1) >= freq {
                h.1 = now;
                let sample = if fresh && fps10 > 0 {
                    (fps10, MIN_TENTHS.load(Ordering::Relaxed))
                } else {
                    (0, 0)
                };
                h.0.push_back(sample);
                while h.0.len() > 90 { h.0.pop_front(); }
            }
            graph_version = h.1;
        }
    }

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
            let mut out = format!("\u{E002}{:>3}\u{E003}", (state.smooth_fps10 / 10.0).round() as u32);
            if cfg.show_min {
                let min10 = MIN_TENTHS.load(Ordering::Relaxed);
                if min10 > 0 {
                    out.push_str(&format!(" \u{E004}\u{2193}{}\u{E005}", (min10 as f32 / 10.0).round() as u32));
                } else {
                    out.push_str(" \u{E004}\u{2193}-\u{E005}");
                }
            }
            out
        } else {
            state.smooth_fps10 = 0.0;
            if cfg.show_dash { "  -".to_string() } else { String::new() }
        };
        let candidate = if candidate.is_empty() {
            candidate
        } else {
            format!("{}{}{}", candidate, vram_text(&cfg, now, freq), gpu_cpu_text(&cfg, now, freq))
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

    let (text_w, text_h, _, pad_x, pad_y) = measure_text(&cfg, &expand_separator(&text, &cfg));
    let (w, h, _) = panel_size(&cfg, text_w, text_h, pad_x, pad_y);
    let (x, y) = anchored_pos(&cfg, mon, w, h);
    let render_key = format!("{}|{:?}|{}|{}|{}|{}|{}", text, cfg, x, y, w, h, graph_version);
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
        LAST_TOPMOST_QPC.store(now, Ordering::Relaxed);
    } else if now.saturating_sub(LAST_TOPMOST_QPC.load(Ordering::Relaxed)) >= freq / 2 {
        // Re-assert topmost (at most twice a second, and only when some
        // window is actually above us): a borderless game can make itself
        // topmost when it regains the foreground (Cyberpunk 2077 does),
        // burying the overlay with nothing else to bring it back. No
        // SWP_SHOWWINDOW, so no flicker.
        unsafe {
            if GetWindow(hwnd, GW_HWNDPREV).is_ok() {
                let _ = SetWindowPos(hwnd, HWND_TOPMOST, 0, 0, 0, 0,
                    SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE | SWP_NOREDRAW);
            }
        }
        LAST_TOPMOST_QPC.store(now, Ordering::Relaxed);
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
        let autostart_flags = if autostart_enabled() { MF_STRING | MF_CHECKED } else { MF_STRING };
        let _ = AppendMenuW(menu, autostart_flags, MENU_AUTOSTART, w!("Start at logon"));
        let service_label = if service_installed() { w!("Remove service") } else { w!("Install service") };
        let _ = AppendMenuW(menu, MF_STRING, MENU_SERVICE, service_label);
        let _ = AppendMenuW(menu, MF_SEPARATOR, 0, PCWSTR::null());
        let _ = AppendMenuW(menu, MF_STRING, MENU_EXIT, w!("Exit"));
        let mut pt = POINT::default();
        let _ = GetCursorPos(&mut pt);
        let _ = SetForegroundWindow(hwnd);
        let _ = TrackPopupMenu(menu, TPM_LEFTALIGN | TPM_BOTTOMALIGN | TPM_RIGHTBUTTON, pt.x, pt.y, 0, hwnd, None);
        let _ = DestroyMenu(menu);
    }
}

// Autostart uses the per-user Run key: the entry Windows lists under
// Settings > Apps > Startup and Task Manager's Startup apps. Explorer
// launches it unelevated at logon and the overlay then requests UAC
// elevation itself, so this prompts once per logon. The StartupApproved
// value is the on/off flag Settings and Task Manager write; its first
// byte is even when enabled (0x02) and odd when disabled (0x03).
const RUN_KEY: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";
const STARTUP_APPROVED_RUN_KEY: &str =
    r"Software\Microsoft\Windows\CurrentVersion\Explorer\StartupApproved\Run";
const AUTOSTART_VALUE_NAME: &str = "bare-fps";

struct RegKey(HKEY);

impl Drop for RegKey {
    fn drop(&mut self) {
        unsafe {
            let _ = RegCloseKey(self.0);
        }
    }
}

fn open_reg_key(path: &str, access: REG_SAM_FLAGS, create: bool) -> Option<RegKey> {
    let path_w = wide(path);
    let mut key = HKEY::default();
    let result = unsafe {
        if create {
            RegCreateKeyExW(
                HKEY_CURRENT_USER,
                PCWSTR(path_w.as_ptr()),
                0,
                PCWSTR::null(),
                REG_OPTION_NON_VOLATILE,
                access,
                None,
                &mut key,
                None,
            )
        } else {
            RegOpenKeyExW(
                HKEY_CURRENT_USER,
                PCWSTR(path_w.as_ptr()),
                0,
                access,
                &mut key,
            )
        }
    };
    if result == ERROR_SUCCESS {
        Some(RegKey(key))
    } else {
        None
    }
}

fn reg_query_bytes(key: &RegKey, name: &str) -> Option<Vec<u8>> {
    let name_w = wide(name);
    let mut len: u32 = 0;
    let result = unsafe {
        RegQueryValueExW(
            key.0,
            PCWSTR(name_w.as_ptr()),
            None,
            None,
            None,
            Some(&mut len),
        )
    };
    if result != ERROR_SUCCESS || len == 0 {
        return None;
    }
    let mut buf = vec![0u8; len as usize];
    let result = unsafe {
        RegQueryValueExW(
            key.0,
            PCWSTR(name_w.as_ptr()),
            None,
            None,
            Some(buf.as_mut_ptr()),
            Some(&mut len),
        )
    };
    if result != ERROR_SUCCESS {
        return None;
    }
    buf.truncate(len as usize);
    Some(buf)
}

fn reg_set_bytes(
    key: &RegKey,
    name: &str,
    value_type: windows::Win32::System::Registry::REG_VALUE_TYPE,
    bytes: &[u8],
) -> bool {
    let name_w = wide(name);
    unsafe {
        RegSetValueExW(
            key.0,
            PCWSTR(name_w.as_ptr()),
            0,
            value_type,
            Some(bytes),
        ) == ERROR_SUCCESS
    }
}

fn reg_delete_value(key: &RegKey, name: &str) -> bool {
    let name_w = wide(name);
    let result = unsafe { RegDeleteValueW(key.0, PCWSTR(name_w.as_ptr())) };
    result == ERROR_SUCCESS || result == ERROR_FILE_NOT_FOUND
}

// Enabled only when the Run value points at this exe and Settings /
// Task Manager have not switched it off, so moving the exe or disabling
// it there shows the menu unchecked and one click turns it back on.
fn autostart_enabled() -> bool {
    let Ok(exe) = std::env::current_exe() else { return false };
    let Some(run_key) = open_reg_key(RUN_KEY, KEY_READ, false) else { return false };
    let Some(bytes) = reg_query_bytes(&run_key, AUTOSTART_VALUE_NAME) else { return false };
    let units: Vec<u16> = bytes
        .chunks_exact(2)
        .map(|c| u16::from_le_bytes([c[0], c[1]]))
        .collect();
    let command = String::from_utf16_lossy(&units);
    let command = command.trim_end_matches('\0').trim().trim_matches('"');
    if !command.eq_ignore_ascii_case(&exe.to_string_lossy()) {
        return false;
    }
    if let Some(approved_key) = open_reg_key(STARTUP_APPROVED_RUN_KEY, KEY_READ, false) {
        if let Some(flag) = reg_query_bytes(&approved_key, AUTOSTART_VALUE_NAME) {
            if flag.first().map(|b| b & 1 == 1).unwrap_or(false) {
                return false;
            }
        }
    }
    true
}

fn set_autostart(enabled: bool) -> bool {
    let Some(run_key) = open_reg_key(RUN_KEY, KEY_SET_VALUE, true) else { return false };
    let Some(approved_key) = open_reg_key(STARTUP_APPROVED_RUN_KEY, KEY_SET_VALUE, true) else {
        return false;
    };
    if enabled {
        let Ok(exe) = std::env::current_exe() else { return false };
        let command = format!("\"{}\"", exe.to_string_lossy());
        let command_w = wide(&command);
        let command_bytes: Vec<u8> = command_w.iter().flat_map(|u| u.to_le_bytes()).collect();
        // Same enabled flag Windows itself writes: 0x02 plus zero padding.
        let mut flag = [0u8; 12];
        flag[0] = 0x02;
        reg_set_bytes(&run_key, AUTOSTART_VALUE_NAME, REG_SZ, &command_bytes)
            && reg_set_bytes(&approved_key, AUTOSTART_VALUE_NAME, REG_BINARY, &flag)
    } else {
        reg_delete_value(&run_key, AUTOSTART_VALUE_NAME)
            && reg_delete_value(&approved_key, AUTOSTART_VALUE_NAME)
    }
}

fn toggle_autostart() {
    if !set_autostart(!autostart_enabled()) {
        unsafe {
            MessageBoxW(
                HWND::default(),
                w!("Failed to update the \"Start at logon\" startup entry."),
                w!("Bare FPS"),
                MB_OK | MB_ICONERROR,
            );
        }
    }
}

// ---- Service (Steam-style split) ----
//
// ETW present events need administrator rights, so the privileged half
// runs as a Windows service under LocalSystem, installed once with a
// single UAC prompt. The overlay itself stays unelevated: it autostarts
// through the Run key above (Settings > Apps > Startup), tells the
// service the foreground PID over a named pipe, and gets the FPS back.
// No UAC prompt at logon, and no scheduled task.
//
// Installing copies the exe to %ProgramFiles%\Bare FPS and points the
// service there, so a standard user cannot replace the binary a SYSTEM
// service runs. The pipe only answers "FPS for this PID", nothing else.
const SERVICE_NAME: &str = "BareFpsService";
const SERVICE_DISPLAY_NAME: &str = "Bare FPS Service";
const PIPE_NAME: &str = r"\\.\pipe\bare-fps";

struct OwnedHandle(HANDLE);

impl Drop for OwnedHandle {
    fn drop(&mut self) {
        if !self.0.is_invalid() {
            unsafe {
                let _ = CloseHandle(self.0);
            }
        }
    }
}

struct ScHandle(SC_HANDLE);

impl Drop for ScHandle {
    fn drop(&mut self) {
        if !self.0.is_invalid() {
            unsafe {
                let _ = CloseServiceHandle(self.0);
            }
        }
    }
}

fn win32_error_code(err: &windows::core::Error) -> u32 {
    // FACILITY_WIN32 HRESULTs keep the Win32 code in the low word.
    (err.code().0 as u32) & 0xffff
}

fn service_installed() -> bool {
    unsafe {
        let Ok(scm) = OpenSCManagerW(PCWSTR::null(), PCWSTR::null(), SC_MANAGER_CONNECT) else {
            return false;
        };
        let _scm = ScHandle(scm);
        let name_w = wide(SERVICE_NAME);
        match OpenServiceW(scm, PCWSTR(name_w.as_ptr()), SERVICE_QUERY_STATUS) {
            Ok(service) => {
                let _service = ScHandle(service);
                true
            }
            // Anything other than "does not exist" (e.g. access denied)
            // means the service is there.
            Err(err) => win32_error_code(&err) != ERROR_SERVICE_DOES_NOT_EXIST.0,
        }
    }
}

fn service_state(service: &ScHandle) -> Option<SERVICE_STATUS_CURRENT_STATE> {
    let mut status = SERVICE_STATUS::default();
    unsafe { QueryServiceStatus(service.0, &mut status) }
        .ok()
        .map(|_| status.dwCurrentState)
}

fn wait_service_state(service: &ScHandle, wanted: SERVICE_STATUS_CURRENT_STATE) -> bool {
    for _ in 0..50 {
        if service_state(service) == Some(wanted) {
            return true;
        }
        std::thread::sleep(std::time::Duration::from_millis(200));
    }
    service_state(service) == Some(wanted)
}

fn stop_service(service: &ScHandle) -> bool {
    if service_state(service) == Some(SERVICE_STOPPED) {
        return true;
    }
    let mut status = SERVICE_STATUS::default();
    let _ = unsafe { ControlService(service.0, SERVICE_CONTROL_STOP, &mut status) };
    wait_service_state(service, SERVICE_STOPPED)
}

fn service_install_path() -> PathBuf {
    let program_files =
        std::env::var_os("ProgramFiles").unwrap_or_else(|| r"C:\Program Files".into());
    PathBuf::from(program_files)
        .join("Bare FPS")
        .join("bare-fps.exe")
}

fn install_service_elevated() -> bool {
    unsafe {
        let Ok(scm) = OpenSCManagerW(PCWSTR::null(), PCWSTR::null(), SC_MANAGER_ALL_ACCESS)
        else {
            return false;
        };
        let _scm = ScHandle(scm);
        let name_w = wide(SERVICE_NAME);
        let existing = OpenServiceW(scm, PCWSTR(name_w.as_ptr()), SERVICE_ALL_ACCESS)
            .ok()
            .map(ScHandle);
        if let Some(service) = &existing {
            // Stop first so the installed copy can be replaced.
            if !stop_service(service) {
                return false;
            }
        }

        let dest = service_install_path();
        if let Some(dir) = dest.parent() {
            if std::fs::create_dir_all(dir).is_err() {
                return false;
            }
        }
        let Ok(current) = std::env::current_exe() else { return false };
        let same_file = current
            .to_string_lossy()
            .eq_ignore_ascii_case(&dest.to_string_lossy());
        if !same_file && std::fs::copy(&current, &dest).is_err() {
            return false;
        }

        let binary_w = wide(&format!("\"{}\" --service", dest.to_string_lossy()));
        let display_w = wide(SERVICE_DISPLAY_NAME);
        let service = match existing {
            Some(service) => {
                let changed = ChangeServiceConfigW(
                    service.0,
                    SERVICE_WIN32_OWN_PROCESS,
                    SERVICE_AUTO_START,
                    SERVICE_ERROR_NORMAL,
                    PCWSTR(binary_w.as_ptr()),
                    PCWSTR::null(),
                    None,
                    PCWSTR::null(),
                    PCWSTR::null(),
                    PCWSTR::null(),
                    PCWSTR(display_w.as_ptr()),
                );
                if changed.is_err() {
                    return false;
                }
                service
            }
            None => match CreateServiceW(
                scm,
                PCWSTR(name_w.as_ptr()),
                PCWSTR(display_w.as_ptr()),
                SERVICE_ALL_ACCESS,
                SERVICE_WIN32_OWN_PROCESS,
                SERVICE_AUTO_START,
                SERVICE_ERROR_NORMAL,
                PCWSTR(binary_w.as_ptr()),
                PCWSTR::null(),
                None,
                PCWSTR::null(),
                PCWSTR::null(),
                PCWSTR::null(),
            ) {
                Ok(service) => ScHandle(service),
                Err(_) => return false,
            },
        };

        let mut description_w = wide("Reads ETW frame events for the Bare FPS overlay.");
        let description = SERVICE_DESCRIPTIONW {
            lpDescription: PWSTR(description_w.as_mut_ptr()),
        };
        let _ = ChangeServiceConfig2W(
            service.0,
            SERVICE_CONFIG_DESCRIPTION,
            Some(&description as *const _ as *const c_void),
        );
        let mut actions = [SC_ACTION {
            Type: SC_ACTION_RESTART,
            Delay: 5000,
        }; 3];
        let failure = SERVICE_FAILURE_ACTIONSW {
            dwResetPeriod: 86400,
            lpRebootMsg: PWSTR::null(),
            lpCommand: PWSTR::null(),
            cActions: actions.len() as u32,
            lpsaActions: actions.as_mut_ptr(),
        };
        let _ = ChangeServiceConfig2W(
            service.0,
            SERVICE_CONFIG_FAILURE_ACTIONS,
            Some(&failure as *const _ as *const c_void),
        );

        if service_state(&service) != Some(SERVICE_RUNNING) {
            let _ = StartServiceW(service.0, None);
        }
        wait_service_state(&service, SERVICE_RUNNING)
    }
}

fn uninstall_service_elevated() -> bool {
    let deleted = unsafe {
        let Ok(scm) = OpenSCManagerW(PCWSTR::null(), PCWSTR::null(), SC_MANAGER_ALL_ACCESS)
        else {
            return false;
        };
        let _scm = ScHandle(scm);
        let name_w = wide(SERVICE_NAME);
        match OpenServiceW(scm, PCWSTR(name_w.as_ptr()), SERVICE_ALL_ACCESS) {
            Ok(service) => {
                let service = ScHandle(service);
                stop_service(&service) && DeleteService(service.0).is_ok()
            }
            Err(err) => win32_error_code(&err) == ERROR_SERVICE_DOES_NOT_EXIST.0,
        }
    };
    if deleted {
        let dest = service_install_path();
        let _ = std::fs::remove_file(&dest);
        if let Some(dir) = dest.parent() {
            let _ = std::fs::remove_dir(dir);
        }
    }
    deleted
}

fn relaunch_elevated_wait(arg: &str) -> Option<u32> {
    let exe = std::env::current_exe().ok()?;
    let exe_w = wide(&exe.to_string_lossy());
    let arg_w = wide(arg);
    let mut info = SHELLEXECUTEINFOW {
        cbSize: size_of::<SHELLEXECUTEINFOW>() as u32,
        fMask: SEE_MASK_NOCLOSEPROCESS,
        hwnd: HWND::default(),
        lpVerb: w!("runas"),
        lpFile: PCWSTR(exe_w.as_ptr()),
        lpParameters: PCWSTR(arg_w.as_ptr()),
        lpDirectory: PCWSTR::null(),
        nShow: SW_SHOWNORMAL.0,
        ..unsafe { zeroed() }
    };
    unsafe {
        ShellExecuteExW(&mut info).ok()?;
        if info.hProcess.is_invalid() {
            return None;
        }
        let process = OwnedHandle(info.hProcess);
        WaitForSingleObject(process.0, u32::MAX);
        let mut code = 1u32;
        GetExitCodeProcess(process.0, &mut code).ok()?;
        Some(code)
    }
}

fn install_service() -> bool {
    if unsafe { IsUserAnAdmin().as_bool() } {
        install_service_elevated()
    } else {
        relaunch_elevated_wait("--install-service") == Some(0)
    }
}

fn uninstall_service() -> bool {
    if unsafe { IsUserAnAdmin().as_bool() } {
        uninstall_service_elevated()
    } else {
        relaunch_elevated_wait("--uninstall-service") == Some(0)
    }
}

fn message_box(text: &str, error: bool) {
    let text_w = wide(text);
    unsafe {
        MessageBoxW(
            HWND::default(),
            PCWSTR(text_w.as_ptr()),
            w!("Bare FPS"),
            if error { MB_OK | MB_ICONERROR } else { MB_OK },
        );
    }
}

fn toggle_service() {
    if service_installed() {
        if uninstall_service() {
            set_autostart(false);
            message_box("Bare FPS service removed.", false);
        } else {
            message_box("Failed to remove the Bare FPS service.", true);
        }
    } else if install_service() {
        set_autostart(true);
        message_box(
            "Bare FPS service installed and running.\nStart at logon is on; no UAC prompt at logon.",
            false,
        );
    } else {
        message_box("Failed to install the Bare FPS service.", true);
    }
}

// Named-pipe IPC: the overlay sends a foreground PID (u32 LE) and the
// service answers FPS tenths, last-frame age in ms and min FPS
// tenths (three u32 LE). Older services
// answer only the first two; the overlay accepts either length.
fn pipe_security_attributes() -> Option<(SECURITY_ATTRIBUTES, PSECURITY_DESCRIPTOR)> {
    // SYSTEM and Administrators full control; authenticated users may
    // read/write, which is all the overlay needs to ask for an FPS.
    let sddl = w!("D:P(A;;GA;;;SY)(A;;GA;;;BA)(A;;GRGW;;;AU)");
    let mut descriptor = PSECURITY_DESCRIPTOR::default();
    unsafe {
        ConvertStringSecurityDescriptorToSecurityDescriptorW(
            sddl,
            SDDL_REVISION_1,
            &mut descriptor,
            None,
        )
        .ok()?;
    }
    let attrs = SECURITY_ATTRIBUTES {
        nLength: size_of::<SECURITY_ATTRIBUTES>() as u32,
        lpSecurityDescriptor: descriptor.0,
        bInheritHandle: BOOL(0),
    };
    Some((attrs, descriptor))
}

fn serve_pipe_client(handle: HANDLE) {
    let _handle = OwnedHandle(handle);
    let mut request = [0u8; 4];
    let mut read = 0u32;
    let read_ok = unsafe {
        ReadFile(handle, Some(&mut request), Some(&mut read), None).is_ok() && read == 4
    };
    if !read_ok {
        unsafe {
            let _ = DisconnectNamedPipe(handle);
        }
        return;
    }
    let pid = u32::from_le_bytes(request);
    if pid != 0 && TARGET_PID.swap(pid, Ordering::Relaxed) != pid {
        FPS_TENTHS.store(0, Ordering::Relaxed);
        MIN_TENTHS.store(0, Ordering::Relaxed);
        LAST_FRAME_QPC.store(0, Ordering::Relaxed);
        if let Ok(mut c) = counter().lock() {
            *c = Counter::default();
        }
    }
    let freq = QPC_FREQ.load(Ordering::Relaxed).max(1);
    let last = LAST_FRAME_QPC.load(Ordering::Relaxed);
    let age_ms = if last == 0 {
        u32::MAX
    } else {
        ((qpc_now().saturating_sub(last)) as u128 * 1000 / freq as u128).min(u32::MAX as u128)
            as u32
    };
    let mut response = [0u8; 12];
    response[..4].copy_from_slice(&FPS_TENTHS.load(Ordering::Relaxed).to_le_bytes());
    response[4..8].copy_from_slice(&age_ms.to_le_bytes());
    response[8..].copy_from_slice(&MIN_TENTHS.load(Ordering::Relaxed).to_le_bytes());
    let mut written = 0u32;
    unsafe {
        let _ = WriteFile(handle, Some(&response), Some(&mut written), None);
        let _ = DisconnectNamedPipe(handle);
    }
}

fn pipe_server_loop() {
    let name_w = wide(PIPE_NAME);
    loop {
        let Some((attrs, descriptor)) = pipe_security_attributes() else {
            std::thread::sleep(std::time::Duration::from_secs(1));
            continue;
        };
        let handle = unsafe {
            CreateNamedPipeW(
                PCWSTR(name_w.as_ptr()),
                PIPE_ACCESS_DUPLEX,
                PIPE_TYPE_BYTE | PIPE_READMODE_BYTE | PIPE_WAIT,
                PIPE_UNLIMITED_INSTANCES,
                64,
                64,
                0,
                Some(&attrs),
            )
        };
        unsafe {
            let _ = LocalFree(HLOCAL(descriptor.0));
        }
        if handle.is_invalid() {
            std::thread::sleep(std::time::Duration::from_secs(1));
            continue;
        }
        // Blocks until a client connects; ERROR_PIPE_CONNECTED also means
        // a client is already there.
        let connected = unsafe { ConnectNamedPipe(handle, None) };
        if connected.is_ok()
            || unsafe { GetLastError() } == windows::Win32::Foundation::ERROR_PIPE_CONNECTED
        {
            // HANDLE is not Send; pass the raw value to the worker thread.
            let raw = handle.0 as usize;
            std::thread::spawn(move || serve_pipe_client(HANDLE(raw as *mut c_void)));
        } else {
            let _handle = OwnedHandle(handle);
            std::thread::sleep(std::time::Duration::from_millis(100));
        }
    }
}

fn query_service_fps(pid: u32) -> Option<(u32, u32, u32)> {
    let name_w = wide(PIPE_NAME);
    let handle = unsafe {
        match CreateFileW(
            PCWSTR(name_w.as_ptr()),
            (FILE_GENERIC_READ | FILE_GENERIC_WRITE).0,
            FILE_SHARE_READ | FILE_SHARE_WRITE,
            None,
            OPEN_EXISTING,
            FILE_ATTRIBUTE_NORMAL,
            None,
        ) {
            Ok(handle) => handle,
            Err(err) if win32_error_code(&err) == ERROR_PIPE_BUSY.0 => {
                let _ = WaitNamedPipeW(PCWSTR(name_w.as_ptr()), 100);
                CreateFileW(
                    PCWSTR(name_w.as_ptr()),
                    (FILE_GENERIC_READ | FILE_GENERIC_WRITE).0,
                    FILE_SHARE_READ | FILE_SHARE_WRITE,
                    None,
                    OPEN_EXISTING,
                    FILE_ATTRIBUTE_NORMAL,
                    None,
                )
                .ok()?
            }
            Err(_) => return None,
        }
    };
    let _handle = OwnedHandle(handle);
    let mut written = 0u32;
    unsafe {
        WriteFile(handle, Some(&pid.to_le_bytes()), Some(&mut written), None).ok()?;
    }
    if written != 4 {
        return None;
    }
    let mut response = [0u8; 12];
    let mut read = 0u32;
    unsafe {
        ReadFile(handle, Some(&mut response), Some(&mut read), None).ok()?;
    }
    if read != 8 && read != 12 {
        return None;
    }
    let word = |i: usize| -> u32 {
        if (read as usize) >= i + 4 {
            u32::from_le_bytes(response[i..i + 4].try_into().unwrap())
        } else {
            0
        }
    };
    Some((word(0), word(4), word(8)))
}

// Overlay side: poll the service for the foreground PID's FPS and publish
// it where update_overlay already reads it.
fn fps_client_loop() {
    loop {
        let pid = TARGET_PID.load(Ordering::Relaxed);
        let mut delay_ms = 200;
        if pid != 0 {
            match query_service_fps(pid) {
                Some((fps10, age_ms, min10)) => {
                    FPS_TENTHS.store(fps10, Ordering::Relaxed);
                    MIN_TENTHS.store(min10, Ordering::Relaxed);
                    if age_ms == u32::MAX {
                        LAST_FRAME_QPC.store(0, Ordering::Relaxed);
                    } else {
                        let freq = QPC_FREQ.load(Ordering::Relaxed).max(1);
                        let age_ticks = freq * age_ms as u64 / 1000;
                        LAST_FRAME_QPC
                            .store(qpc_now().saturating_sub(age_ticks), Ordering::Relaxed);
                    }
                }
                // Service not installed or not running yet; retry slower.
                None => delay_ms = 1000,
            }
        }
        std::thread::sleep(std::time::Duration::from_millis(delay_ms));
    }
}

static SERVICE_STATUS_HANDLE_RAW: AtomicUsize = AtomicUsize::new(0);
static SERVICE_STOP_EVENT_RAW: AtomicUsize = AtomicUsize::new(0);
static SERVICE_CHECKPOINT: AtomicU32 = AtomicU32::new(0);

fn report_service_status(state: SERVICE_STATUS_CURRENT_STATE, exit_code: u32) {
    let raw = SERVICE_STATUS_HANDLE_RAW.load(Ordering::Relaxed);
    if raw == 0 {
        return;
    }
    let pending = state == SERVICE_START_PENDING || state == SERVICE_STOP_PENDING;
    let status = SERVICE_STATUS {
        dwServiceType: SERVICE_WIN32_OWN_PROCESS,
        dwCurrentState: state,
        dwControlsAccepted: if state == SERVICE_RUNNING {
            SERVICE_ACCEPT_STOP | SERVICE_ACCEPT_SHUTDOWN
        } else {
            0
        },
        dwWin32ExitCode: exit_code,
        dwServiceSpecificExitCode: 0,
        dwCheckPoint: if pending {
            SERVICE_CHECKPOINT.fetch_add(1, Ordering::Relaxed) + 1
        } else {
            0
        },
        dwWaitHint: if pending { 5000 } else { 0 },
    };
    unsafe {
        let _ = SetServiceStatus(
            SERVICE_STATUS_HANDLE(raw as *mut c_void),
            &status,
        );
    }
}

unsafe extern "system" fn service_control_handler(
    control: u32,
    _event_type: u32,
    _event_data: *mut c_void,
    _context: *mut c_void,
) -> u32 {
    match control {
        SERVICE_CONTROL_STOP | SERVICE_CONTROL_SHUTDOWN => {
            report_service_status(SERVICE_STOP_PENDING, 0);
            let raw = SERVICE_STOP_EVENT_RAW.load(Ordering::Relaxed);
            if raw != 0 {
                unsafe {
                    let _ = SetEvent(HANDLE(raw as *mut c_void));
                }
            }
            0
        }
        SERVICE_CONTROL_INTERROGATE => 0,
        _ => 120, // ERROR_CALL_NOT_IMPLEMENTED
    }
}

unsafe extern "system" fn service_main(_argc: u32, _argv: *mut PWSTR) {
    let name_w = wide(SERVICE_NAME);
    let Ok(status_handle) = (unsafe {
        RegisterServiceCtrlHandlerExW(
            PCWSTR(name_w.as_ptr()),
            Some(service_control_handler),
            None,
        )
    }) else {
        return;
    };
    SERVICE_STATUS_HANDLE_RAW.store(status_handle.0 as usize, Ordering::Relaxed);
    report_service_status(SERVICE_START_PENDING, 0);

    let Ok(stop_event) = (unsafe { CreateEventW(None, BOOL(1), BOOL(0), PCWSTR::null()) })
    else {
        report_service_status(SERVICE_STOPPED, 1);
        return;
    };
    SERVICE_STOP_EVENT_RAW.store(stop_event.0 as usize, Ordering::Relaxed);
    let _stop_event = OwnedHandle(stop_event);

    let mut freq = 0i64;
    unsafe {
        let _ = QueryPerformanceFrequency(&mut freq);
    }
    QPC_FREQ.store(freq.max(1) as u64, Ordering::Relaxed);

    match EtwSession::start() {
        Ok(session) => {
            shutdown_sensors();
            if let Ok(mut s) = etw_session().lock() {
                *s = Some(session);
            }
        }
        Err(code) => {
            report_service_status(SERVICE_STOPPED, code);
            return;
        }
    }

    std::thread::spawn(pipe_server_loop);
    report_service_status(SERVICE_RUNNING, 0);

    unsafe {
        WaitForSingleObject(stop_event, u32::MAX);
    }
    if let Ok(mut s) = etw_session().lock() {
        if let Some(mut session) = s.take() {
            session.stop();
        }
    }
    report_service_status(SERVICE_STOPPED, 0);
}

fn run_service() -> i32 {
    let mut name_w = wide(SERVICE_NAME);
    let table = [
        SERVICE_TABLE_ENTRYW {
            lpServiceName: PWSTR(name_w.as_mut_ptr()),
            lpServiceProc: Some(service_main),
        },
        SERVICE_TABLE_ENTRYW {
            lpServiceName: PWSTR::null(),
            lpServiceProc: None,
        },
    ];
    match unsafe { StartServiceCtrlDispatcherW(table.as_ptr()) } {
        Ok(()) => 0,
        Err(err) => win32_error_code(&err) as i32,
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
    if msg != 0 && msg == TASKBAR_CREATED.load(Ordering::Relaxed) {
        let data = tray_data(hwnd);
        let _ = Shell_NotifyIconW(NIM_ADD, &data);
        return LRESULT(0);
    }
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
                    retry_sensors();
                    if let Ok(mut t) = LAST_RENDER_KEY.lock() { t.clear(); }
                    if let Ok(mut p) = LAST_RECT.lock() { *p = (i32::MIN, i32::MIN, 0, 0); }
                    update_overlay(hwnd);
                }
                MENU_OPEN_CONFIG => open_config(),
                MENU_AUTOSTART => toggle_autostart(),
                MENU_SERVICE => toggle_service(),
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
            shutdown_sensors();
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
    let mut info = SHELLEXECUTEINFOW {
        cbSize: size_of::<SHELLEXECUTEINFOW>() as u32,
        fMask: 0,
        hwnd: HWND::default(),
        lpVerb: w!("runas"),
        lpFile: PCWSTR(exe_w.as_ptr()),
        lpParameters: PCWSTR::null(),
        lpDirectory: PCWSTR::null(),
        nShow: SW_SHOWNORMAL.0,
        ..unsafe { zeroed() }
    };
    unsafe { ShellExecuteExW(&mut info).is_ok() }
}

fn main() {
    // One exe, three modes: the overlay (no arguments), the ETW service
    // (--service, run by the Service Control Manager as LocalSystem),
    // and service install/uninstall (--install-service /
    // --uninstall-service, elevated once through UAC).
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.iter().any(|a| a == "--service") {
        std::process::exit(run_service());
    }
    if args.iter().any(|a| a == "--install-service") {
        std::process::exit(if install_service() { 0 } else { 1 });
    }
    if args.iter().any(|a| a == "--uninstall-service") {
        std::process::exit(if uninstall_service() { 0 } else { 1 });
    }

    unsafe {
        let _ = SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
    }
    // Elevated, the overlay reads ETW itself. Unelevated with the service
    // installed, the service reads ETW for it. Unelevated without the
    // service, relaunch elevated (the pre-service behavior; silent when
    // UAC is off, one prompt otherwise). If the user declines, keep
    // running unelevated: CPU/GPU still show, FPS shows "-".
    if !unsafe { IsUserAnAdmin().as_bool() } && !service_installed() && relaunch_elevated() {
        return;
    }
    let mutex = unsafe { CreateMutexW(None, BOOL(0), w!("Local\\BareFps")) };
    if unsafe { GetLastError() } == ERROR_ALREADY_EXISTS { return; }
    let mutex = mutex.ok();

    let mut freq = 0i64;
    unsafe { let _ = QueryPerformanceFrequency(&mut freq); }
    QPC_FREQ.store(freq.max(1) as u64, Ordering::Relaxed);
    let _ = config();
    let local_etw = unsafe { IsUserAnAdmin().as_bool() }
        && match EtwSession::start() {
            Ok(session) => {
                shutdown_sensors();
            if let Ok(mut s) = etw_session().lock() {
                    *s = Some(session);
                }
                true
            }
            Err(_) => false,
        };
    if !local_etw {
        std::thread::spawn(fps_client_loop);
    }

    unsafe {
        TASKBAR_CREATED.store(RegisterWindowMessageW(w!("TaskbarCreated")), Ordering::Relaxed);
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
