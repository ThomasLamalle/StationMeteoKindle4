# Kindle Meteo Station Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** A jailbroken Kindle 4 on battery shows room and outside temperature/humidity (and CO2 later) as pages drawn by a Raspberry Pi, with full history kept on the Pi and copied to the PC.

**Architecture:** ESP32 sensor boards (ESPHome) report to Home Assistant on a Raspberry Pi. Our Python renderer reads Home Assistant through a swappable `DataSource`, draws PNG pages and serves them over HTTP. A shell client on the Kindle wakes hourly or on the power switch, downloads all pages, and lets the page buttons flip through them. A PC job copies backups and exports history to SQLite.

**Tech Stack:** Python 3.12, Pillow, FastAPI + uvicorn, httpx, PyYAML, pytest, respx · POSIX `sh` (busybox) on the Kindle, bats-core + shellcheck for tests on the PC · ESPHome · Home Assistant OS · systemd user timers on the PC.

**Spec:** `docs/superpowers/specs/2026-12-18-kindle-meteo-station-design.md` (overview: the `.html` next to it)

## Words used in this plan

Same glossary as the spec, plus:
- **Endpoint:** a web address the renderer answers, like `/pages.json`.
- **Fixture / fake:** pretend data used in tests so they don't need real sensors.
- **Spike:** a quick throw-away experiment to learn how something works before building it properly.
- **bats:** a tool to write tests for shell scripts.
- **eips:** the Kindle's built-in command that draws an image on the screen.

## Global Constraints

- Kindle: Kindle 4 Non-Touch, 600×800, 16 greys. Only the top `usable_height` px are used (measured in Task 2; default 600). Everything below is white.
- PNGs: 600×800, 8-bit greyscale (mode `L`), only 16 grey levels (0, 17, 34, …, 255).
- Refresh every 3600 s. No automatic wakes 23:00–06:00 (configurable). Button session ends after 60 s idle (configurable).
- Buttons: power switch = wake (show Main from cache, no Wi-Fi). Page buttons = next/prev page, wrapping. Home = refresh all pages. Power switch again or idle = show Main, sleep.
- CO2 thresholds: > 1000 ppm = "air the room" (alert bar, ▲), > 1400 ppm = strong warning. Shaded area on graphs above 1000.
- Stale: no reading for > 2 h → show "—" and "last seen HH:MM".
- Low battery: < 10% → "charge me" mark in the Main header.
- Modularity: adding a room or sensor is config-only (ESPHome node file + Home Assistant area). No room names in code.
- Initial rooms: Up north, Up south, Living room; plus Outside (HA area id `outside`). Up to 4 room tiles per Main page; more spill onto Main page 2.
- History: minute data kept forever on the Pi; daily SQLite export to the PC; daily HA backups pulled to the PC.
- Everything local. No cloud services.

## Review Focus

1. **Kindle can't reach the Pi** (Wi-Fi down, Pi off): keep showing the last pages, retry next cycle, never a blank screen. → test in Task 11 (`fetch_pages` keeps the old set).
2. **A sensor goes silent or a room has no data yet:** tile shows "—" and "last seen", never a crash. → tests in Tasks 4 and 6.
3. **Rooms count changes** (0 rooms, 5 rooms, a room with only CO2): pages still render, spill works. → tests in Tasks 6 and 7.
4. **Button pressed at night or just before the hourly alarm:** the hourly schedule stays aligned and quiet hours are respected. → tests in Task 11.
5. **Home Assistant returns odd values** (`unavailable`, `unknown`, non-numbers): skipped, not drawn as 0. → test in Task 8.

## File Structure

```
renderer/                      Python package "meteo" (runs on the Pi)
  pyproject.toml
  meteo/model.py               Metric, Reading, Room
  meteo/config.py              Config + load_config()
  meteo/datasource.py          DataSource protocol
  meteo/fake_source.py         FakeDataSource (tests, demo)
  meteo/ha_source.py           HomeAssistantSource
  meteo/stats.py               day_min_max, trend, is_stale, co2_level
  meteo/draw/canvas.py         new_canvas, quantize, fonts
  meteo/draw/charts.py         sparkline, line_graph
  meteo/pages/layout.py        paginate_rooms, page_ids
  meteo/pages/main_page.py     render_main
  meteo/pages/room_page.py     render_room
  meteo/server.py              FastAPI app: /pages.json, /page/{id}.png
  meteo/export.py              SQLite export CLI (runs on the PC)
  config.example.yaml
  Dockerfile, addon/config.yaml
  tests/...
kindle/meteo/                  copied to /mnt/us/meteo on the Kindle
  config.sh, bin/meteo.sh, bin/calibrate.sh
  lib/schedule.sh, lib/fetch.sh, lib/display.sh, lib/buttons.sh, lib/power.sh
  tests/*.bats
esphome/                       sensor board configs
  common.yaml, packages/{sht4x,scd41_co2only,scd41_full}.yaml
  nodes/{up-north,up-south,living-room,outside}.yaml, secrets.example.yaml
ha/                            Home Assistant config snippets + dashboard
pc/                            backup pull script + systemd user units
docs/setup/                    step-by-step guides for manual (hands-on) tasks
```

---

## Part A: Kindle unlock and spike (hands-on, do first: it carries the biggest risks)

### Task 1: Repo and jailbreak guide

**Files:** Create `.gitignore` (`.superpowers/`, `secrets.yaml`, `__pycache__/`, `*.sqlite`), `README.md`, `docs/setup/01-kindle-jailbreak.md`

- [ ] **Step 1:** `git init`, add the files above plus the spec, commit `chore: init repo with design`.
- [ ] **Step 2:** On the Kindle, read the firmware: Menu → Settings → Menu → Device Info. Record it in `01-kindle-jailbreak.md`.
- [ ] **Step 3:** Write `01-kindle-jailbreak.md` for that firmware: the K4 jailbreak (kindlemodding.org / MobileRead "Kindle 4 jailbreak"), then the **USBNetwork** hack (gives SSH = remote command line over USB/Wi-Fi), and **disabling automatic Amazon updates** (they can undo the jailbreak). Include download links and checksums.
- [ ] **Step 4 (user, with guide):** Do it. Check: `ssh root@192.168.15.244` over USB works.
- [ ] **Step 5:** Commit `docs: kindle jailbreak guide`.

### Task 2: Calibration and hardware spike

**Files:** Create `kindle/meteo/bin/calibrate.sh`, `docs/setup/02-kindle-spike-results.md`

**Produces (recorded in the results doc, used by Tasks 10–12):** `usable_height` (px); key codes for left/right page buttons and Home; the input device for each; working commands for: stop the stock UI, RTC alarm + suspend, detect resume, Wi-Fi on/off, read battery %; current draw estimate.

- [ ] **Step 1:** `calibrate.sh`: draws a horizontal line and its y value every 25 px (with `eips` text and `eips -g` of a generated grid PNG). User reads the last fully clean line → `usable_height`.
- [ ] **Step 2:** Try, over SSH, and write down what works:
  - stop the stock UI from redrawing (`stop framework` / `/etc/init.d/framework stop`) and the screensaver (`lipc-set-prop com.lab126.powerd preventScreenSaver 1`);
  - read keys: `waitforkey` (K4 built-in) for page buttons and Home; note codes;
  - RTC alarm + suspend: `echo +60 > /sys/class/rtc/rtc1/wakealarm` (or `rtcwake`) then `echo mem > /sys/power/state`; check it wakes after 60 s; check the power switch also wakes it;
  - Wi-Fi: `lipc-set-prop com.lab126.cmd wirelessEnable 0/1`, wait for connection (`lipc-get-prop com.lab126.wifid cmState` = `CONNECTED`);
  - battery: `gasgauge-info -c` or `lipc-get-prop com.lab126.powerd battLevel`.
- [ ] **Step 3:** Battery test: a loop of "wake every 10 min, Wi-Fi on 20 s, off, suspend" for 24 h. Record % used. Extrapolate to hourly.
- [ ] **Step 4:** Fill `02-kindle-spike-results.md`. **If a key behaviour is impossible** (e.g. the power switch can't wake from suspend), stop and bring it back to the user before Part D.
- [ ] **Step 5:** Commit `feat(kindle): calibration script and spike results`.

---

## Part B: Renderer (software only, testable on the PC with fake data)

### Task 3: Python project, model, config, fake data

**Files:** Create `renderer/pyproject.toml`, `meteo/model.py`, `meteo/config.py`, `meteo/datasource.py`, `meteo/fake_source.py`, `config.example.yaml`, `tests/test_config.py`, `tests/test_fake_source.py`

**Produces:**
- `Metric = Literal["temperature", "humidity", "co2"]`
- `@dataclass(frozen=True) Reading(ts: datetime, value: float)` (ts timezone-aware)
- `@dataclass(frozen=True) Room(id: str, name: str, metrics: dict[Metric, str], is_outside: bool)` (metric → source key, e.g. HA entity id)
- `class DataSource(Protocol)`: `rooms() -> list[Room]`, `latest(room: Room, metric: Metric) -> Reading | None`, `history(room: Room, metric: Metric, since: datetime) -> list[Reading]`
- `@dataclass Config(order: list[str], names: dict[str,str], outside_area: str = "outside", hidden: list[str] = [], co2_warn: int = 1000, co2_alert: int = 1400, usable_height: int = 600, timezone: str = "Europe/Paris", stale_after_min: int = 120, font_path: str, ha_url: str, ha_token: str)`; `load_config(path: Path) -> Config`
- `FakeDataSource(now: datetime, rooms: list[Room], seed: int = 0)`: deterministic sine + noise, one reading per minute; a room id ending in `-stale` stops 3 h before `now`.
- `order_rooms(rooms: list[Room], cfg: Config) -> list[Room]`: outside excluded, hidden removed, configured order first then alphabetical.

- [ ] **Step 1: Failing tests:** `test_load_config_defaults` (minimal YAML with `ha_url`, `ha_token` → `co2_warn == 1000`, `usable_height == 600`); `test_order_rooms` (rooms b, a, outside, c; order `[c]` → `[c, a, b]`); `test_fake_history_one_per_minute` (24 h → 1440 ± 1 readings, ascending); `test_fake_stale_room` (`latest().ts` ≤ now − 3 h).
- [ ] **Step 2:** `cd renderer && pytest -q` → FAIL (import errors).
- [ ] **Step 3:** Implement.
- [ ] **Step 4:** `pytest -q` → PASS.
- [ ] **Step 5:** Commit `feat(renderer): model, config, fake data source`.

### Task 4: Stats helpers

**Files:** Create `meteo/stats.py`, `tests/test_stats.py`

**Produces:** `day_min_max(readings, now: datetime, tz: str) -> tuple[float, float] | None` (since local midnight); `trend(readings, now) -> Literal["up","down","flat"]` (latest vs reading nearest to now − 60 min; ≥ +0.3 up, ≤ −0.3 down); `is_stale(latest: Reading | None, now, after_min: int) -> bool` (None → True); `co2_level(ppm: float | None, cfg) -> Literal["ok","warn","alert"]` (> warn → warn, > alert → alert).

- [ ] **Step 1: Failing tests:** min/max ignores readings before local midnight; empty → None; trend up/down/flat at +0.5/−0.5/+0.1; `is_stale(None)` is True, 119 min False, 121 min True; `co2_level(1000)` ok, `1001` warn, `1401` alert, `None` ok.
- [ ] **Step 2:** Run → FAIL. **Step 3:** Implement. **Step 4:** Run → PASS.
- [ ] **Step 5:** Commit `feat(renderer): stats helpers`.

### Task 5: Drawing primitives

**Files:** Create `meteo/draw/canvas.py`, `meteo/draw/charts.py`, `tests/test_draw.py`

**Produces:** `new_canvas() -> Image` (600×800, mode L, white); `finalize(img, usable_height: int) -> Image` (paints everything below `usable_height` white, then quantizes to the 16 levels); `font(size: int, bold: bool = True) -> ImageFont` (from `cfg.font_path`, default DejaVu Sans); `sparkline(draw, box: tuple[int,int,int,int], readings) -> None`; `line_graph(draw, box, series: list[tuple[list[Reading], str]], since, now, band_above: float | None = None, y_label: str = "") -> None` (styles: `"solid"`, `"dashed"`, `"dotted"`; x labels −24h/−12h/now; grey band above `band_above`).

- [ ] **Step 1: Failing tests:** `test_finalize_16_levels` (set of pixel values ⊆ {0,17,…,255}); `test_finalize_blank_below_usable` (draw black everywhere, finalize(…, 600) → rows 600–799 all 255); `test_line_graph_empty_series_does_not_crash`; `test_sparkline_single_point`.
- [ ] **Step 2:** FAIL. **Step 3:** Implement (lines 2–3 px wide so they stay sharp on e-ink). **Step 4:** PASS.
- [ ] **Step 5:** Commit `feat(renderer): canvas and charts`.

### Task 6: Page list and Main page

**Files:** Create `meteo/pages/layout.py`, `meteo/pages/main_page.py`, `tests/test_main_page.py`, `tests/golden/` (PNG snapshots for eyeballing, not compared)

**Produces:** `paginate_rooms(rooms: list[Room], per_page: int = 4) -> list[list[Room]]` (at least one page, even empty); `page_ids(rooms, outside: Room | None) -> list[str]` → `["main-1", ("main-2"…), "room-<id>"…, "room-outside"]`; `render_main(src: DataSource, cfg: Config, page_rooms: list[Room], outside: Room | None, all_rooms: list[Room], now: datetime, battery: int | None) -> Image`.

Main layout (top square, see mockup `pages-v3.html`): header (outside temp large, trend arrow, day min/max, humidity; date, render time, battery % with "charge me" if < 10); black alert bar listing rooms with `co2_level != "ok"` (from `all_rooms`) only if any; 2×2 tiles: name, temp large, humidity, temperature sparkline, humidity sparkline, CO2 value + ▲ if the room has CO2; stale room → "—" and "last seen HH:MM"; empty slot left blank.

- [ ] **Step 1: Failing tests:** `test_paginate` (0→[[]], 3→[[3]], 5→[[4],[1]]); `test_page_ids` (3 rooms + outside → `["main-1","room-a","room-b","room-c","room-outside"]`; 5 rooms → contains `main-2`); `test_render_main_variants` renders without error for 0, 3 and 5 rooms, no outside room, a stale room, a CO2-only room, battery None/5; `test_alert_bar_only_with_co2` (fake data with one room at 1300 ppm → pixel row under the header is black; without CO2 → white). Save renders to `tests/golden/`.
- [ ] **Step 2:** FAIL. **Step 3:** Implement. **Step 4:** PASS, then open the golden PNGs and compare to the mockup.
- [ ] **Step 5:** Commit `feat(renderer): main page`.

### Task 7: Room detail page

**Files:** Create `meteo/pages/room_page.py`, `tests/test_room_page.py`

**Produces:** `render_room(src, cfg, room: Room, outside: Room | None, now, battery: int | None) -> Image`. Layout: room name, small "outside X° · HH:MM", large temp + humidity with day min/max, 24h temperature graph (room solid, outside dashed, omitted for the outside page), 24h humidity graph, 24h CO2 graph with band above `co2_warn` only if the room has CO2 (graphs share the height that's left).

- [ ] **Step 1: Failing tests:** renders for a temp+hum room, a temp+hum+CO2 room, the outside room, a room with no data at all ("—"); output size 600×800, blank below `usable_height`.
- [ ] **Step 2:** FAIL. **Step 3:** Implement. **Step 4:** PASS + look at golden PNGs.
- [ ] **Step 5:** Commit `feat(renderer): room detail page`.

### Task 8: Home Assistant data source

**Files:** Create `meteo/ha_source.py`, `tests/test_ha_source.py`

**Produces:** `HomeAssistantSource(cfg: Config, client: httpx.Client | None = None)` implementing `DataSource`.
- `rooms()`: one `POST /api/template` whose Jinja lists `areas()` → `area_name`, `area_entities` filtered on `sensor.*` with `device_class` in temperature/humidity/carbon_dioxide → JSON. Map device class → metric (`carbon_dioxide` → `co2`). If a room has two entities for one metric, take the first by entity id and log a warning. Areas with no matching sensor are skipped. `is_outside = area_id == cfg.outside_area`. Cache 5 min.
- `latest()`: `GET /api/states/<entity>`.
- `history()`: `GET /api/history/period/<since ISO>?filter_entity_id=<e>&minimal_response&no_attributes`.
- States that aren't numbers (`unavailable`, `unknown`, `""`) are skipped.

- [ ] **Step 1: Failing tests** with `respx` mocked HA: `test_rooms_from_areas` (2 areas + 1 empty area → 2 rooms, metrics mapped); `test_history_skips_unavailable` (`["21.0","unavailable","21.2"]` → 2 readings); `test_latest_none_when_unknown`; `test_auth_header` (`Bearer <token>`).
- [ ] **Step 2:** FAIL. **Step 3:** Implement. **Step 4:** PASS.
- [ ] **Step 5:** Commit `feat(renderer): home assistant data source`.

### Task 9: Web server and packaging

**Files:** Create `meteo/server.py`, `tests/test_server.py`, `Dockerfile`, `addon/config.yaml`, `docs/setup/04-renderer.md`

**Produces:** `create_app(src: DataSource, cfg: Config, clock: Callable[[], datetime]) -> FastAPI`:
- `GET /pages.json?battery=NN` → `{"now_epoch": int, "pages": ["/page/main-1.png", …]}`; stores `battery` in memory.
- `GET /page/{id}.png` → PNG (404 for unknown id), `Cache-Control: no-store`.
- `python -m meteo.server --config config.yaml --fake` serves fake data (demo without sensors).

- [ ] **Step 1: Failing tests** (FastAPI `TestClient`, fake source): pages.json lists ids from `page_ids`; each listed PNG returns 200, `image/png`, 600×800 mode L; unknown id → 404; battery passed on pages.json shows up in the next `main-1` render (call `render_main` spy or compare images with battery 5 vs 80).
- [ ] **Step 2:** FAIL. **Step 3:** Implement + Dockerfile (python:3.12-slim, `fonts-dejavu-core`) + HA local add-on config (port 8099). **Step 4:** PASS; `docker build` succeeds; run `--fake` and open `http://localhost:8099/page/main-1.png`.
- [ ] **Step 5:** Commit `feat(renderer): http server and add-on packaging`.

---

## Part C: Pi, Home Assistant and sensors (hands-on + config files)

### Task 10: Pi + Home Assistant + ESPHome configs

**Files:** Create `docs/setup/03-pi-and-sensors.md` (shopping list + steps), `esphome/common.yaml`, `esphome/packages/sht4x.yaml`, `esphome/packages/scd41_co2only.yaml` (CO2 only; its temp/humidity `internal: true`), `esphome/packages/scd41_full.yaml` (CO2 + temp + humidity, `temperature_offset` substitution, default 1.5 °C), `esphome/nodes/{up-north,up-south,living-room,outside}.yaml`, `esphome/secrets.example.yaml`, `ha/recorder.yaml` (`purge_keep_days: 3650`, include only `sensor.*` of the meteo nodes), `ha/dashboard.yaml` (history graphs per area)

Node file = substitutions (`name`, `room`) + `packages:` list. Shopping list: Raspberry Pi 5 4 GB (or Pi 4) + official power supply + USB SSD (or good SD card) · 4 × ESP32-C3 mini with Qwiic/STEMMA connector · 4 × SHT40/SHT45 Qwiic modules · 4 USB chargers + cables · 1 outdoor radiation shield.

- [ ] **Step 1:** Write the configs. Check: `esphome config esphome/nodes/<each>.yaml` → "Configuration is valid" for all four, and for a test node using `sht4x + scd41_co2only`.
- [ ] **Step 2 (user, with guide):** install Home Assistant OS on the Pi, add the ESPHome add-on, flash the first board, assign it to area "Up north". Check: its temperature shows in HA History.
- [ ] **Step 3:** Apply `recorder.yaml` and the dashboard. Check: config check in HA passes.
- [ ] **Step 4:** Install the renderer add-on with real config. Check: `/page/main-1.png` shows the real Up north tile.
- [ ] **Step 5:** Commit `feat(sensors): esphome configs, ha snippets, setup guide`.

---

## Part D: Kindle client

### Task 11: Scheduling and fetch logic (tested on the PC)

**Files:** Create `kindle/meteo/config.sh`, `kindle/meteo/lib/schedule.sh`, `kindle/meteo/lib/fetch.sh`, `kindle/meteo/tests/schedule.bats`, `kindle/meteo/tests/fetch.bats`

POSIX `sh` only (busybox ash on the Kindle); `shellcheck -s sh` clean.

**Produces:**
- `config.sh`: `SERVER_URL`, `INTERVAL=3600`, `QUIET_START=23`, `QUIET_END=6`, `IDLE_TIMEOUT=60`, `USABLE_HEIGHT`, `TZ` (e.g. `CET-1CEST,M3.5.0,M10.5.0/3`), key codes from Task 2, `CACHE_DIR=/mnt/us/meteo/cache`.
- `sleep_seconds HOUR MIN INTERVAL QSTART QEND` → prints seconds until next automatic wake: if now + interval lands in quiet hours, until `QEND:00`.
- `wake_reason NOW_EPOCH NEXT_ALARM_EPOCH` → `timer` if now ≥ alarm − 30, else `button`.
- `fetch_pages URL CACHE_DIR BATTERY` → downloads `pages.json` + every PNG into `CACHE_DIR.new`, then swaps to `CACHE_DIR`; on any failure leaves `CACHE_DIR` untouched and returns 1. Writes the ordered page file list to `CACHE_DIR/pages.txt`. Sets the clock from `now_epoch`.

- [ ] **Step 1: Failing bats tests:** `sleep_seconds 10 15 3600 23 6` → 3600; `22 30` → 27000; `22 0` → 28800; `2 0` → 14400; `5 30` → 3600; `wake_reason 1000 1020` → timer; `wake_reason 1000 2000` → button; `fetch_pages` against a local `python -m http.server` fixture → cache has the PNGs and `pages.txt`; with one PNG missing (404) → returns 1 and the old cache is unchanged.
- [ ] **Step 2:** `bats kindle/meteo/tests` → FAIL. **Step 3:** Implement. **Step 4:** PASS + `shellcheck -s sh kindle/meteo/lib/*.sh` clean.
- [ ] **Step 5:** Commit `feat(kindle): schedule and fetch logic`.

### Task 12: Main loop, buttons, display (on the Kindle)

**Files:** Create `kindle/meteo/bin/meteo.sh`, `kindle/meteo/lib/display.sh`, `kindle/meteo/lib/buttons.sh`, `kindle/meteo/lib/power.sh`, `docs/setup/05-kindle-client.md` (install + autostart + manual test checklist)

Uses the commands recorded in Task 2. Behaviour (spec §5.5):
- Start: stop stock UI, prevent screensaver, then loop.
- Timer wake: Wi-Fi on → `fetch_pages` (battery %) → Wi-Fi off → show page 1 (full refresh `eips -f -g`) → set alarm with `sleep_seconds` → store `NEXT_ALARM` → suspend.
- Button wake (`wake_reason` = button): show page 1 from cache; loop on key with `IDLE_TIMEOUT`: next/prev → show neighbour page (wrap); Home → Wi-Fi on, `fetch_pages`, Wi-Fi off, redraw current page; power switch or timeout → show page 1, re-arm the **original** `NEXT_ALARM` (or the next one if it has passed), suspend.
- Fetch failure: keep old pages; draw a small "offline" mark (`eips` text in the top right corner).
- Autostart via the jailbreak's boot hook (`/etc/upstart` job or KUAL entry, as found in Task 2). An escape hatch: holding Home at boot skips autostart (so the Kindle is never stuck).

- [ ] **Step 1:** Implement, `shellcheck -s sh` clean, `bats` still green.
- [ ] **Step 2:** Copy to `/mnt/us/meteo`, run with `INTERVAL=120`, go through the checklist in `05-kindle-client.md`: timer wake refreshes; power switch shows Main without Wi-Fi; page buttons wrap; Home refreshes; 60 s idle → Main + sleep; Pi stopped → old pages + "offline"; escape hatch works.
- [ ] **Step 3:** Set `INTERVAL=3600`, run 7 days. Record battery % per day in the doc. If the month goal is clearly missed, report to the user (options: longer quiet hours, longer interval).
- [ ] **Step 4:** Commit `feat(kindle): client loop, buttons, display`.

---

## Part E: History on the PC

### Task 13: SQLite export and backup pull

**Files:** Create `meteo/export.py`, `tests/test_export.py`, `pc/pull-backups.sh`, `pc/systemd/meteo-export.{service,timer}`, `pc/systemd/meteo-backup.{service,timer}`, `docs/setup/06-pc-history.md`

**Produces:** `export_since(src: DataSource, db_path: Path, now: datetime, first_since: datetime) -> int` (rows added). Table `readings(ts INTEGER, room TEXT, metric TEXT, value REAL, PRIMARY KEY(ts, room, metric))`. For each room/metric, start from its latest stored ts (or `first_since`); `INSERT OR IGNORE`. CLI: `python -m meteo.export --config config.yaml --db ~/meteo/history.sqlite`.

- [ ] **Step 1: Failing tests** (fake source): first run inserts rows; second run with the same `now` inserts 0; a new room appearing later is exported from `first_since`.
- [ ] **Step 2:** FAIL. **Step 3:** Implement `export.py`; `pull-backups.sh` (rsync over the HA SSH add-on from `/backup` to `~/meteo/backups`, keep the 14 newest); systemd user timers, daily at 03:00 with `Persistent=true` (catches up if the PC was off). **Step 4:** PASS; `systemctl --user list-timers` shows both; a manual run creates the DB and copies a backup.
- [ ] **Step 5:** Commit `feat(history): sqlite export and backup pull`.

---

## Later (not in this plan)

- CO2 survey with the M8 (user), then add `scd41_co2only` to the chosen rooms' node files. No code change expected; check Main and room pages show CO2.
- Outdoor board power (USB vs battery deep sleep), decided when placing it.
