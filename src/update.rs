//! Update check against GitHub Releases. HTTPS goes through WinINet and SHA-256 through BCrypt,
//! both built into Windows, so no extra crates. Nothing installs until the user presses
//! "Restart and update".

use std::io::Write;
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};
use std::sync::{Mutex, OnceLock};
use windows_sys::Win32::Networking::WinInet::*;

pub(crate) const REPO: &str = "IGhostx02/SmoothCat";
pub(crate) const VERSION: &str = env!("CARGO_PKG_VERSION");
const ASSET: &str = "smoothcat.exe";
const SUMS: &str = "SHA256SUMS.txt";

/// Where the update flow stands. One state per screen in the About handoff.
#[derive(Clone, Copy, PartialEq)]
pub(crate) enum Upd {
    UpToDate,
    Checking,
    Available,
    Downloading(f32),
    Ready,
    Error,
}
impl Upd {
    pub(crate) fn has_update(self) -> bool {
        matches!(self, Upd::Available | Upd::Downloading(_) | Upd::Ready)
    }
}

#[derive(Clone, Default)]
pub(crate) struct Release {
    pub(crate) version: String,
    pub(crate) date: String,  // "Dec 14"
    pub(crate) size: String,  // "3.2 MB"
    pub(crate) notes: String, // first lines of the release text
    exe_url: String,
    sums_url: String,
    bytes: u64,
}

pub(crate) struct State {
    pub(crate) upd: Upd,
    pub(crate) rel: Option<Release>,
    pub(crate) checked: Option<(u32, String)>, // (day key, "Dec 14, 9:41 PM") of the last finished check
}
pub(crate) static STATE: Mutex<State> = Mutex::new(State { upd: Upd::UpToDate, rel: None, checked: None });
/// "Check automatically". ponytail: in memory only, add a config field once the owner agrees.
pub(crate) static AUTO: AtomicBool = AtomicBool::new(true);
pub(crate) static CTX: OnceLock<eframe::egui::Context> = OnceLock::new();
static BUSY: AtomicBool = AtomicBool::new(false);
static CANCEL: AtomicBool = AtomicBool::new(false);

pub(crate) fn state() -> Upd {
    STATE.lock().unwrap().upd
}

fn set(u: Upd) {
    STATE.lock().unwrap().upd = u;
    if let Some(c) = CTX.get() {
        c.request_repaint();
    }
}

/// Fake states for screenshots (SMOOTHCAT_FAKE_UPDATE): a sample release so every screen fills in.
pub(crate) fn fake(u: Upd) {
    let mut s = STATE.lock().unwrap();
    s.upd = u;
    s.rel.get_or_insert_with(|| Release {
        version: "1.1.0".into(),
        date: "Dec 14".into(),
        size: "3.2 MB".into(),
        notes: "Smoother coasting on high-resolution wheels, a fix for apps that lost their profile after sleep, and the new About page.".into(),
        ..Default::default()
    });
}

/// "today, 9:41 PM", or "Dec 14, 9:41 PM" on another day.
pub(crate) fn checked_text() -> Option<String> {
    let s = STATE.lock().unwrap();
    let (day, text) = s.checked.as_ref()?;
    let (today, _) = stamp();
    Some(if *day == today { format!("today, {}", text.split_once(", ").map_or(text.as_str(), |x| x.1)) } else { text.clone() })
}

fn stamp() -> (u32, String) {
    let mut t: windows_sys::Win32::Foundation::SYSTEMTIME = unsafe { std::mem::zeroed() };
    unsafe { windows_sys::Win32::System::SystemInformation::GetLocalTime(&mut t) };
    let h = match t.wHour % 12 {
        0 => 12,
        h => h,
    };
    let day = t.wYear as u32 * 10000 + t.wMonth as u32 * 100 + t.wDay as u32;
    (day, format!("{} {}, {}:{:02} {}", month(t.wMonth as usize), t.wDay, h, t.wMinute, if t.wHour < 12 { "AM" } else { "PM" }))
}

fn month(m: usize) -> &'static str {
    ["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"].get(m.wrapping_sub(1)).copied().unwrap_or("")
}

/// Once a minute after start (Wi-Fi may still be connecting at sign-in), then weekly.
pub(crate) fn auto_loop() {
    std::thread::spawn(|| {
        std::thread::sleep(std::time::Duration::from_secs(60));
        loop {
            if AUTO.load(Relaxed) && matches!(state(), Upd::UpToDate | Upd::Error) {
                check();
            }
            std::thread::sleep(std::time::Duration::from_secs(7 * 24 * 3600));
        }
    });
}

pub(crate) fn check() {
    if BUSY.swap(true, Relaxed) {
        return;
    }
    set(Upd::Checking);
    std::thread::spawn(|| {
        let t0 = std::time::Instant::now();
        let r = latest();
        // an instant answer (offline, or a quick error) would just flash: let the spinner turn a moment
        std::thread::sleep(std::time::Duration::from_millis(1200).saturating_sub(t0.elapsed()));
        {
            let mut s = STATE.lock().unwrap();
            match r {
                Ok(Some(rel)) => {
                    s.rel = Some(rel);
                    s.upd = Upd::Available;
                }
                Ok(None) => s.upd = Upd::UpToDate,
                Err(e) => {
                    crate::engine::log(&format!("update check failed: {e}"));
                    s.upd = Upd::Error;
                }
            }
            s.checked = Some(stamp());
        }
        BUSY.store(false, Relaxed);
        set(state());
    });
}

pub(crate) fn download() {
    let Some(rel) = STATE.lock().unwrap().rel.clone() else { return };
    if BUSY.swap(true, Relaxed) {
        return;
    }
    CANCEL.store(false, Relaxed);
    set(Upd::Downloading(0.0));
    std::thread::spawn(move || {
        let path = temp_file();
        let r = fetch_and_verify(&rel, &path);
        if r.is_err() || CANCEL.load(Relaxed) {
            std::fs::remove_file(&path).ok();
        }
        BUSY.store(false, Relaxed);
        match r {
            _ if CANCEL.load(Relaxed) => set(Upd::Available),
            Ok(()) => set(Upd::Ready),
            Err(e) => {
                crate::engine::log(&format!("update download failed: {e}"));
                set(Upd::Error);
            }
        }
    });
}

pub(crate) fn cancel() {
    CANCEL.store(true, Relaxed);
}

/// Swap the verified download in for the running exe and start it. Windows lets a running exe be
/// renamed, so the old one steps aside as smoothcat.old and is deleted on the next start.
pub(crate) fn install() {
    let r = (|| -> std::io::Result<()> {
        let exe = std::env::current_exe()?;
        let old = exe.with_extension("old");
        std::fs::remove_file(&old).ok();
        std::fs::rename(&exe, &old)?;
        if let Err(e) = std::fs::copy(temp_file(), &exe) {
            std::fs::rename(&old, &exe).ok();
            return Err(e);
        }
        std::fs::remove_file(temp_file()).ok();
        std::process::Command::new(&exe).arg("--after-update").spawn()?;
        std::process::exit(0);
    })();
    if let Err(e) = r {
        crate::engine::log(&format!("update install failed: {e}"));
        set(Upd::Error);
    }
}

/// Leftover from the last update, if any.
pub(crate) fn clean_up() {
    if let Ok(exe) = std::env::current_exe() {
        std::fs::remove_file(exe.with_extension("old")).ok();
    }
}

fn temp_file() -> std::path::PathBuf {
    std::env::temp_dir().join("smoothcat-update.exe")
}

// ---------- GitHub ----------

fn latest() -> Result<Option<Release>, String> {
    let mut body = Vec::new();
    get(&format!("https://api.github.com/repos/{REPO}/releases/latest"), "Accept: application/vnd.github+json", |c| {
        body.extend_from_slice(c);
        true
    })?;
    let v: serde_json::Value = serde_json::from_slice(&body).map_err(|e| e.to_string())?;
    let tag = v["tag_name"].as_str().ok_or("no tag_name")?.trim_start_matches('v');
    if !newer(tag, VERSION) {
        return Ok(None);
    }
    let assets = v["assets"].as_array().ok_or("no assets")?;
    let find = |n: &str| assets.iter().find(|a| a["name"].as_str().is_some_and(|x| x.eq_ignore_ascii_case(n)));
    let exe = find(ASSET).ok_or("release has no smoothcat.exe")?;
    let sums = find(SUMS).ok_or("release has no SHA256SUMS.txt")?;
    let bytes = exe["size"].as_u64().unwrap_or(0);
    let date = v["published_at"].as_str().unwrap_or("");
    let date = match (date.get(5..7).and_then(|m| m.parse::<usize>().ok()), date.get(8..10).and_then(|d| d.parse::<u32>().ok())) {
        (Some(m), Some(d)) => format!("{} {d}", month(m)),
        _ => String::new(),
    };
    Ok(Some(Release {
        version: tag.to_string(),
        date,
        size: format!("{:.1} MB", bytes as f64 / 1_048_576.0),
        notes: notes(v["body"].as_str().unwrap_or("")),
        exe_url: exe["browser_download_url"].as_str().unwrap_or("").into(),
        sums_url: sums["browser_download_url"].as_str().unwrap_or("").into(),
        bytes,
    }))
}

/// The release text above the workflow's "Verify your download" part, as one plain line.
fn notes(body: &str) -> String {
    let top = body.split("### Verify").next().unwrap_or("");
    let text: Vec<&str> = top.lines().map(|l| l.trim().trim_start_matches(['#', '-', '*', ' '])).filter(|l| !l.is_empty()).collect();
    let mut s = text.join(" ").replace("**", "");
    if s.is_empty() {
        return "See the release notes on GitHub for what changed.".into();
    }
    if s.chars().count() > 240 {
        s = s.chars().take(237).collect::<String>() + "…";
    }
    s
}

/// a > b, comparing dotted numbers ("1.10.0" > "1.9.2"); anything after a '-' is ignored.
fn newer(a: &str, b: &str) -> bool {
    let p = |s: &str| s.split('-').next().unwrap_or("").split('.').map(|n| n.parse::<u64>().unwrap_or(0)).collect::<Vec<_>>();
    let (mut a, mut b) = (p(a), p(b));
    let n = a.len().max(b.len());
    a.resize(n, 0);
    b.resize(n, 0);
    a > b
}

fn fetch_and_verify(rel: &Release, path: &std::path::Path) -> Result<(), String> {
    let mut f = std::fs::File::create(path).map_err(|e| e.to_string())?;
    let mut got = 0u64;
    let mut werr = None;
    let done = get(&rel.exe_url, "Accept: application/octet-stream", |c| {
        if CANCEL.load(Relaxed) {
            return false;
        }
        if let Err(e) = f.write_all(c) {
            werr = Some(e.to_string());
            return false;
        }
        got += c.len() as u64;
        set(Upd::Downloading(if rel.bytes > 0 { (got as f64 / rel.bytes as f64).min(1.0) as f32 } else { 0.0 }));
        true
    })?;
    if let Some(e) = werr {
        return Err(e);
    }
    if !done {
        return Err("cancelled".into());
    }
    drop(f);
    let mut sums = Vec::new();
    get(&rel.sums_url, "Accept: application/octet-stream", |c| {
        sums.extend_from_slice(c);
        true
    })?;
    let sums = String::from_utf8_lossy(&sums);
    let want = sums
        .lines()
        .find(|l| l.to_ascii_lowercase().contains(ASSET))
        .and_then(|l| l.split_whitespace().next())
        .ok_or("no smoothcat.exe line in SHA256SUMS.txt")?
        .to_ascii_lowercase();
    let have = sha256_hex(&std::fs::read(path).map_err(|e| e.to_string())?)?;
    if have != want {
        return Err(format!("checksum mismatch: {have} != {want}"));
    }
    Ok(())
}

fn sha256_hex(data: &[u8]) -> Result<String, String> {
    use windows_sys::Win32::Security::Cryptography::{BCryptHash, BCRYPT_SHA256_ALG_HANDLE};
    let mut out = [0u8; 32];
    let st = unsafe { BCryptHash(BCRYPT_SHA256_ALG_HANDLE, std::ptr::null(), 0, data.as_ptr(), data.len() as u32, out.as_mut_ptr(), 32) };
    if st != 0 {
        return Err(format!("BCryptHash failed: {st:#x}"));
    }
    Ok(out.iter().map(|b| format!("{b:02x}")).collect())
}

// ---------- HTTPS via WinINet ----------

struct H(*mut core::ffi::c_void);
impl Drop for H {
    fn drop(&mut self) {
        unsafe { InternetCloseHandle(self.0) };
    }
}

fn w(s: &str) -> Vec<u16> {
    s.encode_utf16().chain([0]).collect()
}

/// GET `url` (redirects followed), feeding the body to `chunk`. Ok(false) if `chunk` stopped it.
fn get(url: &str, header: &str, mut chunk: impl FnMut(&[u8]) -> bool) -> Result<bool, String> {
    unsafe {
        let net = H(InternetOpenW(w(&format!("SmoothCat/{VERSION}")).as_ptr(), INTERNET_OPEN_TYPE_PRECONFIG, std::ptr::null(), std::ptr::null(), 0));
        if net.0.is_null() {
            return Err("InternetOpen failed".into());
        }
        let hdr = w(&format!("{header}\r\n"));
        let flags = INTERNET_FLAG_RELOAD | INTERNET_FLAG_NO_CACHE_WRITE | INTERNET_FLAG_SECURE;
        let req = H(InternetOpenUrlW(net.0, w(url).as_ptr(), hdr.as_ptr(), u32::MAX, flags, 0));
        if req.0.is_null() {
            return Err(format!("could not reach {url} (offline?)"));
        }
        let (mut code, mut len) = (0u32, 4u32);
        HttpQueryInfoW(req.0, HTTP_QUERY_STATUS_CODE | HTTP_QUERY_FLAG_NUMBER, &mut code as *mut u32 as _, &mut len, std::ptr::null_mut());
        if code != 200 {
            return Err(format!("HTTP {code} from {url}"));
        }
        let mut buf = vec![0u8; 64 * 1024];
        loop {
            let mut n = 0u32;
            if InternetReadFile(req.0, buf.as_mut_ptr() as _, buf.len() as u32, &mut n) == 0 {
                return Err("download interrupted".into());
            }
            if n == 0 {
                return Ok(true);
            }
            if !chunk(&buf[..n as usize]) {
                return Ok(false);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn versions_and_notes() {
        assert!(newer("1.1.0", "1.0.0"));
        assert!(newer("1.10.0", "1.9.9"));
        assert!(newer("2", "1.9"));
        assert!(!newer("1.0.0", "1.0.0"));
        assert!(!newer("1.0.0-beta", "1.0.0"));
        assert!(!newer("0.9.9", "1.0.0"));
        assert_eq!(notes("## What's new\n- **Faster** coasting\n\n### Verify your download\nhash"), "What's new Faster coasting");
        assert_eq!(sha256_hex(b"abc").unwrap(), "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad");
    }

    /// Live: the GitHub API answers and a release asset (behind GitHub's redirect) downloads.
    /// `cargo test --release -- --ignored`
    #[test]
    #[ignore]
    fn live_github() {
        let mut body = Vec::new();
        get("https://api.github.com/repos/BurntSushi/ripgrep/releases/latest", "Accept: application/vnd.github+json", |c| {
            body.extend_from_slice(c);
            true
        })
        .unwrap();
        let v: serde_json::Value = serde_json::from_slice(&body).unwrap();
        let url = v["assets"].as_array().unwrap().iter().find_map(|a| a["browser_download_url"].as_str().filter(|u| u.ends_with(".sha256"))).unwrap();
        let mut sum = Vec::new();
        get(url, "Accept: application/octet-stream", |c| {
            sum.extend_from_slice(c);
            true
        })
        .unwrap();
        assert!(String::from_utf8_lossy(&sum).split_whitespace().next().unwrap().len() == 64);
    }
}
