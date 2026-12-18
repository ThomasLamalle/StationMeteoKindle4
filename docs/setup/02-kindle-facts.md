# 02 · Kindle 4 facts (from the probe package, 2026-12-18)

Raw output: `02-kindle-probe-raw.txt` (serial numbers removed).

## Confirmed
- **Jailbreak works:** `/etc/uks/pubdevkey01.pem` is installed, and our KindleTool package (`ota2`, `-d kindle4`) ran as root.
- Kindle 4 Non-Touch silver, board "MX50 YOSHI", **firmware 4.1.1** (025-H3_yoshi-181303), kernel **2.6.31-rt11-lab126**.
- CPU: ARMv7 Cortex-A8 (part 0xc08), 800 MHz, **VFPv3 + NEON**. RAM 256 MB (~165 MB free with the stock UI running).
- System libc: glibc 2.12.1, soft-float ABI (`ld-linux.so.3`). A **static** Rust binary avoids it.
- Storage: rootfs 349 MB (108 MB free), `/var/local` 31 MB, `/mnt/us` 1.4 GB (FUSE over vfat; no exec bit issues to check in the spike).
- Clock: `rtc0` = mxc_rtc (was at 2012-11-08), `rtc1` = pmic_rtc. `/sys/power/state` = `standby mem`. No `rtcwake`; the wake alarm attribute is to be found in the spike.
- Input: `event0` "tequila-keypad" (Home, Menu, Back, keyboard, page keys?), `event1` "fiveway", `event2` "volume". Exact key codes: spike.
- Battery: `gasgauge-info -s` → percent (97%), `-k` → **battery temperature** (75 °F), `-v` voltage, `-l` current.
- Tools present: `eips`, `lipc-get-prop/set-prop`, `waitforkey`, `wpa_cli`, `wpa_supplicant` (`/etc/wpa_supplicant.conf`, `/var/local/system/wifid.conf`), `curl`, `wget`, `openssl` 0.9.8 (too old for modern HTTPS), **`ntpdate`**, **`rdate`**, BusyBox 1.7.2 (no `grep -E`).
- Boot: SysV init. `/etc/rcS.d` then `/etc/rc5.d` (`S95framework` = stock UI, `S96boot_finished`). Our boot hook can be an `rc5.d` link after `S96`.

## Spike run 1 (2026-12-18, current stable Rust, static musl armv7hf)
- **Rust runs** on kernel 2.6.31: process, files, rename, threads all PASS (binary 1.4 MB).
- **Screen:** `eips -c`, `eips -f -g file.png` work. Text lines are 50 columns wide (12 px per char). **Readable area: down to y ≈ 500 px** (user read `y=500` as the last clean label) → `usable_height = 500`.
- **Stopping the stock UI:** `/etc/init.d/framework stop` / `start` work; `preventScreenSaver 1` works.
- **Key codes** (pressed in a given order, to double-check later): event0: Home 102, Menu 139, Back 158, Keyboard 29, left long page 104, left short 193, right long 191, right short 109. event1 (5-way): up 103, down 108, left 105, right 106, centre 194.
- **Sleep + RTC wake works:** write `since_epoch + 60` (absolute, from `rtc1` = pmic_rtc) to `/sys/class/rtc/rtc1/wakealarm`, then `mem` to `/sys/power/state` → woke after 61 s on its own.
- **Battery:** 96%, 4141 mV, -6 mA with the UI stopped; battery temperature 77 °F.
- **Wi-Fi FAILED:** stock `wpa_supplicant.conf` has `ap_scan=2` and wifid has 0 profiles; adding a network through `wpa_cli` stayed DISCONNECTED. Run 2 tries `ap_scan 1` + `key_mgmt WPA-PSK`, then our own `wpa_supplicant` + `udhcpc`.
- wifid lipc properties exist for `createProfile`, `cmConnect`, `scan` (hash type; option C if run 2 fails).

## Consequences for the plan
- Rust target: `armv7-unknown-linux-musleabihf` (static) is fine (the CPU has VFP); kernel 2.6.31 is the remaining risk → spike.
- Time sync: `ntpdate` exists, so the clock can be set before HTTPS without writing our own code (Rust `Date`-header fallback stays as plan B).
- Room temperature "for free": battery temperature is readable, but it is warmed by the Kindle itself; useful only as a rough indoor hint.
