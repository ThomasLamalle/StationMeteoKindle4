#!/bin/sh
# Removes the spike boot hook and files (keeps the logs on the USB drive).
{
  echo "uninstall $(date)"
  mount -o rw,remount / 2>&1
  rm -f /etc/rc5.d/S99meteospike /etc/init.d/meteospike
  rm -rf /var/local/meteo
  sync
  echo "uninstall ok"
} >> /mnt/us/meteo/install.log 2>&1
exit 0
