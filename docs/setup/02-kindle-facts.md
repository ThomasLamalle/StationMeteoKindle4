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

## Consequences for the plan
- Rust target: `armv7-unknown-linux-musleabihf` (static) is fine (the CPU has VFP); kernel 2.6.31 is the remaining risk → spike.
- Time sync: `ntpdate` exists, so the clock can be set before HTTPS without writing our own code (Rust `Date`-header fallback stays as plan B).
- Room temperature "for free": battery temperature is readable, but it is warmed by the Kindle itself; useful only as a rough indoor hint.
