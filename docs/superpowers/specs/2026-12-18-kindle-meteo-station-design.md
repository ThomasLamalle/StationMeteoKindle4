# Kindle Meteo Station: Design (upcycled)

Date: 2026-12-18 · Status: **approved** (2026-12-18). Previous version (Pi hub + ESP32 sensors): `archive/2026-12-18-kindle-meteo-station-design-pi-esp32.md`.

## 1. Why a rethink

The project started as "give the old, half-broken Kindle 4 a second life". The approved design grew into a Pi, 4 ESP32 boards, 4 sensors, a radiation shield, an MQTT broker and a database: about 125 € of new parts, with the Kindle as only one piece of it. That doesn't fit the upcycling idea.

New rule for this design: **start with zero purchases, reuse what is already at home, and buy something only when a real need appears, used first.**

## 2. Intent (revised)

- Glance at the **outside weather** quickly: now, the next hours, the next days.
- The Kindle does it **on its own**: no hub, no sensors, no computer that must stay on.
- Battery: about **one month per charge**, hourly refresh. (A similar stand-alone K4 project reports ~4 weeks: [kindle-weather-stand-alone](https://github.com/x-magic/kindle-weather-stand-alone).)
- **Phase 2: a real outside sensor** (the user wants one in the end and is willing to buy it), then optionally indoor rooms, with second-hand or already-owned parts.

**Anti-goals kept:** a Kindle needing charging every few days; bricking the Kindle; a screen unreadable from a few metres; anything locked to an account or vendor app.

**Changed from the previous spec:**
- "No cloud services" is relaxed: outside weather comes from **Open-Meteo**, a free, open-source weather service with **no account and no API key**. It can be swapped for another provider (Météo-France…) by changing one module.
- The outside temperature is a **forecast-model value for your location**, not measured at your wall. Usually within 1–2 °C; in exchange you get forecasts, rain and wind, which a sensor can't give.
- No own long-term database. Open-Meteo already keeps a free historical archive of past weather for any location. The Kindle keeps a small local log anyway (see §4.4).

## 3. Kept from the previous spec

- Jailbreak, calibration grid and `usable_height` (only the top ~600×600 px works).
- Rust client on the Kindle, the language-risk spike (current Rust → Rust 1.63 → fallback), no Linux upgrade.
- Hourly RTC wake, quiet hours, power-switch button session, page turns, Home = refresh, ~60 s idle → sleep.
- Big, bold, readable-from-afar layout, 16 greys, render time and battery on each page.

## 4. Design

### 4.1 Architecture

```
            hourly RTC wake
[Kindle 4, jailbroken] ──Wi-Fi──▶ Open-Meteo (JSON forecast, free, no key)
    │  meteo-kindle (Rust, one static binary)
    ├─ fetch forecast → parse
    ├─ render pages to PNG on the device (fonts built in)
    ├─ eips → screen
    └─ append a line to a local CSV log
```

Nothing else runs anywhere. The PC is only used to install and update the binary over USB/SSH.

### 4.2 Pages (all inside the usable top square)

1. **Now:** big outside temperature, "feels like", weather icon, humidity, wind, rain in the next hour, today's min/max, sunrise/sunset, render time, battery %.
2. **Next 24 h:** temperature curve with rain bars underneath.
3. **Next 5 days:** one row per day: icon, min/max, rain amount.

Page buttons flip through them; Home refreshes. Location (latitude/longitude), timezone, units and quiet hours live in a small config file on the Kindle.

### 4.3 Rendering on the device

- The Rust binary draws the PNG itself (image + ab_glyph style crates, DejaVu Sans built in) and shows it with the Kindle's `eips`.
- HTTPS is done inside the binary (rustls), because the Kindle's own 2010-era TLS tools can't talk to modern servers.
- **Fallback if Rust can't run on the K4's Linux 2.6.31:** Kindle Python (proven on K4 by the project above), or render the pages on a free scheduled cloud job (e.g. GitHub Actions, hourly) and have the Kindle download a plain PNG. Decided by the spike.

### 4.4 Small local log

Each wake appends `time, outside temp, humidity, battery %` to a CSV on the Kindle's 1.4 GB storage (years of space). It's handy for checking battery drain, and can be copied to the PC over USB at any time.

### 4.5 Phase 2: outside sensor, then indoor rooms (upcycled)

Phase 1 (forecast only) comes first. Then:

- **The bridge: the user's old Android phone**, left on a charger (confirmed available). The Kindle 4 has no Bluetooth, so the phone listens to Bluetooth sensors and serves the latest readings as one small JSON over Wi-Fi. The Kindle fetches it on each wake, next to the forecast. Tiny app or script on the phone; exact stack decided at build time.
- **Outside sensor (wanted, will be bought):** a Bluetooth temperature/humidity sensor made for outdoors, e.g. RuuviTag (IP67, ~40 €, 1–2 years on a coin cell, long range) or Shelly BLU H&T ZB (IP54, ~19 €, needs a sheltered spot or a small shield). Mounted out of direct sun. The Now page then shows the **measured** outside temperature and humidity, and the forecast keeps providing rain, wind and the next days.
- **Indoor rooms (optional, later):** second-hand Bluetooth thermometers (~3–5 € used), read by the same phone. Adds a "Rooms" page.
- **Free, to check after jailbreak:** the Kindle's battery may report its temperature, a rough value for the room the Kindle is in. Not verified.
- **CO2:** the M8 stays the portable detector, read by hand.

If the phone is out of Bluetooth range of the outside sensor, move the phone closer to that wall or pick the long-range sensor.

## 5. Build order

1. Read firmware, jailbreak, USBNetwork/SSH, calibration → `usable_height`. *(unchanged)*
2. Spike: run a Rust test binary on the K4; HTTPS fetch of Open-Meteo; draw a PNG on the device; RTC suspend/wake; buttons. Measure battery drain.
3. Build the three pages with real forecast data; config file; local CSV log.
4. Run one week on battery, tune refresh and quiet hours.
5. Phase 2: phone bridge + outside sensor. Then indoor rooms if wanted.

## 6. Open questions

- Which outside sensor (RuuviTag vs Shelly) depends on the mounting spot: exposed → RuuviTag.
- Which location to use for the forecast (set as latitude/longitude in the config).
