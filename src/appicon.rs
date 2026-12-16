//! Real program icons for app profiles. Profiles only store "chrome.exe", so the full path is
//! looked up when needed: a running process with that name, then Windows' "App Paths" registry,
//! then any path picked with Browse this session. Nothing here is saved.

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::Mutex;
use winreg::{enums::HKEY_LOCAL_MACHINE, enums::HKEY_CURRENT_USER, RegKey};

static PICKED: Mutex<Option<HashMap<String, PathBuf>>> = Mutex::new(None);

/// Remember a full path (from the Browse dialog) for its file name.
pub(crate) fn remember(path: PathBuf) {
    if let Some(n) = path.file_name() {
        PICKED.lock().unwrap().get_or_insert_with(HashMap::new).insert(n.to_string_lossy().to_lowercase(), path);
    }
}

pub(crate) fn exe_path(name: &str) -> Option<PathBuf> {
    let key = name.to_lowercase();
    if let Some(p) = PICKED.lock().unwrap().as_ref().and_then(|m| m.get(&key)).cloned() {
        return Some(p);
    }
    running(&key).or_else(|| app_paths(&key))
}

fn running(name: &str) -> Option<PathBuf> {
    use windows_sys::Win32::Foundation::CloseHandle;
    use windows_sys::Win32::System::Diagnostics::ToolHelp::*;
    use windows_sys::Win32::System::Threading::{OpenProcess, QueryFullProcessImageNameW, PROCESS_NAME_WIN32, PROCESS_QUERY_LIMITED_INFORMATION};
    unsafe {
        let snap = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0);
        if snap.is_null() || snap as isize == -1 {
            return None;
        }
        let mut e: PROCESSENTRY32W = std::mem::zeroed();
        e.dwSize = std::mem::size_of::<PROCESSENTRY32W>() as u32;
        let mut found = None;
        let mut ok = Process32FirstW(snap, &mut e) != 0;
        while ok && found.is_none() {
            let len = e.szExeFile.iter().position(|&c| c == 0).unwrap_or(0);
            if String::from_utf16_lossy(&e.szExeFile[..len]).eq_ignore_ascii_case(name) {
                let h = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, e.th32ProcessID);
                if !h.is_null() {
                    let mut buf = [0u16; 1024];
                    let mut n = buf.len() as u32;
                    if QueryFullProcessImageNameW(h, PROCESS_NAME_WIN32, buf.as_mut_ptr(), &mut n) != 0 {
                        found = Some(PathBuf::from(String::from_utf16_lossy(&buf[..n as usize])));
                    }
                    CloseHandle(h);
                }
            }
            ok = Process32NextW(snap, &mut e) != 0;
        }
        CloseHandle(snap);
        found
    }
}

fn app_paths(name: &str) -> Option<PathBuf> {
    let sub = format!(r"Software\Microsoft\Windows\CurrentVersion\App Paths\{name}");
    [HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE].into_iter().find_map(|root| {
        let v: String = RegKey::predef(root).open_subkey(&sub).ok()?.get_value("").ok()?;
        let p = PathBuf::from(v.trim_matches('"'));
        p.exists().then_some(p)
    })
}

/// The file's icon as straight-alpha RGBA, `size` x `size`.
pub(crate) fn icon_rgba(path: &std::path::Path, size: u32) -> Option<Vec<u8>> {
    use windows_sys::Win32::Graphics::Gdi::*;
    use windows_sys::Win32::UI::Shell::SHDefExtractIconW;
    use windows_sys::Win32::UI::WindowsAndMessaging::{DestroyIcon, GetIconInfo, ICONINFO};
    let wide: Vec<u16> = path.as_os_str().to_string_lossy().encode_utf16().chain([0]).collect();
    unsafe {
        let mut icon = std::ptr::null_mut();
        if SHDefExtractIconW(wide.as_ptr(), 0, 0, &mut icon, std::ptr::null_mut(), size) != 0 || icon.is_null() {
            return None;
        }
        let mut ii: ICONINFO = std::mem::zeroed();
        let ok = GetIconInfo(icon, &mut ii) != 0;
        let n = size as usize;
        let read = |bmp: HBITMAP| -> Option<Vec<u8>> {
            if bmp.is_null() {
                return None;
            }
            let mut bi: BITMAPINFO = std::mem::zeroed();
            bi.bmiHeader = BITMAPINFOHEADER { biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32, biWidth: n as i32, biHeight: -(n as i32), biPlanes: 1, biBitCount: 32, ..std::mem::zeroed() };
            let mut px = vec![0u8; n * n * 4];
            let dc = GetDC(std::ptr::null_mut());
            let lines = GetDIBits(dc, bmp, 0, n as u32, px.as_mut_ptr() as _, &mut bi, DIB_RGB_COLORS);
            ReleaseDC(std::ptr::null_mut(), dc);
            (lines == n as i32).then_some(px)
        };
        let color = if ok { read(ii.hbmColor) } else { None };
        let mask = if ok { read(ii.hbmMask) } else { None };
        if ok {
            DeleteObject(ii.hbmColor);
            DeleteObject(ii.hbmMask);
        }
        DestroyIcon(icon);
        let mut px = color?;
        let has_alpha = px.chunks(4).any(|c| c[3] != 0);
        for (i, c) in px.chunks_mut(4).enumerate() {
            c.swap(0, 2); // BGRA -> RGBA
            if !has_alpha {
                // old icons: no alpha channel, transparency lives in the mask (black = opaque)
                c[3] = if mask.as_ref().is_some_and(|m| m[i * 4] != 0) { 0 } else { 255 };
            }
        }
        Some(px)
    }
}
