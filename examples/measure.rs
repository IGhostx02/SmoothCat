//! Records what SmoothCat emits for a fixed wheel input.
//! Run while SmoothCat is active:  measure.exe [scenario ...] > out.csv
//! Test notches carry dwExtraInfo = MAGIC so SmoothCat accepts them as real input.

use std::sync::Mutex;
use std::time::{Duration, Instant};
use windows_sys::Win32::UI::Input::KeyboardAndMouse::*;
use windows_sys::Win32::UI::WindowsAndMessaging::*;

const MAGIC: usize = 0x5353_5253; // "SSRS"
// time, vertical delta, horizontal delta, is_test_input
static LOG: Mutex<Vec<(Instant, i32, i32, bool)>> = Mutex::new(Vec::new());
static PHYSICAL: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
// live mode: time, v, h, injected (= emitted by SmoothCat)
static LIVE: Mutex<Vec<(Instant, i32, i32, bool)>> = Mutex::new(Vec::new());

/// "ClassName (root ClassName)" of the window under the cursor.
fn under_cursor() -> String {
    unsafe {
        let mut p = std::mem::zeroed();
        GetCursorPos(&mut p);
        let h = WindowFromPoint(p);
        let cls = |h| {
            let mut b = [0u16; 256];
            let n = GetClassNameW(h, b.as_mut_ptr(), 256);
            String::from_utf16_lossy(&b[..n.max(0) as usize])
        };
        format!("{} (root {}) at {},{}", cls(h), cls(GetAncestor(h, GA_ROOT)), p.x, p.y)
    }
}

unsafe extern "system" fn hook(code: i32, w: usize, l: isize) -> isize {
    let m = w as u32;
    if code == HC_ACTION as i32 && (m == WM_MOUSEWHEEL || m == WM_MOUSEHWHEEL) {
        let i = &*(l as *const MSLLHOOKSTRUCT);
        let d = (i.mouseData >> 16) as i16 as i32;
        let (v, h) = if m == WM_MOUSEWHEEL { (d, 0) } else { (0, d) };
        if i.flags & LLMHF_INJECTED == 0 {
            PHYSICAL.fetch_add(1, std::sync::atomic::Ordering::Relaxed); // a human touched the wheel
        }
        LIVE.lock().unwrap().push((Instant::now(), v, h, i.flags & LLMHF_INJECTED != 0));
        LOG.lock().unwrap().push((Instant::now(), v, h, i.dwExtraInfo == MAGIC));
    }
    CallNextHookEx(std::ptr::null_mut(), code, w, l)
}

fn send(input: INPUT) {
    unsafe { SendInput(1, &input, std::mem::size_of::<INPUT>() as i32) };
}

fn wheel(delta: i32, horiz: bool) {
    send(INPUT {
        r#type: INPUT_MOUSE,
        Anonymous: INPUT_0 {
            mi: MOUSEINPUT {
                dx: 0,
                dy: 0,
                mouseData: delta as _,
                dwFlags: if horiz { MOUSEEVENTF_HWHEEL } else { MOUSEEVENTF_WHEEL },
                time: 0,
                dwExtraInfo: MAGIC,
            },
        },
    });
}

fn shift(down: bool) {
    send(INPUT {
        r#type: INPUT_KEYBOARD,
        Anonymous: INPUT_0 {
            ki: KEYBDINPUT { wVk: VK_SHIFT, wScan: 0, dwFlags: if down { 0 } else { KEYEVENTF_KEYUP }, time: 0, dwExtraInfo: MAGIC },
        },
    });
}

fn main() {
    std::thread::spawn(|| unsafe {
        SetWindowsHookExW(WH_MOUSE_LL, Some(hook), std::ptr::null_mut(), 0);
        let mut msg = std::mem::zeroed();
        while GetMessageW(&mut msg, std::ptr::null_mut(), 0, 0) > 0 {}
    });
    std::thread::sleep(Duration::from_millis(300));

    // (name, hold shift, notches: (ms after start, delta, horizontal))
    let scenarios: [(&str, bool, &[(u64, i32, bool)]); 8] = [
        ("single", false, &[(0, -120, false)]),
        ("double_150ms", false, &[(0, -120, false), (150, -120, false)]),
        ("burst_5x30ms", false, &[(0, -120, false), (30, -120, false), (60, -120, false), (90, -120, false), (120, -120, false)]),
        ("reverse_100ms", false, &[(0, -120, false), (100, 120, false)]),
        ("tilt_right", false, &[(0, 120, true)]),
        ("shift_wheel", true, &[(0, -120, false)]),
        ("hires_4x30", false, &[(0, -30, false), (8, -30, false), (16, -30, false), (24, -30, false)]),
        // the README demo: two slow clicks, then two steady spins (~11 clicks a second)
        ("demo", false, &[(0, -120, false), (600, -120, false), (1200, -120, false), (1288, -120, false), (1382, -120, false), (1468, -120, false), (1565, -120, false), (1655, -120, false), (1747, -120, false), (1832, -120, false), (1931, -120, false), (2022, -120, false), (2110, -120, false), (2205, -120, false), (2295, -120, false), (2388, -120, false), (3300, -120, false), (3390, -120, false), (3476, -120, false), (3571, -120, false), (3663, -120, false), (3751, -120, false), (3845, -120, false), (3935, -120, false)]),
    ];
    let only: Vec<String> = std::env::args().skip(1).collect();
    eprintln!("cursor over: {}", under_cursor());
    if only.iter().any(|o| o == "live") {
        // Real-mouse mode: wait (up to 5 min) for the user to scroll, then record 12 s of
        // physical input ("in") and whatever SmoothCat emits ("out").
        eprintln!("live: waiting for you to scroll...");
        let deadline = Instant::now() + Duration::from_secs(300);
        while PHYSICAL.load(std::sync::atomic::Ordering::Relaxed) == 0 && Instant::now() < deadline {
            std::thread::sleep(Duration::from_millis(20));
        }
        let t0 = LIVE.lock().unwrap().iter().find(|e| !e.3).map(|e| e.0).unwrap_or_else(Instant::now);
        std::thread::sleep(Duration::from_secs(12));
        println!("kind,ms,v,h,injected");
        let log = LIVE.lock().unwrap().clone();
        let (mut vin, mut vout, mut nin, mut nout) = (0, 0, 0, 0);
        let mut sizes = std::collections::BTreeMap::new();
        for (t, v, h, injected) in log.iter().filter(|e| e.0 >= t0) {
            let kind = if *injected { "out" } else { "in" };
            println!("{kind},{:.1},{v},{h},{injected}", t.duration_since(t0).as_secs_f64() * 1000.0);
            if *injected {
                vout += v;
                nout += 1;
            } else {
                vin += v;
                nin += 1;
                *sizes.entry(*v).or_insert(0) += 1;
            }
        }
        eprintln!("physical wheel events: {nin}, total {vin}, delta sizes(count): {sizes:?}");
        eprintln!("SmoothCat output events: {nout}, total {vout}");
        return;
    }
    if only.iter().any(|o| o == "stall") {
        // For a `--features stalltest` build: hang its hook so Windows drops it, then wiggle
        // the cursor so the watchdog can notice the hook went silent.
        send(INPUT {
            r#type: INPUT_MOUSE,
            Anonymous: INPUT_0 { mi: MOUSEINPUT { dx: 0, dy: 0, mouseData: 0, dwFlags: MOUSEEVENTF_WHEEL, time: 0, dwExtraInfo: 0x5354_4C4C } },
        });
        for i in 0..30 {
            std::thread::sleep(Duration::from_millis(100));
            let dx = if i % 2 == 0 { 2 } else { -2 };
            send(INPUT { r#type: INPUT_MOUSE, Anonymous: INPUT_0 { mi: MOUSEINPUT { dx, dy: 0, mouseData: 0, dwFlags: MOUSEEVENTF_MOVE, time: 0, dwExtraInfo: 0 } } });
        }
        eprintln!("stall sent");
        return;
    }
    println!("scenario,ms,v,h,v_cum,h_cum");
    for (name, hold_shift, notches) in scenarios {
        if !only.is_empty() && !only.iter().any(|o| o == name) {
            continue;
        }
        if hold_shift {
            shift(true);
            std::thread::sleep(Duration::from_millis(50));
        }
        LOG.lock().unwrap().clear();
        let t0 = Instant::now();
        for &(at, d, h) in notches {
            std::thread::sleep((t0 + Duration::from_millis(at)).saturating_duration_since(Instant::now()));
            wheel(d, h);
        }
        std::thread::sleep(Duration::from_millis(2500));
        if hold_shift {
            shift(false);
        }
        let log = LOG.lock().unwrap().clone();
        let (mut vc, mut hc) = (0, 0);
        let passed = log.iter().filter(|e| e.3).count();
        let emitted = log.len() - passed;
        for (t, v, h, test) in log {
            if test {
                continue; // our own input notch passed through untouched
            }
            vc += v;
            hc += h;
            println!("{name},{:.1},{v},{h},{vc},{hc}", t.duration_since(t0).as_secs_f64() * 1000.0);
        }
        eprintln!("{name}: v_total={vc} h_total={hc} smoothed_events={emitted} raw_passed_through={passed}");
    }
    let human = PHYSICAL.load(std::sync::atomic::Ordering::Relaxed);
    if human > 0 {
        eprintln!("WARNING: {human} physical wheel events during the run, results are contaminated");
    }
}
