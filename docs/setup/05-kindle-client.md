# meteo-kindle on the Kindle: install and test

## Install
1. Build: `INTERVAL=300 KINDLETOOL=~/.local/bin/kindletool kindle/pkg/build.sh` (5-minute refresh for testing; leave out INTERVAL for hourly).
2. Copy `target/kpkg/meteo/Update_meteo_install_k4.bin` to the root of the Kindle's USB drive, eject.
3. Home → Menu → Settings → Menu → Update Your Kindle → OK. The Kindle installs and restarts.
4. About 1 minute after the restart, the normal Kindle screen disappears and the weather appears.

## Buttons
| Button | Does |
|---|---|
| Power (bottom edge) | wakes it: shows the first page from memory (no Wi-Fi). While asleep, the header shows a power symbol and "to interact": the other buttons cannot wake it (tested 2026-12-18, wake-up switches on the input devices had no effect) |
| Page buttons (side edges) | next / previous page (long = next, short = previous); 5-way left/right too |
| Home | refresh now ("updating…" in the corner) |
| Back | back to sleep now |
| **Keyboard** | **normal Kindle back** (the weather pauses) |
| **Power** (in the normal Kindle) | **back to the weather**: when the normal Kindle goes to sleep (Power, or left alone ~10 min), the weather comes back. Not while plugged in as a USB drive. Holding Keyboard 3 s also works. (First try on 2026-12-18 failed: the program waited forever on `framework start`, which stays in the foreground; it is now started detached.) |
| no press for 60 s | back to page 1, sleep |

## Way out
- Keyboard key → normal Kindle → USB works → install `Update_meteo_uninstall_k4.bin`, or create an empty file `meteo/DISABLE` on the USB drive (the boot hook then does nothing).
- Files on the USB drive: `meteo/meteo-log.txt` (what happened), `meteo/log.csv` (time, temp, humidity, battery), `meteo/config.toml` (settings), `meteo/cache.json` (last forecast).

## Test checklist (INTERVAL=300)
- [ ] Weather appears after install, header shows time and battery.
- [ ] Left alone: the screen refreshes every ~5 minutes by itself (time in the header changes).
- [ ] Power button while asleep: page 1 shows at once, no Wi-Fi.
- [ ] Page buttons cycle 1 → 2 → 3 → 1 and back.
- [ ] Home: "updating…", then fresh data.
- [ ] No press for 60 s: back to page 1.
- [ ] Router off (or wrong Wi-Fi): black "OFFLINE · data HH:MM" bar, old pages kept.
- [ ] Keyboard key: normal Kindle comes back.
- [ ] Uninstall package works.

## Results
(to fill in)
