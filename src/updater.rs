//! Updates from the GitHub releases: looks for a newer version, downloads the package this copy
//! came in, checks its SHA-256 and swaps the files.
//!
//! The background process installs by itself; the editor installs when it closes or when the
//! person clicks the button. Copies it cannot replace (built from source, or in a folder the
//! user cannot write to) only learn that there is a new version.

use serde::Deserialize;
use sha2::{Digest, Sha256};
use std::fs;
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Mutex;
use std::time::{Duration, SystemTime};

const VERSION: &str = env!("CARGO_PKG_VERSION");
const API: &str = "https://api.github.com/repos/madebybit/ttlcd/releases/latest";
const DOWNLOADS: &str = "https://github.com/madebybit/ttlcd/releases/download/";
pub const PAGE: &str = "https://github.com/madebybit/ttlcd/releases/latest";
const DAY: Duration = Duration::from_secs(24 * 3600);
const RETRY: Duration = Duration::from_secs(1800);
/// Files replaced while in use on Windows; removed at the next start.
const OLD: &str = "ttlcd-old";

/// The "update automatically" setting.
pub static AUTO: AtomicBool = AtomicBool::new(false);
static BUSY: AtomicBool = AtomicBool::new(false);
static STATUS: Mutex<Status> = Mutex::new(Status::Idle);
static FOUND: Mutex<Option<Update>> = Mutex::new(None);

#[derive(Clone, Debug, PartialEq)]
pub enum Status {
    Idle,
    Checking,
    UpToDate,
    /// There is a new version, not downloaded.
    Available(String),
    /// The new version has to be installed by hand.
    Manual(String),
    Downloading(String, u8),
    /// Downloaded and checked.
    Ready(String),
    Installing,
    Failed(String),
}

/// What runs once the new version is in place.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum After {
    Editor,
    Background,
    Nothing,
}

/// How this copy was installed, which decides the package to download.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Kind {
    Setup,
    Zip,
    AppImage,
    Tar,
    Manual,
}

impl Kind {
    fn suffix(self) -> &'static str {
        match self {
            Kind::Setup => "-windows-x64-setup.exe",
            Kind::Zip => "-windows-x64.zip",
            Kind::AppImage => "-x86_64.AppImage",
            Kind::Tar => "-linux-x64.tar.gz",
            Kind::Manual => "",
        }
    }
}

#[derive(Clone, Debug)]
struct Update {
    version: String,
    kind: Kind,
    asset: Asset,
}

#[derive(Deserialize)]
struct Release {
    tag_name: String,
    assets: Vec<Asset>,
}

#[derive(Clone, Debug, Deserialize)]
struct Asset {
    name: String,
    size: u64,
    /// "sha256:<hex>"
    digest: Option<String>,
    browser_download_url: String,
}

pub fn status() -> Status {
    STATUS.lock().unwrap().clone()
}
fn set(s: Status) {
    *STATUS.lock().unwrap() = s;
}

/// Another address for the release list, to test updates without publishing one.
fn test_api() -> Option<String> {
    std::env::var("TTLCD_UPDATE_API").ok().filter(|s| !s.is_empty())
}

fn newer(a: &str, b: &str) -> bool {
    let parts = |v: &str| -> Option<Vec<u32>> { v.split('.').map(|p| p.parse().ok()).collect() };
    matches!((parts(a), parts(b)), (Some(a), Some(b)) if a > b)
}

fn writable(dir: &Path) -> bool {
    let f = dir.join(format!(".ttlcd-write-test-{}", std::process::id()));
    let ok = fs::write(&f, b"").is_ok();
    let _ = fs::remove_file(f);
    ok
}

/// `target/release/ttlcd`, `target/<triple>/debug/ttlcd`...: whoever builds it updates it.
fn built_here(exe: &Path) -> bool {
    let profile = exe.parent().and_then(|d| d.file_name()).is_some_and(|n| n == "release" || n == "debug");
    profile && exe.components().any(|c| c.as_os_str() == "target")
}

fn kind_of(exe: &Path) -> Kind {
    let Some(dir) = exe.parent() else { return Kind::Manual };
    if crate::CLI || !cfg!(target_arch = "x86_64") || built_here(exe) {
        return Kind::Manual;
    }
    if cfg!(windows) && dir.join("unins000.exe").is_file() {
        return Kind::Setup; // asks for administrator by itself where it has to
    }
    if !writable(dir) {
        return Kind::Manual;
    }
    if cfg!(windows) {
        Kind::Zip
    } else if !cfg!(target_os = "linux") {
        Kind::Manual
    } else if std::env::var_os("APPIMAGE").is_some_and(|a| Path::new(&a) == exe) {
        Kind::AppImage
    } else {
        Kind::Tar
    }
}

fn work_dir() -> PathBuf {
    dirs::cache_dir().unwrap_or_else(std::env::temp_dir).join("ttlcd").join("update")
}
/// Holds the last version that was installed or that failed to install.
fn tried_file() -> PathBuf {
    work_dir().join("tried")
}
fn tried() -> String {
    fs::read_to_string(tried_file()).unwrap_or_default().trim().to_string()
}

fn agent(limit: Duration) -> ureq::Agent {
    let tls = ureq::tls::TlsConfig::builder().root_certs(ureq::tls::RootCerts::PlatformVerifier).build();
    ureq::Agent::config_builder()
        .https_only(test_api().is_none())
        .tls_config(tls)
        .user_agent(format!("ttlcd/{VERSION}"))
        .timeout_connect(Some(Duration::from_secs(20)))
        .timeout_global(Some(limit))
        .build()
        .into()
}

/// The newest release, when it is newer than this one.
fn look() -> Result<Option<Update>, String> {
    let url = test_api().unwrap_or_else(|| API.into());
    let text = agent(Duration::from_secs(40)).get(&url).header("Accept", "application/vnd.github+json").call().and_then(|mut r| r.body_mut().read_to_string()).map_err(|e| e.to_string())?;
    let r: Release = serde_json::from_str(&text).map_err(|e| e.to_string())?;
    let exe = crate::self_exe().map_err(|e| e.to_string())?;
    Ok(pick(r, kind_of(&exe)))
}

fn pick(r: Release, mut kind: Kind) -> Option<Update> {
    let version = r.tag_name.trim_start_matches('v').to_string();
    if !newer(&version, VERSION) {
        return None;
    }
    let want = format!("ttlcd-{version}{}", kind.suffix());
    let official = |a: &Asset| test_api().is_some() || a.browser_download_url.starts_with(DOWNLOADS);
    let asset = r.assets.into_iter().find(|a| a.name == want && a.digest.is_some() && official(a));
    if asset.is_none() {
        kind = Kind::Manual;
    }
    let asset = asset.unwrap_or(Asset { name: String::new(), size: 0, digest: None, browser_download_url: String::new() });
    Some(Update { version, kind, asset })
}

fn sha256(f: &Path) -> std::io::Result<String> {
    let mut f = fs::File::open(f)?;
    let (mut h, mut buf) = (Sha256::new(), vec![0u8; 1 << 16]);
    loop {
        match f.read(&mut buf)? {
            0 => break,
            n => h.update(&buf[..n]),
        }
    }
    Ok(h.finalize().iter().map(|b| format!("{b:02x}")).collect())
}

fn intact(f: &Path, a: &Asset) -> bool {
    let want = a.digest.as_deref().and_then(|d| d.strip_prefix("sha256:")).unwrap_or("-");
    sha256(f).is_ok_and(|h| h.eq_ignore_ascii_case(want))
}

/// Downloads the package, unless it is already here from before, and checks it.
fn download(u: &Update) -> Result<(), String> {
    let (dir, file) = (work_dir(), work_dir().join(&u.asset.name));
    if intact(&file, &u.asset) {
        return Ok(());
    }
    // what an older download left
    for f in fs::read_dir(&dir).into_iter().flatten().flatten() {
        if f.path() != tried_file() {
            let _ = fs::remove_dir_all(f.path()).or_else(|_| fs::remove_file(f.path()));
        }
    }
    fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let part = dir.join("download.part");
    let r = agent(Duration::from_secs(3600)).get(&u.asset.browser_download_url).call().map_err(|e| e.to_string())?;
    let mut from = r.into_body().into_reader().take(u.asset.size + 1);
    let mut to = fs::File::create(&part).map_err(|e| e.to_string())?;
    let (mut buf, mut done) = (vec![0u8; 1 << 16], 0u64);
    loop {
        let n = from.read(&mut buf).map_err(|e| e.to_string())?;
        if n == 0 {
            break;
        }
        to.write_all(&buf[..n]).map_err(|e| e.to_string())?;
        done += n as u64;
        set(Status::Downloading(u.version.clone(), (done * 100 / u.asset.size.max(1)).min(100) as u8));
    }
    drop(to);
    if !intact(&part, &u.asset) {
        let _ = fs::remove_file(&part);
        return Err(crate::i18n::t("the downloaded file is damaged").into());
    }
    fs::rename(&part, &file).map_err(|e| e.to_string())
}

/// Looks for a new version now, and downloads it when `fetch` is set. False when it failed.
fn run(fetch: bool) -> bool {
    if BUSY.swap(true, Ordering::SeqCst) {
        return true;
    }
    set(Status::Checking);
    let r = look().and_then(|u| {
        *FOUND.lock().unwrap() = u.clone();
        let Some(u) = u else { return Ok(Status::UpToDate) };
        if u.kind == Kind::Manual {
            return Ok(Status::Manual(u.version));
        }
        if !fetch {
            return Ok(Status::Available(u.version));
        }
        download(&u).map(|_| Status::Ready(u.version))
    });
    let ok = r.is_ok();
    if let Err(e) = &r {
        say_err!("[ttlcd] update: {e}");
    }
    set(r.unwrap_or_else(Status::Failed));
    BUSY.store(false, Ordering::SeqCst);
    ok
}

/// The "check now" button (`fetch` off) and the "update" button (`fetch` on).
pub fn check(fetch: bool) {
    std::thread::spawn(move || run(fetch));
}

/// Looks for updates once a day for as long as the program runs, while the setting is on.
pub fn watch() {
    std::thread::spawn(|| {
        cleanup();
        std::thread::sleep(Duration::from_secs(if test_api().is_some() { 3 } else { 30 }));
        let mut next = SystemTime::now();
        loop {
            // by the clock of the system: a computer that slept still checks on time
            let busy = matches!(status(), Status::Ready(_) | Status::Installing);
            if AUTO.load(Ordering::Relaxed) && !busy && SystemTime::now() >= next {
                // a version that did not install is left for the button, or it would repeat forever
                let ok = run(false) && match status() {
                    Status::Available(v) if v != tried() => run(true),
                    _ => true,
                };
                next = SystemTime::now() + if ok { DAY } else { RETRY };
            }
            std::thread::sleep(Duration::from_secs(5));
        }
    });
}

/// True when a downloaded version can be installed without asking anything.
pub fn can_install_alone() -> bool {
    if !AUTO.load(Ordering::Relaxed) || !matches!(*STATUS.lock().unwrap(), Status::Ready(_)) {
        return false;
    }
    let Some(u) = FOUND.lock().unwrap().clone() else { return false };
    // installed for all users: the administrator prompt would show up out of nowhere
    u.version != tried() && crate::self_exe().is_ok_and(|e| e.parent().is_some_and(writable))
}

/// Puts the downloaded version in place. True: the caller must now end and start `exe` again
/// (`restart`). False: the Windows installer took over; it closes ttlcd and opens it again.
pub fn install(after: After) -> Result<Option<PathBuf>, String> {
    let r = install_now(after);
    match &r {
        Ok(_) => set(Status::Installing),
        Err(e) => {
            say_err!("[ttlcd] update: {e}");
            set(Status::Failed(e.clone()));
        }
    }
    r
}

fn install_now(after: After) -> Result<Option<PathBuf>, String> {
    let io = |e: std::io::Error| e.to_string();
    let u = FOUND.lock().unwrap().clone().ok_or("no update")?;
    let file = work_dir().join(&u.asset.name);
    let exe = crate::self_exe().map_err(io)?;
    fs::write(tried_file(), &u.version).map_err(io)?;
    if !intact(&file, &u.asset) {
        return Err(crate::i18n::t("the downloaded file is damaged").into());
    }
    match u.kind {
        Kind::Setup => {
            let dir = exe.parent().ok_or("no folder")?;
            let mode = match after {
                After::Editor => "editor",
                After::Background => "background",
                After::Nothing => "none",
            };
            // the choice in the settings is the current one, not the one made in the installer
            let start = if crate::autostart::enabled() { "autostart" } else { "!autostart" };
            let mut c = Command::new(&file);
            c.args(["/VERYSILENT", "/SUPPRESSMSGBOXES", "/NORESTART", if writable(dir) { "/CURRENTUSER" } else { "/ALLUSERS" }]);
            c.arg(format!("/update={mode}")).arg(format!("/MERGETASKS={start}"));
            start_detached(&mut c).map_err(io)?;
            return Ok(None);
        }
        Kind::AppImage => swap(&[(file, exe.clone())])?,
        Kind::Zip | Kind::Tar => {
            let new = work_dir().join("new");
            let _ = fs::remove_dir_all(&new);
            fs::create_dir_all(&new).map_err(io)?;
            unpack(&file, &new)?;
            let files = if u.kind == Kind::Zip { zip_files(&new, &exe) } else { tar_files(&new, &exe) };
            if !files.iter().any(|f| f.1 == exe) {
                return Err("the package has no ttlcd".into());
            }
            swap(&files)?;
            let _ = fs::remove_dir_all(&new);
        }
        Kind::Manual => return Err("manual".into()),
    }
    Ok(Some(exe))
}

/// Starts a program that outlives this one.
fn start_detached(c: &mut Command) -> std::io::Result<()> {
    crate::no_fd_leaks();
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        c.creation_flags(0x0000_0008 | 0x0000_0200); // DETACHED_PROCESS | CREATE_NEW_PROCESS_GROUP
    }
    c.stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).spawn().map(|_| ())
}

/// Runs the new version in place of this process, which must have released the LCD already.
/// On Linux it keeps the process id, so a systemd service goes on.
pub fn restart(exe: &Path, args: &[String]) {
    let mut c = Command::new(exe);
    c.args(args);
    #[cfg(unix)]
    {
        use std::os::unix::process::CommandExt;
        crate::no_fd_leaks();
        let e = c.exec();
        say_err!("[ttlcd] update: {e}");
    }
    #[cfg(not(unix))]
    if let Err(e) = start_detached(c.arg("--after-gui")) {
        say_err!("[ttlcd] update: {e}");
    }
}

/// `tar` is part of Linux and of Windows 10 and later, where it also opens zip files.
fn unpack(file: &Path, to: &Path) -> Result<(), String> {
    #[cfg(windows)]
    let mut c = {
        use std::os::windows::process::CommandExt;
        let root = std::env::var_os("SystemRoot").unwrap_or_else(|| "C:\\Windows".into());
        let mut c = Command::new(Path::new(&root).join("System32").join("tar.exe"));
        c.creation_flags(0x0800_0000); // CREATE_NO_WINDOW
        c
    };
    #[cfg(not(windows))]
    let mut c = Command::new("tar");
    let out = c.arg("-xf").arg(file).arg("-C").arg(to).stdin(Stdio::null()).output().map_err(|e| format!("tar: {e}"))?;
    if out.status.success() { Ok(()) } else { Err(format!("tar: {}", String::from_utf8_lossy(&out.stderr).trim())) }
}

/// Every file of the zip goes to the same place beside ttlcd.exe.
fn zip_files(new: &Path, exe: &Path) -> Vec<(PathBuf, PathBuf)> {
    fn walk(dir: &Path, to: &Path, out: &mut Vec<(PathBuf, PathBuf)>) {
        for f in fs::read_dir(dir).into_iter().flatten().flatten() {
            let (from, to) = (f.path(), to.join(f.file_name()));
            if from.is_dir() {
                walk(&from, &to, out);
            } else if !(to.exists() && to.extension().is_some_and(|e| e == "config")) {
                out.push((from, to)); // LibreHardwareMonitor keeps its settings in a .config file
            }
        }
    }
    let mut out = vec![];
    if let Some(dir) = exe.parent() {
        walk(new, dir, &mut out);
    }
    // the exe may have been renamed
    if let Some(f) = out.iter_mut().find(|f| f.0 == new.join("ttlcd.exe")) {
        f.1 = exe.to_path_buf();
    }
    out
}

/// The program, and ffmpeg where install.sh put it (or beside the program, in the unpacked folder).
fn tar_files(new: &Path, exe: &Path) -> Vec<(PathBuf, PathBuf)> {
    let Some(top) = fs::read_dir(new).ok().and_then(|mut d| d.find_map(|f| f.ok().map(|f| f.path()).filter(|p| p.is_dir()))) else { return vec![] };
    let mut out = vec![(top.join("ttlcd"), exe.to_path_buf())];
    if let Some(dir) = exe.parent() {
        let places = [Some(dir.join("ffmpeg")), dir.parent().map(|d| d.join("lib/ttlcd/ffmpeg"))];
        if let Some(f) = places.into_iter().flatten().find(|f| f.is_file()) {
            out.push((top.join("ffmpeg"), f));
        }
    }
    out.retain(|f| f.0.is_file());
    out
}

fn with_suffix(f: &Path, s: &str) -> PathBuf {
    let mut n = f.file_name().unwrap_or_default().to_os_string();
    n.push(".");
    n.push(s);
    f.with_file_name(n)
}

fn same(a: &Path, b: &Path) -> bool {
    let len = |f: &Path| fs::metadata(f).map(|m| m.len()).ok();
    len(a).is_some() && len(a) == len(b) && matches!((sha256(a), sha256(b)), (Ok(a), Ok(b)) if a == b)
}

/// Replaces the second file of each pair with the first one: all of them, or none if any fails.
/// Files in use can be replaced too, because they are renamed and not written over.
fn swap(files: &[(PathBuf, PathBuf)]) -> Result<(), String> {
    let changed: Vec<_> = files.iter().filter(|(from, to)| !same(from, to)).collect();
    let fresh = |to: &Path| with_suffix(to, "ttlcd-new");
    let copy = |from: &Path, to: &Path| -> std::io::Result<()> {
        fs::create_dir_all(to.parent().unwrap_or(to))?;
        fs::copy(from, fresh(to))?;
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            fs::set_permissions(fresh(to), fs::Permissions::from_mode(0o755))?;
        }
        fs::File::options().write(true).open(fresh(to))?.sync_all()
    };
    let mut done: Vec<&Path> = vec![];
    let mut r = changed.iter().try_for_each(|(from, to)| copy(from, to));
    for (_, to) in &changed {
        if r.is_err() {
            break;
        }
        let old = with_suffix(to, OLD);
        let _ = fs::remove_file(&old);
        let had = to.exists();
        r = if had { fs::rename(to, &old) } else { Ok(()) };
        if r.is_ok() {
            r = fs::rename(fresh(to), to);
            if r.is_ok() {
                done.push(to);
            } else if had {
                let _ = fs::rename(&old, to);
            }
        }
    }
    if let Err(e) = r {
        for to in done {
            let _ = fs::remove_file(to);
            let _ = fs::rename(with_suffix(to, OLD), to);
        }
        for (_, to) in &changed {
            let _ = fs::remove_file(fresh(to));
        }
        return Err(e.to_string());
    }
    // on Windows the ones in use stay until the next start
    for (_, to) in &changed {
        let _ = fs::remove_file(with_suffix(to, OLD));
    }
    Ok(())
}

/// Removes what the last update left: replaced files and the package already installed.
fn cleanup() {
    if let Some(dir) = crate::self_exe().ok().and_then(|e| e.parent().map(Path::to_path_buf)).filter(|_| cfg!(windows)) {
        for d in [dir.join("sensores"), dir] {
            for f in fs::read_dir(d).into_iter().flatten().flatten().map(|f| f.path()) {
                if f.extension().is_some_and(|e| e == OLD) {
                    let _ = fs::remove_file(f);
                }
            }
        }
    }
    if !newer(&tried(), VERSION) {
        for f in fs::read_dir(work_dir()).into_iter().flatten().flatten().map(|f| f.path()) {
            let current = f.file_name().is_some_and(|n| n.to_string_lossy().starts_with(&format!("ttlcd-{VERSION}-")));
            if current {
                let _ = fs::remove_file(f);
            }
        }
    }
}

/// True once after an update to this version, for the editor to say so.
pub fn just_updated() -> bool {
    tried() == VERSION && fs::remove_file(tried_file()).is_ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("ttlcd-update-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&d);
        fs::create_dir_all(&d).unwrap();
        d
    }

    #[test]
    fn compares_versions_as_numbers() {
        assert!(newer("0.16.0", "0.15.1") && newer("0.15.10", "0.15.9") && newer("1.0.0", "0.99.9"));
        assert!(!newer("0.15.1", "0.15.1") && !newer("0.15.0", "0.15.1") && !newer("0.16.0-beta", "0.15.1") && !newer("", "0.15.1"));
    }

    #[test]
    fn picks_the_package_of_this_install() {
        let asset = |name: &str, digest: Option<&str>, url: &str| Asset { name: name.into(), size: 1, digest: digest.map(Into::into), browser_download_url: format!("{url}{name}") };
        let release = |tag: &str, digest, url| Release { tag_name: tag.into(), assets: vec![asset("ttlcd-99.0.0-windows-x64.zip", digest, url), asset("ttlcd-99.0.0-windows-x64-setup.exe", digest, url)] };
        let sum = Some("sha256:00");
        assert_eq!(pick(release("v99.0.0", sum, DOWNLOADS), Kind::Setup).unwrap().asset.name, "ttlcd-99.0.0-windows-x64-setup.exe");
        assert!(pick(release("v0.0.1", sum, DOWNLOADS), Kind::Setup).is_none());
        // nothing to install by itself: no such package, no checksum, or from somewhere else
        assert_eq!(pick(release("v99.0.0", sum, DOWNLOADS), Kind::Tar).unwrap().kind, Kind::Manual);
        assert_eq!(pick(release("v99.0.0", None, DOWNLOADS), Kind::Zip).unwrap().kind, Kind::Manual);
        assert_eq!(pick(release("v99.0.0", sum, "https://example.com/"), Kind::Zip).unwrap().kind, Kind::Manual);
    }

    #[test]
    fn refuses_a_damaged_file() {
        let f = temp("sum").join("a");
        fs::write(&f, "abc").unwrap();
        let a = |d: &str| Asset { name: "a".into(), size: 3, digest: Some(d.into()), browser_download_url: String::new() };
        assert!(intact(&f, &a("sha256:ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad")));
        assert!(!intact(&f, &a("sha256:00")) && !intact(&f, &a("")));
    }

    #[test]
    fn swaps_all_files_or_none() {
        let d = temp("swap");
        let w = |n: &str, s: &str| {
            fs::write(d.join(n), s).unwrap();
            d.join(n)
        };
        let (n1, n2, t1, t2) = (w("n1", "new1"), w("n2", "new2"), w("t1", "old1"), w("t2", "old2"));
        let read = |f: &Path| fs::read_to_string(f).unwrap();
        // the second one is missing: the first stays as it was
        assert!(swap(&[(n1.clone(), t1.clone()), (d.join("none"), t2.clone())]).is_err());
        assert_eq!((read(&t1), read(&t2)), ("old1".into(), "old2".into()));
        // the second one cannot be put in place (a folder with files is there): same
        let blocked = d.join("blocked");
        fs::create_dir_all(with_suffix(&blocked, OLD).join("x")).unwrap();
        fs::write(&blocked, "b").unwrap();
        assert!(swap(&[(n1.clone(), t1.clone()), (n2.clone(), blocked.clone())]).is_err());
        assert_eq!((read(&t1), read(&blocked)), ("old1".into(), "b".into()));
        swap(&[(n1, t1.clone()), (n2, t2.clone())]).unwrap();
        assert_eq!((read(&t1), read(&t2)), ("new1".into(), "new2".into()));
        assert!(!with_suffix(&t1, OLD).exists() && !with_suffix(&t1, "ttlcd-new").exists());
    }

    #[test]
    fn leaves_builds_from_source_alone() {
        assert!(built_here(Path::new("/home/a/ttlcd/target/release/ttlcd")));
        assert!(built_here(Path::new("/home/a/ttlcd/target/x86_64-unknown-linux-gnu/debug/ttlcd")));
        assert!(!built_here(Path::new("/home/a/.local/bin/ttlcd")));
    }
}
