# KEYS · Lighting Studio

A focused Windows lighting controller for the **Havit HV-KB432L** keyboard (USB `258A:0016`).

## What it does

- 15 onboard lighting effects, including Off
- Live keyboard preview with animated colour and reactive effects
- Speed, brightness, direction and colour controls
- Detects lighting changes made with the keyboard's Fn shortcuts
- Restore your original settings from the first backup in `Desktop\kb432l-backup`
- No admin rights, extra drivers, accounts or internet access required

The on-screen keyboard is an approximation of the hardware effects. Reactive preview effects can be tested by typing while KEYS is focused or by tapping a key in the preview.

## Get it

Open the **Actions** tab, choose the latest successful run and download the **KEYS** artifact. It contains one portable `.exe` only; there is no installer. They are unsigned, so Windows SmartScreen may show a warning on first launch.

## Run from source

```sh
npm ci
npm start
```

Run the layout checks with `npm test`; create Windows builds with `npm run build`.

## Device and safety notes

KEYS only communicates with the supported keyboard on Windows. It uses the keyboard's HID feature reports and verifies changes by reading the settings back. A backup is saved before the first change so the original lighting can be restored.

The keyboard protocol is based on [rampage-mac-rgb-controller](https://github.com/medonmez/rampage-mac-rgb-controller) (MIT), which follows OpenRGB. This is unofficial software; other boards sharing the same USB ID may behave differently.

The earlier B-Z network app is on the `b-z-backup` branch.
