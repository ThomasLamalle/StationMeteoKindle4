//! Throw-away spike for the Kindle 4 (Task 4). Writes PASS/FAIL lines to /mnt/us/meteo/spike.txt.
use std::fs::{self, File, OpenOptions};
use std::io::{Read, Write};
use std::os::unix::io::AsRawFd;
use std::process::{Command, Stdio};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

const OUT_DIR: &str = "/mnt/us/meteo";
const LAT: &str = "47.7251";
const LON: &str = "-3.34066";

struct Log(File);
impl Log {
    fn line(&mut self, s: &str) {
        let t = SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0);
        let _ = writeln!(self.0, "[{t}] {s}");
        let _ = self.0.flush();
        let _ = self.0.sync_all();
    }
    fn check(&mut self, name: &str, ok: bool, detail: &str) {
        self.line(&format!("{} {name}: {detail}", if ok { "PASS" } else { "FAIL" }));
    }
}

/// Run a shell command with a timeout; returns (exit code or -1, combined output).
fn sh(cmd: &str, timeout: Duration) -> (i32, String) {
    let mut child = match Command::new("/bin/sh").arg("-c").arg(format!("{cmd} 2>&1"))
        .stdout(Stdio::piped()).stderr(Stdio::null()).spawn() {
        Ok(c) => c,
        Err(e) => return (-1, format!("spawn error: {e}")),
    };
    let start = Instant::now();
    loop {
        match child.try_wait() {
            Ok(Some(st)) => {
                let mut out = String::new();
                if let Some(mut so) = child.stdout.take() { let _ = so.read_to_string(&mut out); }
                return (st.code().unwrap_or(-1), out.trim_end().to_string());
            }
            Ok(None) if start.elapsed() > timeout => {
                let _ = child.kill();
                let _ = child.wait();
                return (-1, "TIMEOUT".into());
            }
            Ok(None) => std::thread::sleep(Duration::from_millis(100)),
            Err(e) => return (-1, format!("wait error: {e}")),
        }
    }
}

fn eips(text_row: u32, text: &str) {
    let safe: String = text.chars().map(|c| if c.is_ascii_alphanumeric() || " .:=-+%/()".contains(c) { c } else { ' ' }).collect();
    let _ = sh(&format!("eips 1 {text_row} '{safe}'"), Duration::from_secs(5));
}

fn grid_png(path: &str) -> std::io::Result<()> {
    let (w, h) = (600u32, 800u32);
    let mut px = vec![255u8; (w * h) as usize];
    for y in (0..h).step_by(25) {
        let thick = if y % 100 == 0 { 3 } else { 1 };
        for dy in 0..thick { let yy = y + dy; if yy < h { for x in 0..w { px[(yy * w + x) as usize] = 0; } } }
    }
    // 16 grey levels strip on the right
    for (i, x0) in (440..600).step_by(10).enumerate() {
        for y in 30..90 { for x in x0..x0 + 10 { px[(y * w + x) as usize] = (i as u32 * 17).min(255) as u8; } }
    }
    let f = File::create(path)?;
    let mut enc = png::Encoder::new(f, w, h);
    enc.set_color(png::ColorType::Grayscale);
    enc.set_depth(png::BitDepth::Eight);
    let mut wr = enc.write_header().map_err(|e| std::io::Error::new(std::io::ErrorKind::Other, e))?;
    wr.write_image_data(&px).map_err(|e| std::io::Error::new(std::io::ErrorKind::Other, e))?;
    Ok(())
}

fn read_keys(log: &mut Log, secs: u64) -> usize {
    let mut files = vec![];
    for i in 0..3 {
        let p = format!("/dev/input/event{i}");
        match OpenOptions::new().read(true).custom_flags_nonblock().open(&p) {
            Ok(f) => files.push((p, f)),
            Err(e) => log.line(&format!("open {p}: {e}")),
        }
    }
    let mut count = 0;
    let deadline = Instant::now() + Duration::from_secs(secs);
    while Instant::now() < deadline {
        let mut fds: Vec<libc::pollfd> = files.iter().map(|(_, f)| libc::pollfd { fd: f.as_raw_fd(), events: libc::POLLIN, revents: 0 }).collect();
        let left = deadline.saturating_duration_since(Instant::now()).as_millis() as i32;
        let n = unsafe { libc::poll(fds.as_mut_ptr(), fds.len() as libc::nfds_t, left.max(1)) };
        if n < 0 { log.line(&format!("poll error: {}", std::io::Error::last_os_error())); break; }
        for (i, pfd) in fds.iter().enumerate() {
            if pfd.revents & libc::POLLIN == 0 { continue; }
            let mut buf = [0u8; 16 * 16];
            let r = unsafe { libc::read(pfd.fd, buf.as_mut_ptr() as *mut libc::c_void, buf.len()) };
            if r <= 0 { continue; }
            for ev in buf[..r as usize].chunks_exact(16) {
                let typ = u16::from_le_bytes([ev[8], ev[9]]);
                let code = u16::from_le_bytes([ev[10], ev[11]]);
                let val = i32::from_le_bytes([ev[12], ev[13], ev[14], ev[15]]);
                if typ == 1 {
                    count += 1;
                    log.line(&format!("KEY dev={} code={code} value={val}", files[i].0));
                    if val == 1 { eips(6, &format!("key {} code {code}     ", files[i].0.trim_start_matches("/dev/input/"))); }
                }
            }
        }
    }
    count
}

trait NonBlock { fn custom_flags_nonblock(&mut self) -> &mut Self; }
impl NonBlock for OpenOptions {
    fn custom_flags_nonblock(&mut self) -> &mut Self {
        use std::os::unix::fs::OpenOptionsExt;
        self.custom_flags(libc::O_NONBLOCK)
    }
}

fn wifi_creds() -> Option<(String, String)> {
    let s = fs::read_to_string("/var/local/meteo/wifi.toml").ok()?;
    let get = |k: &str| s.lines().find_map(|l| {
        let (a, b) = l.split_once('=')?;
        if a.trim() == k { Some(b.trim().trim_matches('"').to_string()) } else { None }
    });
    Some((get("ssid")?, get("psk")?))
}

/// Try to join the network: (A) the stock wpa_supplicant via wpa_cli with ap_scan 1, then
/// (B) our own wpa_supplicant + udhcpc with our own script. Returns true once wlan0 has an IP.
fn wifi_connect(log: &mut Log, ssid: &str, psk: &str) -> bool {
    let to = Duration::from_secs(15);
    for cmd in ["ls /usr/bin/lipc* /usr/sbin/lipc* 2>/dev/null",
                "for p in /proc/[0-9]*; do c=$(tr '\\000' ' ' < $p/cmdline 2>/dev/null); case \"$c\" in *wpa_supplicant*|*udhcpc*|*wifid*|*dhcp*) echo \"$p: $c\";; esac; done",
                "ls -la /usr/share/udhcpc/ /etc/udhcpc* 2>&1", "iwconfig wlan0 2>&1"] {
        let (_, o) = sh(cmd, to);
        log.line(&format!("$ {cmd}\n{o}"));
    }
    let (c, o) = sh("lipc-set-prop com.lab126.cmd wirelessEnable 1", to);
    log.line(&format!("wirelessEnable 1: {c} {o}"));
    std::thread::sleep(Duration::from_secs(8));
    let q = |s: &str| s.replace('\'', "'\\''");

    // (A) stock supplicant
    let (_, o) = sh("wpa_cli -i wlan0 ap_scan 1; wpa_cli -i wlan0 scan; sleep 6; wpa_cli -i wlan0 scan_results", Duration::from_secs(30));
    let tail = format!("\t{ssid}");
    let seen: Vec<String> = o.lines().filter(|l| l.ends_with(&tail)).map(|l| l.split('\t').skip(1).take(3).collect::<Vec<_>>().join(" ")).collect();
    log.line(&format!("A: scan: {} lines, target seen (freq signal flags): {:?}", o.lines().count(), seen));
    let (_, id) = sh("wpa_cli -i wlan0 add_network | tail -1", to);
    let id = id.trim().to_string();
    let cmds = format!("wpa_cli -i wlan0 set_network {id} ssid '\"{}\"' && wpa_cli -i wlan0 set_network {id} psk '\"{}\"' && wpa_cli -i wlan0 set_network {id} key_mgmt WPA-PSK && wpa_cli -i wlan0 set_network {id} scan_ssid 1 && wpa_cli -i wlan0 select_network {id} && wpa_cli -i wlan0 enable_network {id} && wpa_cli -i wlan0 reassociate", q(ssid), q(psk));
    let (c, o) = sh(&cmds, to);
    log.line(&format!("A: configure network {id}: {c} {}", o.replace('\n', " ")));
    if wait_ip(log, "A", 45) { return true; }

    // (B) own supplicant + own udhcpc script
    let script = "#!/bin/sh\ncase \"$1\" in bound|renew)\n  ifconfig $interface $ip netmask $subnet\n  route del default 2>/dev/null\n  for r in $router; do route add default gw $r dev $interface; done\n  : > /var/tmp/resolv.conf; for d in $dns; do echo nameserver $d >> /var/tmp/resolv.conf; done\n  cat /var/tmp/resolv.conf > /etc/resolv.conf\n;; esac\nexit 0\n";
    let _ = fs::write("/var/tmp/meteo-udhcpc.sh", script);
    let _ = sh("chmod 755 /var/tmp/meteo-udhcpc.sh", to);
    let conf = format!("ctrl_interface=/var/run/wpa_meteo\nap_scan=1\nnetwork={{\n  ssid=\"{ssid}\"\n  psk=\"{psk}\"\n  key_mgmt=WPA-PSK\n  scan_ssid=1\n}}\n");
    let _ = fs::write("/var/tmp/meteo-wpa.conf", conf);
    let (c, o) = sh("killall wpa_supplicant; sleep 2; ifconfig wlan0 up; wpa_supplicant -B -i wlan0 -D wext -c /var/tmp/meteo-wpa.conf; sleep 1; wpa_cli -p /var/run/wpa_meteo -i wlan0 status", to);
    log.line(&format!("B: own wpa_supplicant (wext): {c} {o}"));
    let start = Instant::now();
    while start.elapsed() < Duration::from_secs(40) {
        let (_, st) = sh("wpa_cli -p /var/run/wpa_meteo -i wlan0 status | grep wpa_state", to);
        if st.contains("COMPLETED") { break; }
        std::thread::sleep(Duration::from_secs(2));
    }
    let (_, st) = sh("wpa_cli -p /var/run/wpa_meteo -i wlan0 status", to);
    log.line(&format!("B: status after wait: {}", st.replace('\n', " ")));
    let (c, o) = sh("udhcpc -i wlan0 -n -q -s /var/tmp/meteo-udhcpc.sh", Duration::from_secs(30));
    log.line(&format!("B: udhcpc: {c} {o}"));
    wait_ip(log, "B", 10)
}

fn wait_ip(log: &mut Log, tag: &str, secs: u64) -> bool {
    let start = Instant::now();
    while start.elapsed() < Duration::from_secs(secs) {
        if let Some(ip) = wifi_ip() { if !ip.is_empty() { log.line(&format!("{tag}: ip {ip} after {:?}", start.elapsed())); return true; } }
        std::thread::sleep(Duration::from_secs(2));
    }
    let (_, o) = sh("wpa_cli -i wlan0 status; lipc-get-prop com.lab126.wifid cmState", Duration::from_secs(10));
    log.line(&format!("{tag}: no IP after {secs}s: {}", o.replace('\n', " ")));
    false
}

fn wifi_ip() -> Option<String> {
    let (_, out) = sh("ifconfig wlan0", Duration::from_secs(5));
    out.split("inet addr:").nth(1).map(|r| r.split_whitespace().next().unwrap_or("").to_string())
}

fn set_clock_from_http(log: &mut Log) -> bool {
    let url = format!("http://api.open-meteo.com/v1/forecast?latitude={LAT}&longitude={LON}&current=temperature_2m");
    match ureq::get(&url).timeout(Duration::from_secs(20)).call() {
        Ok(r) => {
            let date = r.header("date").unwrap_or("").to_string();
            log.check("http_plain", true, &format!("status {} date {date}", r.status()));
            let (c, o) = sh(&format!("date -u -s \"$(echo '{date}' | awk '{{print $4\" \"$3\" \"$2}}')\" 2>&1; date -u"), Duration::from_secs(5));
            log.line(&format!("busybox date set attempt: {c} {o}"));
            // Fallback: parse with awk-free Rust
            if let Some(epoch) = parse_http_date(&date) {
                #[allow(deprecated)]
                let tv = libc::timeval { tv_sec: epoch as libc::time_t, tv_usec: 0 };
                let rc = unsafe { libc::settimeofday(&tv, std::ptr::null()) };
                log.check("settimeofday", rc == 0, &format!("epoch {epoch} rc {rc}"));
                return rc == 0;
            }
            false
        }
        Err(e) => { log.check("http_plain", false, &e.to_string()); false }
    }
}

fn parse_http_date(s: &str) -> Option<i64> {
    // "Thu, 18 Dec 2026 17:00:00 GMT"
    let p: Vec<&str> = s.split_whitespace().collect();
    if p.len() < 5 { return None; }
    let day: i64 = p[1].parse().ok()?;
    let mon = ["Jan","Feb","Mar","Apr","May","Jun","Jul","Aug","Sep","Oct","Nov","Dec"].iter().position(|m| *m == p[2])? as i64 + 1;
    let year: i64 = p[3].parse().ok()?;
    let hms: Vec<i64> = p[4].split(':').filter_map(|x| x.parse().ok()).collect();
    if hms.len() != 3 { return None; }
    // days from civil (Howard Hinnant)
    let (y, m) = if mon <= 2 { (year - 1, mon + 9) } else { (year, mon - 3) };
    let era = y.div_euclid(400);
    let yoe = y - era * 400;
    let doy = (153 * m + 2) / 5 + day - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    let days = era * 146097 + doe - 719468;
    Some(days * 86400 + hms[0] * 3600 + hms[1] * 60 + hms[2])
}

fn main() {
    let _ = fs::create_dir_all(OUT_DIR);
    let f = OpenOptions::new().create(true).append(true).open(format!("{OUT_DIR}/spike.txt")).expect("open log");
    let mut log = Log(f);
    std::panic::set_hook(Box::new(|info| {
        if let Ok(mut f) = OpenOptions::new().create(true).append(true).open(format!("{OUT_DIR}/spike.txt")) {
            let _ = writeln!(f, "PANIC {info}");
            let _ = f.sync_all();
        }
    }));
    let steps = std::env::var("SPIKE_STEPS").unwrap_or_else(|_| "all".into());
    let want = |s: &str| steps == "all" || steps.split(',').any(|x| x.trim() == s);
    log.line(&format!("=== kindle-check start, steps={steps}"));
    log.check("rust_runs", true, &format!("pid {}", std::process::id()));
    let (_, uname) = sh("uname -a", Duration::from_secs(5));
    log.line(&format!("uname: {uname}"));

    // File I/O + rename
    let t = format!("{OUT_DIR}/io.tmp");
    let ok = fs::write(&t, b"hello").and_then(|_| fs::rename(&t, format!("{t}2"))).and_then(|_| fs::read(format!("{t}2"))).map(|b| b == b"hello").unwrap_or(false);
    let _ = fs::remove_file(format!("{t}2"));
    log.check("file_io", ok, "write/rename/read");

    // Threads
    let th = std::thread::spawn(|| 40 + 2).join().map(|v| v == 42).unwrap_or(false);
    log.check("thread", th, "spawn/join");

    // Stop the stock UI so it doesn't redraw or react to keys
    let (c, o) = sh("lipc-set-prop com.lab126.powerd preventScreenSaver 1", Duration::from_secs(10));
    log.line(&format!("preventScreenSaver: {c} {o}"));
    let (c, o) = sh("/etc/init.d/framework stop", Duration::from_secs(60));
    log.line(&format!("framework stop: {c} {o}"));
    std::thread::sleep(Duration::from_secs(3));

    if want("screen") {
    let (c, o) = sh("eips -c", Duration::from_secs(10));
    log.check("eips_clear", c == 0, &o);
    match grid_png("/var/tmp/grid.png") {
        Ok(()) => {
            let (c, o) = sh("eips -f -g /var/tmp/grid.png", Duration::from_secs(15));
            log.check("eips_png", c == 0, &o);
            for row in (5..40).step_by(5) { eips(row, &format!("y={}", row * 20)); }
        }
        Err(e) => log.check("png_write", false, &e.to_string()),
    }
    }
    if want("keys") {
        eips(1, "METEO SPIKE: press each button once (40 s):");
        let n = read_keys(&mut log, 40);
        log.check("keys", n > 0, &format!("{n} key events"));
    }
    eips(1, "Testing Wi-Fi and weather, wait 3 min...       ");

    if want("battery") {
    for a in ["-s", "-k", "-v", "-l"] {
        let (c, o) = sh(&format!("gasgauge-info {a}"), Duration::from_secs(5));
        log.line(&format!("gasgauge-info {a}: {c} {o}"));
    }

    }
    if want("rtcinfo") {
    for cmd in ["ls -la /sys/class/rtc/rtc0/ /sys/class/rtc/rtc1/", "cat /sys/class/rtc/rtc0/since_epoch /sys/class/rtc/rtc1/since_epoch",
                "find /sys/devices/platform -maxdepth 3 -name '*wake*'", "ls /dev/rtc*", "cat /proc/driver/rtc"] {
        let (_, o) = sh(cmd, Duration::from_secs(10));
        log.line(&format!("$ {cmd}\n{o}"));
    }

    }
    // Wi-Fi
    for cmd in ["cat /etc/wpa_supplicant.conf", "lipc-get-prop com.lab126.cmd wirelessEnable", "lipc-get-prop com.lab126.wifid cmState",
                "which lipc-probe && lipc-probe -v com.lab126.wifid", "which lipc-probe && lipc-probe -v com.lab126.cmd"] {
        let (_, o) = sh(cmd, Duration::from_secs(10));
        log.line(&format!("$ {cmd}\n{o}"));
    }
    let mut online = false;
    if !want("wifi") {} else if let Some((ssid, psk)) = wifi_creds() {
        log.line("wifi creds found (not logged)");
        online = wifi_connect(&mut log, &ssid, &psk);
        let (_, o) = sh("wpa_cli -i wlan0 status; lipc-get-prop com.lab126.wifid cmState; ifconfig wlan0; cat /etc/resolv.conf; route -n", Duration::from_secs(10));
        log.check("wifi", online, &o);
    } else {
        log.check("wifi", false, "no /var/local/meteo/wifi.toml");
    }

    if online {
        let (c, o) = sh("date -u; ntpdate -u pool.ntp.org; date -u", Duration::from_secs(40));
        log.check("ntpdate", c == 0, &o);
        let clock_ok = c == 0 || set_clock_from_http(&mut log);
        if c == 0 { let _ = set_clock_from_http(&mut log); }
        let (_, o) = sh("hwclock -w 2>&1; date -u; cat /sys/class/rtc/rtc0/date", Duration::from_secs(10));
        log.line(&format!("clock now: {o} (clock_ok {clock_ok})"));
        let url = format!("https://api.open-meteo.com/v1/forecast?latitude={LAT}&longitude={LON}&current=temperature_2m,relative_humidity_2m,weather_code,wind_speed_10m&timezone=Europe%2FParis");
        match ureq::get(&url).timeout(Duration::from_secs(30)).call() {
            Ok(r) => {
                let status = r.status();
                let body = r.into_string().unwrap_or_default();
                log.check("https", status == 200, &format!("status {status} body {}", &body[..body.len().min(400)]));
                if let Some(t) = body.split("\"temperature_2m\":").nth(2).and_then(|s| s.split([',', '}']).next()) {
                    eips(8, &format!("Locmiquelic now: {t} C"));
                    eips(9, "(Open-Meteo over HTTPS)");
                }
            }
            Err(e) => log.check("https", false, &e.to_string()),
        }
    }
    let (c, o) = sh("lipc-set-prop com.lab126.cmd wirelessEnable 0", Duration::from_secs(10));
    log.line(&format!("wirelessEnable 0: {c} {o}"));

    // Suspend + RTC wake (last; if it never wakes, the power button wakes it)
    let mut tried = false;
    let rtcs: &[&str] = if want("suspend") { &["rtc1", "rtc0"] } else { &[] };
    for rtc in rtcs {
        let wa = format!("/sys/class/rtc/{rtc}/wakealarm");
        if !std::path::Path::new(&wa).exists() { log.line(&format!("{wa} missing")); continue; }
        let now: i64 = fs::read_to_string(format!("/sys/class/rtc/{rtc}/since_epoch")).ok().and_then(|s| s.trim().parse().ok()).unwrap_or(0);
        let _ = fs::write(&wa, "0");
        let set = fs::write(&wa, format!("{}", now + 60));
        log.line(&format!("{wa}: since_epoch {now}, set +60 -> {:?}, readback {:?}", set.is_ok(), fs::read_to_string(&wa).map(|s| s.trim().to_string())));
        if set.is_err() { continue; }
        eips(10, "SLEEP TEST: wakes by itself in 60 s");
        std::thread::sleep(Duration::from_secs(3));
        let t0 = SystemTime::now();
        let rc = fs::write("/sys/power/state", "mem");
        let slept = SystemTime::now().duration_since(t0).map(|d| d.as_secs()).unwrap_or(0);
        let after: i64 = fs::read_to_string(format!("/sys/class/rtc/{rtc}/since_epoch")).ok().and_then(|s| s.trim().parse().ok()).unwrap_or(0);
        log.check("suspend_rtc_wake", rc.is_ok() && after - now >= 55, &format!("{rtc}: write mem {:?}, wall {slept}s, rtc delta {}s", rc.map_err(|e| e.to_string()), after - now));
        eips(11, &format!("Woke up after {} s", after - now));
        tried = true;
        break;
    }
    if !tried && want("suspend") { log.check("suspend_rtc_wake", false, "no usable wakealarm"); }

    log.line("=== kindle-check done, restarting the stock UI");
    eips(13, "SPIKE DONE. Plug USB in.");
    std::thread::sleep(Duration::from_secs(5));
    let (c, o) = sh("/etc/init.d/framework start", Duration::from_secs(90));
    log.line(&format!("framework start: {c} {o}"));
    log.line("=== end");
}
