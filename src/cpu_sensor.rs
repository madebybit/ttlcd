//! Windows CPU temperature helper: drives the LibreHardwareMonitor copy bundled in the release
//! (`<ttlcd dir>/sensores/LibreHardwareMonitor.exe`). Windows only exposes CPU temperatures to a
//! kernel driver, so LHM (with its PawnIO driver) runs elevated through a logon task that is
//! registered once with the user's approval (one UAC prompt).

#[allow(dead_code)]
pub const TASK: &str = "ttlcd LibreHardwareMonitor";

pub fn bundled_lhm() -> Option<std::path::PathBuf> {
    let p = std::env::current_exe().ok()?.parent()?.join("sensores").join("LibreHardwareMonitor.exe");
    (cfg!(windows) && p.is_file()).then_some(p)
}

/// Logon task that runs `exe` elevated for `user`, for as long as it takes.
#[cfg(any(windows, test))]
fn task_xml(exe: &str, user: &str) -> String {
    let esc = |s: &str| s.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;");
    let (exe, user) = (esc(exe), esc(user));
    format!(
        r#"<?xml version="1.0" encoding="UTF-16"?>
<Task version="1.2" xmlns="http://schemas.microsoft.com/windows/2004/02/mit/task">
  <Triggers><LogonTrigger><Enabled>true</Enabled><UserId>{user}</UserId></LogonTrigger></Triggers>
  <Principals><Principal id="Author"><UserId>{user}</UserId><LogonType>InteractiveToken</LogonType><RunLevel>HighestAvailable</RunLevel></Principal></Principals>
  <Settings>
    <MultipleInstancesPolicy>IgnoreNew</MultipleInstancesPolicy>
    <DisallowStartIfOnBatteries>false</DisallowStartIfOnBatteries>
    <StopIfGoingOnBatteries>false</StopIfGoingOnBatteries>
    <ExecutionTimeLimit>PT0S</ExecutionTimeLimit>
  </Settings>
  <Actions Context="Author"><Exec><Command>"{exe}"</Command></Exec></Actions>
</Task>"#
    )
}

#[cfg(windows)]
mod imp {
    use super::*;
    use std::os::windows::process::CommandExt;
    const NO_WINDOW: u32 = 0x0800_0000;

    fn wide(s: &str) -> Vec<u16> {
        s.encode_utf16().chain(Some(0)).collect()
    }

    /// Is the logon task registered?
    pub fn task_exists() -> bool {
        std::process::Command::new("schtasks").args(["/Query", "/TN", TASK]).creation_flags(NO_WINDOW).output().map(|o| o.status.success()).unwrap_or(false)
    }

    /// Start LHM through the existing task (no UAC). Returns false if that is not possible.
    pub fn start_via_task() -> bool {
        std::process::Command::new("schtasks").args(["/Run", "/TN", TASK]).creation_flags(NO_WINDOW).output().map(|o| o.status.success()).unwrap_or(false)
    }

    /// The task as a file for `schtasks /XML`: its other options cannot turn off the limit of 3
    /// days nor the stop on battery power.
    fn write_task(exe: &std::path::Path) -> std::io::Result<std::path::PathBuf> {
        let var = |k| std::env::var(k).unwrap_or_default();
        let xml = task_xml(&exe.to_string_lossy(), &format!("{}\\{}", var("USERDOMAIN"), var("USERNAME")));
        let file = std::env::temp_dir().join("ttlcd-task.xml");
        let bytes: Vec<u8> = Some(0xfeff).into_iter().chain(xml.encode_utf16()).flat_map(u16::to_le_bytes).collect();
        std::fs::write(&file, bytes)?;
        Ok(file)
    }

    /// Needs administrator: cargo test -- --ignored windows_accepts_the_task
    #[test]
    #[ignore]
    fn windows_accepts_the_task() {
        let name = "ttlcd test task";
        let run = |a: &[&str]| {
            let o = std::process::Command::new("schtasks").args(a).output().unwrap();
            assert!(o.status.success(), "{a:?}: {}", String::from_utf8_lossy(&o.stderr));
            String::from_utf8_lossy(&o.stdout).replace('\0', "")
        };
        let file = write_task(std::path::Path::new("C:\\Program Files\\A & B\\x.exe")).unwrap();
        run(&["/Create", "/F", "/TN", name, "/XML", file.to_str().unwrap()]);
        let xml = run(&["/Query", "/TN", name, "/XML"]);
        run(&["/Delete", "/F", "/TN", name]);
        println!("{xml}");
        for part in ["<ExecutionTimeLimit>PT0S<", "<StopIfGoingOnBatteries>false<", "<DisallowStartIfOnBatteries>false<", "HighestAvailable", "A &amp; B"] {
            assert!(xml.contains(part), "{part}");
        }
    }

    /// Register the logon task (highest privileges) and start LHM now. Shows one UAC prompt and
    /// waits for the answer, so it must not run on the window's thread.
    pub fn enable() -> Result<(), String> {
        let exe = bundled_lhm().ok_or(crate::i18n::t("LibreHardwareMonitor not found in ttlcd's 'sensores' folder"))?;
        let file = write_task(&exe).map_err(|e| e.to_string())?;
        let params = format!("/c schtasks /Create /F /TN \"{TASK}\" /XML \"{}\" && schtasks /Run /TN \"{TASK}\"", file.display());
        let r = unsafe {
            windows_sys::Win32::UI::Shell::ShellExecuteW(
                std::ptr::null_mut(),
                wide("runas").as_ptr(),
                wide("cmd.exe").as_ptr(),
                wide(&params).as_ptr(),
                std::ptr::null(),
                0, // SW_HIDE
            )
        };
        if r as isize > 32 { Ok(()) } else { Err(crate::i18n::t("administrator request cancelled or denied").into()) }
    }
}

#[cfg(not(windows))]
mod imp {
    pub fn task_exists() -> bool {
        false
    }
    pub fn start_via_task() -> bool {
        false
    }
    pub fn enable() -> Result<(), String> {
        Err("not needed outside Windows".into())
    }
}

pub use imp::{enable, start_via_task, task_exists};

#[cfg(test)]
mod tests {
    #[test]
    fn task_has_no_time_limit_and_escapes_names() {
        let x = super::task_xml("C:\\A & B\\x.exe", "PC\\a<b");
        assert!(x.contains("<ExecutionTimeLimit>PT0S<") && x.contains("A &amp; B\\x.exe") && x.contains("PC\\a&lt;b"));
    }
}
