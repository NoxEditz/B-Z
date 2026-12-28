# KEYS

Control for the **Havit HV-KB432L** keyboard (USB `258A:0016`) and its mouse (USB `1BCF:08A0`) on Windows.

## Keyboard

- 15 effects (including off), speed, brightness, direction and colour
- Shows what the keyboard is doing, including changes made with Fn keys
- Restore button for your first backup (saved in `Desktop\kb432l-backup`)
- No admin rights, no drivers, no internet access

The on-screen animations are approximations of the keyboard's own effects.

## Mouse

- DPI levels and their colours, light effect and speed
- Remap the five standard buttons, in both button sets
- Button test, report-rate meter, preset, restore from a full memory backup
- Not included: macros, rapid fire, keyboard or media keys on buttons

The mouse protocol was worked out from the maker's Windows setup program (MS1001S V2). Every write is read back and compared.

## Get it

Open the **Actions** tab, pick the latest successful run and download the **KEYS** artifact. It holds a portable `.exe` and an installer. They are unsigned, so SmartScreen may warn on first run.

## Run from source

    npm ci
    npm start

## Credit and risk

The protocol comes from [rampage-mac-rgb-controller](https://github.com/medonmez/rampage-mac-rgb-controller) (MIT), which follows OpenRGB. This is unofficial software that writes settings to your keyboard. Other boards with the same USB ID may behave differently.

The earlier B-Z network app is on the `b-z-backup` branch.
