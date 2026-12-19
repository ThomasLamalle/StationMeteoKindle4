# Kindle Meteo Station

A jailbroken Kindle 4 on battery shows the outside and room temperature, humidity and (later) CO2. A Rust hub on a Raspberry Pi receives readings from ESP32 sensor boards over MQTT, stores them in DuckDB and draws the Kindle pages.

- Design: `docs/superpowers/specs/2026-12-18-kindle-meteo-station-design.md` (overview: the `.html` next to it)
- Plan: `docs/superpowers/plans/2026-12-18-kindle-meteo-station.md`
- Setup guides: `docs/setup/` (start with `01-kindle-jailbreak.md`)

## Build and install on the Kindle

```sh
cd ~/Projects/StationMeteoKindle
# Build the release and the update package (needs cross + podman, and KindleTool,
# built from https://github.com/NiLuJe/KindleTool and kept in ~/.local/bin).
# Add INTERVAL=300 in front for a 5-minute refresh while testing.
KINDLETOOL=~/.local/bin/kindletool kindle/pkg/build.sh
# Plug the Kindle in by USB, copy the package to the root of its drive, then eject.
cp target/kpkg/meteo/Update_meteo_install_k4.bin /run/media/$USER/Kindle/
sync && udisksctl unmount -b /dev/disk/by-label/Kindle
```

Then on the Kindle: Home → Menu → Settings → Menu → Update Your Kindle → OK. It installs and restarts, and the weather appears about a minute later. The install replaces `meteo/config.toml` on the Kindle (the old one is kept as `config.toml.bak`). More in `docs/setup/05-kindle-client.md`.
