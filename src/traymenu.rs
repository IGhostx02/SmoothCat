//! The tray menu, drawn by us instead of by Windows, so it looks like the rest of the app on
//! Windows 10 too: rounded corners, soft shadow, Figtree, the app's palette, dark or light like the
//! taskbar. It is a layered (per-pixel alpha) popup window on the tray's own thread: we paint a
//! premultiplied BGRA bitmap (shapes by hand, text with GDI) and hand it to UpdateLayeredWindow.
//!
//! Behaviour copied from native menus: opens beside the cursor inside the monitor's work area
//! (taskbar on any edge), closes when it loses focus (a click anywhere else) or on Esc,
//! Up/Down/Enter/Space work, disabled items are skipped.

use super::*;
use std::cell::RefCell;
use windows_sys::Win32::Foundation::{HWND, LPARAM, LRESULT, POINT, RECT, SIZE, WPARAM};
use windows_sys::Win32::Graphics::Gdi::*;
use windows_sys::Win32::UI::Input::KeyboardAndMouse::{TrackMouseEvent, TME_LEAVE, TRACKMOUSEEVENT, VK_DOWN, VK_ESCAPE, VK_RETURN, VK_SPACE, VK_UP};
use windows_sys::Win32::UI::WindowsAndMessaging::*;

#[derive(Clone, Copy, PartialEq)]
enum Act {
    Open,
    Toggle,
    App,
    Quit,
}

#[derive(Clone, Copy, PartialEq)]
enum Glyph {
    None,
    Cat,
    Check(bool),
}

struct Item {
    label: String,
    right: String,
    glyph: Glyph,
    bold: bool,
    enabled: bool,
    act: Option<Act>, // None = separator
}

struct Theme {
    bg: u32,
    border: (u32, f32),
    hover: u32,
    text: u32,
    muted: u32,
    accent: u32,
    shadow: f32,
}
const DARK: Theme = Theme { bg: 0x262626, border: (0xFFFFFF, 0.09), hover: 0x383838, text: 0xF2F2F2, muted: 0x9E9E9E, accent: 0xC8BCFF, shadow: 0.55 };
const LIGHT: Theme = Theme { bg: 0xFFFFFF, border: (0x3C288C, 0.10), hover: 0xEFEBFF, text: 0x2A2346, muted: 0x6E6790, accent: 0x6E63E8, shadow: 0.20 };

// Layout in logical px (scaled by the monitor's DPI).
const MARGIN: f32 = 18.0; // room for the shadow around the panel
const PAD: f32 = 5.0;
const ROW: f32 = 28.0;
const SEP: f32 = 11.0;
const RADIUS: f32 = 8.0;

struct Menu {
    hwnd: HWND,
    items: Vec<Item>,
    theme: &'static Theme,
    s: f32,              // DPI scale
    w: i32,              // window size, physical px
    h: i32,
    panel: [f32; 4],     // panel rect inside the window, physical px
    rows: Vec<[f32; 4]>, // per item, physical px
    hover: Option<usize>,
    born: std::time::Instant,
    ctx: egui::Context,
    dc: HDC,
    bmp: HBITMAP,
    old: HGDIOBJ,
}

thread_local! {
    static MENU: RefCell<Option<Menu>> = const { RefCell::new(None) };
}

fn items() -> Vec<Item> {
    let cfg = CONFIG.read().unwrap();
    let (exe, game) = last_app();
    let item = |label: String, right: String, glyph, bold, enabled, act| Item { label, right, glyph, bold, enabled, act: Some(act) };
    let sep = || Item { label: String::new(), right: String::new(), glyph: Glyph::None, bold: false, enabled: false, act: None };
    let shortcut = if cfg.hotkey[1] != 0 { hotkey_label(cfg.hotkey) } else { String::new() };
    let app = if exe.is_empty() {
        item("Disable for… (scroll in an app first)".into(), String::new(), Glyph::Check(false), false, false, Act::App)
    } else {
        let tag = if game { " (game)" } else { "" };
        let off = !cfg.profile(&exe, game).enabled; // ticked = smoothing off there (saved)
        item(format!("Disable for {exe}{tag}"), String::new(), Glyph::Check(off), false, true, Act::App)
    };
    vec![
        item("Open settings".into(), String::new(), Glyph::Cat, true, true, Act::Open),
        sep(),
        item("Enabled".into(), shortcut, Glyph::Check(cfg.enabled), false, true, Act::Toggle),
        app,
        sep(),
        item("Quit".into(), String::new(), Glyph::None, false, true, Act::Quit),
    ]
}

fn run(act: Act, ctx: &egui::Context) {
    match act {
        Act::Open => show_window(true, ctx),
        Act::Toggle => {
            let mut cfg = CONFIG.write().unwrap();
            cfg.enabled = !cfg.enabled;
            save(&cfg);
        }
        Act::App => toggle_app(last_app()),
        Act::Quit => std::process::exit(0),
    }
    ctx.request_repaint();
}

// ---------- fonts ----------

fn load_fonts() {
    static ONCE: std::sync::Once = std::sync::Once::new();
    ONCE.call_once(|| {
        for bytes in [&include_bytes!("../assets/fonts/Figtree-Regular.ttf")[..], include_bytes!("../assets/fonts/Figtree-SemiBold.ttf"), include_bytes!("../assets/fonts/Figtree-Bold.ttf")] {
            let mut n = 0u32;
            unsafe { AddFontMemResourceEx(bytes.as_ptr() as _, bytes.len() as u32, std::ptr::null(), &mut n) };
        }
    });
}

fn font(px: f32, bold: bool) -> HFONT {
    let face: Vec<u16> = "Figtree".encode_utf16().chain([0]).collect();
    unsafe {
        CreateFontW(-(px.round() as i32), 0, 0, 0, if bold { 700 } else { 400 }, 0, 0, 0, DEFAULT_CHARSET as u32, OUT_TT_PRECIS as u32, CLIP_DEFAULT_PRECIS as u32, ANTIALIASED_QUALITY as u32, (DEFAULT_PITCH | FF_SWISS) as u32, face.as_ptr())
    }
}

fn text_width(dc: HDC, f: HFONT, s: &str) -> i32 {
    let w: Vec<u16> = s.encode_utf16().collect();
    let mut sz = SIZE { cx: 0, cy: 0 };
    unsafe {
        let old = SelectObject(dc, f);
        GetTextExtentPoint32W(dc, w.as_ptr(), w.len() as i32, &mut sz);
        SelectObject(dc, old);
    }
    sz.cx
}

// ---------- painting ----------

fn rgb(c: u32) -> [f32; 3] {
    [((c >> 16) & 255) as f32, ((c >> 8) & 255) as f32, (c & 255) as f32]
}
fn colorref(c: u32) -> u32 {
    ((c & 255) << 16) | (c & 0xFF00) | ((c >> 16) & 255) // 0xRRGGBB -> COLORREF (0x00BBGGRR)
}

/// Signed distance from `p` to a rounded rect (negative inside).
fn sd_rrect(x: f32, y: f32, r: [f32; 4], rad: f32) -> f32 {
    let (cx, cy) = ((r[0] + r[2]) / 2.0, (r[1] + r[3]) / 2.0);
    let (hx, hy) = ((r[2] - r[0]) / 2.0 - rad, (r[3] - r[1]) / 2.0 - rad);
    let (qx, qy) = ((x - cx).abs() - hx, (y - cy).abs() - hy);
    (qx.max(0.0).hypot(qy.max(0.0))) + qx.max(qy).min(0.0) - rad
}

struct Canvas {
    px: *mut u8, // BGRA, premultiplied, top-down
    w: i32,
    h: i32,
}
impl Canvas {
    /// Source-over one straight-alpha colour onto a pixel.
    fn blend(&self, x: i32, y: i32, c: [f32; 3], a: f32) {
        if a <= 0.0 || x < 0 || y < 0 || x >= self.w || y >= self.h {
            return;
        }
        let p = unsafe { std::slice::from_raw_parts_mut(self.px.add(((y * self.w + x) * 4) as usize), 4) };
        let k = 1.0 - a;
        p[0] = (c[2] * a + p[0] as f32 * k).round() as u8;
        p[1] = (c[1] * a + p[1] as f32 * k).round() as u8;
        p[2] = (c[0] * a + p[2] as f32 * k).round() as u8;
        p[3] = (255.0 * a + p[3] as f32 * k).round() as u8;
    }
    /// Fill pixels in `bbox` with coverage from `cov(x, y)` (pixel centres).
    fn fill(&self, bbox: [f32; 4], c: [f32; 3], a: f32, cov: impl Fn(f32, f32) -> f32) {
        for y in bbox[1].floor() as i32..bbox[3].ceil() as i32 {
            for x in bbox[0].floor() as i32..bbox[2].ceil() as i32 {
                self.blend(x, y, c, a * cov(x as f32 + 0.5, y as f32 + 0.5).clamp(0.0, 1.0));
            }
        }
    }
    fn rrect(&self, r: [f32; 4], rad: f32, c: [f32; 3], a: f32) {
        self.fill(r, c, a, |x, y| 0.5 - sd_rrect(x, y, r, rad));
    }
    fn line(&self, a: (f32, f32), b: (f32, f32), w: f32, c: [f32; 3]) {
        let bbox = [a.0.min(b.0) - w, a.1.min(b.1) - w, a.0.max(b.0) + w, a.1.max(b.1) + w];
        self.fill(bbox, c, 1.0, |x, y| {
            let (dx, dy) = (b.0 - a.0, b.1 - a.1);
            let t = (((x - a.0) * dx + (y - a.1) * dy) / (dx * dx + dy * dy)).clamp(0.0, 1.0);
            w / 2.0 + 0.5 - (x - a.0 - t * dx).hypot(y - a.1 - t * dy)
        });
    }
    /// The head-and-mouse cat, box-filtered down from 64 px into the square `r`.
    fn icon(&self, r: [f32; 4]) {
        let (src, sn) = (include_bytes!("../assets/profile.rgba"), 64usize); // head-and-mouse cat
        let n = (r[2] - r[0]).round() as usize;
        for y in 0..n {
            for x in 0..n {
                let (x0, x1) = (x * sn / n, ((x + 1) * sn / n).max(x * sn / n + 1));
                let (y0, y1) = (y * sn / n, ((y + 1) * sn / n).max(y * sn / n + 1));
                let (mut acc, cnt) = ([0f32; 4], ((x1 - x0) * (y1 - y0)) as f32);
                for sy in y0..y1 {
                    for sx in x0..x1 {
                        let i = (sy * sn + sx) * 4;
                        let a = src[i + 3] as f32 / 255.0;
                        acc[0] += src[i] as f32 * a;
                        acc[1] += src[i + 1] as f32 * a;
                        acc[2] += src[i + 2] as f32 * a;
                        acc[3] += a;
                    }
                }
                if acc[3] > 0.0 {
                    let c = [acc[0] / acc[3], acc[1] / acc[3], acc[2] / acc[3]];
                    self.blend(r[0] as i32 + x as i32, r[1] as i32 + y as i32, c, acc[3] / cnt);
                }
            }
        }
    }
}

impl Menu {
    fn paint(&self) {
        let (t, s) = (self.theme, self.s);
        let cv = Canvas { px: self.bits(), w: self.w, h: self.h };
        unsafe { std::ptr::write_bytes(cv.px, 0, (self.w * self.h * 4) as usize) };
        let p = self.panel;
        // soft shadow, offset down (CSS: 0 14px 34px), shaped like the panel
        let (off, blur) = (5.0 * s, 14.0 * s);
        let sp = [p[0], p[1] + off, p[2], p[3] + off];
        cv.fill([0.0, 0.0, self.w as f32, self.h as f32], [8.0, 5.0, 24.0], t.shadow, |x, y| {
            // Gaussian-like falloff outside the (offset) panel edge
            let d = (sd_rrect(x, y, sp, RADIUS * s) + 2.0 * s).max(0.0) / (blur * 0.5);
            (-d * d).exp() * 0.8
        });
        // panel, then a 1 px hairline just inside its edge
        let bg = rgb(t.bg);
        cv.rrect(p, RADIUS * s, bg, 1.0);
        let bc = rgb(t.border.0);
        cv.fill(p, bc, t.border.1, |x, y| {
            let d = sd_rrect(x, y, p, RADIUS * s);
            (0.5 - d).clamp(0.0, 1.0) - (0.5 - d - s).clamp(0.0, 1.0)
        });
        // rows
        for (i, (it, r)) in self.items.iter().zip(&self.rows).enumerate() {
            if it.act.is_none() {
                let y = ((r[1] + r[3]) / 2.0).floor();
                cv.fill([r[0] - PAD * s, y, r[2] + PAD * s, y + s.round()], bc, t.border.1, |_, _| 1.0);
                continue;
            }
            if self.hover == Some(i) && it.enabled {
                cv.rrect(*r, 4.0 * s, rgb(t.hover), 1.0);
            }
            let cy = (r[1] + r[3]) / 2.0;
            let gx = r[0] + 6.0 * s;
            match it.glyph {
                Glyph::Cat => {
                    let n = (20.0 * s).round();
                    cv.icon([gx.round(), (cy - n / 2.0).round(), gx.round() + n, (cy - n / 2.0).round() + n]);
                }
                Glyph::Check(true) => {
                    let (c, k) = ((gx + 10.0 * s, cy), 0.8 * s);
                    let col = rgb(if it.enabled { t.accent } else { t.muted });
                    cv.line((c.0 - 5.0 * k, c.1 + 0.2 * k), (c.0 - 1.6 * k, c.1 + 3.6 * k), 1.8 * k, col);
                    cv.line((c.0 - 1.6 * k, c.1 + 3.6 * k), (c.0 + 5.2 * k, c.1 - 3.4 * k), 1.8 * k, col);
                }
                _ => {}
            }
        }
        // text (GDI writes colour and leaves alpha at 0 under each glyph: put the panel's alpha back after)
        unsafe {
            SetBkMode(self.dc, TRANSPARENT as i32);
            let (f, fb, fs) = (font(12.0 * s, false), font(12.0 * s, true), font(12.0 * s, false));
            for (it, r) in self.items.iter().zip(&self.rows) {
                if it.act.is_none() {
                    continue;
                }
                let color = if it.enabled { t.text } else { t.muted };
                let draw = |f: HFONT, txt: &str, c: u32, rc: RECT, fmt: u32| {
                    let w: Vec<u16> = txt.encode_utf16().collect();
                    let mut rc = rc;
                    SelectObject(self.dc, f);
                    SetTextColor(self.dc, colorref(c));
                    DrawTextW(self.dc, w.as_ptr(), w.len() as i32, &mut rc, fmt | DT_SINGLELINE | DT_VCENTER | DT_NOPREFIX | DT_END_ELLIPSIS);
                };
                let rc = RECT { left: (r[0] + 34.0 * s) as i32, top: r[1] as i32, right: (r[2] - 12.0 * s) as i32, bottom: r[3] as i32 };
                draw(if it.bold { fb } else { f }, &it.label, color, rc, DT_LEFT);
                if !it.right.is_empty() {
                    draw(fs, &it.right, t.muted, rc, DT_RIGHT);
                }
            }
            SelectObject(self.dc, self.old_font());
            for h in [f, fb, fs] {
                DeleteObject(h);
            }
        }
        for y in p[1] as i32..p[3] as i32 {
            for x in p[0] as i32..p[2] as i32 {
                if sd_rrect(x as f32 + 0.5, y as f32 + 0.5, p, RADIUS * s) < -0.5 {
                    unsafe { *cv.px.add(((y * self.w + x) * 4 + 3) as usize) = 255 };
                }
            }
        }
        self.present();
    }

    fn old_font(&self) -> HGDIOBJ {
        unsafe { GetStockObject(DEFAULT_GUI_FONT) }
    }

    fn bits(&self) -> *mut u8 {
        let mut ds: DIBSECTION = unsafe { std::mem::zeroed() };
        unsafe { GetObjectW(self.bmp, std::mem::size_of::<DIBSECTION>() as i32, &mut ds as *mut _ as _) };
        ds.dsBm.bmBits as *mut u8
    }

    /// Pushes the bitmap to the screen, faded in over the first 120 ms.
    fn present(&self) {
        let t = (self.born.elapsed().as_secs_f32() / 0.12).min(1.0);
        let a = 1.0 - (1.0 - t).powi(3);
        let blend = BLENDFUNCTION { BlendOp: AC_SRC_OVER as u8, BlendFlags: 0, SourceConstantAlpha: (a * 255.0) as u8, AlphaFormat: AC_SRC_ALPHA as u8 };
        let (size, src) = (SIZE { cx: self.w, cy: self.h }, POINT { x: 0, y: 0 });
        unsafe { UpdateLayeredWindow(self.hwnd, std::ptr::null_mut(), std::ptr::null(), &size, self.dc, &src, 0, &blend, ULW_ALPHA) };
    }

    fn hit(&self, x: i32, y: i32) -> Option<usize> {
        let (x, y) = (x as f32, y as f32);
        self.rows.iter().position(|r| x >= r[0] && x < r[2] && y >= r[1] && y < r[3]).filter(|&i| self.items[i].act.is_some() && self.items[i].enabled)
    }

    fn step(&mut self, dir: i32) {
        let n = self.items.len() as i32;
        let mut i = self.hover.map(|h| h as i32).unwrap_or(if dir > 0 { -1 } else { n });
        for _ in 0..n {
            i = (i + dir).rem_euclid(n);
            if self.items[i as usize].act.is_some() && self.items[i as usize].enabled {
                self.hover = Some(i as usize);
                return;
            }
        }
    }
}

impl Drop for Menu {
    fn drop(&mut self) {
        unsafe {
            SelectObject(self.dc, self.old);
            DeleteObject(self.bmp);
            DeleteDC(self.dc);
        }
    }
}

// ---------- window ----------

/// Closes the menu; if `act` is given, runs it afterwards (after the window is gone).
fn close(act: Option<Act>) {
    let Some(m) = MENU.with_borrow_mut(|m| m.take()) else { return };
    let (hwnd, ctx) = (m.hwnd, m.ctx.clone());
    drop(m);
    unsafe { DestroyWindow(hwnd) };
    if let Some(a) = act {
        run(a, &ctx);
    }
}

fn with<R>(f: impl FnOnce(&mut Menu) -> R) -> Option<R> {
    MENU.with_borrow_mut(|m| m.as_mut().map(f))
}

unsafe extern "system" fn wndproc(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    let (x, y) = ((lp & 0xFFFF) as i16 as i32, ((lp >> 16) & 0xFFFF) as i16 as i32);
    match msg {
        WM_MOUSEMOVE => {
            let mut tme = TRACKMOUSEEVENT { cbSize: std::mem::size_of::<TRACKMOUSEEVENT>() as u32, dwFlags: TME_LEAVE, hwndTrack: hwnd, dwHoverTime: 0 };
            TrackMouseEvent(&mut tme);
            with(|m| {
                let h = m.hit(x, y);
                if h != m.hover {
                    m.hover = h;
                    m.paint();
                }
            });
            0
        }
        0x02A3 /* WM_MOUSELEAVE */ => {
            with(|m| {
                if m.hover.is_some() {
                    m.hover = None;
                    m.paint();
                }
            });
            0
        }
        WM_LBUTTONUP | WM_RBUTTONUP => {
            match with(|m| (m.hit(x, y), m.panel)) {
                Some((Some(i), _)) => {
                    let act = with(|m| m.items[i].act).flatten();
                    close(act);
                }
                // a click on the shadow counts as outside
                Some((None, p)) if !(x as f32 >= p[0] && x as f32 <= p[2] && y as f32 >= p[1] && y as f32 <= p[3]) => close(None),
                _ => {}
            }
            0
        }
        WM_KEYDOWN => {
            match wp as u16 {
                VK_ESCAPE => close(None),
                VK_DOWN | VK_UP => {
                    with(|m| {
                        m.step(if wp as u16 == VK_DOWN { 1 } else { -1 });
                        m.paint();
                    });
                }
                VK_RETURN | VK_SPACE => {
                    let act = with(|m| m.hover.and_then(|i| m.items[i].act)).flatten();
                    if act.is_some() {
                        close(act);
                    }
                }
                _ => {}
            }
            0
        }
        WM_ACTIVATE if (wp & 0xFFFF) as u32 == WA_INACTIVE => {
            close(None);
            0
        }
        WM_TIMER if wp == 1 => {
            let done = with(|m| {
                m.present();
                m.born.elapsed().as_secs_f32() > 0.13
            });
            if done != Some(false) {
                KillTimer(hwnd, 1);
            }
            0
        }
        // Safety net: if Windows refused us the foreground, WM_ACTIVATE never comes, so a
        // click elsewhere couldn't close us. Close as soon as another window is in front.
        WM_TIMER => {
            let fg = GetForegroundWindow();
            if fg != hwnd && with(|m| m.born.elapsed().as_secs_f32() > 0.3) == Some(true) {
                close(None);
            }
            0
        }
        WM_MOUSEACTIVATE => MA_ACTIVATE as LRESULT,
        _ => DefWindowProcW(hwnd, msg, wp, lp),
    }
}

/// Opens the menu at the cursor. Call on the thread that owns the tray icon.
pub(crate) fn open(ctx: &egui::Context) {
    close(None);
    load_fonts();
    unsafe {
        let class: Vec<u16> = "SmoothCatTrayMenu".encode_utf16().chain([0]).collect();
        let hinst = windows_sys::Win32::System::LibraryLoader::GetModuleHandleW(std::ptr::null());
        static REG: std::sync::Once = std::sync::Once::new();
        REG.call_once(|| {
            let wc = WNDCLASSW { lpfnWndProc: Some(wndproc), hInstance: hinst, lpszClassName: class.as_ptr(), hCursor: LoadCursorW(std::ptr::null_mut(), IDC_ARROW), ..std::mem::zeroed() };
            RegisterClassW(&wc);
        });

        let mut cur = POINT { x: 0, y: 0 };
        GetCursorPos(&mut cur);
        let mon = MonitorFromPoint(cur, MONITOR_DEFAULTTONEAREST);
        let mut mi: MONITORINFO = std::mem::zeroed();
        mi.cbSize = std::mem::size_of::<MONITORINFO>() as u32;
        GetMonitorInfoW(mon, &mut mi);
        let (mut dx, mut dy) = (96u32, 96u32);
        if windows_sys::Win32::UI::HiDpi::GetDpiForMonitor(mon, windows_sys::Win32::UI::HiDpi::MDT_EFFECTIVE_DPI, &mut dx, &mut dy) != 0 {
            dx = windows_sys::Win32::UI::HiDpi::GetDpiForSystem();
        }
        let s = dx as f32 / 96.0;
        let light = RegKey::predef(HKEY_CURRENT_USER)
            .open_subkey(r"Software\Microsoft\Windows\CurrentVersion\Themes\Personalize")
            .and_then(|k| k.get_value::<u32, _>("SystemUsesLightTheme"))
            .is_ok_and(|v| v != 0);

        // measure
        let items = items();
        let screen = GetDC(std::ptr::null_mut());
        let dc = CreateCompatibleDC(screen);
        ReleaseDC(std::ptr::null_mut(), screen);
        let (f, fb, fs) = (font(12.0 * s, false), font(12.0 * s, true), font(12.0 * s, false));
        let content = items
            .iter()
            .filter(|i| i.act.is_some())
            .map(|i| text_width(dc, if i.bold { fb } else { f }, &i.label) as f32 + if i.right.is_empty() { 0.0 } else { 32.0 * s + text_width(dc, fs, &i.right) as f32 })
            .fold(0.0f32, f32::max);
        for h in [f, fb, fs] {
            DeleteObject(h);
        }
        let pw = (34.0 * s + content + 12.0 * s).max(200.0 * s).min(420.0 * s).round() + 2.0 * PAD * s;
        let ph = (2.0 * PAD + items.iter().map(|i| if i.act.is_some() { ROW } else { SEP }).sum::<f32>()) * s;
        let m = (MARGIN * s).round();
        let (w, h) = ((pw + 2.0 * m) as i32, (ph.round() + 2.0 * m) as i32);
        let panel = [m, m, m + pw, m + ph.round()];
        let mut rows = vec![];
        let mut y = m + PAD * s;
        for it in &items {
            let rh = if it.act.is_some() { ROW } else { SEP } * s;
            rows.push([m + PAD * s, y, m + pw - PAD * s, y + rh]);
            y += rh;
        }

        // place it like Telegram's: up and to the right of the cursor, flipped to stay
        // inside the work area (so it clears the taskbar wherever it is)
        let wa = mi.rcWork;
        let (pwi, phi, mi_) = (pw as i32, ph.round() as i32, m as i32);
        let mut px = cur.x; // to the right of the cursor, like Telegram's
        let mut py = cur.y - phi;
        if px + pwi > wa.right {
            px = cur.x - pwi;
        }
        if py < wa.top {
            py = cur.y;
        }
        px = px.clamp(wa.left, (wa.right - pwi).max(wa.left));
        py = py.clamp(wa.top, (wa.bottom - phi).max(wa.top));

        let mut bi: BITMAPINFO = std::mem::zeroed();
        bi.bmiHeader = BITMAPINFOHEADER { biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32, biWidth: w, biHeight: -h, biPlanes: 1, biBitCount: 32, ..std::mem::zeroed() };
        let mut bits = std::ptr::null_mut();
        let bmp = CreateDIBSection(dc, &bi, DIB_RGB_COLORS, &mut bits, std::ptr::null_mut(), 0);
        let old = SelectObject(dc, bmp);

        let hwnd = CreateWindowExW(
            WS_EX_LAYERED | WS_EX_TOPMOST | WS_EX_TOOLWINDOW,
            class.as_ptr(),
            std::ptr::null(),
            WS_POPUP,
            px - mi_,
            py - mi_,
            w,
            h,
            std::ptr::null_mut(),
            std::ptr::null_mut(),
            hinst,
            std::ptr::null(),
        );
        if hwnd.is_null() || bmp.is_null() {
            SelectObject(dc, old);
            DeleteObject(bmp);
            DeleteDC(dc);
            return;
        }
        let menu = Menu { hwnd, items, theme: if light { &LIGHT } else { &DARK }, s, w, h, panel, rows, hover: None, born: std::time::Instant::now(), ctx: ctx.clone(), dc, bmp, old };
        menu.paint();
        MENU.set(Some(menu));
        ShowWindow(hwnd, SW_SHOW);
        SetForegroundWindow(hwnd);
        SetTimer(hwnd, 1, 15, None); // fade-in
        SetTimer(hwnd, 2, 100, None); // focus watchdog
    }
}
