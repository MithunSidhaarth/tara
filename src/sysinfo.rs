//! System glance: battery + fixed-disk free space, read ONCE when Tara opens (no
//! polling, no timers, no CPU/RAM). Windows reads are behind `cfg(windows)`; the
//! formatting helpers are pure and cross-platform so they can be unit-tested.

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum BatStatus {
    Discharging,
    Charging,
    Full,
}

#[derive(Clone, Debug)]
pub struct Battery {
    pub pct: u8,
    pub status: BatStatus,
    /// Windows' own estimate, minutes; None when Windows gives none / on AC.
    pub minutes_left: Option<i32>,
}

#[derive(Clone, Debug)]
pub struct Drive {
    pub letter: String, // "C:"
    pub label: String,  // volume label, may be empty
    pub free_gib: f64,
    pub size_gib: f64,
}

#[derive(Clone, Debug, Default)]
pub struct SysInfo {
    pub battery: Option<Battery>,
    pub drives: Vec<Drive>,
}

/// Explorer-style size: 1 GB = 1024³ bytes, labelled GB; ≥1024 GB → TB (2 dp).
/// Returns (number, unit). Mirrors the mock's GB(). Input is gibibytes.
pub fn gb_label(gib: f64) -> (String, &'static str) {
    if gib >= 1024.0 {
        (format!("{:.2}", gib / 1024.0), "TB")
    } else if gib < 10.0 {
        (format!("{gib:.1}"), "GB")
    } else {
        (format!("{}", gib.round() as i64), "GB")
    }
}

/// Minutes → "3 h 10 m" / "24 m".
pub fn hm(minutes: i32) -> String {
    let (h, m) = (minutes / 60, minutes % 60);
    if h > 0 {
        format!("{h} h {m} m")
    } else {
        format!("{m} m")
    }
}

/// Battery is low under 15% and discharging (the fill turns red + says "Low").
pub fn battery_low(pct: u8, status: BatStatus) -> bool {
    pct <= 15 && status == BatStatus::Discharging
}

/// A drive is low under 10% free.
pub fn disk_low(free_gib: f64, size_gib: f64) -> bool {
    size_gib > 0.0 && free_gib / size_gib < 0.10
}

#[cfg(windows)]
pub fn read() -> SysInfo {
    SysInfo {
        battery: read_battery(),
        drives: read_drives(),
    }
}

#[cfg(not(windows))]
pub fn read() -> SysInfo {
    SysInfo::default()
}

#[cfg(windows)]
fn read_battery() -> Option<Battery> {
    use windows::Win32::System::Power::{GetSystemPowerStatus, SYSTEM_POWER_STATUS};
    let mut s = SYSTEM_POWER_STATUS::default();
    if unsafe { GetSystemPowerStatus(&mut s) }.is_err() {
        return None;
    }
    // BatteryFlag bit 128 = no system battery (desktop); BatteryLifePercent 255 = unknown.
    if s.BatteryFlag & 128 != 0 || s.BatteryLifePercent > 100 {
        return None;
    }
    let online = s.ACLineStatus == 1;
    let status = if online {
        if s.BatteryLifePercent >= 99 {
            BatStatus::Full
        } else {
            BatStatus::Charging
        }
    } else {
        BatStatus::Discharging
    };
    // BatteryLifeTime: seconds remaining, 0xFFFFFFFF = unknown; only meaningful on battery.
    let minutes_left = if !online && s.BatteryLifeTime != u32::MAX {
        Some((s.BatteryLifeTime / 60) as i32)
    } else {
        None
    };
    Some(Battery {
        pct: s.BatteryLifePercent,
        status,
        minutes_left,
    })
}

#[cfg(windows)]
fn read_drives() -> Vec<Drive> {
    use windows::core::PCWSTR;
    use windows::Win32::Storage::FileSystem::{
        GetDiskFreeSpaceExW, GetDriveTypeW, GetLogicalDrives, GetVolumeInformationW,
    };
    const GIB: f64 = 1024.0 * 1024.0 * 1024.0;
    const DRIVE_FIXED: u32 = 3; // winbase.h DRIVE_FIXED (not re-exported by windows 0.58)
    let mut out = Vec::new();
    let mask = unsafe { GetLogicalDrives() };
    for i in 0..26u32 {
        if mask & (1 << i) == 0 {
            continue;
        }
        let letter = (b'A' + i as u8) as char;
        // "C:\" as a null-terminated wide string (must outlive the calls below).
        let root: [u16; 4] = [letter as u16, b':' as u16, b'\\' as u16, 0];
        let root_p = PCWSTR(root.as_ptr());
        if unsafe { GetDriveTypeW(root_p) } != DRIVE_FIXED {
            continue; // fixed drives only — no network/removable (a sleeping NAS would stall)
        }
        let mut free_avail: u64 = 0;
        let mut total: u64 = 0;
        let ok = unsafe {
            GetDiskFreeSpaceExW(root_p, Some(&mut free_avail), Some(&mut total), None)
        }
        .is_ok();
        if !ok || total == 0 {
            continue;
        }
        let mut name_buf = [0u16; 256];
        let label = unsafe {
            if GetVolumeInformationW(root_p, Some(&mut name_buf), None, None, None, None).is_ok() {
                let len = name_buf.iter().position(|&c| c == 0).unwrap_or(name_buf.len());
                String::from_utf16_lossy(&name_buf[..len])
            } else {
                String::new()
            }
        };
        out.push(Drive {
            letter: format!("{letter}:"),
            label,
            free_gib: free_avail as f64 / GIB,
            size_gib: total as f64 / GIB,
        });
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn gb_labels_use_explorer_units() {
        assert_eq!(gb_label(112.4), ("112".into(), "GB")); // ≥10 → rounded int
        assert_eq!(gb_label(6.1), ("6.1".into(), "GB")); // <10 → one decimal
        assert_eq!(gb_label(1210.0), ("1.18".into(), "TB")); // ≥1024 → TB, 2 dp
        assert_eq!(gb_label(1024.0), ("1.00".into(), "TB"));
    }

    #[test]
    fn hm_formats_time_left() {
        assert_eq!(hm(190), "3 h 10 m");
        assert_eq!(hm(24), "24 m");
        assert_eq!(hm(60), "1 h 0 m");
    }

    #[test]
    fn low_thresholds() {
        assert!(battery_low(9, BatStatus::Discharging));
        assert!(!battery_low(9, BatStatus::Charging)); // charging is never "low"
        assert!(!battery_low(20, BatStatus::Discharging));
        assert!(disk_low(40.0, 476.0)); // ~8% free
        assert!(!disk_low(112.0, 476.0)); // ~24% free
        assert!(!disk_low(1.0, 0.0)); // guard divide-by-zero
    }
}
