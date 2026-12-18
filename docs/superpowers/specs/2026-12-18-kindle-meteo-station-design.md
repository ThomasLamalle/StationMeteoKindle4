# Kindle Meteo Station: Design

Date: 2026-12-18 · Status: approved (revised 2026-12-18: Rust everywhere, custom hub instead of Home Assistant, DuckDB). Previous version: `archive/2026-12-18-kindle-meteo-station-design-ha-python.md`.

## Glossary (plain words)

- **Jailbreak:** unlocking the Kindle so it can run our own programs. Reversible in practice, done by copying a file over USB.
- **ESP32:** a tiny, cheap (~€5) Wi-Fi computer board. Each sensor plugs into one.
- **ESPHome:** free software that turns an ESP32 + sensor into a Wi-Fi sensor using a short config file, without programming.
- **SHT4x (SHT40/SHT45):** a small temperature and humidity sensor chip (~€3–10).
- **SCD41:** a small CO2 sensor that also measures temperature and humidity (~€25–45).
- **I2C:** the standard 4-wire connector used to plug sensors onto the ESP32. Several sensors can share it.
- **Raspberry Pi ("the Pi"):** a small, cheap computer that stays on 24/7 and acts as the hub.
- **MQTT:** a simple messaging standard. Sensor boards publish each reading on a "topic" like `meteo/up-north/temperature`.
- **Mosquitto:** the small MQTT server ("broker") on the Pi that passes messages from the boards to the hub.
- **Hub (meteo-hub):** our own Rust program on the Pi. It receives readings, stores them, draws the Kindle pages and shows history graphs in a browser.
- **Room id:** the short name a board puts in its topic, like `up-north`. A new id is a new room.
- **Renderer:** the part of the hub that draws the Kindle pages as images (PNG files).
- **DataSource:** the one part of the renderer that fetches data. Pages read data only through it, so storage can change without touching the pages.
- **PNG:** an image file format.
- **E-ink:** the Kindle's paper-like screen. It keeps its image with no power.
- **RTC alarm:** the Kindle's built-in wake-up timer, used to wake it every hour.
- **Suspend / sleep:** the Kindle's very-low-power state. Buttons except the power switch do nothing in it.
- **DuckDB:** a fast database that is just one file, made for analysing lots of measurements. You can open it on your PC in a browser view (`duckdb -ui`).
- **Parquet:** a standard file format for tables of data, readable by most data tools.
- **Rust:** the programming language used for all our code.
- **Radiation shield:** a small slatted cover that keeps sun and rain off the outdoor sensor so it measures the air, not the sunshine.
- **ppm:** parts per million, the unit for CO2. Outside air is ~420 ppm; above ~1000 ppm indoors, it's time to air the room.
- **Sparkline:** a tiny graph without axes, showing just the trend.

## 1. Intent

Turn an old Kindle 4 into a battery-powered weather and indoor-air display. The user wants to:

- glance at the **outside temperature** quickly;
- see **one tile per room** with current temperature, humidity and CO2, plus the 24h trend;
- be told when a room needs **airing** (CO2 high);
- keep the **full history** of all measurements and browse it from their PC.

Sensors don't exist yet. Initial rooms: **Up north, Up south, Living room**, plus **Outside**. **Modularity is a core requirement:** adding a room, or a sensor to a room, must be config-only. They will be Wi-Fi boards built or bought for this project. The user likes to customize and is happy to build things with AI help. The project is only a weather station, not the start of a smart home, so it uses a small custom hub written in Rust instead of Home Assistant (see §4). All code we write is Rust.

## 2. Goals, non-goals, anti-goals

**Goals**
- Kindle shows, in the usable top square of its screen, a Main page (outside header + room tiles) and one detail page per room.
- Kindle runs on battery, refreshes **once an hour**, and aims for **about one month per charge**. The user accepts tuning this after real-world measurement.
- Power switch wakes the Kindle; page buttons flip between pages (Main + one per room); the Home button forces a refresh; it sleeps again after ~60 s idle.
- All sensor data is kept long-term and can be viewed from the PC in a browser.
- Automatic backup of the hub to the user's PC.

**Non-goals**
- Real-time alarms on the Kindle. With hourly refresh, CO2 advice can be up to 1h late. The M8 detector keeps its own beeping alarm.
- Colour, touch, or interactive settings on the Kindle.
- Cloud services. Everything stays on the local network.

**Anti-goals** (failure even if it "works")
- A Kindle that needs charging every few days.
- Sensors locked to a vendor cloud or phone app.
- A screen that can't be read at a glance from a few metres.
- Bricking the Kindle, which is the only display.
- Adding a room or sensor requiring code changes.

## 3. Constraints and known facts

**Kindle**
- Kindle 4 Non-Touch (serial prefix 9023, USB 1949:0004, ~1.4 GB user storage), almost factory-fresh.
- 6" e-ink, 600×800, 16 greys. Buttons: 5-way pad, left/right page turn, home, menu, back, keyboard, power switch.
- **The bottom part of the screen is broken.** Only roughly the top 600×600 px is usable. The exact limit is measured with a calibration grid after jailbreak and stored as a config value (`usable_height`).
- Firmware version is unknown. Read it on the device (Menu → Settings → Menu → Device Info) before choosing the jailbreak. The K4 uses the classic USB-dropped jailbreak (mobileread / kindlemodding.org). Newer exploits (WinterBreak, AdBreak, Nosebleed) are not needed for this model.
- Wi-Fi is 2.4 GHz with WPA/WPA2 only. The home network must offer that.
- While suspended, the K4 can only be woken by its RTC alarm or the power switch. Page buttons do nothing while it sleeps.

**Network and placement**
- Wi-Fi reaches the outdoor sensor location (user confirmed).
- Kindle location: indoor, battery-powered, not permanently plugged in.

**Hub**
- A Raspberry Pi, to be bought by the user.

## 4. Approaches considered

1. **Home Assistant on the Pi + custom Kindle renderer.** Fast to set up, with history graphs, a phone app and automations for free. But heavy, updated monthly, and most of it is unused for a weather station.
2. **MQTT + InfluxDB + Grafana + custom renderer.** Light and flexible history, but four components to maintain.
3. **Single custom hub in Rust (MQTT + DuckDB).** One program receives readings, stores them, draws the Kindle pages and shows simple history graphs.

**Chosen: 3** (revised 2026-12-18; first draft chose 1). The user wants only a weather station, prefers customizing, and wants Rust for all code. Accepted losses: no phone app, no automations, history graphs simpler than Home Assistant's. Kept from before:
- pages get data only through a small **DataSource** trait (`rooms()`, `latest(room, metric)`, `history(room, metric, since)`), so storage can change later;
- ESPHome stays on the boards, so adding a room or sensor is still config-only.

## 5. Design

### 5.1 Architecture

```
[ESP32 + sensor] x N ──MQTT meteo/<room>/<metric>──▶ [Raspberry Pi OS Lite]
                                                       ├─ Mosquitto (broker, password, LAN only)
                                                       └─ meteo-hub (Rust, one binary)
                                                            ├─ DuckDB file (all readings, forever)
                                                            ├─ HTTP: /pages.json + /page/<id>.png ◀── Kindle
                                                            ├─ HTTP: /history ◀── PC browser
                                                            └─ nightly snapshot + monthly Parquet
[Kindle 4, jailbroken, Rust client] ──hourly / on power switch──▶ GET pages ──▶ eips display
[PC] ◀── nightly pull of snapshots (rsync) ──▶ duckdb -ui
```

### 5.2 Sensors: modular by design

**Principle:** a sensor node is *an ESP32 + any combination of sensor modules*. A room is *whatever nodes sit in it*. Adding a room or a sensor must never require code changes, only config.

- **Base node:** ESP32 (e.g. ESP32-C3 mini) running ESPHome, USB-powered, with an I2C connector (Qwiic/STEMMA QT style recommended, so modules plug in without soldering).
- **Modules (plug onto the same I2C bus, different addresses):**
  - `sht4x`: temperature + humidity (SHT40/SHT45, 0x44). Cheap (~€3–10). **Default for every indoor room and outside.**
  - `scd41`: CO2 + temperature + humidity (0x62). ~€25–45. **Optional**, added later to rooms that turn out to need it, on the existing board. A node may carry the SCD41 alone (it then provides temperature/humidity too, with an ESPHome temperature offset to correct its self-heating), or alongside an existing SHT4x (then temperature/humidity come from the SHT4x, which is more accurate). Typical upgrade path: plug an SCD41 onto a room's existing SHT4x node rather than building a new one.
  - others later (pressure BME280, light…) follow the same pattern.
- **ESPHome packages:** `common.yaml` (Wi-Fi, MQTT, OTA, naming), plus one package per module (`sht4x.yaml`, `scd41_co2only.yaml`, `scd41_full.yaml`). A node file is just its name, room id, and the list of packages. Each sensor publishes to `meteo/<room>/<metric>` (`temperature`, `humidity`, `co2`), not retained. Adding a sensor = adding one line and flashing over the air. Only one board per metric per room. Boards are flashed from the PC with the ESPHome command-line tool (no Home Assistant needed).
- **Initial deployment:** Up north, Up south, Living room: ESP32 + SHT4x. Outside: ESP32 + SHT45 in a radiation shield. **No CO2 sensor at first.**
- **CO2 decision deferred:** the user first measures CO2 with the M8 (portable, 400–5000 ppm) in each room for 1–2 weeks: closed doors, nights, cooking. If a room regularly goes above ~1000 ppm, it gets an SCD41 module added to its existing node.
- The M8 stays a standalone portable detector.
- Sampling: every 60 s (builder may tune).

### 5.3 Hub (Raspberry Pi)

- Raspberry Pi OS Lite (64-bit). Mosquitto (password required, LAN only). **meteo-hub** as a systemd service that restarts on failure.
- Pi model: a Pi 4 (2 GB) or Pi Zero 2 W is enough. A high-endurance microSD card is fine for this small data volume; a USB SSD is optional.
- **Storage:** every reading (timestamp, room, metric, value) goes into one **DuckDB** file, **kept forever** at minute resolution (about 4–6 million rows a year, tens of MB). The hub adds the timestamp when a message arrives and ignores retained (replayed) messages.
- **Backup and PC archive:** each night the hub writes a consistent snapshot of the DuckDB file (14 kept on the Pi) and, at each month's end, a Parquet file of that month. A timer on the user's PC pulls them with rsync. The PC copy opens with `duckdb -ui` (browser view) and survives the Pi dying.
- **History from PC:** a simple `/history` page served by the hub: graphs per room for 24 h, 7 days, 30 days, 1 year. Grafana is out of scope for now.

### 5.4 Kindle renderer (part of meteo-hub, Rust)

- Part of the hub. Serves PNGs over HTTP on the LAN.
- Reads data through the DataSource trait (§4).
- **Room discovery, no hard-coded rooms:** rooms come from the MQTT topics seen in the data (`meteo/<room>/<metric>`). Flashing a new board with a new room id makes it appear on the Kindle at the next refresh. Display names default to the id (`up-north` → "Up north"). The config file only holds optional overrides: room order, display names, which room is "Outside" (default `outside`), hidden rooms.
- **Pages adapt to what exists:** a tile shows only the metrics its room has. The CO2 alert bar and CO2 graphs only appear if a CO2 sensor exists. More than 4 room tiles spill onto a second Main page. A new room automatically gets its own detail page.
- Renders at **600×800, 8-bit greyscale quantized to 16 levels**. All content is placed in the top `usable_height` px. The rest is white.
- Fonts large and bold enough to read from a few metres (DejaVu Sans, built into the binary). No anti-aliasing tricks that look muddy on e-ink.
- Configuration file (overrides only, see above): room order and names, outdoor room, CO2 thresholds (default: >1000 ppm = "air the room", >1400 = strong warning), `usable_height`, timezone, MQTT login.
- Serves `ETag`/`Last-Modified` so the client can skip unchanged pages (optional optimisation).

**Pages** (as validated in mockups, `.superpowers/brainstorm/`, file `pages-v3.html`):

1. **Main:** a small **outside header** on top: outside temperature (large), trend arrow, today's min/max, outdoor humidity, date, time of render, and Kindle battery % (sent by the client as a query parameter, with a "charge me" mark below 10%). Below it, a **2×2 grid of room tiles**: room name, current temperature and humidity, a 24h temperature sparkline and a 24h humidity sparkline, plus a CO2 value and ▲ marker if the room has CO2. A black CO2 alert bar under the header names the rooms above the threshold, only if a CO2 sensor exists. Initial rooms fill 3 tiles, so the 4th slot stays free. Rooms beyond 4 spill onto a second Main page.
2. **One detail page per room, Outside included:** room name, a small outside reminder, and the render time. Large current temperature and humidity with the day's min/max. A 24h temperature graph (room solid, outside dashed), a 24h humidity graph, and a 24h CO2 graph with >1000 ppm shaded, only if the room has CO2.

Page order: Main → each room in configured order → Outside. The renderer publishes an index (`/pages.json`: ordered list of page URLs) so the client needs no knowledge of rooms.

**Stale data:** if a sensor hasn't reported for more than 2h, show "—" and "last seen HH:MM" instead of stale values. (My call.)

### 5.5 Kindle client (on-device, Rust)

Inspired by kindle-dash. A static Rust binary (`armv7-unknown-linux-musleabi`), started by a tiny sh launcher. It calls the Kindle's own `eips` and `lipc` tools for the screen and Wi-Fi, and reads buttons from `/dev/input` itself.

**Language risk:** the K4 runs Linux 2.6.31; current Rust officially needs 3.2. The spike tests, in order: current Rust (static musl), Rust 1.63 (supports 2.6.32), then a POSIX sh client (or C with koxtoolchain). **No Linux upgrade on the Kindle:** no newer firmware exists, the screen and power drivers are Amazon-only, and it could brick the only display.

Behaviour:

- **Startup:** stop the Kindle framework UI (or keep it from redrawing over our screen), disable the screensaver, and launch on boot via the jailbreak's startup hook or a KUAL entry.
- **Pages are cached on the Kindle.** Every refresh downloads `/pages.json` and all listed PNGs, then switches over atomically (keeping the old set if the download fails).
- **Hourly cycle:** RTC wake → Wi-Fi up → refresh all pages → Wi-Fi down → show Main (full e-ink refresh) → set the RTC alarm for +3600 s → suspend. **No automatic wakes during quiet hours** (default 23:00–06:00, configurable): the last evening wake sets the alarm for 06:00.
- **Button session** (started by the power switch while asleep, at any hour):
  - wake and show Main **from cache**, with no Wi-Fi;
  - **page-turn buttons** (left/right, next/prev) flip through the cached pages, wrapping around;
  - the **Home button** refreshes: Wi-Fi up, all pages re-downloaded, Wi-Fi down, current page redrawn with fresh data;
  - the session ends after **~60 s without a button press** (configurable), or when the power switch is pressed again. It then shows Main and suspends, keeping the hourly alarm on its original schedule.
- Each page shows its render time, so stale cached data is visible.
- **Wi-Fi failure:** keep the last image, add a small "offline" marker if possible, and retry at the next cycle.
- **Low battery:** below ~10%, show a "charge me" indicator in the Main page header (rendered by the server from the battery parameter).
- **Calibration mode:** a one-off script that draws a numbered horizontal-line grid, so the user can read off `usable_height`.

**Feasibility risks to spike first:**
- distinguishing power-switch wake from RTC wake, and reading the page and Home buttons via `/dev/input` (the stock UI must not react to them) on K4 firmware;
- stopping the framework UI from fighting the display;
- actual battery drain per wake.

## 6. Build order (suggested)

1. Read firmware, jailbreak the K4, install the tooling needed (USBNetwork/SSH, optionally KUAL), run calibration → `usable_height`.
2. Kindle spike: RTC suspend/wake, power-switch detection, page buttons, display a static PNG, run a Rust test binary. Measure battery drain.
3. meteo-hub with fake data: Main + room detail pages, `/pages.json`, DuckDB store, MQTT ingest, history page, nightly snapshot.
4. Pi + Mosquitto + meteo-hub. First indoor sensor.
5. End-to-end Kindle ↔ hub. Run for a week and check battery.
6. Remaining room sensors, outdoor sensor with shield.
7. Snapshot pull to the PC, `duckdb -ui`.
8. CO2 survey with the M8 (manual, by the user) → add SCD41 modules where useful.

## 7. Left to the builder / open

- Pi model, storage medium, exact Rust crates (suggested: axum, rumqttc, duckdb, image + imageproc + ab_glyph, ureq on the Kindle).
- Exact ESP32 board and sensor part numbers.
- Outdoor sensor power (USB from a nearby outlet vs battery with deep sleep).
- Interval and quiet hours are config values. Tune them after the battery test.
