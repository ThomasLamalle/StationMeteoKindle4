# Kindle Meteo Station Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** A jailbroken Kindle 4 on battery shows room and outside temperature/humidity (and CO2 later) as pages drawn by a Raspberry Pi, with full history kept on the Pi and copied to the PC.

**Architecture:** ESP32 sensor boards (ESPHome) publish readings over MQTT to Mosquitto on a Raspberry Pi. **meteo-hub**, one Rust program on the Pi, receives them, stores them in a DuckDB file, draws the Kindle pages as PNGs and serves them (plus a history page) over HTTP. All page code reads data through a `DataSource` trait. A Rust client on the Kindle wakes hourly or on the power switch, downloads all pages, and lets the page buttons flip through them. The hub writes a nightly snapshot; the PC pulls it and browses it with `duckdb -ui`. No Home Assistant.

**Tech Stack:** Rust (stable) everywhere we write code · hub: tokio, axum, rumqttc, duckdb (bundled), image + imageproc + ab_glyph, serde + serde_yaml_ng, chrono + chrono-tz, clap, thiserror/anyhow, tracing · Kindle: static musl binary (`armv7-unknown-linux-musleabi`), ureq (plain HTTP), png, libc, serde + toml · tests: `cargo test` · cross-compiling: `cross` · config only: ESPHome YAML, Mosquitto, systemd.

**Spec:** `docs/superpowers/specs/2026-12-18-kindle-meteo-station-design.md` (the `.html` overview next to it predates the Rust/no-HA change). Previous Python + Home Assistant version of this plan: `docs/superpowers/plans/archive/2026-12-18-kindle-meteo-station-ha-python.md` (its shell Kindle client is the fallback in Task 2).

## Words used in this plan

Same glossary as the spec, plus:
- **Endpoint:** a web address the hub answers, like `/pages.json`.
- **Fixture / fake:** pretend data used in tests so they don't need real sensors.
- **Spike:** a quick throw-away experiment to learn how something works before building it properly.
- **Crate:** a Rust package. **Trait:** a Rust interface (a list of functions a type must provide).
- **Cross-compile:** build on the PC a program that runs on another kind of computer (the Pi, the Kindle).
- **musl:** a small C library; linking it in makes one self-contained binary that does not depend on the Kindle's old system libraries.
- **eips:** the Kindle's built-in command that draws an image on the screen.
- **Retained message:** an MQTT message the broker keeps and re-sends to every new subscriber.

## Global Constraints

- Kindle: Kindle 4 Non-Touch, 600×800, 16 greys. Only the top `usable_height` px are used (measured in Task 2; default 600). Everything below is white.
- PNGs for the Kindle: 600×800, 8-bit greyscale, only 16 grey levels (0, 17, 34, …, 255).
- Refresh every 3600 s. No automatic wakes 23:00–06:00 (configurable). Button session ends after 60 s idle (configurable).
- Buttons: power switch = wake (show Main from cache, no Wi-Fi). Page buttons = next/prev page, wrapping. Home = refresh all pages. Power switch again or idle = show Main, sleep.
- CO2 thresholds: > 1000 ppm = "air the room" (alert bar, ▲), > 1400 ppm = strong warning. Shaded area on graphs above 1000.
- Stale: no reading for > 2 h → show "—" and "last seen HH:MM".
- Low battery: < 10% → "charge me" mark in the Main header.
- Modularity: adding a room or sensor is config-only (an ESPHome node file with its `room` substitution). The hub learns rooms from MQTT topics `meteo/<room>/<metric>`. No room names in code. One board per metric per room.
- Initial rooms: `up-north`, `up-south`, `living-room`; plus `outside`. Up to 4 room tiles per Main page; more spill onto Main page 2.
- History: minute data kept forever in DuckDB on the Pi; nightly snapshot + monthly Parquet, pulled to the PC.
- Everything local. No cloud services. MQTT needs a password; nothing is exposed outside the LAN.
- Rust only for code we write. Exceptions: ESPHome/Mosquitto/systemd config, a tiny sh launcher on the Kindle, and the Kindle fallback decided in Task 2.

## Review Focus

1. **Kindle can't reach the Pi** (Wi-Fi down, Pi off): keep showing the last pages, retry next cycle, never a blank screen. → test in Task 13 (`fetch_pages` keeps the old set).
2. **A sensor goes silent or a room has no data yet:** tile shows "—" and "last seen", never a crash. → tests in Tasks 4 and 6.
3. **Rooms count changes** (0 rooms, 5 rooms, a room with only CO2): pages still render, spill works. → tests in Tasks 6 and 7.
4. **Button pressed at night or just before the hourly alarm:** the hourly schedule stays aligned and quiet hours are respected. → tests in Task 13.
5. **Odd MQTT payloads** (`nan`, `unavailable`, empty, unknown metric, retained replays): skipped, never stored as 0 or twice. → tests in Task 9.
6. **Hub restart or power cut:** the DuckDB file stays readable, ingest resumes, snapshots stay consistent. → tests in Tasks 8 and 11, manual check in Task 12.

## File Structure

```
Cargo.toml                     workspace: members hub, kindle
hub/                           crate "meteo-hub" (runs on the Pi)
  src/main.rs                  clap CLI: `serve [--fake]`, `snapshot`
  src/model.rs                 Metric, Reading, Room
  src/config.rs                Config + load_config()
  src/source.rs                DataSource trait, order_rooms()
  src/fake.rs                  FakeDataSource (tests, demo)
  src/stats.rs                 day_min_max, trend, is_stale, co2_level
  src/draw/canvas.rs           new_canvas, finalize, fonts (DejaVu Sans built in)
  src/draw/charts.rs           sparkline, line_graph
  src/pages/layout.rs          paginate_rooms, page_ids
  src/pages/main_page.rs       render_main
  src/pages/room_page.rs       render_room
  src/pages/history.rs         history HTML + graph PNGs for the PC
  src/store.rs                 DuckStore (DuckDB), implements DataSource
  src/ingest.rs                MQTT → store
  src/server.rs                axum app
  src/snapshot.rs              nightly snapshot + monthly Parquet
  assets/DejaVuSans-Bold.ttf, assets/DejaVuSans.ttf
  config.example.yaml
  deploy/meteo-hub.service, deploy/mosquitto.conf, deploy/install.md
  tests/...                    integration tests; tests/golden/ PNGs for eyeballing
kindle/                        crate "meteo-kindle" (runs on the Kindle)
  src/main.rs                  `run`, `calibrate`
  src/config.rs, src/schedule.rs, src/fetch.rs, src/display.rs, src/input.rs, src/power.rs
  launcher/meteo.sh            autostart + escape hatch (sh, ~5 lines)
  config.example.toml
spike/kindle-check/            Task 2 throw-away test binary
esphome/                       sensor board configs
  common.yaml, packages/{sht4x,scd41_co2only,scd41_full}.yaml
  nodes/{up-north,up-south,living-room,outside}.yaml, secrets.example.yaml
pc/                            snapshot pull script + systemd user units
docs/setup/                    step-by-step guides for hands-on tasks
```

---

## Part A: Kindle unlock and spike (hands-on, do first: it carries the biggest risks)

### Task 1: Repo and jailbreak guide

**Files:** Create `.gitignore` (`.superpowers/`, `target/`, `secrets.yaml`, `*.duckdb`, `*.duckdb.wal`, `*.parquet`), `README.md`, `docs/setup/01-kindle-jailbreak.md`

- [ ] **Step 1:** `git init`, add the files above plus the spec, commit `chore: init repo with design`.
- [ ] **Step 2:** On the Kindle, read the firmware: Menu → Settings → Menu → Device Info. Record it in `01-kindle-jailbreak.md`.
- [ ] **Step 3:** Write `01-kindle-jailbreak.md` for that firmware: the K4 jailbreak (kindlemodding.org / MobileRead "Kindle 4 jailbreak"), then the **USBNetwork** hack (gives SSH = remote command line over USB/Wi-Fi), and **disabling automatic Amazon updates** (they can undo the jailbreak). Include download links and checksums. **Do not touch the kernel or bootloader** (no Linux upgrade: no newer firmware exists, the e-ink/power drivers are Amazon-only, and it risks bricking the only display).
- [ ] **Step 4 (user, with guide):** Do it. Check: `ssh root@192.168.15.244` over USB works.
- [ ] **Step 5:** Commit `docs: kindle jailbreak guide`.

### Task 2: Calibration, hardware and Rust spike

**Files:** Create `spike/kindle-check/` (Cargo crate), `docs/setup/02-kindle-spike-results.md`

**Produces (recorded in the results doc, used by Tasks 13–14):** `usable_height` (px); kernel version (`uname -a`); key codes for left/right page buttons and Home, and the `/dev/input/eventN` for each; working commands for: stop the stock UI, RTC alarm + suspend, detect resume, Wi-Fi on/off, read battery %; current draw estimate; **the language for the Kindle client** (see Step 3).

- [ ] **Step 1: Calibration.** With `eips` only (no build needed yet): `eips 0 <row> "y=<px>"` text every 25 px plus a grid PNG made on the PC and shown with `eips -g`. User reads the last fully clean line → `usable_height`.
- [ ] **Step 2:** Try, over SSH, and write down what works:
  - stop the stock UI from redrawing (`stop framework` / `/etc/init.d/framework stop`) and the screensaver (`lipc-set-prop com.lab126.powerd preventScreenSaver 1`);
  - read keys: `waitforkey` (K4 built-in) for page buttons and Home; note codes and devices (`cat /proc/bus/input/devices`);
  - RTC alarm + suspend: `echo +60 > /sys/class/rtc/rtc1/wakealarm` (or `rtcwake`) then `echo mem > /sys/power/state`; check it wakes after 60 s; check the power switch also wakes it;
  - Wi-Fi: `lipc-set-prop com.lab126.cmd wirelessEnable 0/1`, wait for connection (`lipc-get-prop com.lab126.wifid cmState` = `CONNECTED`);
  - battery: `gasgauge-info -c` or `lipc-get-prop com.lab126.powerd battLevel`.
- [ ] **Step 3: Rust check.** `spike/kindle-check` (std + ureq + libc, nothing else) does, printing PASS/FAIL per line: write/read/rename a file in `/mnt/us`; run `eips 1 1 "rust ok"`; HTTP GET to a test server on the PC; read one key event from `/dev/input/eventN` with a 10 s `poll` timeout; `std::thread::sleep`; read the clock. Build and run in this order, stop at the first that passes everything:
  1. current stable, `cross build --release --target armv7-unknown-linux-musleabi`;
  2. Rust 1.63 (last version supporting Linux 2.6.32), with dependencies pinned to versions that build on 1.63 (record them; Tasks 13–14 then use 1.63 + those pins);
  3. **fallback:** the Kindle client is written in POSIX `sh` exactly as Tasks 11–12 of the archived plan (bats + shellcheck tests), or in C with koxtoolchain if sh can't read `/dev/input` with a timeout.
- [ ] **Step 4:** Battery test: a loop of "wake every 10 min, Wi-Fi on 20 s, off, suspend" for 24 h. Record % used. Extrapolate to hourly.
- [ ] **Step 5:** Fill `02-kindle-spike-results.md`, including the chosen client language. **If a key behaviour is impossible** (e.g. the power switch can't wake from suspend), or if Rust fails and the fallback is used, stop and bring it back to the user before Part D.
- [ ] **Step 6:** Commit `feat(kindle): spike and calibration results`.

---

## Part B: meteo-hub (software only, testable on the PC with fake data)

### Task 3: Workspace, model, config, fake data

**Files:** Create `Cargo.toml` (workspace), `hub/Cargo.toml`, `hub/src/{lib.rs,model.rs,config.rs,source.rs,fake.rs}`, `hub/config.example.yaml`, tests in each module (`#[cfg(test)]`)

**Produces:**
- `enum Metric { Temperature, Humidity, Co2 }` (serde lowercase; `Metric::from_topic("temperature" | "humidity" | "co2") -> Option<Metric>`)
- `struct Reading { ts: DateTime<Utc>, value: f64 }`
- `struct Room { id: String, name: String, metrics: BTreeSet<Metric>, is_outside: bool }`
- `trait DataSource: Send + Sync`: `rooms(&self) -> anyhow::Result<Vec<Room>>`, `latest(&self, room: &str, m: Metric) -> Result<Option<Reading>>`, `history(&self, room: &str, m: Metric, since: DateTime<Utc>) -> Result<Vec<Reading>>`
- `struct Config { order: Vec<String>, names: HashMap<String,String>, outside_room: String = "outside", hidden: Vec<String>, co2_warn: f64 = 1000, co2_alert: f64 = 1400, usable_height: u32 = 600, timezone: chrono_tz::Tz = Europe/Paris, stale_after_min: i64 = 120, mqtt: MqttConfig { host, port = 1883, user, password, prefix = "meteo" }, db_path: PathBuf, snapshot_dir: PathBuf, http_port: u16 = 8099 }`; `load_config(path) -> Result<Config>` (serde defaults)
- `display_name(id, cfg) -> String`: `cfg.names[id]` or id with dashes → spaces, first letter upper (`up-north` → "Up north").
- `FakeDataSource::new(now, rooms, seed)`: deterministic sine + noise, one reading per minute; a room id ending in `-stale` stops 3 h before `now`.
- `order_rooms(rooms, cfg) -> Vec<Room>`: outside excluded, hidden removed, configured order first then alphabetical.

- [ ] **Step 1: Failing tests:** `load_config_defaults` (minimal YAML with `mqtt` + `db_path` → `co2_warn == 1000`, `usable_height == 600`); `order_rooms_config_first` (rooms b, a, outside, c; order `[c]` → `[c, a, b]`); `display_name_from_id`; `fake_history_one_per_minute` (24 h → 1440 ± 1 readings, ascending); `fake_stale_room` (`latest().ts` ≤ now − 3 h).
- [ ] **Step 2:** `cargo test -p meteo-hub` → FAIL (does not compile).
- [ ] **Step 3:** Implement.
- [ ] **Step 4:** `cargo test -p meteo-hub` → PASS; `cargo clippy -- -D warnings` clean.
- [ ] **Step 5:** Commit `feat(hub): model, config, fake data source`.

### Task 4: Stats helpers

**Files:** Create `hub/src/stats.rs`

**Produces:** `day_min_max(readings: &[Reading], now, tz: Tz) -> Option<(f64, f64)>` (since local midnight); `trend(readings, now) -> Trend { Up, Down, Flat }` (latest vs reading nearest to now − 60 min; ≥ +0.3 up, ≤ −0.3 down); `is_stale(latest: Option<&Reading>, now, after_min) -> bool` (None → true); `co2_level(ppm: Option<f64>, cfg) -> Co2Level { Ok, Warn, Alert }` (> warn → Warn, > alert → Alert).

- [ ] **Step 1: Failing tests:** min/max ignores readings before local midnight (test across a DST change too); empty → None; trend up/down/flat at +0.5/−0.5/+0.1; `is_stale(None)` true, 119 min false, 121 min true; `co2_level(Some(1000.))` Ok, `1001` Warn, `1401` Alert, `None` Ok.
- [ ] **Step 2:** FAIL. **Step 3:** Implement. **Step 4:** PASS.
- [ ] **Step 5:** Commit `feat(hub): stats helpers`.

### Task 5: Drawing primitives

**Files:** Create `hub/src/draw/{mod.rs,canvas.rs,charts.rs}`, `hub/assets/*.ttf`

**Produces:** `new_canvas() -> GrayImage` (600×800, white); `finalize(img, usable_height) -> GrayImage` (paints everything below `usable_height` white, then quantizes to the 16 levels); `encode_png(&GrayImage) -> Vec<u8>`; `font(bold: bool) -> &'static FontArc` (DejaVu Sans, `include_bytes!`); `text(img, x, y, size, bold, s)`; `sparkline(img, rect: Rect, readings)`; `line_graph(img, rect, series: &[(&[Reading], LineStyle)], since, now, band_above: Option<f64>, y_label: &str)` (`LineStyle::{Solid, Dashed, Dotted}`; x labels −24h/−12h/now, or dates for longer ranges; grey band above `band_above`). Works on any canvas size (the history page reuses it).

- [ ] **Step 1: Failing tests:** `finalize_16_levels` (set of pixel values ⊆ {0,17,…,255}); `finalize_blank_below_usable` (black everywhere, finalize(…, 600) → rows 600–799 all 255); `line_graph_empty_series_no_panic`; `sparkline_single_point`; `png_roundtrip` (decode → 600×800 L8).
- [ ] **Step 2:** FAIL. **Step 3:** Implement (lines 2–3 px wide so they stay sharp on e-ink; text without muddy anti-aliasing: threshold glyph coverage to 16 levels). **Step 4:** PASS.
- [ ] **Step 5:** Commit `feat(hub): canvas and charts`.

### Task 6: Page list and Main page

**Files:** Create `hub/src/pages/{mod.rs,layout.rs,main_page.rs}`, `hub/tests/main_page.rs`, `hub/tests/golden/` (PNG snapshots for eyeballing, not compared)

**Produces:** `paginate_rooms(rooms: &[Room], per_page = 4) -> Vec<Vec<Room>>` (at least one page, even empty); `page_ids(rooms, outside: Option<&Room>) -> Vec<String>` → `["main-1", ("main-2"…), "room-<id>"…, "room-outside"]`; `render_main(src: &dyn DataSource, cfg, page_rooms, outside, all_rooms, now, battery: Option<u8>) -> Result<GrayImage>`.

Main layout (top square, see mockup `pages-v3.html`): header (outside temp large, trend arrow, day min/max, humidity; date, render time, battery % with "charge me" if < 10); black alert bar listing rooms with `co2_level != Ok` (from `all_rooms`) only if any; 2×2 tiles: name, temp large, humidity, temperature sparkline, humidity sparkline, CO2 value + ▲ if the room has CO2; stale room → "—" and "last seen HH:MM"; empty slot left blank.

- [ ] **Step 1: Failing tests:** `paginate` (0→[[]], 3→[[3]], 5→[[4],[1]]); `page_ids` (3 rooms + outside → `["main-1","room-a","room-b","room-c","room-outside"]`; 5 rooms → contains `main-2`); `render_main_variants` renders without error for 0, 3 and 5 rooms, no outside room, a stale room, a CO2-only room, battery None/5; `alert_bar_only_with_co2` (one room at 1300 ppm → pixel row under the header is black; without CO2 → white). Save renders to `tests/golden/`.
- [ ] **Step 2:** FAIL. **Step 3:** Implement. **Step 4:** PASS, then open the golden PNGs and compare to the mockup.
- [ ] **Step 5:** Commit `feat(hub): main page`.

### Task 7: Room detail page

**Files:** Create `hub/src/pages/room_page.rs`, `hub/tests/room_page.rs`

**Produces:** `render_room(src, cfg, room, outside: Option<&Room>, now, battery) -> Result<GrayImage>`. Layout: room name, small "outside X° · HH:MM", large temp + humidity with day min/max, 24h temperature graph (room solid, outside dashed, omitted for the outside page), 24h humidity graph, 24h CO2 graph with band above `co2_warn` only if the room has CO2 (graphs share the height that's left).

- [ ] **Step 1: Failing tests:** renders for a temp+hum room, a temp+hum+CO2 room, the outside room, a room with no data at all ("—"); output 600×800, blank below `usable_height`.
- [ ] **Step 2:** FAIL. **Step 3:** Implement. **Step 4:** PASS + look at golden PNGs.
- [ ] **Step 5:** Commit `feat(hub): room detail page`.

### Task 8: DuckDB store

**Files:** Create `hub/src/store.rs`, `hub/tests/store.rs`

**Produces:** `DuckStore::open(path: &Path) -> Result<DuckStore>` (creates `readings(ts TIMESTAMPTZ NOT NULL, room VARCHAR NOT NULL, metric VARCHAR NOT NULL, value DOUBLE NOT NULL)` if missing); `DuckStore::open_in_memory()` for tests; `insert(&self, room, metric, reading) -> Result<()>`; `history_bucketed(room, metric, since, bucket: Duration) -> Result<Vec<Bucket { ts, min, mean, max }>>` (DuckDB `time_bucket`, for long ranges); implements `DataSource` (`rooms()` = distinct room/metric pairs, names from `display_name`, `is_outside = id == cfg.outside_room`). One connection behind a `Mutex` (single writer; reads are short).

- [ ] **Step 1: Failing tests** (in-memory DB): insert then `latest` returns it; `history` ascending and filtered by `since`; `rooms()` lists 2 rooms with their metrics, CO2 only where inserted; `history_bucketed` over 3 days of fake minute data with 1-day buckets → 3 buckets with min ≤ mean ≤ max; **reopen test** (file DB in a temp dir: insert, drop, reopen → data still there).
- [ ] **Step 2:** FAIL. **Step 3:** Implement. **Step 4:** PASS.
- [ ] **Step 5:** Commit `feat(hub): duckdb store`.

### Task 9: MQTT ingest

**Files:** Create `hub/src/ingest.rs`, `hub/tests/ingest.rs`

**Produces:** `parse_message(prefix: &str, topic: &str, payload: &[u8], retained: bool) -> Option<(String /*room*/, Metric, f64)>` (pure, easy to test); `run_ingest(cfg: &MqttConfig, store: Arc<DuckStore>, clock) -> !` (rumqttc client, subscribes `<prefix>/+/+`, stamps each reading with the hub's clock on arrival, reconnects with back-off, logs with `tracing`).

Rules: topic must be exactly `<prefix>/<room>/<metric>`; room id = `[a-z0-9-]+`; metric via `Metric::from_topic`; payload must parse as a finite `f64` (`nan`, `unavailable`, `unknown`, empty → skipped); **retained messages are skipped** (they are old values replayed on reconnect).

- [ ] **Step 1: Failing tests:** `meteo/up-north/temperature` + `21.3` → Some; `nan`/`unavailable`/`""` → None; `meteo/up-north/pressure` → None (unknown metric, warn once per topic); `meteo/Up North/temperature` → None; extra topic level → None; `retained = true` → None; a new room id → accepted with no config change. Integration test: `run_ingest` against a broker started in-process (rumqttd as dev-dependency) publishes 3 messages → 3 rows in an in-memory store.
- [ ] **Step 2:** FAIL. **Step 3:** Implement. **Step 4:** PASS.
- [ ] **Step 5:** Commit `feat(hub): mqtt ingest`.

### Task 10: Web server and history page

**Files:** Create `hub/src/server.rs`, `hub/src/pages/history.rs`, `hub/src/main.rs`, `hub/tests/server.rs`

**Produces:** `app(src: Arc<dyn DataSource>, cfg: Arc<Config>, clock: Arc<dyn Fn() -> DateTime<Utc> + Send + Sync>) -> axum::Router`:
- `GET /pages.json?battery=NN` → `{"now_epoch": i64, "pages": ["/page/main-1.png", …]}`; stores `battery` in memory.
- `GET /page/{id}.png` → PNG (404 for unknown id), `Cache-Control: no-store`. Rendering runs in `spawn_blocking`.
- `GET /history` → one plain HTML page: per room, graphs for temperature, humidity, CO2 (if any), with range links 24h / 7d / 30d / 1y.
- `GET /history/{room}/{metric}.png?range=7d` → 1200×400 PNG via `line_graph` (raw minutes up to 7d; hourly buckets for 30d; daily min/mean/max for 1y).
- CLI: `meteo-hub serve --config config.yaml [--fake]` (`--fake` = `FakeDataSource`, no MQTT, demo without sensors); `serve` without `--fake` opens the store and starts ingest + server + nightly snapshot task (Task 11).

- [ ] **Step 1: Failing tests** (`tower::ServiceExt::oneshot`, fake source): pages.json lists ids from `page_ids`; each listed PNG returns 200, `image/png`, 600×800 L8; unknown id → 404; battery 5 on pages.json makes the next `main-1` differ from battery 80; `/history` returns 200 and contains each room name; `/history/up-north/temperature.png?range=1y` returns a PNG; bad range → 400.
- [ ] **Step 2:** FAIL. **Step 3:** Implement. **Step 4:** PASS; `cargo run -p meteo-hub -- serve --config hub/config.example.yaml --fake`, open `http://localhost:8099/page/main-1.png` and `/history`.
- [ ] **Step 5:** Commit `feat(hub): http server and history page`.

### Task 11: Nightly snapshot and packaging

**Files:** Create `hub/src/snapshot.rs`, `hub/tests/snapshot.rs`, `hub/deploy/meteo-hub.service`, `hub/deploy/mosquitto.conf`, `hub/deploy/install.md`, `Cross.toml`

**Produces:** `snapshot(store, dir: &Path, today: NaiveDate) -> Result<SnapshotReport>`: `CHECKPOINT`; `ATTACH '<dir>/history-<date>.duckdb' AS snap; COPY FROM DATABASE <main> TO snap; DETACH snap` (written to a `.tmp` name, then renamed); if a full month has ended and its Parquet file is missing, `COPY (SELECT … WHERE ts in month) TO '<dir>/readings-YYYY-MM.parquet' (FORMAT parquet)`; keeps the 14 newest `.duckdb` snapshots (Parquet files kept forever). Scheduled inside the hub every day at 02:30 local (DuckDB allows only one process to open the file, so no external job). `meteo-hub snapshot --config …` runs it once when the hub is stopped.

- [ ] **Step 1: Failing tests** (temp dir): snapshot file opens read-only and has the same row count; second run the same day replaces it (no duplicates); on the 1st of a month the previous month's Parquet appears and has only that month's rows; 16 runs → 14 `.duckdb` files left.
- [ ] **Step 2:** FAIL. **Step 3:** Implement. Packaging: `cross build --release --target aarch64-unknown-linux-gnu -p meteo-hub`; systemd unit (user `meteo`, `/etc/meteo/config.yaml`, `/var/lib/meteo/`, `Restart=always`); `mosquitto.conf` (`listener 1883`, `allow_anonymous false`, `password_file`); `install.md` (copy binary, create user and dirs, enable services, update = copy + restart).
- [ ] **Step 4:** PASS; the aarch64 build succeeds.
- [ ] **Step 5:** Commit `feat(hub): nightly snapshot and packaging`.

---

## Part C: Pi and sensors (hands-on + config files)

### Task 12: Pi, Mosquitto, ESPHome boards

**Files:** Create `docs/setup/03-pi-and-sensors.md` (shopping list + steps), `esphome/common.yaml`, `esphome/packages/sht4x.yaml`, `esphome/packages/scd41_co2only.yaml` (CO2 only; its temp/humidity `internal: true`), `esphome/packages/scd41_full.yaml` (CO2 + temp + humidity, `temperature_offset` substitution, default 1.5 °C), `esphome/nodes/{up-north,up-south,living-room,outside}.yaml`, `esphome/secrets.example.yaml`

`common.yaml`: Wi-Fi, OTA, logger, **`mqtt:`** (broker = Pi, user/password from secrets, `discovery: false`, `topic_prefix: meteo/${room}`), no `api:`. Each sensor sets `state_topic: meteo/${room}/<metric>`, `retain: false`, update every 60 s. Node file = substitutions (`name`, `room`) + `packages:` list. Shopping list: Raspberry Pi 4 (2 GB) or Pi Zero 2 W + official power supply + 32 GB high-endurance microSD · 4 × ESP32-C3 mini with Qwiic/STEMMA connector · 4 × SHT40/SHT45 Qwiic modules · 4 USB chargers + cables · 1 outdoor radiation shield. Boards are flashed and updated from the PC with the ESPHome CLI (`pipx install esphome`; first flash over USB, then over Wi-Fi).

- [ ] **Step 1:** Write the configs. Check: `esphome config esphome/nodes/<each>.yaml` → "Configuration is valid" for all four, and for a test node using `sht4x + scd41_co2only`.
- [ ] **Step 2 (user, with guide):** install Raspberry Pi OS Lite (64-bit) with SSH, install Mosquitto with `hub/deploy/mosquitto.conf` and a password, install meteo-hub per `install.md`.
- [ ] **Step 3 (user, with guide):** flash the first board (up-north). Check: `mosquitto_sub -t 'meteo/#' -v` shows `meteo/up-north/temperature 21.4` every minute; `/page/main-1.png` shows the Up north tile; `/history` shows its graph.
- [ ] **Step 4:** Power-cut check: pull the Pi's plug, restore; hub starts, `/history` still shows the old data, new readings arrive.
- [ ] **Step 5:** Commit `feat(sensors): esphome configs, pi setup guide`.

---

## Part D: Kindle client (Rust, unless Task 2 chose the fallback)

If Task 2 chose the fallback, replace Tasks 13–14 with Tasks 11–12 of the archived plan (same behaviour, POSIX sh). Otherwise use the toolchain and dependency pins recorded in Task 2.

### Task 13: Scheduling and fetch logic (tested on the PC)

**Files:** Create `kindle/Cargo.toml`, `kindle/src/{lib.rs,config.rs,schedule.rs,fetch.rs}`, `kindle/config.example.toml`, `kindle/tests/fetch.rs`

**Produces:**
- `config.toml` → `Config { server_url, interval_s = 3600, quiet_start = 23, quiet_end = 6, idle_timeout_s = 60, usable_height, tz (POSIX TZ string, e.g. "CET-1CEST,M3.5.0,M10.5.0/3"), keys { next, prev, home, devices }, cache_dir = "/mnt/us/meteo/cache" }` (key codes from Task 2).
- `sleep_seconds(hour, min, interval_s, qstart, qend) -> u32`: seconds until next automatic wake; if now + interval lands in quiet hours, until `qend:00`.
- `wake_reason(now_epoch, next_alarm_epoch) -> WakeReason { Timer, Button }`: Timer if now ≥ alarm − 30.
- `fetch_pages(url, cache_dir, battery: Option<u8>) -> Result<FetchResult { pages: Vec<PathBuf>, now_epoch }>`: downloads `pages.json` + every PNG (ureq, 10 s timeouts) into `<cache_dir>.new`, then swaps into `cache_dir` (rename old → `.old`, new → cache, delete `.old`); on any failure leaves `cache_dir` untouched and returns Err. Writes the ordered list to `cache_dir/pages.txt`. `cached_pages(cache_dir)` reads it back.

- [ ] **Step 1: Failing tests:** `sleep_seconds(10,15,3600,23,6)` → 3600; `(22,30)` → 27000; `(22,0)` → 28800; `(2,0)` → 14400; `(5,30)` → 3600; `wake_reason(1000,1020)` → Timer; `(1000,2000)` → Button; `fetch_pages` against a test server (std `TcpListener` thread serving a fixture dir) → cache has the PNGs and `pages.txt`; with one PNG 404 → Err and the old cache unchanged; server down → Err, old cache unchanged.
- [ ] **Step 2:** `cargo test -p meteo-kindle` → FAIL. **Step 3:** Implement. **Step 4:** PASS; `cross build --release --target armv7-unknown-linux-musleabi -p meteo-kindle` succeeds; binary size noted.
- [ ] **Step 5:** Commit `feat(kindle): schedule and fetch logic`.

### Task 14: Main loop, buttons, display (on the Kindle)

**Files:** Create `kindle/src/{main.rs,display.rs,input.rs,power.rs}`, `kindle/launcher/meteo.sh`, `docs/setup/05-kindle-client.md` (install + autostart + manual test checklist)

Uses the commands recorded in Task 2.
- `display.rs`: `show(png, full_refresh)` → `eips [-f] -g <png>`; `mark_offline()` → `eips` text in the top-right corner.
- `input.rs`: open the input devices, `libc::poll` with timeout, parse 16-byte `input_event` (32-bit ARM layout), return `Key::{Next, Prev, Home, Power}` on key-down.
- `power.rs`: Wi-Fi on/off + wait for `CONNECTED` (max 30 s) via `lipc-set-prop`/`lipc-get-prop`; battery %; `set_alarm(epoch)` via `/sys/class/rtc/rtc1/wakealarm`; `suspend()` via `/sys/power/state`; stop stock UI + prevent screensaver.
- `main.rs` `run` loop (spec §5.5): timer wake → Wi-Fi on → `fetch_pages` (battery %) → Wi-Fi off → show page 1 (full refresh) → set alarm with `sleep_seconds` → store `next_alarm` in `/mnt/us/meteo/state` → suspend. Button wake → show page 1 from cache; key loop with `idle_timeout_s`: Next/Prev → neighbour page (wrap); Home → Wi-Fi on, fetch, Wi-Fi off, redraw current page; Power or timeout → show page 1, re-arm the **original** `next_alarm` (or the next one if it has passed), suspend. Fetch failure → keep old pages + offline mark.
- `calibrate` subcommand: draws the 25 px numbered grid (png crate) for re-checking `usable_height`.
- `launcher/meteo.sh` (autostart via the boot hook found in Task 2): if Home is held at boot, exit (escape hatch, so the Kindle is never stuck); else `exec /mnt/us/meteo/meteo-kindle run`.

- [ ] **Step 1:** Implement; `cargo test` still green; `cargo clippy -- -D warnings` clean; `shellcheck -s sh kindle/launcher/meteo.sh` clean.
- [ ] **Step 2:** Copy to `/mnt/us/meteo`, run with `interval_s = 120`, go through the checklist in `05-kindle-client.md`: timer wake refreshes; power switch shows Main without Wi-Fi; page buttons wrap; Home refreshes; 60 s idle → Main + sleep; Pi stopped → old pages + "offline"; escape hatch works.
- [ ] **Step 3:** Set `interval_s = 3600`, run 7 days. Record battery % per day in the doc. If the month goal is clearly missed, report to the user (options: longer quiet hours, longer interval).
- [ ] **Step 4:** Commit `feat(kindle): client loop, buttons, display`.

---

## Part E: History on the PC

### Task 15: Snapshot pull and DuckDB browsing

**Files:** Create `pc/pull-snapshots.sh`, `pc/systemd/meteo-pull.{service,timer}`, `docs/setup/06-pc-history.md`

`pull-snapshots.sh` (rsync is the right tool; a few lines of sh): `rsync -a pi:/var/lib/meteo/snapshots/ ~/meteo/snapshots/`, keep the 14 newest `.duckdb` (all Parquet), point `~/meteo/history.duckdb` (symlink) at the newest. Timer daily at 04:00 with `Persistent=true` (catches up if the PC was off). Guide: install the DuckDB CLI, `duckdb -ui ~/meteo/history.duckdb`, three example queries (daily min/max per room, CO2 hours above 1000 per week, last 30 days of outside temperature), reading the Parquet files from Python/Polars if wanted.

- [ ] **Step 1:** Write the script and units; `shellcheck` clean.
- [ ] **Step 2:** `systemctl --user list-timers` shows the timer; a manual run copies the snapshots and the symlink opens in `duckdb -ui`; the example queries return rows.
- [ ] **Step 3:** Commit `feat(history): snapshot pull and duckdb guide`.

---

## Later (not in this plan)

- CO2 survey with the M8 (user), then add `scd41_co2only` to the chosen rooms' node files. No code change expected; check Main, room and history pages show CO2.
- Outdoor board power (USB vs battery deep sleep), decided when placing it.
- If the history page is not enough: Grafana reading the Parquet files, or more views in the hub.
