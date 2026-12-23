//! Small OS helpers shared by the rest of the app.

/// The user's locale, e.g. "pl-PL" (Windows) or "pl_PL.UTF-8" (Linux/macOS).
pub fn locale() -> Option<String> {
    #[cfg(windows)]
    {
        use windows_sys::Win32::Globalization::GetUserDefaultLocaleName;
        let mut buf = [0u16; 85];
        let n = unsafe { GetUserDefaultLocaleName(buf.as_mut_ptr(), buf.len() as i32) };
        if n > 1 {
            return Some(String::from_utf16_lossy(&buf[..(n - 1) as usize]));
        }
        None
    }
    #[cfg(not(windows))]
    {
        for var in ["LC_ALL", "LC_MESSAGES", "LANG"] {
            if let Ok(v) = std::env::var(var) {
                if !v.is_empty() && v != "C" && v != "POSIX" && !v.starts_with("C.") {
                    return Some(v);
                }
            }
        }
        // GUI apps on macOS usually start without LANG: ask the system preferences.
        #[cfg(target_os = "macos")]
        if let Ok(out) = std::process::Command::new("defaults").args(["read", "-g", "AppleLocale"]).output() {
            let s = String::from_utf8_lossy(&out.stdout).trim().to_string();
            if !s.is_empty() {
                return Some(s);
            }
        }
        None
    }
}

/// Two-letter region from the locale ("pl_PL.UTF-8" -> "PL").
pub fn region() -> Option<String> {
    let loc = locale()?;
    let base = loc.split(['.', '@']).next()?;
    let region = base.split(['-', '_']).nth(1)?;
    (region.len() == 2).then(|| region.to_uppercase())
}

/// File name of the Soloist executable on this OS.
pub const SOLOIST_EXE: &str = if cfg!(windows) { "soloist.exe" } else { "soloist" };

/// Folder with settings, logs and caches. `OXYTONE_DATA_DIR` overrides it (tests, demo mode).
pub fn data_dir() -> std::path::PathBuf {
    if let Some(d) = std::env::var_os("OXYTONE_DATA_DIR") {
        return d.into();
    }
    let base = dirs::cache_dir().unwrap_or_else(std::env::temp_dir);
    base.join(if demo() { "oxytone-demo" } else { "oxytone" })
}

/// Started with `--demo`: fictional content, no account and no network.
pub fn demo() -> bool {
    static D: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *D.get_or_init(|| std::env::args().any(|a| a == "--demo"))
}

/// The app used to be called Rustify: take over its settings (and login) once. The old file stays.
pub fn migrate_settings() {
    if demo() || std::env::var_os("OXYTONE_DATA_DIR").is_some() {
        return;
    }
    let new = data_dir().join("settings.json");
    let Some(old) = dirs::cache_dir().map(|d| d.join("rustify").join("settings.json")) else { return };
    if !new.exists() && old.is_file() {
        let _ = std::fs::create_dir_all(data_dir());
        let _ = std::fs::copy(old, new);
    }
}

/// Local date and hour: (year, month, day, hour).
pub fn local_time() -> (i32, u32, u32, u32) {
    #[cfg(windows)]
    {
        let mut t = unsafe { std::mem::zeroed::<windows_sys::Win32::Foundation::SYSTEMTIME>() };
        unsafe { windows_sys::Win32::System::SystemInformation::GetLocalTime(&mut t) };
        (t.wYear as i32, t.wMonth as u32, t.wDay as u32, t.wHour as u32)
    }
    #[cfg(unix)]
    {
        let now = unsafe { libc::time(std::ptr::null_mut()) };
        let mut t = unsafe { std::mem::zeroed::<libc::tm>() };
        unsafe { libc::localtime_r(&now, &mut t) };
        (t.tm_year + 1900, t.tm_mon as u32 + 1, t.tm_mday as u32, t.tm_hour as u32)
    }
}

/// Our own top-level window with this title (other programs may use the same one).
#[cfg(windows)]
fn own_window(title: &str) -> windows_sys::Win32::Foundation::HWND {
    use windows_sys::Win32::UI::WindowsAndMessaging::{FindWindowExW, GetWindowThreadProcessId};
    let wide: Vec<u16> = title.encode_utf16().chain([0]).collect();
    let null = std::ptr::null_mut();
    let mut hwnd = null;
    loop {
        let mut pid = 0;
        unsafe {
            hwnd = FindWindowExW(null, hwnd, std::ptr::null(), wide.as_ptr());
            if hwnd.is_null() {
                return hwnd;
            }
            GetWindowThreadProcessId(hwnd, &mut pid);
        }
        if pid == std::process::id() {
            return hwnd;
        }
    }
}

/// Keeps the window with this title above the others (Windows; elsewhere the window kind does it).
pub fn keep_on_top(title: &str) {
    #[cfg(windows)]
    unsafe {
        use windows_sys::Win32::UI::WindowsAndMessaging::{HWND_TOPMOST, SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOSIZE, SetWindowPos};
        let hwnd = own_window(title);
        if !hwnd.is_null() {
            SetWindowPos(hwnd, HWND_TOPMOST, 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE);
        }
    }
    #[cfg(not(windows))]
    let _ = title;
}

/// Colours the system title bar like the window ground (Windows 11; older versions ignore it).
pub fn tint_titlebar(title: &str, color: gpui::Rgba) {
    #[cfg(windows)]
    unsafe {
        use windows_sys::Win32::Graphics::Dwm::{DWMWA_CAPTION_COLOR, DWMWA_TEXT_COLOR, DwmSetWindowAttribute};
        let hwnd = own_window(title);
        if !hwnd.is_null() {
            let b = |v: f32| (v * 255.).round() as u32;
            let (bar, text) = (b(color.r) | b(color.g) << 8 | b(color.b) << 16, 0x00ff_ffffu32);
            DwmSetWindowAttribute(hwnd, DWMWA_CAPTION_COLOR as u32, (&raw const bar).cast(), 4);
            DwmSetWindowAttribute(hwnd, DWMWA_TEXT_COLOR as u32, (&raw const text).cast(), 4);
        }
    }
    #[cfg(not(windows))]
    let _ = (title, color);
}
