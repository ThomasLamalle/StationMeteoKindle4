# Probe update package

`install.sh` gathers system facts on the Kindle 4 and writes them to `meteo-probe.txt` on its USB drive. It also proves the jailbreak works: Amazon's updater only runs it if the jailbreak key is installed.

Build (KindleTool from https://github.com/NiLuJe/KindleTool, built from source, signs with the jailbreak key by default):

```sh
kindletool create ota2 -d kindle4 kindle/probe/install.sh Update_meteo_probe_k4.bin
```

Copy `Update_meteo_probe_k4.bin` to the Kindle's root, eject, then Home → Menu → Settings → Menu → Update Your Kindle.
