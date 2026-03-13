use std::cmp::Ordering;

use crate::config;
use crate::error::AptErrors;

/// Compares two package versions. The returned ordering applies to ver1 relative to ver2.
pub fn cmp_versions(ver1: &str, ver2: &str) -> Ordering {
    let result = raw::cmp_versions(ver1, ver2);
    match result {
        _ if result < 0 => Ordering::Less,
        _ if result == 0 => Ordering::Equal,
        _ => Ordering::Greater,
    }
}

/// Disk Space that `apt` will use for a transaction.
pub enum DiskSpace {
    /// Additional Disk Space required.
    Require(u64),
    /// Disk Space that will be freed.
    Free(u64),
}

impl std::fmt::Display for DiskSpace {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            DiskSpace::Require(bytes) => {
                write!(
                    f,
                    "{} of additional disk space will be used",
                    unit_str(*bytes, NumSys::Decimal)
                )
            }
            DiskSpace::Free(bytes) => {
                write!(
                    f,
                    "{} of disk space will be freed",
                    unit_str(*bytes, NumSys::Decimal)
                )
            }
        }
    }
}

/// Numeral System for unit conversion.
pub enum NumSys {
    /// Base 2 | 1024 | KibiByte (KiB)
    Binary,
    /// Base 10 | 1000 | KiloByte (KB)
    Decimal,
}

/// Converts bytes into human readable output.
pub fn unit_str(val: u64, base: NumSys) -> String {
    let val = val as f64;
    let (num, tera, giga, mega, kilo) = match base {
        NumSys::Binary => (1024.0_f64, "TiB", "GiB", "MiB", "KiB"),
        NumSys::Decimal => (1000.0_f64, "TB", "GB", "MB", "KB"),
    };

    let powers = [
        (num.powi(4), tera),
        (num.powi(3), giga),
        (num.powi(2), mega),
        (num, kilo),
    ];

    for (divisor, unit) in powers {
        if val >= divisor {
            return format!("{:.2} {unit}", val / divisor);
        }
    }
    format!("{val} B")
}

/// Converts seconds into a human readable time string.
pub fn time_str(seconds: u64) -> String {
    if seconds > 60 * 60 * 24 {
        return format!(
            "{}d {}h {}min {}s",
            seconds / 60 / 60 / 24,
            (seconds / 60 / 60) % 24,
            (seconds / 60) % 60,
            seconds % 60,
        );
    }
    if seconds > 60 * 60 {
        return format!(
            "{}h {}min {}s",
            (seconds / 60 / 60) % 24,
            (seconds / 60) % 60,
            seconds % 60,
        );
    }
    if seconds > 60 {
        return format!("{}min {}s", (seconds / 60) % 60, seconds % 60,);
    }
    format!("{seconds}s")
}

/// Get an APT-styled progress bar.
pub fn get_apt_progress_string(percent: f32, output_width: u32) -> String {
    raw::get_apt_progress_string(percent, output_width)
}

/// Lock the APT lockfile.
pub fn apt_lock() -> Result<(), AptErrors> {
    config::init_config_system();
    Ok(raw::apt_lock()?)
}

/// Unlock the APT lockfile.
pub fn apt_unlock() {
    config::init_config_system();
    raw::apt_unlock()
}

/// Lock the Dpkg lockfile.
pub fn apt_lock_inner() -> Result<(), AptErrors> {
    config::init_config_system();
    Ok(raw::apt_lock_inner()?)
}

/// Unlock the Dpkg lockfile.
pub fn apt_unlock_inner() {
    config::init_config_system();
    raw::apt_unlock_inner()
}

/// Check if the lockfile is locked.
pub fn apt_is_locked() -> bool {
    config::init_config_system();
    raw::apt_is_locked()
}

#[cxx::bridge]
pub(crate) mod raw {
    unsafe extern "C++" {
        include!("aptx/apt-pkg-c/util.h");

        pub fn cmp_versions(ver1: &str, ver2: &str) -> i32;
        pub fn quote_string(string: &str, bad: String) -> String;
        pub fn get_apt_progress_string(percent: f32, output_width: u32) -> String;
        pub fn apt_lock() -> Result<()>;
        pub fn apt_unlock();
        pub fn apt_lock_inner() -> Result<()>;
        pub fn apt_unlock_inner();
        pub fn apt_is_locked() -> bool;
    }
}
