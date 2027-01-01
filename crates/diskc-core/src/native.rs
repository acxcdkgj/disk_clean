//! Small Windows interop helpers: Recycle Bin, recycle-via-shell, elevation check, settings, registry.

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct RecycleBinInfo {
    pub bytes: u64,
    pub items: u64,
}

#[cfg(windows)]
mod imp {
    use super::RecycleBinInfo;
    use std::ffi::OsStr;
    use std::os::windows::ffi::OsStrExt;

    use windows_sys::Win32::Foundation::HWND;
    use windows_sys::Win32::Security::{GetTokenInformation, TokenElevation, TOKEN_ELEVATION, TOKEN_QUERY};
    use windows_sys::Win32::System::Registry::{RegCloseKey, RegOpenKeyExW, RegQueryValueExW, HKEY, KEY_READ, REG_SZ};
    use windows_sys::Win32::System::Threading::{GetCurrentProcess, OpenProcessToken};
    use windows_sys::Win32::UI::Shell::{
        SHFileOperationW, SHQueryRecycleBinW, SHEmptyRecycleBinW, SHFILEOPSTRUCTW, SHQUERYRBINFO, ShellExecuteW,
    };

    const FO_DELETE: u32 = 0x0003;
    const FOF_SILENT: u16 = 0x0004;
    const FOF_NOCONFIRMATION: u16 = 0x0010;
    const FOF_ALLOWUNDO: u16 = 0x0040;
    const FOF_NOERRORUI: u16 = 0x0400;
    const SHERB_NOCONFIRMATION: u32 = 0x1;
    const SHERB_NOPROGRESSUI: u32 = 0x2;
    const SHERB_NOSOUND: u32 = 0x4;

    pub fn wide(s: &str) -> Vec<u16> {
        OsStr::new(s).encode_wide().chain(std::iter::once(0)).collect()
    }

    /// Total size and item count across all drives' Recycle Bins.
    pub fn query_recycle_bin() -> RecycleBinInfo {
        let mut info = SHQUERYRBINFO { cbSize: std::mem::size_of::<SHQUERYRBINFO>() as u32, i64Size: 0, i64NumItems: 0 };
        let hr = unsafe { SHQueryRecycleBinW(std::ptr::null(), &mut info) };
        if hr >= 0 { RecycleBinInfo { bytes: info.i64Size.max(0) as u64, items: info.i64NumItems.max(0) as u64 } } else { RecycleBinInfo::default() }
    }

    pub fn empty_recycle_bin() -> bool {
        let hr = unsafe { SHEmptyRecycleBinW(std::ptr::null_mut(), std::ptr::null(), SHERB_NOCONFIRMATION | SHERB_NOPROGRESSUI | SHERB_NOSOUND) };
        // S_OK, or E_UNEXPECTED when the bin was already empty.
        hr == 0 || hr == 0x8000_FFFFu32 as i32
    }

    /// Sends one file to the Recycle Bin without any dialog or sound.
    pub fn move_to_recycle_bin(full_path: &str) -> bool {
        // pFrom must be double-NUL terminated.
        let mut from: Vec<u16> = wide(full_path);
        from.push(0);
        let mut op: SHFILEOPSTRUCTW = unsafe { std::mem::zeroed() };
        op.wFunc = FO_DELETE;
        op.pFrom = from.as_ptr();
        op.fFlags = FOF_ALLOWUNDO | FOF_NOCONFIRMATION | FOF_SILENT | FOF_NOERRORUI;
        let hr = unsafe { SHFileOperationW(&mut op) };
        hr == 0 && op.fAnyOperationsAborted == 0
    }

    /// True when the current process runs with an elevated (administrator) token.
    pub fn is_elevated() -> bool {
        unsafe {
            let mut token = std::ptr::null_mut();
            if OpenProcessToken(GetCurrentProcess(), TOKEN_QUERY, &mut token) == 0 {
                return false;
            }
            let mut elevation = TOKEN_ELEVATION { TokenIsElevated: 0 };
            let mut size = 0u32;
            let ok = GetTokenInformation(
                token,
                TokenElevation,
                &mut elevation as *mut _ as *mut _,
                std::mem::size_of::<TOKEN_ELEVATION>() as u32,
                &mut size,
            );
            windows_sys::Win32::Foundation::CloseHandle(token);
            ok != 0 && elevation.TokenIsElevated != 0
        }
    }

    /// Opens a URI such as "ms-settings:storagesense" with the default handler.
    pub fn shell_open(uri: &str) -> bool {
        let verb = wide("open");
        let target = wide(uri);
        let result = unsafe { ShellExecuteW(std::ptr::null_mut() as HWND, verb.as_ptr(), target.as_ptr(), std::ptr::null(), std::ptr::null(), 1) };
        result as isize > 32
    }

    /// Reads a REG_SZ / REG_EXPAND_SZ value. Returns None when the key or value is missing.
    pub fn registry_string(root: HKEY, subkey: &str, value: &str) -> Option<String> {
        unsafe {
            let mut key: HKEY = std::ptr::null_mut();
            let sub = wide(subkey);
            if RegOpenKeyExW(root, sub.as_ptr(), 0, KEY_READ, &mut key) != 0 {
                return None;
            }
            let name = wide(value);
            let mut kind = 0u32;
            let mut size = 0u32;
            let mut status = RegQueryValueExW(key, name.as_ptr(), std::ptr::null(), &mut kind, std::ptr::null_mut(), &mut size);
            if status != 0 || size == 0 || (kind != REG_SZ && kind != windows_sys::Win32::System::Registry::REG_EXPAND_SZ) {
                RegCloseKey(key);
                return None;
            }
            let mut buf: Vec<u16> = vec![0; (size as usize).div_ceil(2) + 1];
            status = RegQueryValueExW(key, name.as_ptr(), std::ptr::null(), &mut kind, buf.as_mut_ptr() as *mut u8, &mut size);
            RegCloseKey(key);
            if status != 0 {
                return None;
            }
            let len = buf.iter().position(|&c| c == 0).unwrap_or(buf.len());
            Some(String::from_utf16_lossy(&buf[..len]))
        }
    }
}

#[cfg(windows)]
pub use imp::{empty_recycle_bin, is_elevated, move_to_recycle_bin, query_recycle_bin, registry_string, shell_open};

#[cfg(not(windows))]
mod stub {
    use super::RecycleBinInfo;
    pub fn query_recycle_bin() -> RecycleBinInfo {
        RecycleBinInfo::default()
    }
    pub fn empty_recycle_bin() -> bool {
        false
    }
    pub fn move_to_recycle_bin(_full_path: &str) -> bool {
        false
    }
    pub fn is_elevated() -> bool {
        false
    }
    pub fn shell_open(_uri: &str) -> bool {
        false
    }
}

#[cfg(not(windows))]
pub use stub::{empty_recycle_bin, is_elevated, move_to_recycle_bin, query_recycle_bin, shell_open};
