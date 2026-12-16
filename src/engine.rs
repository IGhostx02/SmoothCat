//! Global wheel hook + smooth-scroll animator.
//! The hook swallows real wheel events and hands them to an animator thread,
//! which re-injects the same total distance as many tiny wheel events over time.

use serde::{Deserialize, Serialize};
use std::sync::mpsc::{channel, Receiver, Sender};
use std::collections::BTreeMap;
use std::sync::atomic::{AtomicU32, Ordering::Relaxed};
use std::sync::{Mutex, OnceLock, RwLock};
use windows_sys::Win32::System::SystemInformation::GetTickCount;
use windows_sys::Win32::System::Threading::GetCurrentThreadId;
use std::time::{Duration, Instant};
use windows_sys::Win32::Foundation::{CloseHandle, POINT};
use windows_sys::Win32::System::Threading::{
    OpenProcess, QueryFullProcessImageNameW, PROCESS_NAME_WIN32, PROCESS_QUERY_LIMITED_INFORMATION,
};
use windows_sys::Win32::UI::Input::KeyboardAndMouse::*;
use windows_sys::Win32::UI::WindowsAndMessaging::*;

#[derive(Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    pub enabled: bool,
    pub step_size: f32,       // px per notch (120 = one native notch)
    pub animation_ms: f32,
    pub accel_delta_ms: f32,  // notches closer than this accelerate
    pub accel_max: f32,
    pub tail_head_ratio: f32, // ease-out exponent: bigger = longer glide
    pub easing: bool,
    pub shift_horizontal: bool,
    pub horizontal_smooth: bool,
    pub reverse: bool,
}

impl Settings {
    pub const DEFAULT: Settings = Settings {
        enabled: true,
        step_size: 120.0,
        animation_ms: 320.0,
        accel_delta_ms: 70.0,
        accel_max: 7.0,
        tail_head_ratio: 3.0,
        easing: true,
        shift_horizontal: true,
        horizontal_smooth: true,
        reverse: false,
    };
}

impl Default for Settings {
    fn default() -> Self {
        Self::DEFAULT
    }
}

/// Everything saved to disk: master switch, default profile, per-app overrides (key = "chrome.exe").
#[derive(Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Config {
    pub enabled: bool,
    pub pause_games: bool,
    pub hotkey: [u32; 2], // on/off hotkey: [MOD_* flags, virtual key]; key 0 = none
    pub def: Settings,
    pub apps: BTreeMap<String, Settings>,
}

impl Config {
    pub const DEFAULT: Config = Config { enabled: true, pause_games: true, hotkey: [0x2 | 0x1, b'Z' as u32] /* Ctrl+Alt+Z */, def: Settings::DEFAULT, apps: BTreeMap::new() };

    /// `game`: the exe runs from a game folder (see `path_is_game`).
    pub fn profile(&self, exe: &str, game: bool) -> Settings {
        match self.apps.get(exe) {
            Some(s) => *s,
            // Media players and games treat every wheel message as one step (volume, weapon),
            // so ~66 smoothed messages per notch overshoot wildly. Pass through unless the
            // user made a profile for them.
            None if exe.starts_with("potplayer") || (self.pause_games && game) => Settings { enabled: false, ..self.def },
            None => self.def,
        }
    }
}

/// Install folders that only hold games (lowercase). Matched on the folder, not on fullscreen,
/// so it works in windowed mode and never hits a fullscreen browser. ponytail: hard-coded; a game elsewhere gets "Disable for x.exe" from the tray.
const GAME_DIRS: &[&str] = &[
    "\\steamapps\\", "\\epic games\\", "\\xboxgames\\", "\\riot games\\", "\\ea games\\",
    "\\origin games\\", "\\ubisoft game launcher\\games\\", "\\gog galaxy\\games\\",
    "\\rockstar games\\", "\\games\\",
];

pub fn path_is_game(path: &str) -> bool {
    let p = path.to_lowercase();
    GAME_DIRS.iter().any(|d| p.contains(d))
}

impl Default for Config {
    fn default() -> Self {
        Self::DEFAULT
    }
}

pub static CONFIG: RwLock<Config> = RwLock::new(Config::DEFAULT);
/// Exe name of the last window the user wheeled over (shown in the UI for quick "add profile").
pub static LAST_APP: Mutex<(String, bool)> = Mutex::new((String::new(), false)); // (exe, from a game folder)
type Event = (f32, bool, Settings, Instant); // (wheel delta, horizontal, profile, arrival time)
static TX: OnceLock<Sender<Event>> = OnceLock::new();

pub fn start() {
    let (tx, rx) = channel();
    TX.set(tx).ok();
    // Stay responsive under CPU load (a laggy LL hook stalls the whole mouse).
    unsafe {
        windows_sys::Win32::System::Threading::SetPriorityClass(
            windows_sys::Win32::System::Threading::GetCurrentProcess(),
            windows_sys::Win32::System::Threading::ABOVE_NORMAL_PRIORITY_CLASS,
        )
    };
    std::thread::spawn(move || animate(rx));
    std::thread::spawn(|| unsafe {
        HOOK_TID.store(GetCurrentThreadId(), Relaxed);
        SEEN_TICK.store(GetTickCount(), Relaxed);
        let install = || SetWindowsHookExW(WH_MOUSE_LL, Some(hook), std::ptr::null_mut(), 0);
        let mut h = install();
        let mut msg: MSG = std::mem::zeroed();
        while GetMessageW(&mut msg, std::ptr::null_mut(), 0, 0) > 0 {
            if msg.message == WM_APP {
                UnhookWindowsHookEx(h);
                h = install();
                log("mouse hook was dropped by Windows; reinstalled");
            }
        }
    });
    std::thread::spawn(watchdog);
}

// ---------- hook watchdog ----------
// Windows silently removes a low-level hook that ever answers too slowly (e.g. during a
// system stall). Symptom: the cursor moves but our hook stops being called. Then reinstall.

static HOOK_TID: AtomicU32 = AtomicU32::new(0);
static SEEN_TICK: AtomicU32 = AtomicU32::new(0); // last time the hook ran

fn watchdog() {
    // Compare the cursor only with itself a second ago (never with hook coordinates:
    // on a scaled 4K screen the two can be in different units and always "differ").
    let mut prev: Option<(i32, i32)> = None;
    loop {
        std::thread::sleep(Duration::from_secs(1));
        unsafe {
            let mut p: POINT = std::mem::zeroed();
            if GetCursorPos(&mut p) == 0 {
                prev = None; // secure desktop (lock screen / UAC): nothing to check
                continue;
            }
            let moved = prev.is_some_and(|q| q != (p.x, p.y));
            prev = Some((p.x, p.y));
            // The mouse moved within the last second, so the hook must have run in it.
            if moved && GetTickCount().wrapping_sub(SEEN_TICK.load(Relaxed)) > 1500 {
                PostThreadMessageW(HOOK_TID.load(Relaxed), WM_APP, 0, 0);
            }
        }
    }
}

/// Appends a timestamped line to %APPDATA%\smooth-scroll\log.txt.
pub fn log(line: &str) {
    use std::io::Write;
    let dir = std::path::PathBuf::from(std::env::var("APPDATA").unwrap_or_default()).join("smooth-scroll");
    std::fs::create_dir_all(&dir).ok();
    let secs = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0);
    if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(dir.join("log.txt")) {
        writeln!(f, "[unix {secs}] {line}").ok();
    }
}

/// Lowercase exe name ("chrome.exe") of the window under `pt`; cached per pid.
/// Also says whether it runs from a game folder (checked per process, not per name:
/// a "launcher.exe" in a game folder must not pause every other launcher.exe).
fn exe_under(pt: POINT) -> (String, bool) {
    static CACHE: Mutex<(u32, String, bool)> = Mutex::new((0, String::new(), false));
    unsafe {
        let mut pid = 0;
        GetWindowThreadProcessId(WindowFromPoint(pt), &mut pid);
        let mut c = CACHE.lock().unwrap();
        if c.0 != pid {
            let (mut name, mut game) = (String::new(), false);
            let h = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid);
            if !h.is_null() {
                let mut buf = [0u16; 1024];
                let mut len = buf.len() as u32;
                if QueryFullProcessImageNameW(h, PROCESS_NAME_WIN32, buf.as_mut_ptr(), &mut len) != 0 {
                    let path = String::from_utf16_lossy(&buf[..len as usize]);
                    name = path.rsplit('\\').next().unwrap_or("").to_lowercase();
                    game = path_is_game(&path);
                }
                CloseHandle(h);
            }
            *c = (pid, name, game);
        }
        (c.1.clone(), c.2)
    }
}

fn key_down(vk: VIRTUAL_KEY) -> bool {
    unsafe { GetAsyncKeyState(vk as i32) < 0 }
}

unsafe extern "system" fn hook(code: i32, wparam: usize, lparam: isize) -> isize {
    let msg = wparam as u32;
    if code == HC_ACTION as i32 {
        SEEN_TICK.store(GetTickCount(), Relaxed); // watchdog heartbeat
        #[cfg(feature = "stalltest")]
        if (*(lparam as *const MSLLHOOKSTRUCT)).dwExtraInfo == 0x5354_4C4C {
            std::thread::sleep(Duration::from_millis(1500)); // simulate a hung hook (Windows drops it)
        }
    }
    // Tilt-wheel (WM_MOUSEHWHEEL) passes through untouched.
    if code == HC_ACTION as i32 && msg == WM_MOUSEWHEEL {
        let info = &*(lparam as *const MSLLHOOKSTRUCT);
        let raw = (info.mouseData >> 16) as i16;
        // Skip our own injected events, Ctrl+wheel (zoom must stay notch-based),
        // and non-notch deltas (touchpads, hi-res wheels are already smooth).
        // examples/measure.rs tags its test notches so they count as real input.
        let real = info.flags & LLMHF_INJECTED == 0 || info.dwExtraInfo == 0x5353_5253;
        let ours = real && raw % 120 == 0 && !key_down(VK_CONTROL);
        let (exe, game) = if ours { exe_under(info.pt) } else { (String::new(), false) };
        let (on, s) = {
            let cfg = CONFIG.read().unwrap();
            (cfg.enabled, cfg.profile(&exe, game))
        };
        if ours {
            *LAST_APP.lock().unwrap() = (exe, game);
        }
        if ours && on && s.enabled {
            let mut delta = raw as f32;
            let mut horiz = false;
            if s.shift_horizontal && key_down(VK_SHIFT) {
                horiz = true;
                delta = -delta; // wheel down -> scroll right
            }
            if s.reverse {
                delta = -delta;
            }
            if !horiz || s.horizontal_smooth {
                if let Some(tx) = TX.get() {
                    tx.send((delta, horiz, s, Instant::now())).ok();
                    return 1; // swallow the real notch
                }
            }
        }
    }
    CallNextHookEx(std::ptr::null_mut(), code, wparam, lparam)
}

struct Segment {
    start: Instant,
    total: f32,
    done: f32,
    horiz: bool,
    s: Settings,
}

/// "Pulse" curve (pulseScale = tail to head ratio): slow head, long exponential tail.
fn pulse_raw(x: f32, scale: f32) -> f32 {
    let x = x * scale;
    if x < 1.0 {
        x - (1.0 - (-x).exp())
    } else {
        let start = (-1f32).exp();
        start + (1.0 - (-(x - 1.0)).exp()) * (1.0 - start)
    }
}

/// Fraction of a segment's distance covered at normalized time t.
pub fn ease(t: f32, s: &Settings) -> f32 {
    let t = t.clamp(0.0, 1.0);
    if !s.easing {
        return t;
    }
    let scale = s.tail_head_ratio.max(0.1);
    pulse_raw(t, scale) / pulse_raw(1.0, scale)
}

/// Speed multiplier for a notch arriving `elapsed_ms` after the previous one.
pub fn accel(elapsed_ms: f32, s: &Settings) -> f32 {
    if elapsed_ms >= s.accel_delta_ms {
        return 1.0;
    }
    ((1.0 + s.accel_delta_ms / elapsed_ms.max(1.0)) / 2.0).clamp(1.0, s.accel_max.max(1.0))
}

// ---------- refresh-rate sync ----------
// One scroll step per display refresh: at 240 Hz that's a step
// every 4.17 ms, at 60 Hz every 16.7 ms. A fixed timer drifts against the screen and gives
// frames with 0 or 2 steps (visible micro-stutter). Uses the GDI kernel-thunk vblank wait.

#[repr(C)]
struct OpenAdapterFromHdc {
    hdc: windows_sys::Win32::Graphics::Gdi::HDC,
    h_adapter: u32,
    luid: [u32; 2],
    vid_pn_source_id: u32,
}

#[repr(C)]
struct WaitForVblank {
    h_adapter: u32,
    h_device: u32,
    vid_pn_source_id: u32,
}

#[link(name = "gdi32")]
extern "system" {
    fn D3DKMTOpenAdapterFromHdc(p: *mut OpenAdapterFromHdc) -> i32;
    fn D3DKMTWaitForVerticalBlankEvent(p: *const WaitForVblank) -> i32;
}

/// Waits on the vblank of the monitor under the cursor (picked once per scroll burst).
struct Vsync {
    // device name -> (adapter, output). ponytail: adapters stay open; a handful of monitors at most.
    cache: Vec<(Vec<u16>, u32, u32)>,
    current: Option<(u32, u32)>,
}

impl Vsync {
    fn pick_monitor(&mut self) {
        use windows_sys::Win32::Graphics::Gdi::*;
        unsafe {
            let mut p: POINT = std::mem::zeroed();
            GetCursorPos(&mut p);
            let mut mi: MONITORINFOEXW = std::mem::zeroed();
            mi.monitorInfo.cbSize = std::mem::size_of::<MONITORINFOEXW>() as u32;
            if GetMonitorInfoW(MonitorFromPoint(p, MONITOR_DEFAULTTONEAREST), &mut mi as *mut _ as *mut MONITORINFO) == 0 {
                self.current = None;
                return;
            }
            let dev = mi.szDevice.to_vec();
            if let Some(&(_, a, s)) = self.cache.iter().find(|c| c.0 == dev) {
                self.current = Some((a, s));
                return;
            }
            let hdc = CreateDCW(dev.as_ptr(), dev.as_ptr(), std::ptr::null(), std::ptr::null());
            let mut o = OpenAdapterFromHdc { hdc, h_adapter: 0, luid: [0; 2], vid_pn_source_id: 0 };
            let ok = !hdc.is_null() && D3DKMTOpenAdapterFromHdc(&mut o) == 0;
            if !hdc.is_null() {
                DeleteDC(hdc);
            }
            self.current = ok.then_some((o.h_adapter, o.vid_pn_source_id));
            if ok {
                self.cache.push((dev, o.h_adapter, o.vid_pn_source_id));
            }
        }
    }

    fn wait(&self) {
        if let Some((a, s)) = self.current {
            let w = WaitForVblank { h_adapter: a, h_device: 0, vid_pn_source_id: s };
            if unsafe { D3DKMTWaitForVerticalBlankEvent(&w) } == 0 {
                return;
            }
        }
        std::thread::sleep(Duration::from_millis(4)); // fallback: no vblank available
    }
}

fn animate(rx: Receiver<Event>) {
    let mut segs: Vec<Segment> = Vec::new();
    let mut last = [(Instant::now(), 0f32); 2]; // per axis: last notch time, direction
    let mut rest = [0f32; 2]; // sub-unit remainder per axis
    let mut vsync = Vsync { cache: Vec::new(), current: None };

    loop {
        let mut incoming: Vec<Event> = Vec::new();
        if segs.is_empty() {
            match rx.recv() {
                Ok(m) => incoming.push(m),
                Err(_) => return,
            }
            vsync.pick_monitor(); // new scroll burst: sync to the screen it's on
        }
        incoming.extend(rx.try_iter());

        // Timestamps come from the hook: acceleration needs true notch spacing, not tick-quantized.
        for (delta, horiz, s, now) in incoming {
            let axis = horiz as usize;
            let (prev, dir) = last[axis];
            // A reversed notch doesn't cancel the glide, it just
            // adds an opposite segment (net motion sums). Acceleration only for same direction.
            let factor = if dir == delta.signum() { accel(now.duration_since(prev).as_secs_f32() * 1000.0, &s) } else { 1.0 };
            last[axis] = (now, delta.signum());
            segs.push(Segment { start: now, total: s.step_size * delta / 120.0 * factor, done: 0.0, horiz, s });
        }

        let mut out = [0f32; 2];
        for g in &mut segs {
            let t = g.start.elapsed().as_micros() as f32 / (g.s.animation_ms.max(1.0) * 1000.0);
            let target = g.total * ease(t, &g.s);
            out[g.horiz as usize] += target - g.done;
            g.done = target;
        }
        segs.retain(|g| (g.start.elapsed().as_micros() as f32) < g.s.animation_ms.max(1.0) * 1000.0);

        for axis in 0..2 {
            rest[axis] += out[axis];
            let n = rest[axis].trunc();
            if n != 0.0 {
                rest[axis] -= n;
                send_wheel(n as i32, axis == 1);
            }
        }
        vsync.wait(); // next step lands right after the next screen refresh
    }
}

fn send_wheel(delta: i32, horiz: bool) {
    let input = INPUT {
        r#type: INPUT_MOUSE,
        Anonymous: INPUT_0 {
            mi: MOUSEINPUT {
                dx: 0,
                dy: 0,
                mouseData: delta as _,
                dwFlags: if horiz { MOUSEEVENTF_HWHEEL } else { MOUSEEVENTF_WHEEL },
                time: 0,
                dwExtraInfo: 0,
            },
        },
    };
    unsafe { SendInput(1, &input, std::mem::size_of::<INPUT>() as i32) };
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ease_and_accel() {
        let s = Settings::DEFAULT;
        assert!(!Config::DEFAULT.profile("potplayermini64.exe", false).enabled);
        assert!(Config::DEFAULT.profile("chrome.exe", false).enabled);
        assert!(path_is_game(r"D:\SteamLibrary\steamapps\common\Game\game.exe"));
        assert!(path_is_game(r"C:\Riot Games\VALORANT\live\VALORANT.exe"));
        assert!(!path_is_game(r"C:\Program Files\Google\Chrome\Application\chrome.exe"));
        assert!(!path_is_game(r"C:\Program Files (x86)\Steam\steam.exe")); // the client itself
        assert!(!Config::DEFAULT.profile("game.exe", true).enabled);
        assert!(Config { pause_games: false, ..Config::DEFAULT }.profile("game.exe", true).enabled);
        assert_eq!(ease(0.0, &s), 0.0);
        assert_eq!(ease(1.0, &s), 1.0);
        assert!(ease(0.5, &s) > 0.5); // ease-out front-loads motion
        assert_eq!(accel(100.0, &s), 1.0);
        assert!(accel(30.0, &s) > 1.0);
        assert_eq!(accel(0.0, &s), s.accel_max);
    }
}
