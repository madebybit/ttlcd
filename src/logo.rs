//! Custom boot and standby videos for one MineCube face, and the boot video of the TH360 V3 Ultra.
//!
//! Boot: a "logo" transport is stored in /media/logo/<slot>/ and, once confirmed, the face
//! plays logo_<n>.mp4 from there at power-on instead of its built-in video.
//! Standby: a "suspend" transport is stored in /media/suspend/ and, once confirmed, the face
//! plays suspend_<n>.mp4 on its standby screen. That screen is shown after the boot video, when
//! a program stops streaming, and while the computer sleeps.
//! Either falls back to the built-in video when the file is missing. Faces at 0 or 180 degrees
//! use n = 0, faces at 90 or 270 degrees n = 1.
//!
//! Sequence: conn -> transport {"type",fileSize,fileName} -> file blocks (same block frame as
//! real-time images) -> final block answered with 200 -> transported {fileName,md5}.
//!
//! Nothing else may write to the face during the transfer: real-time image blocks from another
//! program are taken as file blocks. The transported request is sent once only: the face closes
//! its file handle while answering it, and a second one closes that handle again.

use crate::device::{KNOWN_PIDS, MINECUBE_PID, TH360_PID, VENDOR};
use crate::hid::{self, HidDevice};
use crate::protocol as p;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

/// Largest file accepted: the block counter is 16 bits wide.
const MAX_BYTES: usize = 0xffff * p::RT_DATA;

fn now_ms() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_millis() as u64).unwrap_or(0)
}

/// Label of the TH360 V3 Ultra, the only single-panel cooler these uploads may talk to. Only
/// its boot video has been tested, so standby and sync do not accept it.
pub const PANEL: &str = "panel";

/// Does this HID device answer to `label`? Cube faces match by the USBn name in their product
/// string; the single panel matches by product id only, so neither can be taken for the other.
fn matches_label(product_id: u16, product: &str, label: &str) -> bool {
    if label == PANEL {
        return product_id == TH360_PID;
    }
    product_id == MINECUBE_PID && product.split_whitespace().any(|x| x == label)
}

/// Face label ("USB1".."USB4") for a side name or label given on the command line.
pub fn face_label(arg: &str) -> Option<&'static str> {
    match arg.to_ascii_lowercase().as_str() {
        "front" | "usb1" => Some("USB1"),
        "right" | "usb2" => Some("USB2"),
        "top" | "usb3" => Some("USB3"),
        "left" | "usb4" => Some("USB4"),
        _ => None,
    }
}

/// Which built-in video a file replaces.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Slot {
    Boot,
    Standby,
}

impl Slot {
    fn transport_type(self) -> &'static str {
        match self {
            Slot::Boot => "logo",
            Slot::Standby => "suspend",
        }
    }

    fn done_message(self) -> &'static str {
        match self {
            Slot::Boot => "custom boot video set; it plays at the next power-on",
            Slot::Standby => "custom standby video set; it plays whenever nothing is streaming to the face",
        }
    }
}

/// Face labels for a side name, a label, or "all".
pub fn face_labels(arg: &str) -> Option<Vec<&'static str>> {
    if arg.eq_ignore_ascii_case("all") {
        return Some(vec!["USB1", "USB2", "USB3", "USB4"]);
    }
    face_label(arg).map(|l| vec![l])
}

/// Like `face_labels`, plus "panel" for the TH360: the targets of the boot video and restart.
pub fn boot_labels(arg: &str) -> Option<Vec<&'static str>> {
    if arg.eq_ignore_ascii_case(PANEL) {
        return Some(vec![PANEL]);
    }
    face_labels(arg)
}

/// File name the face plays for a slot at its rotation.
pub fn file_name_for_degree(slot: Slot, degree: u64) -> &'static str {
    let side = matches!(degree, 90 | 270);
    match (slot, side) {
        (Slot::Boot, false) => "logo_0.mp4",
        (Slot::Boot, true) => "logo_1.mp4",
        (Slot::Standby, false) => "suspend_0.mp4",
        (Slot::Standby, true) => "suspend_1.mp4",
    }
}

/// Name of a running program that streams to the faces (TT's "TT LCD Screen" or SignalRGB's
/// main app, which runs the device plugins; its background service keeps running after the app
/// exits and does not stream), if any. Its frames would interleave with a file transfer.
pub fn streaming_app_running() -> Option<&'static str> {
    let mut sys = sysinfo::System::new();
    sys.refresh_processes(sysinfo::ProcessesToUpdate::All, true);
    let names: Vec<String> = sys.processes().values().map(|p| p.name().to_string_lossy().to_ascii_lowercase()).collect();
    if names.iter().any(|n| n == "tt lcd screen.exe") {
        Some("TT LCD Screen")
    } else if names.iter().any(|n| n == "signalrgb.exe" || n == "signalrgb") {
        Some("SignalRGB")
    } else {
        None
    }
}

/// Transport file blocks: each carries up to 1000 bytes of the file.
pub fn file_blocks(data: &[u8], unix_secs: u64) -> Vec<[u8; p::REPORT_SIZE + 1]> {
    p::jpeg_blocks(data, unix_secs)
}

#[cfg(windows)]
fn md5_hex(data: &[u8]) -> Option<String> {
    use windows_sys::Win32::Security::Cryptography::{BCryptHash, BCRYPT_MD5_ALG_HANDLE};
    let mut out = [0u8; 16];
    let st = unsafe { BCryptHash(BCRYPT_MD5_ALG_HANDLE, std::ptr::null(), 0, data.as_ptr(), data.len() as u32, out.as_mut_ptr(), 16) };
    (st == 0).then(|| out.iter().map(|b| format!("{b:02x}")).collect())
}

#[cfg(not(windows))]
fn md5_hex(data: &[u8]) -> Option<String> {
    Some(md5(data).iter().map(|b| format!("{b:02x}")).collect())
}

/// MD5 (RFC 1321): only the checksum the panel asks for, not used for security.
#[cfg(any(test, not(windows)))]
fn md5(data: &[u8]) -> [u8; 16] {
    const S: [[u32; 4]; 4] = [[7, 12, 17, 22], [5, 9, 14, 20], [4, 11, 16, 23], [6, 10, 15, 21]];
    let mut h: [u32; 4] = [0x67452301, 0xefcdab89, 0x98badcfe, 0x10325476];
    let mut msg = data.to_vec();
    msg.push(0x80);
    while msg.len() % 64 != 56 {
        msg.push(0);
    }
    msg.extend_from_slice(&((data.len() as u64).wrapping_mul(8)).to_le_bytes());
    for chunk in msg.chunks_exact(64) {
        let m: Vec<u32> = chunk.chunks_exact(4).map(|b| u32::from_le_bytes([b[0], b[1], b[2], b[3]])).collect();
        let [mut a, mut b, mut c, mut d] = h;
        for i in 0..64 {
            let (f, g) = match i / 16 {
                0 => ((b & c) | (!b & d), i),
                1 => ((d & b) | (!d & c), (5 * i + 1) % 16),
                2 => (b ^ c ^ d, (3 * i + 5) % 16),
                _ => (c ^ (b | !d), (7 * i) % 16),
            };
            let k = (((i + 1) as f64).sin().abs() * 4294967296.0) as u32;
            let x = a.wrapping_add(f).wrapping_add(k).wrapping_add(m[g]).rotate_left(S[i / 16][i % 4]);
            (a, d, c, b) = (d, c, b, b.wrapping_add(x));
        }
        for (v, x) in h.iter_mut().zip([a, b, c, d]) {
            *v = v.wrapping_add(x);
        }
    }
    let mut out = [0u8; 16];
    for (o, v) in out.chunks_exact_mut(4).zip(h) {
        o.copy_from_slice(&v.to_le_bytes());
    }
    out
}

struct Session {
    dev: HidDevice,
    reader: p::FrameReader,
    seq: u32,
    debug: bool,
}

impl Session {
    fn open(label: &str, debug: bool) -> Result<Self, String> {
        Self::open_where(debug, |d| matches_label(d.product_id, &d.product, label)).and_then(|s| s.ok_or_else(|| format!("face {label} not found")))
    }

    /// Opens the first panel accepted by `want`; None when there is no such panel.
    fn open_where(debug: bool, want: impl Fn(&hid::DeviceInfo) -> bool) -> Result<Option<Self>, String> {
        let Some(d) = hid::enumerate(VENDOR).into_iter().filter(|d| want(d)).find(|d| d.usage_page == 0 || d.usage_page >= 0xff00) else { return Ok(None) };
        let dev = HidDevice::open(&d.path).map_err(|e| format!("open {}: {e}", d.path))?;
        Ok(Some(Self { dev, reader: p::FrameReader::default(), seq: 0, debug }))
    }

    fn write(&mut self, reports: &[[u8; p::REPORT_SIZE + 1]]) -> Result<(), String> {
        for r in reports {
            self.dev.write(r).map_err(|e| e.to_string())?;
        }
        Ok(())
    }

    /// Wait for a response accepted by `want`.
    fn wait(&mut self, timeout: Duration, want: impl Fn(&p::Response) -> bool) -> Result<p::Response, String> {
        let mut buf = [0u8; 2048];
        let deadline = Instant::now() + timeout;
        while Instant::now() < deadline {
            let left = deadline.saturating_duration_since(Instant::now()).as_millis() as u32;
            let n = self.dev.read_timeout(&mut buf, left.max(1)).map_err(|e| e.to_string())?;
            if self.debug && n > 0 {
                let head: String = buf[..n.min(48)].iter().map(|b| format!("{b:02x}")).collect();
                say_err!("   raw {n} bytes: {head}");
            }
            for r in self.reader.push(&buf[..n]) {
                if self.debug {
                    say_err!("<- {} ack {:?} {}", r.code, r.ack, r.body);
                }
                if want(&r) {
                    return Ok(r);
                }
            }
        }
        Err("timeout".into())
    }

    fn request(&mut self, cmd: &str, body: Option<&str>) -> Result<p::Response, String> {
        self.request_wait(cmd, body, Duration::from_secs(10))
    }

    fn request_wait(&mut self, cmd: &str, body: Option<&str>, timeout: Duration) -> Result<p::Response, String> {
        let mut buf = [0u8; 2048];
        while let Ok(n) = self.dev.read_timeout(&mut buf, 0) {
            if n == 0 {
                break;
            }
        }
        let seq = self.seq;
        self.seq += 1;
        if self.debug {
            say_err!("-> {cmd} {} seq {seq}", body.unwrap_or(""));
        }
        let reports = p::to_reports(&p::pack_control(&p::build_request(cmd, seq, body, now_ms())));
        self.write(&reports)?;
        let r = self.wait(timeout, |r| r.ack == Some(seq + 1)).map_err(|e| format!("{cmd}: {e}"))?;
        if r.code != 200 {
            return Err(format!("{cmd}: device answered {} {}", r.code, r.body));
        }
        Ok(r)
    }
}

/// Properties of the first connected panel. Sends `conn` only, so nothing on the panel changes.
pub fn read_props(pid: Option<u16>, debug: bool) -> Result<serde_json::Value, String> {
    let mut s = Session::open_where(debug, |d| pid.map_or(KNOWN_PIDS.contains(&d.product_id), |p| d.product_id == p))?.ok_or("Thermaltake LCD not found")?;
    s.request_wait("conn", None, Duration::from_secs(2))?.json().ok_or_else(|| "conn: no properties in the answer".into())
}

/// Checks the single panel's `conn` answer before a transfer: it must report that it finished
/// starting, a known rotation, and room for the file plus 2 MB (`space` is taken as KB).
fn panel_ready(props: &serde_json::Value, bytes: usize) -> Result<(), String> {
    if props["bootFinish"].as_u64() != Some(1) {
        return Err("the panel has not finished starting; wait and try again".into());
    }
    if !matches!(props["degree"].as_u64(), Some(0 | 90 | 180 | 270)) {
        return Err("the panel did not report its rotation".into());
    }
    let need = bytes as u64 / 1024 + 2048;
    match props["space"].as_u64() {
        Some(s) if s >= need => Ok(()),
        s => Err(format!("not enough free space on the panel ({s:?} KB, need {need} KB)")),
    }
}

/// Upload `data` as the boot or standby video of the face `label`. Prints progress through `say`.
pub fn upload(label: &str, slot: Slot, data: &[u8], debug: bool, say: &dyn Fn(&str)) -> Result<(), String> {
    let problems = crate::mp4spec::check(data);
    if !problems.is_empty() {
        return Err(crate::i18n::tf("video does not match the face format: {}", &[&problems.join("; ")]));
    }
    if data.len() > MAX_BYTES {
        return Err(format!("file too large ({} bytes, limit {MAX_BYTES})", data.len()));
    }
    let mut s = Session::open(label, debug)?;
    let props = s.request("conn", None)?.json().unwrap_or_default();
    if label == PANEL {
        panel_ready(&props, data.len())?;
    }
    let degree = props["degree"].as_u64().unwrap_or(0);
    let name = file_name_for_degree(slot, degree);
    say(&format!("face {label}: rotation {degree}, file {name}, {} bytes", data.len()));

    let kind = slot.transport_type();
    let body = format!(r#"{{"type":"{kind}","fileSize":{},"fileName":"{name}"}}"#, data.len());
    let r = s.request("transport", Some(&body))?;
    let ok = r.json().map(|j| j["state"] == "success").unwrap_or(false);
    if !ok {
        return Err(format!("transport refused: {}", r.body));
    }

    let blocks = file_blocks(data, now_ms() / 1000);
    let total = blocks.len();
    let t0 = Instant::now();
    for (i, b) in blocks.iter().enumerate() {
        s.write(std::slice::from_ref(b)).map_err(|e| format!("block {i}: {e}"))?;
        if (i + 1) % 500 == 0 || i + 1 == total {
            say(&format!("sent {}/{} blocks", i + 1, total));
        }
    }
    // the face answers the last block with AckNumber=0: 200 when the file is complete
    // the face writes the file as it arrives; allow one extra second per megabyte
    let slack = Duration::from_secs(15 + (data.len() / 1_000_000) as u64);
    let done = s.wait(slack, |r| r.ack == Some(0)).map_err(|e| format!("final block: {e}"))?;
    if done.code != 200 {
        return Err(format!("final block answered {}", done.code));
    }
    say(&format!("file stored in {:.1}s", t0.elapsed().as_secs_f32()));
    confirm_on(&mut s, slot, name, data, say)
}

/// Send the transfer confirmation once.
fn confirm_on(s: &mut Session, slot: Slot, name: &str, data: &[u8], say: &dyn Fn(&str)) -> Result<(), String> {
    let body = match md5_hex(data) {
        Some(m) => format!(r#"{{"fileName":"{name}","md5":"{m}"}}"#),
        None => format!(r#"{{"fileName":"{name}"}}"#),
    };
    // the face syncs the file to storage before it answers
    let r = s.request_wait("transported", Some(&body), Duration::from_secs(20 + (data.len() / 1_000_000) as u64))?;
    let ok = r.json().map(|j| j["state"] == "success").unwrap_or(false);
    if !ok {
        return Err(format!("transported refused: {}", r.body));
    }
    say(slot.done_message());
    Ok(())
}

/// Restart the face `label` (it plays its boot video while starting).
fn send_reboot(label: &str, debug: bool) -> Result<(), String> {
    let mut s = Session::open(label, debug)?;
    s.request("conn", None)?;
    s.request("reboot", Some(r#"{"enable":true}"#))?;
    Ok(())
}

/// Restarts the given faces together: the reboot command goes to every face first, then all of
/// them are polled until they answer again, so their boot and standby videos start in step.
/// `say(label, message)` reports progress; returns false if any face failed.
pub fn reboot(labels: &[&str], debug: bool, say: &dyn Fn(&str, &str)) -> bool {
    let mut pending = Vec::new();
    let mut ok = true;
    for &label in labels {
        match send_reboot(label, debug) {
            Ok(()) => {
                say(label, "restarting");
                pending.push(label);
            }
            Err(e) => {
                say(label, &format!("failed: {e}"));
                ok = false;
            }
        }
    }
    let t0 = Instant::now();
    // a face drops off USB within a second of answering; give it that before looking again
    std::thread::sleep(Duration::from_secs(3));
    while !pending.is_empty() && t0.elapsed() < Duration::from_secs(60) {
        pending.retain(|&label| {
            let back = Session::open(label, debug).map(|mut s| s.request_wait("conn", None, Duration::from_secs(2)).is_ok()).unwrap_or(false);
            if back {
                say(label, &format!("back online after {:.0}s", t0.elapsed().as_secs_f32()));
            }
            !back
        });
        if !pending.is_empty() {
            std::thread::sleep(Duration::from_secs(1));
        }
    }
    for label in pending {
        say(label, "failed: did not come back within 60 s");
        ok = false;
    }
    ok
}

fn black_jpeg() -> Vec<u8> {
    let mut pm = tiny_skia::Pixmap::new(720, 720).expect("720x720 pixmap");
    pm.fill(tiny_skia::Color::BLACK);
    crate::render::encode_jpeg(&pm, 80)
}

/// Restarts the standby video on the given faces in step, without a reboot: each face is put
/// in real-time mode, then all of them leave it at the same moment, which makes every face
/// switch to its standby screen together. `say(label, message)` reports progress; returns
/// false if any face failed.
pub fn sync(labels: &[&str], debug: bool, say: &(dyn Fn(&str, &str) + Sync)) -> bool {
    use std::sync::mpsc;
    let mut ok = true;
    std::thread::scope(|scope| {
        let mut ready = Vec::new();
        let (done_tx, done_rx) = mpsc::channel::<(String, Result<(), String>)>();
        for &label in labels {
            let (ready_tx, ready_rx) = mpsc::channel::<Result<(), String>>();
            let (go_tx, go_rx) = mpsc::channel::<()>();
            let done_tx = done_tx.clone();
            scope.spawn(move || {
                let prepared = (|| {
                    let mut s = Session::open(label, debug)?;
                    s.request_wait("conn", None, Duration::from_secs(2))?;
                    let mut last = String::new();
                    for _ in 0..5 {
                        match s.request_wait("realtimeDisplay", Some(r#"{"enable":true}"#), Duration::from_secs(1)) {
                            Ok(_) => {
                                // blank the face so it does not show its last real-time picture while it waits
                                s.write(&file_blocks(&black_jpeg(), now_ms() / 1000))?;
                                return Ok(s);
                            }
                            Err(e) => last = e,
                        }
                        std::thread::sleep(Duration::from_millis(500));
                    }
                    Err(last)
                })();
                let mut s = match prepared {
                    Ok(s) => {
                        let _ = ready_tx.send(Ok(()));
                        s
                    }
                    Err(e) => {
                        let _ = ready_tx.send(Err(e));
                        return;
                    }
                };
                if go_rx.recv().is_err() {
                    let _ = s.request_wait("realtimeDisplay", Some(r#"{"enable":false}"#), Duration::from_secs(1));
                    return;
                }
                let r = s.request_wait("realtimeDisplay", Some(r#"{"enable":false}"#), Duration::from_secs(1)).map(|_| ());
                let _ = done_tx.send((label.to_string(), r));
            });
            ready.push((label, ready_rx, go_tx));
        }
        drop(done_tx);
        let mut go = Vec::new();
        for (label, ready_rx, go_tx) in ready {
            match ready_rx.recv() {
                Ok(Ok(())) => go.push(go_tx),
                Ok(Err(e)) => {
                    say(label, &format!("failed: {e}"));
                    ok = false;
                }
                Err(_) => {
                    say(label, "failed: no answer");
                    ok = false;
                }
            }
        }
        for g in go {
            let _ = g.send(());
        }
        for (label, r) in done_rx {
            match r {
                Ok(()) => say(&label, "standby restarted"),
                Err(e) => {
                    say(&label, &format!("failed: {e}"));
                    ok = false;
                }
            }
        }
    });
    ok
}

#[cfg(test)]
mod tests {
    #[test]
    fn picks_file_by_rotation() {
        use super::{file_name_for_degree as f, Slot};
        assert_eq!(f(Slot::Boot, 0), "logo_0.mp4");
        assert_eq!(f(Slot::Boot, 180), "logo_0.mp4");
        assert_eq!(f(Slot::Boot, 90), "logo_1.mp4");
        assert_eq!(f(Slot::Boot, 270), "logo_1.mp4");
        assert_eq!(f(Slot::Standby, 0), "suspend_0.mp4");
        assert_eq!(f(Slot::Standby, 270), "suspend_1.mp4");
    }

    #[test]
    fn md5_known_values() {
        let hex = |d: &[u8]| super::md5(d).iter().map(|b| format!("{b:02x}")).collect::<String>();
        assert_eq!(hex(b""), "d41d8cd98f00b204e9800998ecf8427e");
        assert_eq!(hex(b"abc"), "900150983cd24fb0d6963f7d28e17f72");
        assert_eq!(hex(&b"1234567890".repeat(8)), "57edf4a22be3c955ac49da2e2107b67a");
    }

    #[test]
    fn panel_is_checked_before_upload() {
        use super::panel_ready as ok;
        let p = |b: u64, s: u64, d: u64| serde_json::json!({"bootFinish": b, "space": s, "degree": d});
        assert!(ok(&p(1, 78700, 90), 40_000).is_ok());
        assert!(ok(&p(0, 78700, 90), 40_000).is_err());
        assert!(ok(&p(1, 1000, 90), 40_000).is_err());
        assert!(ok(&p(1, 78700, 45), 40_000).is_err());
        assert!(ok(&serde_json::json!({}), 1).is_err());
    }

    #[test]
    fn panel_and_faces_never_mix() {
        use super::{matches_label as m, PANEL};
        assert!(m(0x2348, "anything", PANEL));
        assert!(!m(0x22c5, "LCD USB1", PANEL));
        assert!(m(0x22c5, "LCD USB1", "USB1"));
        assert!(!m(0x2348, "LCD USB1", "USB1"));
        assert!(!m(0x2350, "x", PANEL));
        assert_eq!(super::boot_labels("panel"), Some(vec![PANEL]));
        assert_eq!(super::boot_labels("all"), super::face_labels("all"));
        // standby, sync and "all" never select the panel
        assert!(super::face_labels("panel").is_none() && !super::face_labels("all").unwrap().contains(&PANEL));
    }

    #[test]
    fn maps_side_names() {
        assert_eq!(super::face_label("Front"), Some("USB1"));
        assert_eq!(super::face_label("left"), Some("USB4"));
        assert_eq!(super::face_label("usb3"), Some("USB3"));
        assert_eq!(super::face_label("back"), None);
        assert_eq!(super::face_labels("ALL").map(|v| v.len()), Some(4));
        assert_eq!(super::face_labels("top"), Some(vec!["USB3"]));
    }

    #[test]
    fn blocks_carry_length_and_payload() {
        let data: Vec<u8> = (0..2500u32).map(|i| i as u8).collect();
        let b = super::file_blocks(&data, 0);
        assert_eq!(b.len(), 3);
        let last = &b[2][1..];
        assert_eq!(last[0], 0x5c);
        assert_eq!(u16::from_be_bytes([last[1], last[2]]) as usize - 21, 500);
        assert_eq!(&last[24..24 + 500], &data[2000..]);
    }
}
