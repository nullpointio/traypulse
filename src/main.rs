// TrayPulse: two tray icons, memory and CPU, each a bar filled to the current
// usage and coloured by its level. Hovering an icon shows the percentage.
// Right-click → Quit.
// Plain Win32 calls only, so the binary stays small and idle cost stays near zero.
#![windows_subsystem = "windows"]
// The preview build replaces main, which leaves the tray loop unused.
#![cfg_attr(feature = "preview", allow(dead_code, unused_imports))]

#[cfg(feature = "preview")]
mod preview;

use std::cell::Cell;
use std::mem::{size_of, zeroed};
use std::ptr::{null, null_mut};

use windows_sys::core::GUID;
use windows_sys::Win32::Foundation::{
  GetLastError, ERROR_ALREADY_EXISTS, FILETIME, HWND, LPARAM, LRESULT, POINT, WPARAM,
};
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::System::SystemInformation::{GlobalMemoryStatusEx, MEMORYSTATUSEX};
use windows_sys::Win32::System::Threading::{CreateMutexW, GetSystemTimes};
use windows_sys::Win32::UI::Shell::{
  ShellExecuteW, Shell_NotifyIconW, NIF_GUID, NIF_ICON, NIF_MESSAGE, NIF_TIP, NIM_ADD, NIM_DELETE,
  NIM_MODIFY, NOTIFYICONDATAW,
};
use windows_sys::Win32::UI::WindowsAndMessaging::*;

// Fixed icon identities, so Windows treats each icon as the same one across
// restarts and keeps the order the user set by dragging. Windows ties a GUID to
// the exe path it was first used from: a moved exe needs new GUIDs.
const MEM_GUID: GUID = GUID::from_u128(0x74ddad81_dfad_4c7e_aecb_c1adf8542fb5);
const CPU_GUID: GUID = GUID::from_u128(0x59b1c229_db68_4131_89ea_72fb40a8b130);
const WM_TRAY: u32 = WM_APP + 1;
const TIMER_ID: usize = 1;
const REFRESH_MS: u32 = 250;
const QUIT_CMD: usize = 1;
const VERSION: &str = env!("CARGO_PKG_VERSION");
// Colours as BGRA, from calm to busy.
const TEAL: [u8; 4] = [154, 166, 38, 255];
const GREEN: [u8; 4] = [71, 160, 67, 255];
const LIME: [u8; 4] = [51, 202, 192, 255];
const YELLOW: [u8; 4] = [53, 216, 253, 255];
const AMBER: [u8; 4] = [0, 179, 255, 255];
const ORANGE: [u8; 4] = [30, 81, 244, 255];
const RED: [u8; 4] = [53, 57, 229, 255];
// An icon takes the colour of the first level its percentage is below.
// Both icons share one table, so a colour means the same percentage on each.
const LEVELS: &[(u32, [u8; 4])] = &[
  (25, TEAL),
  (50, GREEN),
  (60, LIME),
  (70, YELLOW),
  (80, AMBER),
  (90, ORANGE),
  (u32::MAX, RED),
];
// Below this percentage both icons stretch their fill, so low values stay visible.
const STRETCH_BELOW: f32 = 25.0;
const BORDER: [u8; 4] = [200, 200, 200, 255];
const EMPTY: [u8; 4] = [40, 40, 40, 255];

thread_local! {
  static PREV_IDLE: Cell<u64> = const { Cell::new(0) };
  static PREV_TOTAL: Cell<u64> = const { Cell::new(0) };
  static SHOWN_CPU: Cell<u32> = const { Cell::new(u32::MAX) };
  static SHOWN_MEM: Cell<u32> = const { Cell::new(u32::MAX) };
  static TASKBAR_CREATED: Cell<u32> = const { Cell::new(0) };
}

fn wide(text: &str) -> Vec<u16> {
  text.encode_utf16().chain(Some(0)).collect()
}

fn ticks(time: FILETIME) -> u64 {
  (u64::from(time.dwHighDateTime) << 32) | u64::from(time.dwLowDateTime)
}

/// CPU busy share since the previous call, 0–100.
fn cpu_percent() -> u32 {
  let (mut idle, mut kernel, mut user) = unsafe { (zeroed(), zeroed(), zeroed()) };
  unsafe { GetSystemTimes(&mut idle, &mut kernel, &mut user) };
  let idle = ticks(idle);
  let total = ticks(kernel) + ticks(user); // kernel time includes idle time
  let idle_delta = idle.saturating_sub(PREV_IDLE.replace(idle));
  let total_delta = total.saturating_sub(PREV_TOTAL.replace(total));
  if total_delta == 0 {
    return 0;
  }
  (total_delta.saturating_sub(idle_delta) * 100 / total_delta) as u32
}

fn mem_percent() -> u32 {
  let mut status: MEMORYSTATUSEX = unsafe { zeroed() };
  status.dwLength = size_of::<MEMORYSTATUSEX>() as u32;
  unsafe { GlobalMemoryStatusEx(&mut status) };
  status.dwMemoryLoad
}

fn level_color(percent: u32, levels: &[(u32, [u8; 4])]) -> [u8; 4] {
  levels
    .iter()
    .find(|(below, _)| percent < *below)
    .map_or(RED, |level| level.1)
}

type Levels = [(u32, [u8; 4])];

/// Square tray icon size in pixels for the current display scale.
fn tray_size() -> usize {
  match unsafe { GetSystemMetrics(SM_CXSMICON) } {
    s if s > 2 => s as usize,
    _ => 16,
  }
}

/// Builds an icon from a pixel function; `None` is a transparent pixel.
fn make_icon(size: usize, pixel: impl Fn(usize, usize) -> Option<[u8; 4]>) -> HICON {
  let stride = size.div_ceil(16) * 2; // AND-mask rows are padded to 16 bits
  let mut pixels = Vec::with_capacity(size * size * 4);
  let mut mask = vec![0u8; stride * size];
  for y in 0..size {
    for x in 0..size {
      match pixel(x, y) {
        Some(color) => pixels.extend_from_slice(&color),
        None => {
          pixels.extend_from_slice(&[0, 0, 0, 0]);
          mask[y * stride + x / 8] |= 0x80 >> (x % 8);
        }
      }
    }
  }
  unsafe {
    CreateIcon(
      GetModuleHandleW(null()),
      size as i32,
      size as i32,
      1,
      32,
      mask.as_ptr(),
      pixels.as_ptr(),
    )
  }
}

/// The share of an icon to fill, 0.0–1.0. True from `STRETCH_BELOW` up. Below
/// it, a log curve spreads 0–25% over the same quarter of the icon, so 1% and 5%
/// look different, and meets the true scale at 25%.
fn fill_share(percent: u32) -> f32 {
  let p = percent.min(100) as f32;
  let shown = if p >= STRETCH_BELOW {
    p
  } else {
    STRETCH_BELOW * (1.0 + p).ln() / (1.0 + STRETCH_BELOW).ln()
  };
  shown / 100.0
}

/// An outlined bar filled from the bottom to `fill_share`, coloured by its level;
/// the unfilled part is transparent. A partly covered top row gets partial
/// alpha, so steps smaller than a pixel still show.
fn bar_icon(percent: u32, levels: &Levels) -> HICON {
  let size = tray_size();
  let filled = (size - 2) as f32 * fill_share(percent);
  let color = level_color(percent, levels);
  make_icon(size, |x, y| {
    if x == 0 || y == 0 || x == size - 1 || y == size - 1 {
      return Some(BORDER);
    }
    let row_from_bottom = (size - 2 - y) as f32;
    let coverage = (filled - row_from_bottom).clamp(0.0, 1.0);
    let alpha = (coverage * 255.0).round() as u8;
    (alpha > 0).then_some([color[0], color[1], color[2], alpha])
  })
}

/// A pie: a circle filled clockwise from 12 o'clock to `fill_share`, coloured by its level.
/// No outline. Each pixel averages a 4×4 grid of samples, so the edge and the wedge are smooth.
fn pie_icon(percent: u32, levels: &Levels) -> HICON {
  const GRID: usize = 4;
  let size = tray_size();
  let center = (size as f32 - 1.0) / 2.0;
  let radius = size as f32 / 2.0;
  let filled_angle = fill_share(percent) * std::f32::consts::TAU;
  let color = level_color(percent, levels);
  let sample = |px: f32, py: f32| -> Option<[u8; 4]> {
    let (dx, dy) = (px - center, py - center);
    let distance = (dx * dx + dy * dy).sqrt();
    if distance > radius {
      None
    } else if dx.atan2(-dy).rem_euclid(std::f32::consts::TAU) < filled_angle {
      Some(color)
    } else {
      Some(EMPTY)
    }
  };
  make_icon(size, |x, y| {
    let (mut sum, mut inside) = ([0u32; 3], 0u32);
    for sy in 0..GRID {
      for sx in 0..GRID {
        let offset = |s: usize| (s as f32 + 0.5) / GRID as f32 - 0.5;
        if let Some(c) = sample(x as f32 + offset(sx), y as f32 + offset(sy)) {
          (0..3).for_each(|i| sum[i] += u32::from(c[i]));
          inside += 1;
        }
      }
    }
    if inside == 0 {
      return None;
    }
    let channel = |i: usize| (sum[i] / inside) as u8;
    let alpha = (255 * inside / (GRID * GRID) as u32) as u8;
    Some([channel(0), channel(1), channel(2), alpha])
  })
}

fn notify_data(hwnd: HWND, guid: GUID) -> NOTIFYICONDATAW {
  let mut data: NOTIFYICONDATAW = unsafe { zeroed() };
  data.cbSize = size_of::<NOTIFYICONDATAW>() as u32;
  data.hWnd = hwnd;
  data.uFlags = NIF_GUID;
  data.guidItem = guid;
  data
}

/// One tray icon: its identity, tooltip label, level table and shape.
struct Gauge {
  guid: GUID,
  label: &'static str,
  levels: &'static Levels,
  draw: fn(u32, &Levels) -> HICON,
}

const MEM: Gauge = Gauge {
  guid: MEM_GUID,
  label: "Memory",
  levels: LEVELS,
  draw: pie_icon,
};
const CPU: Gauge = Gauge {
  guid: CPU_GUID,
  label: "CPU",
  levels: LEVELS,
  draw: bar_icon,
};

fn show(hwnd: HWND, gauge: &Gauge, action: u32, percent: u32) {
  let mut data = notify_data(hwnd, gauge.guid);
  data.uFlags |= NIF_ICON | NIF_TIP | NIF_MESSAGE;
  data.uCallbackMessage = WM_TRAY;
  data.hIcon = (gauge.draw)(percent, gauge.levels);
  let label = gauge.label;
  let tip: Vec<u16> = format!("{label} {percent}%").encode_utf16().collect();
  data.szTip[..tip.len()].copy_from_slice(&tip);
  unsafe {
    Shell_NotifyIconW(action, &data);
    DestroyIcon(data.hIcon); // the shell keeps its own copy
  }
}

fn refresh(hwnd: HWND) {
  let mem = mem_percent();
  if SHOWN_MEM.replace(mem) != mem {
    show(hwnd, &MEM, NIM_MODIFY, mem);
  }
  let cpu = cpu_percent();
  if SHOWN_CPU.replace(cpu) != cpu {
    show(hwnd, &CPU, NIM_MODIFY, cpu);
  }
}

fn add_icons(hwnd: HWND) {
  // A crashed run can leave its icons behind, and adding a GUID that is
  // already in the tray fails: remove any first.
  for gauge in [&MEM, &CPU] {
    unsafe { Shell_NotifyIconW(NIM_DELETE, &notify_data(hwnd, gauge.guid)) };
  }
  show(hwnd, &MEM, NIM_ADD, 0);
  show(hwnd, &CPU, NIM_ADD, 0);
  SHOWN_MEM.set(u32::MAX);
  SHOWN_CPU.set(u32::MAX);
  refresh(hwnd);
}

fn show_menu(hwnd: HWND) {
  unsafe {
    let menu = CreatePopupMenu();
    // The running version, greyed out: information, not a command.
    let version = wide(&format!("TrayPulse {VERSION}"));
    AppendMenuW(menu, MF_STRING | MF_GRAYED, 0, version.as_ptr());
    AppendMenuW(menu, MF_SEPARATOR, 0, null());
    let label = wide("Quit TrayPulse");
    AppendMenuW(menu, MF_STRING, QUIT_CMD, label.as_ptr());
    let mut point: POINT = zeroed();
    GetCursorPos(&mut point);
    SetForegroundWindow(hwnd);
    let command = TrackPopupMenu(
      menu,
      TPM_RETURNCMD | TPM_RIGHTBUTTON,
      point.x,
      point.y,
      0,
      hwnd,
      null(),
    );
    DestroyMenu(menu);
    if command as usize == QUIT_CMD {
      DestroyWindow(hwnd);
    }
  }
}

/// Brings an open Task Manager to the front, showing it if it is hidden or
/// minimized, or starts it when none is open.
fn open_task_manager(hwnd: HWND) {
  unsafe {
    let window = FindWindowW(wide("TaskManagerWindow").as_ptr(), null());
    if window.is_null() {
      let task_manager = wide("taskmgr.exe");
      ShellExecuteW(
        hwnd,
        null(),
        task_manager.as_ptr(),
        null(),
        null(),
        SW_SHOWNORMAL,
      );
    } else {
      if IsWindowVisible(window) == 0 {
        ShowWindow(window, SW_SHOW); // hidden, e.g. by "Hide when minimized"
      }
      if IsIconic(window) != 0 {
        ShowWindow(window, SW_RESTORE);
      }
      SetForegroundWindow(window);
    }
  }
}

unsafe extern "system" fn window_proc(
  hwnd: HWND,
  msg: u32,
  wparam: WPARAM,
  lparam: LPARAM,
) -> LRESULT {
  match msg {
    WM_TIMER => refresh(hwnd),
    WM_TRAY if (lparam as u32 & 0xFFFF) == WM_RBUTTONUP => show_menu(hwnd),
    WM_TRAY if (lparam as u32 & 0xFFFF) == WM_LBUTTONUP => open_task_manager(hwnd),
    WM_DESTROY => {
      Shell_NotifyIconW(NIM_DELETE, &notify_data(hwnd, MEM_GUID));
      Shell_NotifyIconW(NIM_DELETE, &notify_data(hwnd, CPU_GUID));
      PostQuitMessage(0);
    }
    // Explorer restarted: the tray is new and empty.
    m if m == TASKBAR_CREATED.get() => add_icons(hwnd),
    _ => return DefWindowProcW(hwnd, msg, wparam, lparam),
  }
  0
}

#[cfg(feature = "preview")]
fn main() {
  preview::run();
}

#[cfg(not(feature = "preview"))]
fn main() {
  unsafe {
    // One instance per user session: a second start finds the mutex and exits.
    // The handle is never closed; Windows releases it when the process ends.
    CreateMutexW(null(), 0, wide("Local\\TrayPulse").as_ptr());
    if GetLastError() == ERROR_ALREADY_EXISTS {
      return;
    }
    let instance = GetModuleHandleW(null());
    let class_name = wide("TrayPulse");
    let mut class: WNDCLASSW = zeroed();
    class.lpfnWndProc = Some(window_proc);
    class.hInstance = instance;
    class.lpszClassName = class_name.as_ptr();
    RegisterClassW(&class);
    // A hidden top-level window: it gets tray callbacks and the TaskbarCreated broadcast.
    let hwnd = CreateWindowExW(
      0,
      class_name.as_ptr(),
      class_name.as_ptr(),
      0,
      0,
      0,
      0,
      0,
      null_mut(),
      null_mut(),
      instance,
      null(),
    );
    TASKBAR_CREATED.set(RegisterWindowMessageW(wide("TaskbarCreated").as_ptr()));
    cpu_percent(); // first sample sets the baseline
    add_icons(hwnd);
    SetTimer(hwnd, TIMER_ID, REFRESH_MS, None);

    let mut msg: MSG = zeroed();
    while GetMessageW(&mut msg, null_mut(), 0, 0) > 0 {
      DispatchMessageW(&msg);
    }
  }
}
