#!/bin/sh
# Installs meteo-kindle and its boot hook. Runs as root inside the Kindle's update mode.
cd "$(dirname "$0")"
mkdir -p /var/local/meteo /mnt/us/meteo
{
  echo "install meteo-kindle $(date)"
  mount -o rw,remount / 2>&1
  # The Task 4 spike: remove its hook and binary (keep wifi.toml).
  rm -f /etc/rc5.d/S99meteospike /etc/init.d/meteospike /var/local/meteo/kindle-check /var/local/meteo/RUN_SPIKE
  killall meteo-kindle 2>/dev/null
  cp -f meteo-kindle /var/local/meteo/meteo-kindle && chmod 755 /var/local/meteo/meteo-kindle
  [ -f wifi.toml ] && cp -f wifi.toml /var/local/meteo/wifi.toml && chmod 600 /var/local/meteo/wifi.toml
  [ -f /mnt/us/meteo/config.toml ] && cp -f /mnt/us/meteo/config.toml /mnt/us/meteo/config.toml.bak
  cp -f config.toml /mnt/us/meteo/config.toml
  rm -f /mnt/us/meteo/DISABLE
  cat > /etc/init.d/meteo <<'EOF'
#!/bin/sh
# meteo-kindle boot hook. To skip it, create the file meteo/DISABLE on the Kindle's USB drive.
case "$1" in
  start)
    [ -f /mnt/us/meteo/DISABLE ] && exit 0
    (
      sleep 45
      n=0
      while [ $n -lt 5 ]; do
        /var/local/meteo/meteo-kindle run >> /mnt/us/meteo/console.txt 2>&1 && exit 0
        n=$((n+1))
        sleep 60
      done
      /etc/init.d/framework start
    ) &
    ;;
  stop)
    killall meteo-kindle 2>/dev/null
    ;;
esac
exit 0
EOF
  chmod 755 /etc/init.d/meteo
  ln -sf ../init.d/meteo /etc/rc5.d/S99meteo
  ls -la /var/local/meteo /etc/rc5.d/S99meteo
  sync
  echo "install ok"
} >> /mnt/us/meteo/install.log 2>&1
exit 0
