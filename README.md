# KEYS

Lighting control for the **Havit HV-KB432L** (USB `258A:0016`) on Windows, with a live on-screen keyboard.

- 15 effects (including off), speed, brightness, direction and colour
- Shows what the keyboard is doing, including changes made with Fn keys
- Restore button for your first backup (saved in `Desktop\kb432l-backup`)
- No admin rights, no drivers, no internet access

The on-screen animations are approximations of the keyboard's own effects.

## Get it

Open the **Actions** tab, pick the latest successful run and download the **KEYS** artifact. It holds a portable `.exe` and an installer. They are unsigned, so SmartScreen may warn on first run.

## Run from source

    npm ci
    npm start

## Credit and risk

The protocol comes from [rampage-mac-rgb-controller](https://github.com/medonmez/rampage-mac-rgb-controller) (MIT), which follows OpenRGB. This is unofficial software that writes settings to your keyboard. Other boards with the same USB ID may behave differently.

The earlier B-Z network app is on the `b-z-backup` branch.
