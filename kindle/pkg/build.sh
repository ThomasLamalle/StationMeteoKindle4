#!/bin/sh
# Builds target/kpkg/Update_meteo_install_k4.bin and Update_meteo_uninstall_k4.bin.
# Needs: cross (podman or docker), KindleTool in $KINDLETOOL, ./wifi.toml (git-ignored, optional).
# INTERVAL=300 kindle/pkg/build.sh  -> refresh every 5 min (for testing).
set -eu
ROOT=$(cd "$(dirname "$0")/../.." && pwd)
KT=${KINDLETOOL:-kindletool}
cd "$ROOT"
CROSS_CONTAINER_ENGINE=${CROSS_CONTAINER_ENGINE:-podman} cross build --release -p meteo-kindle --target armv7-unknown-linux-musleabihf
OUT=target/kpkg/meteo; rm -rf "$OUT"; mkdir -p "$OUT/install" "$OUT/uninstall"
cp target/armv7-unknown-linux-musleabihf/release/meteo-kindle kindle/pkg/install.sh "$OUT/install/"
sed "s/^interval_s = [0-9]*/interval_s = ${INTERVAL:-3600}/" kindle/pkg/config.toml > "$OUT/install/config.toml"
FILES="install.sh meteo-kindle config.toml"
if [ -f wifi.toml ]; then cp wifi.toml "$OUT/install/"; FILES="$FILES wifi.toml"; fi
cp kindle/pkg/uninstall.sh "$OUT/uninstall/"
(cd "$OUT/install" && "$KT" create ota2 -d kindle4 $FILES ../Update_meteo_install_k4.bin </dev/null)
(cd "$OUT/uninstall" && "$KT" create ota2 -d kindle4 uninstall.sh ../Update_meteo_uninstall_k4.bin </dev/null)
ls -la "$OUT"/*.bin
