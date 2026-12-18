//! Kindle 4 hardware: screen (eips), keys, Wi-Fi, clock, battery, RTC suspend.
//! Facts behind each call: docs/setup/02-kindle-facts.md.

use serde::Deserialize;
use std::fs::{self, File, OpenOptions};
use std::io::{Read, Write};
use std::os::unix::fs::OpenOptionsExt;
use std::os::unix::io::AsRawFd;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

pub fn now() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_secs() as i64)
}

/// Appends timestamped lines to a log on the USB storage; starts over above 512 KB.
pub struct Logger(PathBuf);

impl Logger {
    pub fn new(path: PathBuf) -> Logger {
        if fs::metadata(&path).is_ok_and(|m| m.len() > 512 * 1024) {
            let _ = fs::rename(&path, path.with_extension("old.txt"));
        }
        Logger(path)
    }

    pub fn line(&self, s: &str) {
        if let Ok(mut f) = OpenOptions::new().create(true).append(true).open(&self.0) {
            let l = crate::time::local(now(), 0);
            let _ = writeln!(
                f,
                "{}-{:02}-{:02} {:02}:{:02}Z {s}",
                l.year, l.month, l.day, l.hour, l.min
            );
            let _ = f.sync_all();
        }
    }
}

/// Runs a shell command with a timeout: (exit code or -1, output).
pub fn sh(cmd: &str, timeout: Duration) -> (i32, String) {
    let mut child = match Command::new("/bin/sh")
        .arg("-c")
        .arg(format!("{cmd} 2>&1"))
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
    {
        Ok(c) => c,
        Err(e) => return (-1, format!("spawn: {e}")),
    };
    let start = Instant::now();
    loop {
        match child.try_wait() {
            Ok(Some(st)) => {
                let mut out = String::new();
                if let Some(mut so) = child.stdout.take() {
                    let _ = so.read_to_string(&mut out);
                }
                return (st.code().unwrap_or(-1), out.trim_end().to_string());
            }
            Ok(None) if start.elapsed() > timeout => {
                let _ = child.kill();
                let _ = child.wait();
                return (-1, "TIMEOUT".into());
            }
            Ok(None) => std::thread::sleep(Duration::from_millis(100)),
            Err(e) => return (-1, format!("wait: {e}")),
        }
    }
}

const SEC: Duration = Duration::from_secs(1);

// ---- Screen and stock UI ----

pub fn show_png(png: &[u8]) -> Result<(), String> {
    let p = "/var/tmp/meteo-page.png";
    fs::write(p, png).map_err(|e| format!("{p}: {e}"))?;
    match sh(&format!("eips -f -g {p}"), 20 * SEC) {
        (0, _) => Ok(()),
        (c, o) => Err(format!("eips {c}: {o}")),
    }
}

/// Plain text with eips (50 columns × 12 px rows), for errors before fonts are drawn.
pub fn show_text(row: u32, text: &str) {
    let safe: String = text
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || " .:=-+%/()_".contains(c) {
                c
            } else {
                ' '
            }
        })
        .collect();
    let _ = sh(&format!("eips 1 {row} '{safe}'"), 5 * SEC);
}

/// Stops (or restarts) the Kindle's own reading UI and its screensaver.
pub fn stock_ui(on: bool, log: &Logger) {
    let cmds: &[&str] = if on {
        &[
            "lipc-set-prop com.lab126.powerd preventScreenSaver 0",
            // In the foreground this never returns while the UI runs: start it detached.
            "(/etc/init.d/framework start >/dev/null 2>&1 &)",
        ]
    } else {
        &[
            "/etc/init.d/framework stop",
            "lipc-set-prop com.lab126.powerd preventScreenSaver 1",
            "eips -c",
        ]
    };
    for c in cmds {
        let (rc, o) = sh(c, 120 * SEC);
        log.line(&format!("{c}: {rc} {o}"));
    }
}

/// The power manager's state ("active", "screenSaver", …).
pub fn power_state() -> String {
    sh("lipc-get-prop com.lab126.powerd state", 5 * SEC).1
}

/// True while the PC has the USB drive (it is then unmounted on the Kindle).
pub fn usb_drive_mode() -> bool {
    !fs::read_to_string("/proc/mounts").is_ok_and(|m| {
        m.lines()
            .any(|l| l.split_whitespace().nth(1) == Some("/mnt/us"))
    })
}

// ---- Battery ----

pub fn parse_percent(s: &str) -> Option<u8> {
    let digits: String = s
        .chars()
        .skip_while(|c| !c.is_ascii_digit())
        .take_while(char::is_ascii_digit)
        .collect();
    digits.parse().ok().filter(|p| *p <= 100)
}

pub fn battery() -> Option<u8> {
    match sh("gasgauge-info -s", 5 * SEC) {
        (0, o) => parse_percent(&o),
        _ => None,
    }
}

// ---- Keys ----

#[derive(Debug, PartialEq, Eq, Clone, Copy)]
pub enum Key {
    Next,
    Prev,
    Refresh,
    Sleep,
    /// Leave the weather display and give the Kindle back its normal UI (until next reboot).
    Quit,
}

pub const KEYBOARD: u16 = 29;

/// Key codes measured on this Kindle (spike run 1).
pub fn key_action(code: u16) -> Option<Key> {
    match code {
        104 | 191 | 106 => Some(Key::Next), // left long, right long page buttons, 5-way right
        193 | 109 | 105 => Some(Key::Prev), // left short, right short page buttons, 5-way left
        102 => Some(Key::Refresh),          // Home
        158 => Some(Key::Sleep),            // Back
        29 => Some(Key::Quit),              // Keyboard
        _ => None,
    }
}

/// 32-bit ARM `struct input_event` (16 bytes): (type, code, value).
pub fn parse_events(buf: &[u8]) -> Vec<(u16, u16, i32)> {
    buf.as_chunks::<16>()
        .0
        .iter()
        .map(|e| {
            (
                u16::from_le_bytes([e[8], e[9]]),
                u16::from_le_bytes([e[10], e[11]]),
                i32::from_le_bytes([e[12], e[13], e[14], e[15]]),
            )
        })
        .collect()
}

pub struct Keys(Vec<File>);

impl Keys {
    pub fn open(log: &Logger) -> Keys {
        let files = (0..3)
            .filter_map(|i| {
                let p = format!("/dev/input/event{i}");
                OpenOptions::new()
                    .read(true)
                    .custom_flags(libc::O_NONBLOCK)
                    .open(&p)
                    .map_err(|e| log.line(&format!("{p}: {e}")))
                    .ok()
            })
            .collect();
        Keys(files)
    }

    /// Raw events (type, code, value) that arrive within `timeout_ms`.
    fn read_raw(&mut self, timeout_ms: i32) -> Vec<(u16, u16, i32)> {
        let mut fds: Vec<libc::pollfd> = self
            .0
            .iter()
            .map(|f| libc::pollfd {
                fd: f.as_raw_fd(),
                events: libc::POLLIN,
                revents: 0,
            })
            .collect();
        // SAFETY: fds is a valid array of pollfd for the duration of the call.
        let n = unsafe { libc::poll(fds.as_mut_ptr(), fds.len() as libc::nfds_t, timeout_ms) };
        let mut events = Vec::new();
        if n <= 0 {
            if n < 0 {
                std::thread::sleep(Duration::from_millis(200));
            }
            return events;
        }
        for (pfd, f) in fds.iter().zip(self.0.iter_mut()) {
            if pfd.revents & libc::POLLIN == 0 {
                continue;
            }
            let mut buf = [0u8; 16 * 32];
            if let Ok(r) = f.read(&mut buf) {
                events.extend(parse_events(&buf[..r]));
            }
        }
        events
    }

    fn read_all(&mut self, timeout_ms: i32) -> Vec<Key> {
        self.read_raw(timeout_ms)
            .into_iter()
            .filter(|(t, _, v)| *t == 1 && *v == 1)
            .filter_map(|(_, c, _)| key_action(c))
            .collect()
    }

    /// Waits until key `code` is held down for `hold`, or `stop()` (checked every `every`) says so.
    /// Returns the reason and how many key events were seen.
    pub fn wait_hold_or(
        &mut self,
        code: u16,
        hold: Duration,
        every: Duration,
        mut stop: impl FnMut() -> bool,
    ) -> (&'static str, usize) {
        let mut down: Option<Instant> = None;
        let mut seen = 0;
        let mut last_check = Instant::now();
        loop {
            if down.is_some_and(|t| t.elapsed() >= hold) {
                return ("key held", seen);
            }
            if last_check.elapsed() >= every {
                last_check = Instant::now();
                if stop() {
                    return ("normal UI went to sleep", seen);
                }
            }
            for (t, c, v) in self.read_raw(200) {
                if t == 1 {
                    seen += 1;
                }
                if t == 1 && c == code {
                    down = if v == 0 {
                        None
                    } else {
                        down.or(Some(Instant::now()))
                    };
                }
            }
        }
    }

    /// Forgets presses made before now (e.g. the one that woke the Kindle).
    pub fn drain(&mut self) {
        while !self.read_all(0).is_empty() {}
    }

    pub fn wait(&mut self, timeout: Duration) -> Option<Key> {
        let deadline = Instant::now() + timeout;
        loop {
            let left = deadline.saturating_duration_since(Instant::now());
            if left.is_zero() {
                return None;
            }
            if let Some(k) = self
                .read_all(left.as_millis().min(60_000) as i32 + 1)
                .into_iter()
                .next()
            {
                return Some(k);
            }
        }
    }
}

// ---- Wi-Fi ----

#[derive(Deserialize)]
pub struct WifiCreds {
    pub ssid: String,
    pub psk: String,
}

pub fn load_wifi(path: &Path) -> Result<WifiCreds, String> {
    let s = fs::read_to_string(path).map_err(|e| format!("{}: {e}", path.display()))?;
    toml::from_str(&s).map_err(|_| format!("{}: needs ssid and psk", path.display()))
}

fn wifi_ip() -> Option<String> {
    let (_, out) = sh("ifconfig wlan0", 5 * SEC);
    out.split("inet addr:")
        .nth(1)
        .and_then(|r| r.split_whitespace().next())
        .map(str::to_string)
}

fn shq(s: &str) -> String {
    format!("'\"{}\"'", s.replace('\'', "'\\''"))
}

/// The network id of `ssid` in `wpa_cli list_networks` output.
pub fn find_network(list: &str, ssid: &str) -> Option<String> {
    list.lines().skip(1).find_map(|l| {
        let mut f = l.split('\t');
        let id = f.next()?;
        (f.next()? == ssid).then(|| id.to_string())
    })
}

/// Radio on, join through the stock wpa_supplicant with `ap_scan 1` (method A of the spike), wait for an IP.
pub fn wifi_on(c: &WifiCreds, log: &Logger) -> Result<String, String> {
    let t0 = Instant::now();
    sh("lipc-set-prop com.lab126.cmd wirelessEnable 1", 10 * SEC);
    let w = "wpa_cli -i wlan0";
    while sh(&format!("{w} status"), 5 * SEC).0 != 0 {
        if t0.elapsed() > 25 * SEC {
            return Err("wpa_supplicant not answering".into());
        }
        std::thread::sleep(SEC);
    }
    if let Some(ip) = wifi_ip() {
        return Ok(ip);
    }
    let (_, list) = sh(&format!("{w} list_networks"), 5 * SEC);
    let id = match find_network(&list, &c.ssid) {
        Some(id) => id,
        None => {
            let (_, id) = sh(&format!("{w} add_network | tail -1"), 5 * SEC);
            let id = id.trim().to_string();
            let (rc, _) = sh(
                &format!("{w} set_network {id} ssid {} && {w} set_network {id} psk {} && {w} set_network {id} key_mgmt WPA-PSK && {w} set_network {id} scan_ssid 1", shq(&c.ssid), shq(&c.psk)),
                10 * SEC,
            );
            if rc != 0 {
                return Err("wpa_cli could not add the network".into());
            }
            id
        }
    };
    sh(
        &format!(
            "{w} ap_scan 1; {w} select_network {id}; {w} enable_network {id}; {w} reassociate"
        ),
        10 * SEC,
    );
    while t0.elapsed() < 60 * SEC {
        if let Some(ip) = wifi_ip() {
            log.line(&format!("wifi: ip after {}s", t0.elapsed().as_secs()));
            return Ok(ip);
        }
        std::thread::sleep(2 * SEC);
    }
    let (_, st) = sh(&format!("{w} status | grep wpa_state"), 5 * SEC);
    Err(format!("no IP after 60 s ({st})"))
}

pub fn wifi_off() {
    sh("lipc-set-prop com.lab126.cmd wirelessEnable 0", 10 * SEC);
}

// ---- Clock ----

fn set_time(ts: i64) -> bool {
    #[allow(clippy::useless_conversion)]
    let tv = libc::timeval {
        tv_sec: ts as libc::time_t,
        tv_usec: 0,
    };
    // SAFETY: valid timeval pointer, null timezone.
    unsafe { libc::settimeofday(&tv, std::ptr::null()) == 0 }
}

/// ntpdate, else the `Date` header of a plain-HTTP answer. Saves to the hardware clock.
pub fn sync_clock(log: &Logger) -> bool {
    let ok = if sh("ntpdate -u pool.ntp.org", 40 * SEC).0 == 0 {
        true
    } else {
        let resp = match ureq::get("http://api.open-meteo.com/")
            .timeout(15 * SEC)
            .call()
        {
            Ok(r) | Err(ureq::Error::Status(_, r)) => Some(r),
            Err(e) => {
                log.line(&format!("clock: http: {e}"));
                None
            }
        };
        resp.and_then(|r| r.header("date").and_then(crate::clock::from_http_date))
            .is_some_and(set_time)
    };
    if ok {
        sh("hwclock -w", 10 * SEC);
    }
    log.line(&format!("clock sync: {ok}"));
    ok
}

// ---- Suspend ----

/// Cancels the RTC alarm (so it does not wake the Kindle while the normal UI is in use).
pub fn clear_alarm() {
    let _ = fs::write("/sys/class/rtc/rtc1/wakealarm", "0");
}

/// Sets the RTC alarm `secs` from now and suspends to RAM. Returns when woken (alarm or power button).
pub fn suspend_for(secs: i64) -> Result<(), String> {
    let rtc = "/sys/class/rtc/rtc1";
    let since: i64 = fs::read_to_string(format!("{rtc}/since_epoch"))
        .map_err(|e| e.to_string())?
        .trim()
        .parse()
        .map_err(|_| "since_epoch?")?;
    let wa = format!("{rtc}/wakealarm");
    let _ = fs::write(&wa, "0");
    fs::write(&wa, (since + secs).to_string()).map_err(|e| format!("wakealarm: {e}"))?;
    std::thread::sleep(2 * SEC); // let the e-ink refresh finish
    fs::write("/sys/power/state", "mem").map_err(|e| format!("suspend: {e}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn events_and_keys() {
        let mut buf = vec![0u8; 32];
        buf[8..10].copy_from_slice(&1u16.to_le_bytes());
        buf[10..12].copy_from_slice(&191u16.to_le_bytes());
        buf[12..16].copy_from_slice(&1i32.to_le_bytes());
        buf[24..26].copy_from_slice(&1u16.to_le_bytes());
        buf[26..28].copy_from_slice(&102u16.to_le_bytes());
        assert_eq!(parse_events(&buf), vec![(1, 191, 1), (1, 102, 0)]);
        assert_eq!(key_action(191), Some(Key::Next));
        assert_eq!(key_action(193), Some(Key::Prev));
        assert_eq!(key_action(102), Some(Key::Refresh));
        assert_eq!(key_action(29), Some(Key::Quit));
        assert_eq!(key_action(139), None); // Menu: unused
    }

    #[test]
    fn battery_and_networks() {
        assert_eq!(parse_percent("96%"), Some(96));
        assert_eq!(parse_percent("Battery: 100 %"), Some(100));
        assert_eq!(parse_percent("err"), None);
        let list =
            "network id / ssid / bssid / flags\n0\tOther\tany\t\n3\tHome Net\tany\t[CURRENT]";
        assert_eq!(find_network(list, "Home Net"), Some("3".into()));
        assert_eq!(find_network(list, "Home"), None);
        assert_eq!(shq("it's"), r#"'"it'\''s"'"#);
    }
}
