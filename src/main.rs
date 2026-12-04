// TrayPulse: two tray icons, CPU and memory, each a bar filled to the current
// usage. Hovering an icon shows the percentage. Right-click → Quit.
// Plain Win32 calls only, so the binary stays small and idle cost stays near zero.
#![windows_subsystem = "windows"]

use std::cell::Cell;
use std::mem::{size_of, zeroed};
use std::ptr::{null, null_mut};

use windows_sys::Win32::Foundation::{
  GetLastError, ERROR_ALREADY_EXISTS, FILETIME, HWND, LPARAM, LRESULT, POINT, WPARAM,
};
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::System::SystemInformation::{GlobalMemoryStatusEx, MEMORYSTATUSEX};
use windows_sys::Win32::System::Threading::{CreateMutexW, GetSystemTimes};
use windows_sys::Win32::UI::Shell::{
  Shell_NotifyIconW, NIF_ICON, NIF_MESSAGE, NIF_TIP, NIM_ADD, NIM_DELETE, NIM_MODIFY,
  NOTIFYICONDATAW,
};
use windows_sys::Win32::UI::WindowsAndMessaging::*;

const CPU_ID: u32 = 1;
const MEM_ID: u32 = 2;
const WM_TRAY: u32 = WM_APP + 1;
const TIMER_ID: usize = 1;
const REFRESH_MS: u32 = 1000;
const QUIT_CMD: usize = 1;
// Icon colours as BGRA.
const CPU_COLOR: [u8; 4] = [80, 175, 76, 255];
const MEM_COLOR: [u8; 4] = [243, 150, 33, 255];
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

/// A vertical bar filled from the bottom to `percent`, sized for the tray.
fn bar_icon(percent: u32, color: [u8; 4]) -> HICON {
  let size = match unsafe { GetSystemMetrics(SM_CXSMICON) } {
    s if s > 2 => s as usize,
    _ => 16,
  };
  let inner = size - 2;
  let filled_from = 1 + inner - inner * percent.min(100) as usize / 100;
  let mut pixels = Vec::with_capacity(size * size * 4);
  for y in 0..size {
    for x in 0..size {
      let pixel = if x == 0 || y == 0 || x == size - 1 || y == size - 1 {
        BORDER
      } else if y >= filled_from {
        color
      } else {
        EMPTY
      };
      pixels.extend_from_slice(&pixel);
    }
  }
  // AND mask all zero: every pixel opaque. Rows are padded to 16 bits.
  let mask = vec![0u8; size.div_ceil(16) * 2 * size];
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

fn notify_data(hwnd: HWND, id: u32) -> NOTIFYICONDATAW {
  let mut data: NOTIFYICONDATAW = unsafe { zeroed() };
  data.cbSize = size_of::<NOTIFYICONDATAW>() as u32;
  data.hWnd = hwnd;
  data.uID = id;
  data
}

fn show(hwnd: HWND, id: u32, action: u32, label: &str, percent: u32, color: [u8; 4]) {
  let mut data = notify_data(hwnd, id);
  data.uFlags = NIF_ICON | NIF_TIP | NIF_MESSAGE;
  data.uCallbackMessage = WM_TRAY;
  data.hIcon = bar_icon(percent, color);
  let tip: Vec<u16> = format!("{label} {percent}%").encode_utf16().collect();
  data.szTip[..tip.len()].copy_from_slice(&tip);
  unsafe {
    Shell_NotifyIconW(action, &data);
    DestroyIcon(data.hIcon); // the shell keeps its own copy
  }
}

fn refresh(hwnd: HWND) {
  let cpu = cpu_percent();
  if SHOWN_CPU.replace(cpu) != cpu {
    show(hwnd, CPU_ID, NIM_MODIFY, "CPU", cpu, CPU_COLOR);
  }
  let mem = mem_percent();
  if SHOWN_MEM.replace(mem) != mem {
    show(hwnd, MEM_ID, NIM_MODIFY, "Memory", mem, MEM_COLOR);
  }
}

fn add_icons(hwnd: HWND) {
  show(hwnd, MEM_ID, NIM_ADD, "Memory", 0, MEM_COLOR);
  show(hwnd, CPU_ID, NIM_ADD, "CPU", 0, CPU_COLOR);
  SHOWN_CPU.set(u32::MAX);
  SHOWN_MEM.set(u32::MAX);
  refresh(hwnd);
}

fn show_menu(hwnd: HWND) {
  unsafe {
    let menu = CreatePopupMenu();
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

unsafe extern "system" fn window_proc(hwnd: HWND, msg: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
  match msg {
    WM_TIMER => refresh(hwnd),
    WM_TRAY if (lparam as u32 & 0xFFFF) == WM_RBUTTONUP => show_menu(hwnd),
    WM_DESTROY => {
      Shell_NotifyIconW(NIM_DELETE, &notify_data(hwnd, CPU_ID));
      Shell_NotifyIconW(NIM_DELETE, &notify_data(hwnd, MEM_ID));
      PostQuitMessage(0);
    }
    // Explorer restarted: the tray is new and empty.
    m if m == TASKBAR_CREATED.get() => add_icons(hwnd),
    _ => return DefWindowProcW(hwnd, msg, wparam, lparam),
  }
  0
}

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
