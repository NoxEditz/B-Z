# KEYS · SIGNAL

A native Windows lighting studio for the **Havit HV-KB432L** keyboard (USB `258A:0016`).

SIGNAL is built in Rust with a native `wgpu` renderer. It talks directly to the keyboard's HID feature-report interfaces; it does not need Electron, Node.js, PowerShell, an extra device driver, or administrator rights.

## Features

- All 15 onboard lighting effects, including Off
- Live 104-key keyboard preview with animated and reactive effects
- Speed, brightness, direction, and colour controls
- Preset colours, custom HEX input, and colour cycling
- Green LED compensation for closer screen-to-keyboard colour matching
- Live apply, hardware state detection, and restore of the original profile
- Keyboard communication runs on a worker thread so HID reads and writes do not block the UI
- Native GPU rendering through WGPU when a compatible adapter is available, with renderer/adapter status shown in the header

The on-screen keyboard is an approximation of the hardware effects. Reactive preview effects can be tested by typing while the application is focused or by clicking keys in the preview.

## Download

Open the **Actions** tab, choose the latest successful **Build KEYS SIGNAL** run, and download the **KEYS-SIGNAL-Portable** artifact. It contains one portable Windows executable and no installer. The executable is unsigned, so Windows SmartScreen may show a warning the first time it runs.

## Build from source

Install the stable Rust toolchain, then run:

```sh
cargo test --release
cargo run --release
```

Create the optimized Windows executable with:

```sh
cargo build --release
```

The CI workflow runs the tests, builds the release executable, and uploads it as a single portable artifact.

## Keyboard backup and safety

Before the first settings change, KEYS saves a baseline copy of the keyboard's configuration and colour data to:

```
Desktop\kb432l-backup
```

The Restore action writes that baseline back to the keyboard and verifies the result by reading the device settings again. Settings are only written to the supported USB ID after the keyboard's data layout has been checked.

The keyboard protocol is based on [rampage-mac-rgb-controller](https://github.com/medonmez/rampage-mac-rgb-controller) (MIT), which follows OpenRGB. This is unofficial software; other boards sharing the same USB ID may behave differently.

The earlier B-Z network app is on the `b-z-backup` branch.
