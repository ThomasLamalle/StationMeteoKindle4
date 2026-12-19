//! The main loop (spec §3): timer wake → refresh; power wake → cached pages; keys; sleep.

use crate::config::Config;
use crate::device::{self, Key, Keys, Logger, WifiCreds};
use crate::draw::Fonts;
use crate::forecast::{self, OpenMeteo, Weather};
use crate::pages::{self, Status, PAGES};
use crate::schedule::{sleep_seconds, wake_reason, Wake};
use crate::{clock, csvlog, time};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

pub const WIFI_FILE: &str = "/var/local/meteo/wifi.toml";

pub struct App {
    cfg: Config,
    fonts: Fonts,
    log: Logger,
    keys: Keys,
    wifi: Result<WifiCreds, String>,
    weather: Weather,
    offline: bool,
    page: usize,
    next_alarm: Option<i64>,
    last_sync: i64,
}

impl App {
    fn path(&self, name: &str) -> PathBuf {
        Path::new(&self.cfg.data_dir).join(name)
    }

    pub fn new(cfg: Config, log: Logger) -> App {
        let cache = Path::new(&cfg.data_dir).join("cache.json");
        let weather = forecast::load_cache(&cache).unwrap_or_default();
        let wifi = device::load_wifi(Path::new(WIFI_FILE));
        if let Err(e) = &wifi {
            log.line(&format!("wifi: {e}"));
        }
        let keys = Keys::open(&log);
        App {
            cfg,
            fonts: Fonts::load(),
            log,
            keys,
            wifi,
            offline: weather.fetched_at == 0,
            weather,
            page: 0,
            next_alarm: None,
            last_sync: 0,
        }
    }

    fn show(&self, busy: bool, asleep: bool) {
        let st = Status {
            now: device::now(),
            battery: device::battery(),
            offline: self.offline,
            place: self.cfg.place.clone(),
            busy,
            asleep,
        };
        let png = pages::render(self.page, &self.weather, &st, &self.fonts)
            .to_png(self.cfg.usable_height);
        if let Err(e) = device::show_png(&png) {
            self.log.line(&format!("show: {e}"));
        }
    }

    fn fetch(&mut self) -> Result<Weather, String> {
        let creds = self.wifi.as_ref().map_err(Clone::clone)?;
        let ip = device::wifi_on(creds, &self.log)?;
        self.log
            .line(&format!("wifi up ({} chars of ip)", ip.len()));
        let now = device::now();
        if (clock::needs_sync(now) || now - self.last_sync > 86_400)
            && device::sync_clock(&self.log)
        {
            self.last_sync = device::now();
        }
        if clock::needs_sync(device::now()) {
            return Err("clock not set".into());
        }
        let om = OpenMeteo {
            base_url: self.cfg.forecast_url.clone(),
            marine_url: self.cfg.marine_url.clone(),
            sea_lat: self.cfg.sea_lat,
            sea_lon: self.cfg.sea_lon,
            lat: self.cfg.lat,
            lon: self.cfg.lon,
            timezone: self.cfg.timezone.clone(),
            timeout: Duration::from_secs(30),
        };
        forecast::refresh(&om, &self.path("cache.json"), device::now())
    }

    fn refresh(&mut self) {
        let t0 = Instant::now();
        let r = self.fetch();
        device::wifi_off();
        match r {
            Ok(w) => {
                self.weather = w;
                self.offline = false;
                self.log
                    .line(&format!("refresh ok in {}s", t0.elapsed().as_secs()));
            }
            Err(e) => {
                self.offline = true;
                self.log.line(&format!(
                    "refresh failed after {}s: {e}",
                    t0.elapsed().as_secs()
                ));
            }
        }
        let n = &self.weather.now;
        let (temp, hum) = if self.offline {
            (None, None)
        } else {
            (n.temp, n.humidity)
        };
        if let Err(e) = csvlog::append(
            &self.path("log.csv"),
            device::now(),
            self.weather.utc_offset,
            temp,
            hum,
            device::battery(),
        ) {
            self.log.line(&format!("csv: {e}"));
        }
    }

    fn arm(&mut self) {
        let now = device::now();
        let l = time::local(now, self.weather.utc_offset);
        let s = sleep_seconds(
            l.hour,
            l.min,
            self.cfg.interval_s,
            self.cfg.quiet_start,
            self.cfg.quiet_end,
        );
        self.next_alarm = Some(now + s as i64);
        self.log.line(&format!("next refresh in {s}s"));
    }

    /// Key loop until idle, Back, Quit or the refresh alarm is due.
    fn session(&mut self) -> Key {
        self.keys.drain();
        let idle = Duration::from_secs(self.cfg.idle_timeout_s);
        let mut deadline = Instant::now() + idle;
        loop {
            let until_alarm = self.next_alarm.map_or(0, |a| a - device::now());
            let left = deadline.saturating_duration_since(Instant::now());
            if left.is_zero() || until_alarm <= 0 {
                return Key::Sleep;
            }
            let wait = left.min(Duration::from_secs(until_alarm as u64));
            let Some(key) = self.keys.wait(wait) else {
                continue;
            };
            deadline = Instant::now() + idle;
            match key {
                Key::Next | Key::Prev => {
                    self.page = if key == Key::Next {
                        (self.page + 1) % PAGES
                    } else {
                        (self.page + PAGES - 1) % PAGES
                    };
                    self.show(false, false);
                }
                Key::Refresh => {
                    self.show(true, false);
                    self.refresh();
                    self.arm();
                    self.show(false, false);
                }
                Key::Sleep | Key::Quit => return key,
            }
        }
    }

    /// Normal Kindle UI until it goes to sleep (Power pressed, or idle), or the Keyboard key is held 3 s.
    fn pause(&mut self) {
        self.log.line("pause: normal Kindle UI");
        device::clear_alarm();
        device::show_text(20, "Press Power to come back to the weather.");
        device::stock_ui(true, &self.log);
        std::thread::sleep(Duration::from_secs(20)); // let the normal UI come up
        let log = &self.log;
        let mut last = String::new();
        let mut was_active = false;
        let (why, keys) = self.keys.wait_hold_or(
            device::KEYBOARD,
            Duration::from_secs(3),
            Duration::from_secs(3),
            || {
                let s = device::power_state();
                if s != last {
                    log.line(&format!("powerd state: {s}"));
                    last = s.clone();
                }
                let l = s.to_lowercase();
                was_active |= l.contains("active");
                was_active
                    && (l.contains("screensaver") || l.contains("suspend"))
                    && !device::usb_drive_mode()
            },
        );
        self.log.line(&format!(
            "resume: {why} ({keys} key events seen while paused)"
        ));
        device::stock_ui(false, &self.log);
        self.next_alarm = None;
    }

    /// Runs forever. The Keyboard key pauses it (normal Kindle UI) until the Keyboard key is held 3 s.
    pub fn run(&mut self) {
        device::stock_ui(false, &self.log);
        loop {
            self.page = 0;
            if wake_reason(device::now(), self.next_alarm) == Wake::Timer {
                if self.next_alarm.is_none() {
                    self.show(true, false); // first start: cached pages while Wi-Fi comes up
                }
                self.refresh();
                self.arm();
            } else {
                // Power button: buttons work until idle, Back or the next refresh.
                self.show(false, false);
                if self.session() == Key::Quit {
                    self.pause();
                    continue;
                }
                self.page = 0;
            }
            self.show(false, true);
            let left = self.next_alarm.map_or(0, |a| a - device::now());
            if left > 15 {
                if let Err(e) = device::suspend_for(left) {
                    self.log.line(&format!("suspend: {e}"));
                    std::thread::sleep(Duration::from_secs(10));
                }
            }
        }
    }
}
