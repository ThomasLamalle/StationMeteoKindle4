# Kindle Meteo Station Implementation Plan (stand-alone Kindle)

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** The jailbroken, half-broken Kindle 4 shows the outside weather (now, next 24 h, next 5 days) on its own, on battery for about a month, with no hub and no purchases.

**Architecture:** One static Rust binary, `meteo-kindle`, runs on the Kindle. On each hourly RTC wake it turns Wi-Fi on, fetches the Open-Meteo forecast (free, no key), turns Wi-Fi off, draws the pages to PNG on the device, shows one with `eips`, appends a line to a CSV log, sets the next alarm and suspends. Page buttons flip pages; Home refreshes. We install and update it with our own signed update packages (KindleTool), so we don't depend on MobileRead downloads.

**Tech Stack:** Rust (target `armv7-unknown-linux-musleabi`, static), ureq + rustls + webpki-roots (HTTP/HTTPS), serde + serde_json + toml, chrono + chrono-tz, image + imageproc + ab_glyph (DejaVu Sans built in), png, libc · tests: `cargo test` on the PC · cross-compiling: `cross` · packaging: KindleTool (built from https://github.com/NiLuJe/KindleTool, signs with the jailbreak key).

**Spec:** `docs/superpowers/specs/2026-12-18-kindle-meteo-station-design.md`. Previous (Pi hub) version of this plan: in git history (`git log -- docs/superpowers/plans`).

## Known facts (2026-12-18)

- Kindle 4 Non-Touch, silver (serial prefix 9023, KindleTool device `k4`), **firmware 4.1.1** (build 181303), kernel **2.6.31-rt11-lab126**.
- Jailbreak run on 2026-12-18; the "You are Jailbroken" file did not appear, so it is **confirmed by the probe package** (Task 2).
- The Kindle's clock had reset to 2012. It must be set from the network before any HTTPS.
- `update.bin.tmp.partial` folder is on the USB root (blocks Amazon updates).
- Only the top part of the screen is readable. Menus are reached with photos or blind key presses (button map in `docs/setup/01-kindle-jailbreak.md`).

## Global Constraints

- Screen: 600×800, 16 greys. Content only in the top `usable_height` px (measured: **500**); white below.
- Refresh every 3600 s; no automatic wakes 23:00–06:00 (configurable); button session ends after 60 s idle (configurable).
- Buttons: power = wake and show page 1 from cache (no Wi-Fi); page buttons = next/previous page, wrapping; Home = refresh; power again or idle = page 1, sleep.
- Weather from Open-Meteo, behind a `Forecast` trait so another provider can replace it. No account, no key.
- Never a blank screen: on any network or parse failure, keep the last pages and show a small "offline" mark with the time of the last good data.
- Never flash firmware, kernels or bootloaders. Everything we install lives in `/mnt/us/meteo` plus one boot hook, and can be removed with an uninstall package.
- Rust for all code we write. Exceptions: the tiny update-package scripts (`install.sh`) and the boot hook.

## Review Focus

1. **No network / wrong clock:** first boot after a long sleep with the clock in 2012 → time is fixed before HTTPS, or the fetch falls back cleanly. → Tasks 4 and 6.
2. **Open-Meteo returns something odd** (missing fields, nulls, HTTP 5xx, timeout): pages show "—", never crash. → Task 5.
3. **Button pressed at night or just before the alarm:** hourly schedule stays aligned; quiet hours respected. → Task 8.
4. **The Kindle is never stuck:** escape hatch at boot, uninstall package. → Task 9.
5. **Battery:** one week on battery, extrapolated to ≥ 4 weeks. → Task 10.

## File Structure

```
Cargo.toml                     workspace
kindle/
  probe/                       Task 2 probe update package (install.sh)
  pkg/                         install/uninstall update-package scripts + build script
  meteo-kindle/                the Rust crate
    src/main.rs                `run`, `once`, `calibrate`, `render --fake`
    src/config.rs              config.toml (lat/lon, tz, units, quiet hours, keys)
    src/forecast/mod.rs        Forecast trait, Weather model
    src/forecast/open_meteo.rs Open-Meteo client + parser
    src/clock.rs               time from HTTP Date header, set system clock
    src/draw/{canvas,charts,icons}.rs
    src/pages/{now,next24h,days}.rs
    src/schedule.rs            sleep_seconds, wake_reason
    src/log.rs                 CSV log
    src/device/{display,input,power,wifi}.rs
    tests/fixtures/*.json      saved Open-Meteo answers
    tests/golden/              rendered PNGs for eyeballing
  spike/kindle-check/          Task 4 throw-away test binary
docs/setup/                    hands-on guides
```

---

## Part A: Access and spike (do first: biggest risks)

### Task 1: Jailbreak (in progress)

Guide: `docs/setup/01-kindle-jailbreak.md` (button map, steps done on 2026-12-18).

- [x] Jailbreak files copied, diagnostics run (D → R → Q, then D → Disable Diagnostics).
- [x] Update-block folder created.
- [ ] Rewrite the guide's USBNetwork section: replaced by our own update packages (Task 2); SSH becomes optional (Task 3).

### Task 2: Probe package (jailbreak check + facts)

**Files:** `kindle/probe/install.sh`, `kindle/probe/README.md` (done), `docs/setup/02-kindle-facts.md`

- [x] Build KindleTool from source; build `Update_meteo_probe_k4.bin` (`ota2`, `-d kindle4`); copy to the Kindle root.
- [x] **User:** Home → Menu → Settings → Menu → Update Your Kindle → OK.
- [x] **Check:** `meteo-probe.txt` appeared → jailbreak confirmed (second jailbreak attempt).
- [x] Record in `02-kindle-facts.md`: firmware, libc, input devices and key event nodes, RTC device, power states, battery tools, Wi-Fi tools (`wpa_cli`, `lipc`), what is missing.
- [ ] Commit `docs(kindle): device facts from probe`.

### Task 3: Dev loop, boot hook, calibration

**Files:** `kindle/pkg/{install.sh,uninstall.sh,build.sh}`, `docs/setup/03-dev-loop.md`

- [ ] `build.sh`: cross-compile, copy files into `pkg/payload/`, call KindleTool → `Update_meteo_install_k4.bin`; same for uninstall.
- [ ] `install.sh` (runs as root during the update): copies `meteo-kindle` and `config.toml` (if missing) to `/mnt/us/meteo/`; installs the boot hook (an `/etc/init.d`/`rc5.d` entry, exact place from the probe facts) that starts `/mnt/us/meteo/meteo-kindle run` unless `/mnt/us/meteo/DISABLE` exists or Home is held at boot.
- [ ] Runs on the device write `/mnt/us/meteo/last-run.txt` and `stderr.log`, so results are read over USB without SSH.
- [ ] Optional (only if the USB loop is too slow): add SSH with a dropbear we cross-compile ourselves, started by the boot hook on USB networking.
- [ ] `meteo-kindle calibrate`: numbered lines every 25 px. User reads the last clean line → `usable_height`.
- [ ] Commit `feat(kindle): install packages, boot hook, calibration`.

### Task 4: Rust and hardware spike — DONE 2026-12-18 (all checks PASS with current stable Rust; see `02-kindle-facts.md`)

**Files:** `kindle/spike/kindle-check/`, `docs/setup/04-spike-results.md`

The spike binary writes PASS/FAIL per check to `/mnt/us/meteo/spike.txt`:
file I/O and rename; run `eips 1 1 "rust ok"`; read `/dev/input/eventN` with a 10 s `poll` timeout; Wi-Fi on via `lipc-set-prop com.lab126.cmd wirelessEnable 1` and wait for `CONNECTED`; **plain HTTP** GET to Open-Meteo, read the `Date` header, set the clock (`settimeofday`); **HTTPS** GET with rustls; draw a 600×800 PNG and show it; RTC alarm + suspend + resume after 60 s; battery %.

- [ ] Build and install in this order, stop at the first that passes:
  1. current Rust, `armv7-unknown-linux-musleabi`, static;
  2. Rust 1.63 (last with Linux 2.6.32 support) with pinned crates;
  3. fallback (spec §4.3): Kindle Python, or pages rendered by a free hourly cloud job and downloaded as a PNG.
- [ ] Battery test: wake every 10 min, Wi-Fi 20 s, suspend, 24 h. Extrapolate to hourly.
- [ ] **Stop and report to the user** if a key behaviour is impossible (power switch can't wake from suspend, no HTTPS at all…).
- [ ] Commit `feat(kindle): spike results`.

### Task 5 (hands-on): Wi-Fi without the screen — DONE 2026-12-18 (`wpa_cli` with `ap_scan 1`, see `02-kindle-facts.md`)

- [ ] Find where the Kindle stores Wi-Fi profiles (probe facts: `wpa_supplicant` config or `/var/local` profiles via `lipc`).
- [ ] The install package writes the user's network (name + password from a local, git-ignored `wifi.toml`) there. Never committed.
- [ ] Check: the spike's Wi-Fi step passes.

---

## Part B: meteo-kindle (tested on the PC)

### Task 6: Config, forecast model, Open-Meteo client, clock

**Produces:**
- `Config { lat, lon, timezone, units, interval_s = 3600, quiet_start = 23, quiet_end = 6, idle_timeout_s = 60, usable_height = 600, keys {...}, forecast_url }` from `config.toml`.
- `struct Weather { fetched_at, now: Now { temp, feels_like, humidity, wind_kmh, wind_dir, code, rain_next_hour }, hourly: Vec<Hour { ts, temp, precip_mm, precip_prob, code }>, daily: Vec<Day { date, tmin, tmax, precip_mm, code, sunrise, sunset }> }`
- `trait Forecast { fn fetch(&self, now) -> Result<Weather> }`; `OpenMeteo` builds `/v1/forecast?latitude=…&longitude=…&current=…&hourly=…&daily=…&timezone=…&forecast_days=6` and parses it (missing values → `None`).
- `clock::from_http_date(&str) -> Option<DateTime<Utc>>`; `clock::needs_sync(now) -> bool` (year < 2025).
- Cache: last good `Weather` saved as JSON in `/mnt/us/meteo/cache.json`.

- [ ] **Failing tests:** parse a saved real answer (fixture) → 24+ hours, 6 days; fields null → `None`, no panic; HTTP 500 / timeout → `Err` and cache unchanged; `from_http_date("Thu, 18 Dec 2026 17:00:00 GMT")`; config defaults.
- [ ] Implement → PASS. Commit `feat(kindle): config, open-meteo client, clock`.

### Task 7: Drawing and pages

**Produces:** canvas (600×800, quantize to 16 levels, white below `usable_height`), `line_graph`, rain bars, ~10 bold weather icons drawn as shapes (sun, cloud, rain, snow, fog, storm, moon), and three pages:
1. **Now:** big temperature, feels like, icon, humidity, wind, rain next hour, today min/max, sunrise/sunset, render time, battery %, "offline since HH:MM" if stale.
2. **Next 24 h:** temperature curve + rain bars.
3. **Next 5 days:** one row per day: name, icon, min/max, rain.

- [ ] **Failing tests:** 16-level check; blank below `usable_height`; each page renders from the fixture and from an all-`None` `Weather`; `meteo-kindle render --fake` writes `tests/golden/*.png`.
- [ ] Implement → PASS → eyeball the golden PNGs (and on the Kindle via Task 3). Commit `feat(kindle): pages`.

### Task 8: Schedule and log

**Produces:** `sleep_seconds(hour, min, interval, qstart, qend)`, `wake_reason(now, next_alarm)` (same tests as before: 10:15 → 3600; 22:30 → 27000; 22:00 → 28800; 02:00 → 14400; 05:30 → 3600; timer vs button); `log::append(path, now, temp, humidity, battery)` writing `time,temp,humidity,battery`.

- [ ] Failing tests → implement → PASS. Commit `feat(kindle): schedule and csv log`.

### Task 9: Device layer and main loop

**Produces:** `display::show(png, full)` (eips); `input` (poll + parse 16-byte `input_event` → Next/Prev/Home/Power); `power` (RTC alarm, suspend, battery %, stop stock UI + screensaver); `wifi::{on, off, wait_connected}`; `run` loop per spec §3 (timer wake → Wi-Fi → clock sync if needed → fetch → Wi-Fi off → render → show page 1 → log → alarm → suspend; button wake → cached pages, key loop, idle → page 1 → re-arm original alarm → suspend).

- [ ] Implement; `cargo test` + `clippy -D warnings` clean.
- [ ] On the Kindle with `interval_s = 120`: checklist in `docs/setup/05-kindle-client.md` (timer refresh, power wake without Wi-Fi, page buttons wrap, Home refresh, idle sleep, Wi-Fi off → old pages + offline mark, escape hatch, uninstall package).
- [ ] Commit `feat(kindle): device layer and main loop`.

### Task 10: One week on battery

- [ ] `interval_s = 3600`, full charge, 7 days. Read the CSV log over USB. If < 4 weeks extrapolated: longer quiet hours, fewer refreshes, shorter Wi-Fi time. Record in `05-kindle-client.md`.

---

## Phase 2 (later, own plan): outside sensor via the old Android phone

Bluetooth outdoor sensor (RuuviTag or Shelly BLU H&T), the phone serves the latest readings as JSON over Wi-Fi, the Kindle fetches it next to the forecast and shows the measured outside values on the Now page. Then optional indoor rooms. Planned once Phase 1 runs.
