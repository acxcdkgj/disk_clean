//! Tiny local-time helper (no date library needed on Windows).

/// A wall-clock date and time in the machine's local time zone.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct LocalTime {
    pub year: u16,
    pub month: u8,
    pub day: u8,
    pub hour: u8,
    pub minute: u8,
    pub second: u8,
}

impl LocalTime {
    /// The current local time.
    pub fn now() -> Self {
        #[cfg(windows)]
        {
            let mut st = windows_sys::Win32::Foundation::SYSTEMTIME::default();
            unsafe { windows_sys::Win32::System::SystemInformation::GetLocalTime(&mut st) };
            Self::from_systemtime(&st)
        }
        #[cfg(not(windows))]
        {
            // Only used to keep rust-analyzer/tests happy on non-Windows hosts.
            Self { year: 2026, month: 1, day: 1, hour: 0, minute: 0, second: 0 }
        }
    }

    /// Converts a UTC [`SystemTime`](std::time::SystemTime) to local time.
    pub fn from_system_time(utc: std::time::SystemTime) -> Self {
        #[cfg(windows)]
        {
            use windows_sys::Win32::Foundation::{FILETIME, SYSTEMTIME};
            use windows_sys::Win32::System::Time::{FileTimeToSystemTime, SystemTimeToTzSpecificLocalTime};
            let secs = match utc.duration_since(std::time::UNIX_EPOCH) {
                Ok(d) => d.as_secs() as i64,
                Err(e) => -(e.duration().as_secs() as i64),
            };
            // Windows FILETIME counts 100 ns ticks from 1601-01-01; overflow is ~year 30828.
            let ticks = (secs + 11_644_473_600) * 10_000_000;
            let ft = FILETIME { dwLowDateTime: (ticks & 0xFFFF_FFFF) as u32, dwHighDateTime: (ticks >> 32) as u32 };
            let mut st = SYSTEMTIME::default();
            let mut local = SYSTEMTIME::default();
            unsafe {
                if FileTimeToSystemTime(&ft, &mut st) != 0 && SystemTimeToTzSpecificLocalTime(std::ptr::null(), &st, &mut local) != 0 {
                    return Self::from_systemtime(&local);
                }
            }
            Self::now()
        }
        #[cfg(not(windows))]
        {
            let _ = utc;
            Self::now()
        }
    }

    #[cfg(windows)]
    fn from_systemtime(st: &windows_sys::Win32::Foundation::SYSTEMTIME) -> Self {
        Self {
            year: st.wYear,
            month: st.wMonth as u8,
            day: st.wDay as u8,
            hour: st.wHour as u8,
            minute: st.wMinute as u8,
            second: st.wSecond as u8,
        }
    }

    /// Whole calendar days between `self` and an earlier time (negative if `earlier` is in the future).
    pub fn days_since(&self, earlier: LocalTime) -> i64 {
        // Stephen H. Smith's days-from-civil algorithm.
        fn day_number(t: LocalTime) -> i64 {
            let y = t.year as i64 - if t.month <= 2 { 1 } else { 0 };
            let era = if y >= 0 { y } else { y - 399 } / 400;
            let yoe = y - era * 400;
            let m = t.month as i64;
            let doy = (153 * (m + if m > 2 { -3 } else { 9 }) + 2) / 5 + t.day as i64 - 1;
            let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
            era * 146_097 + doe - 719_468
        }
        day_number(*self) - day_number(earlier)
    }
}
