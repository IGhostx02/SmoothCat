#![windows_subsystem = "windows"]

mod appicon;
mod engine;
mod traymenu;
mod ui;
mod update;

use eframe::egui::{self, Color32, Stroke, Vec2};
use engine::{Config, Settings, CONFIG, LAST_APP};
use std::path::PathBuf;
use tray_icon::{Icon, MouseButton, MouseButtonState, TrayIcon, TrayIconBuilder, TrayIconEvent};
use windows_sys::Win32::UI::WindowsAndMessaging::{FindWindowW, SetForegroundWindow, ShowWindow, SW_HIDE, SW_RESTORE, SW_SHOW};
use winreg::{enums::HKEY_CURRENT_USER, RegKey};

const TITLE: &str = "SmoothCat";
const RUN_KEY: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";
const APP_NAME: &str = "SmoothCat";

// ---------- persistence ----------

fn config_path() -> PathBuf {
    PathBuf::from(std::env::var("APPDATA").unwrap_or_default()).join("smooth-scroll").join("config.json")
}

fn load() -> Config {
    // Tolerate a UTF-8 BOM (Notepad / PowerShell 5 add one); serde_json rejects it.
    std::fs::read_to_string(config_path())
        .ok()
        .and_then(|s| serde_json::from_str(s.trim_start_matches('\u{feff}')).ok())
        .unwrap_or_default()
}

fn save(c: &Config) {
    let p = config_path();
    std::fs::create_dir_all(p.parent().unwrap()).ok();
    std::fs::write(p, serde_json::to_string_pretty(c).unwrap()).ok();
}

// Autostart is a Task Scheduler logon task, not the registry Run list: Windows skips the
// Run list for the built-in Administrator account (and some other setups), tasks always run.

fn schtasks(args: &[&str]) -> bool {
    use std::os::windows::process::CommandExt;
    std::process::Command::new("schtasks.exe")
        .args(args)
        .creation_flags(0x0800_0000) // CREATE_NO_WINDOW
        .output()
        .is_ok_and(|o| o.status.success())
}

fn run_entry() -> bool {
    RegKey::predef(HKEY_CURRENT_USER).open_subkey(RUN_KEY).and_then(|k| k.get_value::<String, _>(APP_NAME)).is_ok()
}

fn autostart() -> bool {
    schtasks(&["/query", "/tn", APP_NAME]) || run_entry()
}

fn xml_escape(s: &str) -> String {
    s.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;").replace('"', "&quot;")
}

fn set_autostart(on: bool) {
    // Clear the Run-list entry either way; the logon task below is preferred.
    if let Ok(key) = RegKey::predef(HKEY_CURRENT_USER).open_subkey_with_flags(RUN_KEY, winreg::enums::KEY_SET_VALUE) {
        key.delete_value(APP_NAME).ok();
    }
    if !on {
        schtasks(&["/delete", "/tn", APP_NAME, "/f"]);
        return;
    }
    let exe = std::env::current_exe().unwrap_or_default();
    // HighestAvailable lets the hook reach admin windows, but registering it needs an
    // elevated process on a normal UAC account; fall back to a plain task, then the Run list.
    for level in ["HighestAvailable", "LeastPrivilege"] {
        if create_task(&exe, level) {
            return;
        }
    }
    engine::log("could not create the logon task; using the Run list");
    if let Ok((key, _)) = RegKey::predef(HKEY_CURRENT_USER).create_subkey(RUN_KEY) {
        key.set_value(APP_NAME, &format!("\"{}\" --minimized", exe.display())).ok();
    }
}

fn create_task(exe: &std::path::Path, level: &str) -> bool {
    let user = format!("{}\\{}", std::env::var("USERDOMAIN").unwrap_or_default(), std::env::var("USERNAME").unwrap_or_default());
    // Defaults of a plain `schtasks /create` would kill it after 3 days and skip it on battery.
    let xml = format!(
        r#"<?xml version="1.0" encoding="UTF-16"?>
<Task version="1.2" xmlns="http://schemas.microsoft.com/windows/2004/02/mit/task">
  <Triggers><LogonTrigger><Enabled>true</Enabled><UserId>{user}</UserId></LogonTrigger></Triggers>
  <Principals><Principal id="Author"><UserId>{user}</UserId><LogonType>InteractiveToken</LogonType><RunLevel>{level}</RunLevel></Principal></Principals>
  <Settings>
    <MultipleInstancesPolicy>IgnoreNew</MultipleInstancesPolicy>
    <DisallowStartIfOnBatteries>false</DisallowStartIfOnBatteries>
    <StopIfGoingOnBatteries>false</StopIfGoingOnBatteries>
    <ExecutionTimeLimit>PT0S</ExecutionTimeLimit>
    <Priority>4</Priority>
  </Settings>
  <Actions Context="Author"><Exec><Command>{exe}</Command><Arguments>--minimized</Arguments></Exec></Actions>
</Task>"#,
        user = xml_escape(&user),
        exe = xml_escape(&exe.display().to_string()),
    );
    // schtasks wants UTF-16 LE with a BOM.
    let mut bytes = vec![0xFF, 0xFE];
    bytes.extend(xml.encode_utf16().flat_map(|u| u.to_le_bytes()));
    let file = std::env::temp_dir().join("smoothcat-task.xml");
    let ok = std::fs::write(&file, bytes).is_ok() && schtasks(&["/create", "/tn", APP_NAME, "/xml", &file.display().to_string(), "/f"]);
    std::fs::remove_file(&file).ok();
    engine::log(&format!("logon task ({level}): {ok}"));
    ok
}


// ---------- window show/hide (Win32, works while egui is asleep) ----------

fn show_window(show: bool, ctx: &egui::Context) {
    let title: Vec<u16> = TITLE.encode_utf16().chain([0]).collect();
    unsafe {
        let hwnd = FindWindowW(std::ptr::null(), title.as_ptr());
        if hwnd.is_null() {
            return;
        }
        if show {
            ShowWindow(hwnd, SW_SHOW);
            ShowWindow(hwnd, SW_RESTORE);
            SetForegroundWindow(hwnd);
        } else {
            ShowWindow(hwnd, SW_HIDE);
        }
    }
    ctx.request_repaint();
}

/// Runs 4 times a second. On screen: refresh the window every 500 ms ("last scrolled in", hotkey state).
/// Hidden or minimized: keep it asleep.
///
/// Windows never sends WM_PAINT to a hidden window, but eframe 0.29 polls without pause until a
/// requested repaint arrives: closed to the tray, that burned a whole CPU core. When the hidden
/// window's thread is spinning, hand it that WM_PAINT so it goes back to sleep.
/// `busy`: the thread's CPU time at the last call. Drop the WM_PAINT part once eframe handles hidden windows.
/// `ticks`: calls since it was hidden (after 2 s its memory goes back to Windows); -1/-2 while on screen.
fn window_heartbeat(busy: &mut u64, ticks: &mut i32) {
    use windows_sys::Win32::Foundation::{CloseHandle, FILETIME};
    use windows_sys::Win32::System::Threading::{GetCurrentProcess, GetCurrentProcessId, GetThreadTimes, OpenThread, SetProcessWorkingSetSize, THREAD_QUERY_LIMITED_INFORMATION};
    use windows_sys::Win32::UI::WindowsAndMessaging::{GetWindowThreadProcessId, IsIconic, IsWindowVisible, PostMessageW, WM_PAINT};
    let title: Vec<u16> = TITLE.encode_utf16().chain([0]).collect();
    unsafe {
        let hwnd = FindWindowW(std::ptr::null(), title.as_ptr());
        let mut pid = 0;
        let tid = GetWindowThreadProcessId(hwnd, &mut pid);
        if tid == 0 || pid != GetCurrentProcessId() {
            return;
        }
        if IsWindowVisible(hwnd) != 0 && IsIconic(hwnd) == 0 {
            *ticks = if *ticks == -1 { -2 } else { -1 };
            if let (-1, Some(ctx)) = (*ticks, update::CTX.get()) {
                ctx.request_repaint();
            }
            return;
        }
        *ticks = (*ticks).max(0).saturating_add(1);
        if *ticks == 8 {
            SetProcessWorkingSetSize(GetCurrentProcess(), usize::MAX, usize::MAX);
        }
        let h = OpenThread(THREAD_QUERY_LIMITED_INFORMATION, 0, tid);
        if h.is_null() {
            return;
        }
        let mut t: [FILETIME; 4] = std::mem::zeroed(); // created, exited, kernel, user
        let [c, e, k, u] = &mut t;
        let ok = GetThreadTimes(h, c, e, k, u) != 0;
        CloseHandle(h);
        if !ok {
            return;
        }
        let total: u64 = [t[2], t[3]].iter().map(|f| (f.dwHighDateTime as u64) << 32 | f.dwLowDateTime as u64).sum();
        // 100 ns units: more than 60 ms of work in the last 250 ms
        if total.saturating_sub(std::mem::replace(busy, total)) > 600_000 {
            PostMessageW(hwnd, WM_PAINT, 0, 0);
        }
    }
}

// ---------- tray ----------

// Raw RGBA made by assets/make_icons.py: the cat-head icon for the tray (it reads at 16 px),
// the detailed scrollbar cat for the window/taskbar.
fn tray_icon_image() -> Icon {
    Icon::from_rgba(include_bytes!("../assets/tray.rgba").to_vec(), 32, 32).expect("icon")
}

fn window_icon() -> egui::IconData {
    egui::IconData { rgba: include_bytes!("../assets/window.rgba").to_vec(), width: 256, height: 256 }
}

/// At login the app can start before the taskbar exists; adding a tray icon then fails.
fn wait_for_taskbar() {
    let class: Vec<u16> = "Shell_TrayWnd".encode_utf16().chain([0]).collect();
    for _ in 0..120 {
        if !unsafe { FindWindowW(class.as_ptr(), std::ptr::null()) }.is_null() {
            return;
        }
        std::thread::sleep(std::time::Duration::from_millis(500));
    }
    engine::log("taskbar not found after 60 s");
}

// ---------- on/off hotkey ----------

use std::sync::atomic::{AtomicBool, AtomicU32, Ordering::Relaxed};
use windows_sys::Win32::UI::Input::KeyboardAndMouse::{MOD_ALT, MOD_CONTROL, MOD_SHIFT};
static HOTKEY_TID: AtomicU32 = AtomicU32::new(0);
static HOTKEY_OK: AtomicBool = AtomicBool::new(true);
static HOTKEY_PAUSED: AtomicBool = AtomicBool::new(false); // while the settings window records a new one

fn hotkey_label([mods, vk]: [u32; 2]) -> String {
    if vk == 0 {
        return "None".into();
    }
    let mut s = String::new();
    for (m, name) in [(MOD_CONTROL, "Ctrl+"), (MOD_ALT, "Alt+"), (MOD_SHIFT, "Shift+")] {
        if mods & m != 0 {
            s += name;
        }
    }
    match vk {
        0x70..=0x87 => s + &format!("F{}", vk - 0x6F),
        _ => s + &(vk as u8 as char).to_string(),
    }
}

/// egui key -> Windows virtual key; letters, digits and F1-F24 only.
fn key_vk(k: egui::Key) -> Option<u32> {
    let n = k.name();
    match n.as_bytes() {
        [c] if c.is_ascii_alphanumeric() => Some(c.to_ascii_uppercase() as u32),
        [b'F', rest @ ..] => std::str::from_utf8(rest).ok()?.parse::<u32>().ok().filter(|n| (1..=24).contains(n)).map(|n| 0x6F + n),
        _ => None,
    }
}

/// Tell the hotkey thread to re-read the config (new key, or paused while recording).
fn rearm_hotkey() {
    unsafe { windows_sys::Win32::UI::WindowsAndMessaging::PostThreadMessageW(HOTKEY_TID.load(Relaxed), 0x8000 /* WM_APP */, 0, 0) };
}

/// The configured hotkey flips the master switch from anywhere; a high/low beep says which way.
fn hotkey_thread() {
    use windows_sys::Win32::UI::Input::KeyboardAndMouse::{RegisterHotKey, UnregisterHotKey, MOD_NOREPEAT};
    use windows_sys::Win32::UI::WindowsAndMessaging::{GetMessageW, PeekMessageW, MSG, PM_NOREMOVE, WM_HOTKEY};
    std::thread::spawn(|| unsafe {
        let mut msg: MSG = std::mem::zeroed();
        PeekMessageW(&mut msg, std::ptr::null_mut(), 0, 0, PM_NOREMOVE); // create the queue before anyone posts
        HOTKEY_TID.store(windows_sys::Win32::System::Threading::GetCurrentThreadId(), Relaxed);
        let arm = || {
            UnregisterHotKey(std::ptr::null_mut(), 1);
            let [mods, vk] = CONFIG.read().unwrap().hotkey;
            if vk != 0 && !HOTKEY_PAUSED.load(Relaxed) {
                let ok = RegisterHotKey(std::ptr::null_mut(), 1, mods | MOD_NOREPEAT, vk) != 0;
                HOTKEY_OK.store(ok, Relaxed);
                if !ok {
                    engine::log(&format!("{} is taken by another app", hotkey_label([mods, vk])));
                }
            }
        };
        arm();
        while GetMessageW(&mut msg, std::ptr::null_mut(), 0, 0) > 0 {
            if msg.message == 0x8000 {
                arm();
            } else if msg.message == WM_HOTKEY {
                // silent on purpose: the header and tray menu show the state
                let mut cfg = CONFIG.write().unwrap();
                cfg.enabled = !cfg.enabled;
                save(&cfg);
            }
        }
    });
}

/// Flips smoothing for one app by saving a profile for it (overrides game detection too).
/// The last app scrolled in, never SmoothCat itself: scrolling our own window keeps the app
/// before it (so "Disable for…" and "Last scrolled in" point at something useful).
pub(crate) fn last_app() -> (String, bool) {
    static OTHER: std::sync::Mutex<(String, bool)> = std::sync::Mutex::new((String::new(), false));
    static ME: std::sync::OnceLock<String> = std::sync::OnceLock::new();
    let me = ME.get_or_init(|| {
        std::env::current_exe().ok().and_then(|p| p.file_name().map(|n| n.to_string_lossy().to_lowercase())).unwrap_or_default()
    });
    let now = LAST_APP.lock().unwrap().clone();
    let mut other = OTHER.lock().unwrap();
    if !now.0.is_empty() && !now.0.eq_ignore_ascii_case(me) {
        *other = now;
    }
    other.clone()
}

fn toggle_app((exe, game): (String, bool)) {
    if exe.is_empty() {
        return;
    }
    let mut cfg = CONFIG.write().unwrap();
    let s = cfg.profile(&exe, game);
    cfg.apps.insert(exe, Settings { enabled: !s.enabled, ..s });
    save(&cfg);
}

fn build_tray(ctx: &egui::Context) -> Option<TrayIcon> {
    // Left click opens the settings; right click opens our own menu (traymenu.rs).
    let c = ctx.clone();
    TrayIconEvent::set_event_handler(Some(move |e: TrayIconEvent| {
        if let TrayIconEvent::Click { button, button_state: MouseButtonState::Up, .. } = e {
            match button {
                MouseButton::Left => show_window(true, &c),
                MouseButton::Right => traymenu::open(&c),
                _ => {}
            }
        }
    }));

    // The notification area can lag behind the taskbar window at login: retry for ~10 s.
    for attempt in 1..=10 {
        match TrayIconBuilder::new().with_tooltip(TITLE).with_icon(tray_icon_image()).build() {
            Ok(tray) => return Some(tray),
            Err(e) => {
                engine::log(&format!("tray icon attempt {attempt} failed: {e}"));
                std::thread::sleep(std::time::Duration::from_secs(1));
            }
        }
    }
    None
}

// ---------- app ----------

fn main() -> eframe::Result {
    // One instance only: two hooks would smooth every scroll twice.
    let after_update = std::env::args().any(|a| a == "--after-update");
    unsafe {
        use windows_sys::Win32::Foundation::{GetLastError, ERROR_ALREADY_EXISTS};
        let name: Vec<u16> = "SmoothCat.single".encode_utf16().chain([0]).collect();
        // right after an update the old copy is still closing: wait up to ~10 s for it to let go
        let tries = if after_update { 50 } else { 1 };
        for i in 1..=tries {
            let h = windows_sys::Win32::System::Threading::CreateMutexW(std::ptr::null(), 0, name.as_ptr());
            if GetLastError() != ERROR_ALREADY_EXISTS || i == tries {
                break;
            }
            windows_sys::Win32::Foundation::CloseHandle(h);
            std::thread::sleep(std::time::Duration::from_millis(200));
        }
        if GetLastError() == ERROR_ALREADY_EXISTS {
            show_window(true, &egui::Context::default()); // bring the running one forward
            return Ok(());
        }
    }
    // No console in a windows-subsystem app: record crashes where we can read them later.
    std::panic::set_hook(Box::new(|info| engine::log(&format!("CRASH: {info}"))));
    // Opened by hand: show the window. Started at sign-in (--minimized): wait in the tray.
    let minimized = std::env::args().any(|a| a == "--minimized");
    engine::log("started (in tray)");

    *CONFIG.write().unwrap() = load();
    engine::start(); // smoothing works from here on, even if the UI below fails
    update::clean_up();
    update::auto_loop();
    hotkey_thread();
    // keep last_app() current while the window is closed (it is only read on demand otherwise)
    std::thread::spawn(|| {
        let (mut busy, mut ticks) = (0, 0);
        loop {
            last_app();
            window_heartbeat(&mut busy, &mut ticks);
            std::thread::sleep(std::time::Duration::from_millis(250));
        }
    });
    wait_for_taskbar();

    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_inner_size([480.0, 720.0 + ui::TB])
            .with_resizable(false)
            .with_decorations(false) // our own title bar (ui.rs title_bar)
            .with_maximize_button(false)
            .with_visible(false)
            .with_icon(window_icon())
            .with_title(TITLE),
        ..Default::default()
    };
    let result = eframe::run_native(
        TITLE,
        options,
        Box::new(|cc| {
            let tray = build_tray(&cc.egui_ctx);
            if tray.is_none() {
                engine::log("no tray icon; showing the window instead");
                show_window(true, &cc.egui_ctx); // never leave it running invisibly with no way in
            }
            let start_hidden = if tray.is_some() && minimized && !after_update { 2 } else { 0 };
            Ok(Box::new(ui::App::new(cc, tray, start_hidden)))
        }),
    );
    if let Err(e) = &result {
        engine::log(&format!("window failed to start: {e}"));
    }
    result
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn hotkey_names() {
        assert_eq!(hotkey_label(Config::DEFAULT.hotkey), "Ctrl+Alt+Z");
        assert_eq!(hotkey_label([MOD_ALT | MOD_SHIFT, 0x70 + 4]), "Alt+Shift+F5");
        assert_eq!(hotkey_label([0, 0]), "None");
        assert_eq!(key_vk(egui::Key::Z), Some(b'Z' as u32));
        assert_eq!(key_vk(egui::Key::Num7), Some(b'7' as u32));
        assert_eq!(key_vk(egui::Key::F12), Some(0x7B));
        assert_eq!(key_vk(egui::Key::Escape), None);
    }
}
