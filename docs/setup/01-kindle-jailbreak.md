# 01 · Kindle 4 jailbreak, SSH and update blocking

Goal: unlock the Kindle 4 Non-Touch so it runs our programs, get a remote command line (SSH) from the PC, and stop Amazon updates from undoing it.
Time: about 1 hour. Risk: low. The jailbreak only adds a signing key; it does not touch the kernel or bootloader. **Never flash firmware, kernels or bootloaders on this Kindle:** it's the only display, and we don't need any of that.

## 0. Before you start

- [ ] **Charge the Kindle above 50%.**
- [ ] **Firmware version:** not needed before the jailbreak, since this jailbreak supports every K4 firmware. (The Device Info screen can't be read on our broken screen, and the version isn't on the USB drive.) It is read over SSH in step 3 (`cat /etc/version.txt`).
- [ ] **Turn wireless off** (Home → Menu → Turn Wireless Off) and keep it off until step 4 is done, so no Amazon update can install meanwhile.
- [ ] No books to save on this Kindle (checked 2026-12-18).

On Linux the Kindle shows up as a USB drive named `Kindle`. In these steps, the **root** of the Kindle is the top folder of that drive (where `documents/` is).

## Kindle 4 buttons (for a screen we can't fully read)

- **Below the screen**, left to right: **Back** (curved arrow) · **Keyboard** · **5-way pad** (a square ring you press up/down/left/right, and press in the middle to select) · **Menu** (lines icon) · **Home** (house).
- **On each side edge:** page-turn buttons (a long one = next page, a short one above it = previous page).
- **Bottom edge:** the **power button**, next to the USB port. Short press = sleep/wake. **Hold about 20 s, then release** = forced restart (the screen flashes, then the boot pictures appear).
- On our Kindle the bottom part of the screen is broken, so menus that open low on the screen may be invisible. When in doubt, take a photo and send it.

## 1. Jailbreak

Source: https://kindlemodding.org/jailbreaking/Legacy/K4-Jailbreak/ (NiLuJe's K4 jailbreak).

1. Download https://github.com/KindleModding/K4-Jailbreak/releases/latest/download/K4-Jailbreak.zip
   Check it: `sha256sum K4-Jailbreak.zip` must print
   `b6e22bcf538ee474d7097fcd75969f1a7b2e9f226ec49fb587922d825a454dbb` (release v1.0.0, checked 2026-12-18).
2. Unzip it. Copy **only these three** to the Kindle root:
   - `data.tar.gz`
   - `ENABLE_DIAGS`
   - `diagnostic_logs/` (folder)
   **Do not copy** `Update_jailbreak_1.8.N_uninstall.bin`: it is the uninstaller. Keep it on the PC.
3. Eject the Kindle on the PC, then unplug it.
4. Restart: Home → Menu → Settings → Menu → Restart. The Kindle boots into a **diagnostics** menu (text screen).
5. In the menu, use the 5-way pad (up/down to move; "FW Left" in the menu text means the pad's left key):
   1. `D) Exit, Reboot or Disable Diags`
   2. `R) Reboot System`
   3. `Q) To continue`
6. Wait about 20 seconds. **Success:** a book titled **"You are Jailbroken"** shows up in the library.
   - On our Kindle, a "Jailbreak !" screen shows during the install, then the normal startup tree. (Checked 2026-12-18.)
   - **Never choose `D) Disable Diagnostics` while the jailbreak hasn't run:** on our first try it wiped the jailbreak before it could install. If it comes back to the diagnostics menu, select `U) USB device mode`, plug in, and check what is left on the drive.
   - Blind navigation: `D) Exit, Reboot or Disable Diags` is the line just below `U) USB device mode` (the last readable line). Press down to U, down once more, then the centre of the pad.
7. Plug in again. If `data.tar.gz` or `ENABLE_DIAGS` are still on the root, delete them. You can delete the "You are Jailbroken" book.

## 2. Block Amazon updates

Source: https://kindlemodding.org/jailbreaking/Legacy/post-jailbreak/disable-ota.html (the "firmware ≤ 5.10" case covers all K4 firmware).

1. Plug in. On the Kindle root, **create an empty folder** named `update.bin.tmp.partial`.
2. Delete any file on the root whose name ends in `.bin` or looks like `update.bin.tmp.partial` (keep the folder you just made).
3. Eject and unplug.

To allow updates again one day, delete that folder. We never want to.

## 3. USBNetwork (SSH from the PC)

USBNetwork is NiLuJe's package that adds an SSH server (and rsync) to the Kindle, over the USB cable and later over Wi-Fi.

Sources: MobileRead wiki https://wiki.mobileread.com/wiki/Kindle4NTHacking and NiLuJe's "legacy" hacks thread on MobileRead (linked from the wiki). The wiki was not reachable from my side on 2026-12-18, so **the README inside the package is the reference**. When it differs from this guide, follow the README and fix this guide.

1. Download `kindle-usbnetwork-<version>-k4.zip` (or the "legacy" snapshot that includes the K4) from MobileRead. Write here:
   `File: ______  sha256: ______`
2. Unzip. Read `README_FIRST.txt`. Copy the **K4 install** file (`Update_usbnetwork_<version>_k4_install.bin` or similar) to the Kindle root.
   (Step 2's rule "delete .bin files" applies before this, not now.)
3. Eject, unplug. Home → Menu → Settings → Menu → **Update Your Kindle** → OK. It installs and restarts.
4. Plug in again. A new folder `usbnet/` is on the root. **Set up key login** (safer than passwords):
   ```sh
   # on the PC, once
   ssh-keygen -t ed25519 -f ~/.ssh/kindle -N ""
   cp ~/.ssh/kindle.pub /run/media/$USER/Kindle/usbnet/etc/authorized_keys
   ```
   (Adjust the mount path to where your Kindle drive appears. Check the README for the exact file name.)
5. Eject, **unplug**. On the Kindle Home screen, press the keyboard key and type, one at a time, pressing Enter after each:
   `;debugOn`, then `~usbNetwork`, then `;debugOff`.
   This switches the USB port from "drive" mode to "network" mode. It is **not kept after a restart** (we'll make it permanent in step 5).
6. Plug the cable in. On the PC:
   ```sh
   ip -br link                      # find the new interface (usb0 or enp...u...)
   sudo ip addr add 192.168.15.201/24 dev <iface>
   sudo ip link set dev <iface> up
   ssh -i ~/.ssh/kindle root@192.168.15.244
   ```
   Older USBNetwork versions use `192.168.2.1` (PC) and `192.168.2.2` (Kindle). The README says which one.
   **Success:** you get a `#` prompt on the Kindle. Run `uname -a; cat /etc/version.txt; df -h` and paste the output below.

## 4. Optional: safety copy of the system (over SSH)

Now that SSH works, keep a raw copy of the Kindle's internal storage on the PC (about 2 GB). It is the only way back if something ever breaks.
```sh
ssh -i ~/.ssh/kindle root@192.168.15.244 'cat /proc/partitions'
ssh -i ~/.ssh/kindle root@192.168.15.244 'dd if=/dev/mmcblk0 bs=1M' > ~/meteo/kindle-k4-mmcblk0.img
sha256sum ~/meteo/kindle-k4-mmcblk0.img
```
Paste `/proc/partitions` and the checksum below. Restoring would use MobileRead's debricking tools; hopefully never needed.

## 5. Later (done in Task 2, not now)

- SSH over Wi-Fi (USBNetwork's `usbnet/etc/config`, see the README) so the cable isn't needed.
- Make USBNetwork start at boot (a file in `usbnet/`, per the README).
- Turn wireless back on only after step 2 is done.

## Results (fill in)

- Firmware: ______
- Jailbreak date: ______ · "You are Jailbroken" seen: yes / no
- Update block folder created: yes / no
- USBNetwork file + sha256: ______
- IPs that worked (PC / Kindle): ______
- `uname -a`: ______
- `/etc/version.txt`: ______
- `/proc/partitions`: ______
- Backup image sha256: ______
