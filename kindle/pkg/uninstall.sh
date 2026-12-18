#!/bin/sh
# Removes meteo-kindle, its boot hook and the Wi-Fi file. Keeps the logs in meteo/ on the USB drive.
{
  echo "uninstall meteo-kindle $(date)"
  mount -o rw,remount / 2>&1
  killall meteo-kindle 2>/dev/null
  rm -f /etc/rc5.d/S99meteo /etc/init.d/meteo /etc/rc5.d/S99meteospike /etc/init.d/meteospike
  rm -rf /var/local/meteo
  sync
  echo "uninstall ok"
} >> /mnt/us/meteo/install.log 2>&1
exit 0
