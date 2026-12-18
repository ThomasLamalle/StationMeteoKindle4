# Kindle Meteo Station: Design

Date: 2026-12-18 · Status: draft, awaiting approval

## Glossary (plain words)

- **Jailbreak:** unlocking the Kindle so it can run our own programs. Reversible in practice, done by copying a file over USB.
- **ESP32:** a tiny, cheap (~€5) Wi-Fi computer board. Each sensor plugs into one.
- **ESPHome:** free software that turns an ESP32 + sensor into a Wi-Fi sensor using a short config file, without programming.
- **SHT4x (SHT40/SHT45):** a small temperature and humidity sensor chip (~€3–10).
- **SCD41:** a small CO2 sensor that also measures temperature and humidity (~€25–45).
- **I2C:** the standard 4-wire connector used to plug sensors onto the ESP32. Several sensors can share it.
- **Raspberry Pi ("the Pi"):** a small, cheap computer that stays on 24/7 and acts as the hub.
- **Home Assistant (HA):** free home-automation software running on the Pi. It collects sensor data, stores the history and shows graphs in a browser.
- **Area (in Home Assistant):** a room label you give to each device, like "Living room".
- **Renderer:** our own small program on the Pi that draws the Kindle pages as images (PNG files).
- **DataSource:** the one part of the renderer that fetches data. Swapping it is how we could leave Home Assistant later.
- **PNG:** an image file format.
- **E-ink:** the Kindle's paper-like screen. It keeps its image with no power.
- **RTC alarm:** the Kindle's built-in wake-up timer, used to wake it every hour.
- **Suspend / sleep:** the Kindle's very-low-power state. Buttons except the power switch do nothing in it.
- **SQLite:** a database that is just one file. You can open it on your PC.
- **Radiation shield:** a small slatted cover that keeps sun and rain off the outdoor sensor so it measures the air, not the sunshine.
- **ppm:** parts per million, the unit for CO2. Outside air is ~420 ppm; above ~1000 ppm indoors, it's time to air the room.
- **Sparkline:** a tiny graph without axes, showing just the trend.

## 1. Intent

Turn an old Kindle 4 into a battery-powered weather and indoor-air display. The user wants to:

- glance at the **outside temperature** quickly;
- see **one tile per room** with current temperature, humidity and CO2, plus the 24h trend;
- be told when a room needs **airing** (CO2 high);
- keep the **full history** of all measurements and browse it from their PC.

Sensors don't exist yet. Initial rooms: **Up north, Up south, Living room**, plus **Outside**. **Modularity is a core requirement:** adding a room, or a sensor to a room, must be config-only. They will be Wi-Fi boards built or bought for this project. The user likes to customize and is happy to build things with AI help. Home Assistant is the starting point because it is fast to get running, and it must stay replaceable (see §4).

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

1. **Home Assistant on the Pi + custom Kindle renderer.** HA ingests the ESPHome sensors natively, stores history and long-term statistics, and gives PC and phone history views. Our renderer draws the Kindle pages. Trade-off: HA is heavy. Raw history is 10 days by default (configurable). Long-term hourly statistics are kept forever.
2. **MQTT + InfluxDB + Grafana + custom renderer.** Light and very flexible history. Four components to maintain, no automations or phone app out of the box.
3. **Single custom app (Python + SQLite).** Minimal, but the history UI would have to be built from scratch.

**Chosen: 1**, with a later move to 2 or 3 explicitly kept possible. The user prefers customization. To keep the move cheap:
- the renderer gets its data only through a small **DataSource interface** (`latest(sensor)`, `history(sensor, metric, since)`). The first implementation reads the HA REST API. A later one could read InfluxDB or SQLite;
- ESPHome firmware can additionally publish over MQTT if needed later.

## 5. Design

### 5.1 Architecture

```
[ESP32 + sensor] x N ──ESPHome native API──▶ [Raspberry Pi: Home Assistant OS]
                                              ├─ Recorder DB (history, long-term stats)
                                              ├─ HA web UI ◀── PC browser (history)
                                              └─ kindle-renderer (add-on/container)
                                                   └─ HTTP: /pages.json + /page/<id>.png
[Kindle 4, jailbroken] ──hourly / on power switch──▶ GET pages ──▶ eips display
[PC] ◀── scheduled pull of HA backups
```

### 5.2 Sensors: modular by design

**Principle:** a sensor node is *an ESP32 + any combination of sensor modules*. A room is *whatever nodes sit in it*. Adding a room or a sensor must never require code changes, only config.

- **Base node:** ESP32 (e.g. ESP32-C3 mini) running ESPHome, USB-powered, with an I2C connector (Qwiic/STEMMA QT style recommended, so modules plug in without soldering).
- **Modules (plug onto the same I2C bus, different addresses):**
  - `sht4x`: temperature + humidity (SHT40/SHT45, 0x44). Cheap (~€3–10). **Default for every indoor room and outside.**
  - `scd41`: CO2 + temperature + humidity (0x62). ~€25–45. **Optional**, added later to rooms that turn out to need it, on the existing board. A node may carry the SCD41 alone (it then provides temperature/humidity too, with an ESPHome temperature offset to correct its self-heating), or alongside an existing SHT4x (then temperature/humidity come from the SHT4x, which is more accurate). Typical upgrade path: plug an SCD41 onto a room's existing SHT4x node rather than building a new one.
  - others later (pressure BME280, light…) follow the same pattern.
- **ESPHome packages:** `common.yaml` (Wi-Fi, API, OTA, naming), plus one package per module (`sht4x.yaml`, `scd41.yaml`). A node file is just its name, room, and the list of packages. Adding a sensor = adding one line and flashing over the air.
- **Initial deployment:** Up north, Up south, Living room: ESP32 + SHT4x. Outside: ESP32 + SHT45 in a radiation shield. **No CO2 sensor at first.**
- **CO2 decision deferred:** the user first measures CO2 with the M8 (portable, 400–5000 ppm) in each room for 1–2 weeks: closed doors, nights, cooking. If a room regularly goes above ~1000 ppm, it gets an SCD41 module added to its existing node.
- The M8 stays a standalone portable detector.
- Sampling: every 60 s (builder may tune).

### 5.3 Hub (Raspberry Pi)

- Home Assistant OS with the ESPHome add-on.
- Recorder: keep **minute-level raw history indefinitely** (e.g. `purge_keep_days: 3650`). Data volume is small (a few hundred MB per year). Exclude unrelated entities from the recorder to keep it small. Long-term statistics (hourly mean/min/max) are kept forever by HA.
- Storage: prefer a USB SSD over the SD card for durability. The builder may decide based on the Pi model bought.
- **Backup:** HA scheduled backups (daily), pulled by a scheduled job on the user's PC (Linux, via the SSH or Samba add-on).
- **Browsable PC archive:** a daily export of all sensor readings (timestamp, sensor, metric, value) into a **SQLite file on the PC**, appended incrementally. It can be browsed without the Pi (e.g. with a small local viewer, Datasette, or a notebook). It also survives the Pi dying.
- **History from PC:** HA's History and Statistics views, plus a dashboard with statistics-graph cards per room. Grafana is out of scope for now.

### 5.4 Kindle renderer (custom, Python)

- Runs on the Pi as an HA add-on or Docker container (builder's choice). Serves PNGs over HTTP on the LAN.
- Reads data through the DataSource interface (§4).
- **Room discovery, no hard-coded rooms:** the HA DataSource lists rooms from HA **areas** and their sensors by **device_class** (temperature, humidity, carbon_dioxide). Assigning a new node to an area in HA makes it appear on the Kindle at the next refresh. The config file only holds optional overrides: room order, display names, which room is "Outside", hidden rooms.
- **Pages adapt to what exists:** a tile shows only the metrics its room has. The CO2 alert bar and CO2 graphs only appear if a CO2 sensor exists. More than 4 room tiles spill onto a second Main page. A new room automatically gets its own detail page.
- Renders at **600×800, 8-bit greyscale quantized to 16 levels**. All content is placed in the top `usable_height` px. The rest is white.
- Fonts large and bold enough to read from a few metres. No anti-aliasing tricks that look muddy on e-ink.
- Configuration file (overrides only, see above): room order and names, outdoor room, CO2 thresholds (default: >1000 ppm = "air the room", >1400 = strong warning), `usable_height`, timezone.
- Serves `ETag`/`Last-Modified` so the client can skip unchanged pages (optional optimisation).

**Pages** (as validated in mockups, `.superpowers/brainstorm/`, file `pages-v3.html`):

1. **Main:** a small **outside header** on top: outside temperature (large), trend arrow, today's min/max, outdoor humidity, date, time of render, and Kindle battery % (sent by the client as a query parameter, with a "charge me" mark below 10%). Below it, a **2×2 grid of room tiles**: room name, current temperature and humidity, a 24h temperature sparkline and a 24h humidity sparkline, plus a CO2 value and ▲ marker if the room has CO2. A black CO2 alert bar under the header names the rooms above the threshold, only if a CO2 sensor exists. Initial rooms fill 3 tiles, so the 4th slot stays free. Rooms beyond 4 spill onto a second Main page.
2. **One detail page per room, Outside included:** room name, a small outside reminder, and the render time. Large current temperature and humidity with the day's min/max. A 24h temperature graph (room solid, outside dashed), a 24h humidity graph, and a 24h CO2 graph with >1000 ppm shaded, only if the room has CO2.

Page order: Main → each room in configured order → Outside. The renderer publishes an index (`/pages.json`: ordered list of page URLs) so the client needs no knowledge of rooms.

**Stale data:** if a sensor hasn't reported for more than 2h, show "—" and "last seen HH:MM" instead of stale values. (My call.)

### 5.5 Kindle client (on-device shell script)

Inspired by kindle-dash. Behaviour:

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
2. Kindle client spike: RTC suspend/wake, power-switch detection, page buttons, display a static PNG. Measure battery drain.
3. Pi + Home Assistant OS + ESPHome. First indoor sensor.
4. Renderer with fake data, then with the HA DataSource. Main + room detail pages, `/pages.json`.
5. End-to-end Kindle ↔ renderer. Run for a week and check battery.
6. Remaining room sensors, outdoor sensor with shield.
8b. Daily SQLite export to the PC.
7. CO2 survey with the M8 (manual, by the user) → add SCD41 modules where useful.
8. Backups to the PC, HA history dashboard.

## 7. Left to the builder / open

- Pi model, storage medium, renderer packaging (add-on vs container), Python libraries (Pillow suggested).
- Exact ESP32 board and sensor part numbers.
- Outdoor sensor power (USB from a nearby outlet vs battery with deep sleep).
- Interval and quiet hours are config values. Tune them after the battery test.
