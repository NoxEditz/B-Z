#[derive(Clone, Copy, Debug)]
pub struct KeySpec {
    pub code: &'static str,
    pub label: &'static str,
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
}

enum Part {
    Key(&'static str, &'static str, f32, f32),
    Gap(f32),
}

fn key(code: &'static str, label: &'static str, width: f32) -> Part {
    Part::Key(code, label, width, 1.0)
}

fn tall_key(code: &'static str, label: &'static str, width: f32, height: f32) -> Part {
    Part::Key(code, label, width, height)
}

fn gap(width: f32) -> Part {
    Part::Gap(width)
}

pub const BOARD_WIDTH: f32 = 22.5;
pub const BOARD_HEIGHT: f32 = 6.35;

pub fn keyboard_layout() -> Vec<KeySpec> {
    let rows: Vec<(f32, Vec<Part>)> = vec![
        (0.0, vec![
            key("Escape", "Esc", 1.0), gap(1.0),
            key("F1", "F1", 1.0), key("F2", "F2", 1.0), key("F3", "F3", 1.0), key("F4", "F4", 1.0), gap(0.5),
            key("F5", "F5", 1.0), key("F6", "F6", 1.0), key("F7", "F7", 1.0), key("F8", "F8", 1.0), gap(0.5),
            key("F9", "F9", 1.0), key("F10", "F10", 1.0), key("F11", "F11", 1.0), key("F12", "F12", 1.0), gap(0.25),
            key("PrintScreen", "Prt\nSc", 1.0), key("ScrollLock", "Scr\nLk", 1.0), key("Pause", "Pause", 1.0),
        ]),
        (1.35, vec![
            key("Backquote", "~\n`", 1.0),
            key("Digit1", "!\n1", 1.0), key("Digit2", "@\n2", 1.0), key("Digit3", "#\n3", 1.0),
            key("Digit4", "$\n4", 1.0), key("Digit5", "%\n5", 1.0), key("Digit6", "^\n6", 1.0),
            key("Digit7", "&\n7", 1.0), key("Digit8", "*\n8", 1.0), key("Digit9", "(\n9", 1.0),
            key("Digit0", ")\n0", 1.0), key("Minus", "_\n-", 1.0), key("Equal", "+\n=", 1.0),
            key("Backspace", "⌫", 2.0), gap(0.25),
            key("Insert", "Ins", 1.0), key("Home", "Home", 1.0), key("PageUp", "Pg\nUp", 1.0), gap(0.25),
            key("NumLock", "Num", 1.0), key("NumpadDivide", "/", 1.0), key("NumpadMultiply", "*", 1.0), key("NumpadSubtract", "−", 1.0),
        ]),
        (2.35, vec![
            key("Tab", "Tab", 1.5),
            key("KeyQ", "Q", 1.0), key("KeyW", "W", 1.0), key("KeyE", "E", 1.0), key("KeyR", "R", 1.0),
            key("KeyT", "T", 1.0), key("KeyY", "Y", 1.0), key("KeyU", "U", 1.0), key("KeyI", "I", 1.0),
            key("KeyO", "O", 1.0), key("KeyP", "P", 1.0), key("BracketLeft", "{\n[", 1.0),
            key("BracketRight", "}\n]", 1.0), key("Backslash", "|\n\\", 1.5), gap(0.25),
            key("Delete", "Del", 1.0), key("End", "End", 1.0), key("PageDown", "Pg\nDn", 1.0), gap(0.25),
            key("Numpad7", "7", 1.0), key("Numpad8", "8", 1.0), key("Numpad9", "9", 1.0),
            tall_key("NumpadAdd", "+", 1.0, 2.0),
        ]),
        (3.35, vec![
            key("CapsLock", "Caps", 1.75),
            key("KeyA", "A", 1.0), key("KeyS", "S", 1.0), key("KeyD", "D", 1.0), key("KeyF", "F", 1.0),
            key("KeyG", "G", 1.0), key("KeyH", "H", 1.0), key("KeyJ", "J", 1.0), key("KeyK", "K", 1.0),
            key("KeyL", "L", 1.0), key("Semicolon", ":\n;", 1.0), key("Quote", "\"\n'", 1.0),
            key("Enter", "Enter", 2.25), gap(3.5),
            key("Numpad4", "4", 1.0), key("Numpad5", "5", 1.0), key("Numpad6", "6", 1.0),
        ]),
        (4.35, vec![
            key("ShiftLeft", "Shift", 2.25),
            key("KeyZ", "Z", 1.0), key("KeyX", "X", 1.0), key("KeyC", "C", 1.0), key("KeyV", "V", 1.0),
            key("KeyB", "B", 1.0), key("KeyN", "N", 1.0), key("KeyM", "M", 1.0),
            key("Comma", "<\n,", 1.0), key("Period", ">\n.", 1.0), key("Slash", "?\n/", 1.0),
            key("ShiftRight", "Shift", 2.75), gap(1.25),
            key("ArrowUp", "↑", 1.0), gap(1.25),
            key("Numpad1", "1", 1.0), key("Numpad2", "2", 1.0), key("Numpad3", "3", 1.0),
            tall_key("NumpadEnter", "En\nter", 1.0, 2.0),
        ]),
        (5.35, vec![
            key("ControlLeft", "Ctrl", 1.25), key("MetaLeft", "Win", 1.25), key("AltLeft", "Alt", 1.25),
            key("Space", "", 6.25), key("AltRight", "Alt", 1.25), key("Fn", "Fn", 1.25),
            key("ContextMenu", "☰", 1.25), key("ControlRight", "Ctrl", 1.25), gap(0.25),
            key("ArrowLeft", "←", 1.0), key("ArrowDown", "↓", 1.0), key("ArrowRight", "→", 1.0), gap(0.25),
            key("Numpad0", "0", 2.0), key("NumpadDecimal", ".", 1.0),
        ]),
    ];

    let mut keys = Vec::with_capacity(104);
    for (y, parts) in rows {
        let mut x = 0.0;
        for part in parts {
            match part {
                Part::Gap(width) => x += width,
                Part::Key(code, label, width, height) => {
                    keys.push(KeySpec { code, label, x, y, w: width, h: height });
                    x += width;
                }
            }
        }
    }
    keys
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn full_size_keyboard_layout_has_104_non_overlapping_keys() {
        let keys = keyboard_layout();
        assert_eq!(keys.len(), 104);
        for (i, a) in keys.iter().enumerate() {
            assert!(a.x >= 0.0 && a.x + a.w <= BOARD_WIDTH + 0.001, "{} is out of bounds", a.code);
            assert!(a.y >= 0.0 && a.y + a.h <= BOARD_HEIGHT + 0.001, "{} is out of bounds", a.code);
            for b in keys.iter().skip(i + 1) {
                let overlaps = a.x < b.x + b.w - 0.001
                    && b.x < a.x + a.w - 0.001
                    && a.y < b.y + b.h - 0.001
                    && b.y < a.y + a.h - 0.001;
                assert!(!overlaps, "{} overlaps {}", a.code, b.code);
            }
        }
        assert_eq!(keys.iter().map(|k| k.code).collect::<std::collections::HashSet<_>>().len(), 104);
    }
}
