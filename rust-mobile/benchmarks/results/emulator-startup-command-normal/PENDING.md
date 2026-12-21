The first normal pause/resume attempt was stopped during boot after the QEMU
monitor reported `Disk quota exceeded` writing its display capture. It never
reached the app. The subsequent private workspace-backed emulator retry passed;
see `../emulator-startup-command-normal-retry/README.md`.
