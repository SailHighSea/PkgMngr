//! A few facts about this PC for the terminal's idle screen. They are only displayed.

use serde::Serialize;
use windows::{
    core::{w, HSTRING},
    Win32::{
        Storage::FileSystem::GetDiskFreeSpaceExW,
        System::Registry::{RegGetValueW, HKEY_LOCAL_MACHINE, RRF_RT_REG_SZ},
    },
};

#[derive(Serialize)]
pub struct Info {
    user: String,
    host: String,
    os: String,
    drive: String,
    free_gb: Option<u64>,
}

/// Windows 11 still calls itself version 10; only the build number tells them apart.
fn os_name(build: Option<u32>) -> &'static str {
    match build {
        Some(22000..) => "Windows 11",
        Some(_) => "Windows 10",
        None => "Windows",
    }
}

fn build_number() -> Option<u32> {
    let mut data = [0u16; 16];
    let mut size = size_of_val(&data) as u32;
    // SAFETY: the buffer is as long as `size` says.
    let result = unsafe {
        RegGetValueW(
            HKEY_LOCAL_MACHINE,
            w!(r"SOFTWARE\Microsoft\Windows NT\CurrentVersion"),
            w!("CurrentBuildNumber"),
            RRF_RT_REG_SZ,
            None,
            Some(data.as_mut_ptr().cast()),
            Some(&mut size),
        )
    };
    result.ok().ok()?;
    let length = data.iter().position(|&c| c == 0).unwrap_or(data.len());
    String::from_utf16_lossy(&data[..length]).parse().ok()
}

fn free_bytes(drive: &str) -> Option<u64> {
    let mut free = 0;
    // SAFETY: the path is NUL-terminated and the out-pointer is valid.
    unsafe { GetDiskFreeSpaceExW(&HSTRING::from(format!("{drive}\\")), Some(&mut free), None, None).ok()? };
    Some(free)
}

pub fn info() -> Info {
    let var = |name| std::env::var(name).unwrap_or_default();
    let drive = Some(var("SystemDrive")).filter(|d| !d.is_empty()).unwrap_or_else(|| "C:".into());
    Info {
        user: var("USERNAME"),
        host: var("COMPUTERNAME").to_lowercase(),
        os: os_name(build_number()).into(),
        free_gb: free_bytes(&drive).map(|bytes| bytes >> 30),
        drive,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn this_pc_is_described() {
        assert_eq!(os_name(Some(26200)), "Windows 11");
        assert_eq!(os_name(Some(19045)), "Windows 10");
        let info = info();
        assert!(info.os.starts_with("Windows 1"));
        assert!(info.free_gb.is_some());
    }
}
