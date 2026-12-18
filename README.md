# Kindle Meteo Station

A jailbroken Kindle 4 on battery shows the outside and room temperature, humidity and (later) CO2. A Rust hub on a Raspberry Pi receives readings from ESP32 sensor boards over MQTT, stores them in DuckDB and draws the Kindle pages.

- Design: `docs/superpowers/specs/2026-12-18-kindle-meteo-station-design.md` (overview: the `.html` next to it)
- Plan: `docs/superpowers/plans/2026-12-18-kindle-meteo-station.md`
- Setup guides: `docs/setup/` (start with `01-kindle-jailbreak.md`)
