#!/bin/sh
# Builds Update_meteo_spike_k4.bin and Update_meteo_spike_uninstall_k4.bin into target/kpkg/.
# Needs: cross (with podman or docker), KindleTool in $KINDLETOOL, ./wifi.toml (git-ignored).
set -eu
ROOT=$(cd "$(dirname "$0")/../../.." && pwd)
KT=${KINDLETOOL:-kindletool}
cd "$ROOT"
CROSS_CONTAINER_ENGINE=${CROSS_CONTAINER_ENGINE:-podman} cross build --release -p kindle-check --target armv7-unknown-linux-musleabihf
OUT=target/kpkg; rm -rf "$OUT"; mkdir -p "$OUT/install" "$OUT/uninstall"
cp target/armv7-unknown-linux-musleabihf/release/kindle-check kindle/spike/pkg/install.sh "$OUT/install/"
printf '%s' "${SPIKE_STEPS:-all}" > "$OUT/install/steps.txt"
[ -f wifi.toml ] && cp wifi.toml "$OUT/install/"
cp kindle/spike/pkg/uninstall.sh "$OUT/uninstall/"
(cd "$OUT/install" && "$KT" create ota2 -d kindle4 install.sh kindle-check steps.txt $( [ -f wifi.toml ] && echo wifi.toml ) ../Update_meteo_spike_k4.bin)
(cd "$OUT/uninstall" && "$KT" create ota2 -d kindle4 uninstall.sh ../Update_meteo_spike_uninstall_k4.bin)
ls -la "$OUT"/*.bin
