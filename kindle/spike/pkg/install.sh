#!/bin/sh
# Installs the Task 4 spike: runs once, about 45 s after the next normal boot.
cd "$(dirname "$0")"
LOG=/mnt/us/meteo/install.log
mkdir -p /var/local/meteo /mnt/us/meteo
{
  echo "install $(date)"
  mount -o rw,remount / 2>&1
  cp -f kindle-check /var/local/meteo/kindle-check && chmod 755 /var/local/meteo/kindle-check
  [ -f wifi.toml ] && cp -f wifi.toml /var/local/meteo/wifi.toml && chmod 600 /var/local/meteo/wifi.toml
  cat > /etc/init.d/meteospike <<'EOF'
#!/bin/sh
case "$1" in
  start)
    if [ -f /var/local/meteo/RUN_SPIKE ]; then
      SPIKE_STEPS=$(cat /var/local/meteo/RUN_SPIKE); [ -n "$SPIKE_STEPS" ] || SPIKE_STEPS=all
      export SPIKE_STEPS
      rm -f /var/local/meteo/RUN_SPIKE
      ( sleep 45; /var/local/meteo/kindle-check > /mnt/us/meteo/spike-console.txt 2>&1 ) &
    fi
    ;;
esac
exit 0
EOF
  chmod 755 /etc/init.d/meteospike
  ln -sf ../init.d/meteospike /etc/rc5.d/S99meteospike
  cp -f steps.txt /var/local/meteo/RUN_SPIKE 2>/dev/null || touch /var/local/meteo/RUN_SPIKE
  ls -la /var/local/meteo /etc/rc5.d/S99meteospike
  sync
  echo "install ok"
} >> "$LOG" 2>&1
exit 0
