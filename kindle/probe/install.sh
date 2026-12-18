#!/bin/sh
# Probe for the Kindle 4: runs as root during "Update Your Kindle".
# Writes system facts to the USB drive. If this file appears, the jailbreak key is installed.
OUT=/mnt/us/meteo-probe.txt
[ -d /mnt/us ] || OUT=/var/local/meteo-probe.txt
{
  echo "=== meteo probe $(date)"
  s() { echo; echo "### $*"; sh -c "$*" 2>&1; }
  s 'uname -a'
  s 'cat /etc/version.txt; cat /etc/prettyversion.txt'
  s 'cat /proc/cmdline'
  s 'cat /proc/cpuinfo'
  s 'head -5 /proc/meminfo'
  s 'cat /proc/partitions; mount; df -h'
  s 'ls -la /etc/uks /var/local/java/keystore'
  s 'cat /proc/bus/input/devices'
  s 'ls -la /dev/input'
  s 'ls /sys/class/rtc; for r in /sys/class/rtc/*; do echo "$r: $(cat $r/name) $(cat $r/date 2>/dev/null) $(cat $r/time 2>/dev/null)"; ls $r; done'
  s 'cat /sys/power/state'
  s 'ls /sys/class/power_supply; ls /sys/devices/platform | grep -i -e batt -e pmic -e charg'
  s 'gasgauge-info -s; gasgauge-info -c; gasgauge-info -k; gasgauge-info -t'
  s 'for c in eips lipc-get-prop lipc-set-prop waitforkey rtcwake gasgauge-info wpa_cli wpa_supplicant curl wget openssl busybox ntpdate rdate; do printf "%s: " $c; which $c || echo missing; done'
  s 'busybox 2>&1 | head -40'
  s 'ls -la /lib/libc* /lib/ld-* /usr/lib/libssl* /usr/lib/libcrypto* 2>&1'
  s 'eips 2>&1 | head -5'
  s 'ifconfig -a'
  s 'ls -la /etc/wpa_supplicant* /var/local/system/ 2>&1; ls -la /etc/init.d /etc/rcS.d /etc/rc5.d 2>&1'
  s 'ls -la /mnt/us'
  echo; echo "=== end"
} > "$OUT" 2>&1
sync
exit 0
