#[cfg(any(feature = "desktop", not(windows)))]
use crate::media::cmd;
#[cfg(feature = "desktop")]
use crate::media::{Result, err};
use std::path::Path;

pub fn soc_temperature() -> Option<f64> {
    #[cfg(target_os = "linux")]
    {
        let zones = std::fs::read_dir("/sys/class/thermal").ok()?;
        zones
            .flatten()
            .filter_map(|z| {
                if !z.file_name().to_string_lossy().starts_with("thermal_zone") {
                    return None;
                }
                let kind = std::fs::read_to_string(z.path().join("type"))
                    .ok()?
                    .to_lowercase();
                if !["cpu", "soc", "x86_pkg", "package"]
                    .iter()
                    .any(|k| kind.contains(k))
                {
                    return None;
                }
                let t = std::fs::read_to_string(z.path().join("temp"))
                    .ok()?
                    .trim()
                    .parse::<f64>()
                    .ok()?
                    / 1000.;
                (0.0..=130.0).contains(&t).then_some(t)
            })
            .max_by(f64::total_cmp)
    }
    #[cfg(not(target_os = "linux"))]
    {
        None
    }
}
#[cfg(feature = "desktop")]
use std::sync::Mutex;
#[cfg(feature = "desktop")]
use std::time::Instant;

#[cfg(windows)]
pub fn free(dir: &Path) -> Option<u64> {
    use std::{os::windows::ffi::OsStrExt, ptr::null_mut};
    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn GetDiskFreeSpaceExW(
            dir: *const u16,
            available: *mut u64,
            total: *mut u64,
            free: *mut u64,
        ) -> i32;
    }
    let path: Vec<_> = dir.as_os_str().encode_wide().chain([0]).collect();
    let mut bytes = 0;
    // SAFETY: path is a NUL-terminated UTF-16 string. Only the available-byte
    // output is requested, and its storage lives through the synchronous call.
    let ok = unsafe { GetDiskFreeSpaceExW(path.as_ptr(), &mut bytes, null_mut(), null_mut()) };
    (ok != 0).then_some(bytes)
}
#[cfg(not(windows))]
pub fn free(dir: &Path) -> Option<u64> {
    let out = cmd("df")
        .arg("-Pk")
        .arg(dir)
        .env("LC_ALL", "C")
        .output()
        .ok()?;
    if !out.status.success() {
        return None;
    }
    let line = std::str::from_utf8(&out.stdout).ok()?.lines().last()?;
    let fields = line.split_whitespace().collect::<Vec<_>>();
    let percent = fields.iter().position(|v| v.ends_with('%'))?;
    fields
        .get(percent.checked_sub(1)?)?
        .parse::<u64>()
        .ok()?
        .checked_mul(1024)
}

#[cfg(windows)]
pub fn volume(dir: &Path) -> Option<String> {
    use std::os::windows::ffi::OsStrExt;
    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn GetVolumePathNameW(path: *const u16, volume: *mut u16, len: u32) -> i32;
    }
    let input: Vec<_> = dir.as_os_str().encode_wide().chain([0]).collect();
    let mut buffer = vec![0u16; 32768];
    // SAFETY: The input is NUL-terminated and the output capacity matches len.
    let ok =
        unsafe { GetVolumePathNameW(input.as_ptr(), buffer.as_mut_ptr(), buffer.len() as u32) };
    if ok == 0 {
        return None;
    }
    let end = buffer.iter().position(|v| *v == 0)?;
    Some(String::from_utf16_lossy(&buffer[..end]).to_lowercase())
}
#[cfg(not(windows))]
pub fn volume(dir: &Path) -> Option<String> {
    use std::os::unix::fs::MetadataExt;
    Some(dir.metadata().ok()?.dev().to_string())
}

// No OS timer is installed. Disarming, closing the window or starting a new job
// invalidates the request. A stale UI timer cannot trigger a later power-off.
#[cfg(feature = "desktop")]
static READY: Mutex<Option<Instant>> = Mutex::new(None);
#[cfg(feature = "desktop")]
pub fn arm(enabled: bool) {
    if let Ok(mut state) = READY.lock() {
        *state = enabled.then(Instant::now);
    }
}
#[cfg(feature = "desktop")]
pub fn finish(sleep: bool) -> Result<()> {
    let at = READY.lock().map_err(err)?.take().ok_or("Arrêt annulé")?;
    if !(59..=90).contains(&at.elapsed().as_secs()) || cfg!(any(test, feature = "smoke")) {
        return Err("Arrêt annulé".into());
    }
    if sleep {
        #[cfg(windows)]
        {
            #[link(name = "PowrProf")]
            unsafe extern "system" {
                fn SetSuspendState(hibernate: u8, force: u8, disable_wake: u8) -> u8;
            }
            // No forced suspend and no change to wake event settings.
            if unsafe { SetSuspendState(0, 0, 0) } != 0 {
                return Ok(());
            }
        }
        #[cfg(target_os = "macos")]
        if cmd("pmset")
            .arg("sleepnow")
            .status()
            .map_err(err)?
            .success()
        {
            return Ok(());
        }
        #[cfg(not(any(windows, target_os = "macos")))]
        if cmd("systemctl")
            .arg("suspend")
            .status()
            .map_err(err)?
            .success()
        {
            return Ok(());
        }
        return Err("Veille impossible".into());
    }
    #[cfg(windows)]
    let status = cmd("shutdown.exe").args(["/s", "/t", "0"]).status();
    #[cfg(target_os = "macos")]
    let status = cmd("osascript")
        .args(["-e", r#"tell application "System Events" to shut down"#])
        .status();
    #[cfg(not(any(windows, target_os = "macos")))]
    let status = cmd("systemctl").arg("poweroff").status();
    if status.map_err(err)?.success() {
        Ok(())
    } else {
        Err("Arrêt annulé".into())
    }
}
// There is deliberately no permanent-delete fallback on any platform.
#[cfg(feature = "desktop")]
pub fn recycle(path: &Path) -> Result<()> {
    if cfg!(any(test, feature = "smoke")) {
        return Err("Corbeille indisponible".into());
    }
    #[cfg(windows)]
    let ok = std::thread::scope(|s| {
        s.spawn(|| crate::windows_bin::send(path).is_ok())
            .join()
            .unwrap_or(false)
    });
    #[cfg(target_os="macos")]
    let ok=cmd("osascript").args(["-l","JavaScript","-e",r#"function run(argv) {
        ObjC.import('Foundation')
        const url=$.NSURL.fileURLWithPath(argv[0])
        if (!$.NSFileManager.defaultManager.trashItemAtURLResultingItemURLError(url,null,null)) throw Error('Trash')
    }"#,"--"]).arg(path).status().is_ok_and(|s|s.success());
    #[cfg(not(any(windows, target_os = "macos")))]
    let ok = cmd("gio")
        .args(["trash", "--"])
        .arg(path)
        .status()
        .is_ok_and(|s| s.success());
    if ok && matches!(path.try_exists(), Ok(false)) {
        Ok(())
    } else {
        Err("Corbeille indisponible".into())
    }
}

#[cfg(windows)]
pub fn cpu_ticks() -> Option<(u64, u64)> {
    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn GetSystemTimes(idle: *mut u64, kernel: *mut u64, user: *mut u64) -> i32;
    }
    let (mut i, mut k, mut u) = (0, 0, 0);
    // FILETIME writes two DWORDs to each aligned 8-byte destination.
    (unsafe { GetSystemTimes(&mut i, &mut k, &mut u) } != 0).then_some((i, k + u))
}
#[cfg(target_os = "linux")]
pub fn cpu_ticks() -> Option<(u64, u64)> {
    let stat = std::fs::read_to_string("/proc/stat").ok()?;
    let t = stat
        .lines()
        .next()?
        .split_whitespace()
        .skip(1)
        .take(8)
        .map(str::parse::<u64>)
        .collect::<std::result::Result<Vec<_>, _>>()
        .ok()?;
    Some((
        *t.get(3)? + t.get(4).copied().unwrap_or_default(),
        t.iter().sum(),
    ))
}
#[cfg(not(any(windows, target_os = "linux")))]
pub fn cpu_ticks() -> Option<(u64, u64)> {
    None
}
