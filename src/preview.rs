use eframe::egui::Color32;

use crate::layout::KeySpec;
use std::f32::consts::PI;

#[derive(Clone, Copy, Debug)]
pub struct KeyPress {
    pub index: usize,
    pub at: f32,
}

pub const EFFECTS: [(&str, &str); 15] = [
    ("Off", "All lighting is disabled."),
    ("Colour cycle", "The keyboard slowly cycles through the spectrum."),
    ("Breathing", "A steady colour fades in and out."),
    ("Static", "One clean, constant colour."),
    ("Ripples", "Rings travel outward from each key press."),
    ("Reaction", "Pressed keys light up, then fade."),
    ("Flash away", "A wider light wave spreads across the board."),
    ("Sine wave", "A smooth wave sweeps from side to side."),
    ("Raindrops", "Random keys flicker like falling drops."),
    ("Rainbow wave", "A moving spectrum flows across the rows."),
    ("Rainbow wheel", "The spectrum rotates around the keyboard."),
    ("Adorn", "A soft stepped colour pattern moves across the board."),
    ("Stars", "Individual keys twinkle at random."),
    ("Shadow", "Pressed keys briefly disappear, then return."),
    ("Snake", "A short ribbon of light travels across the keys."),
];

pub fn effect_has_speed(mode: usize) -> bool {
    matches!(mode, 1 | 2 | 4 | 5 | 6 | 7 | 8 | 9 | 10 | 11 | 12 | 13 | 14)
}

pub fn effect_has_colour(mode: usize) -> bool {
    matches!(mode, 2 | 3 | 4 | 5 | 6 | 7 | 8 | 12 | 13 | 14)
}

pub fn effect_has_direction(mode: usize) -> bool {
    matches!(mode, 9 | 10)
}

pub fn effect_allows_random(mode: usize) -> bool {
    mode != 3
}

pub fn parse_hex(value: &str) -> Option<[u8; 3]> {
    let hex = value.trim().trim_start_matches('#');
    if !hex.is_ascii() || hex.len() != 6 {
        return None;
    }
    let r = u8::from_str_radix(&hex[0..2], 16).ok()?;
    let g = u8::from_str_radix(&hex[2..4], 16).ok()?;
    let b = u8::from_str_radix(&hex[4..6], 16).ok()?;
    Some([r, g, b])
}

pub fn format_hex(color: [u8; 3]) -> String {
    format!("#{:02X}{:02X}{:02X}", color[0], color[1], color[2])
}

pub fn green_compensated(hex: &str, power: f32) -> Option<String> {
    let [r, g, b] = parse_hex(hex)?;
    let corrected_g = (255.0 * (g as f32 / 255.0).powf(power)).round().clamp(0.0, 255.0) as u8;
    Some(format_hex([r, corrected_g, b]))
}

fn hsv(hue: f32) -> [u8; 3] {
    let h = hue.rem_euclid(360.0);
    let f = |n: f32| {
        let k = (n + h / 60.0).rem_euclid(6.0);
        255.0 * (1.0 - (k.min(4.0 - k).min(1.0)).max(0.0))
    };
    [f(5.0).round() as u8, f(3.0).round() as u8, f(1.0).round() as u8]
}

fn noise(a: usize, b: i32) -> f32 {
    let x = ((a as f32 * 91.7 + b as f32 * 47.3).sin() * 43_758.5453).fract();
    if x < 0.0 { x + 1.0 } else { x }
}

pub fn preview_color(
    index: usize,
    key: &KeySpec,
    keys: &[KeySpec],
    mode: usize,
    clock: f32,
    now: f32,
    base: [u8; 3],
    brightness: u8,
    reverse: bool,
    random: bool,
    presses: &[KeyPress],
) -> Color32 {
    let x = key.x + key.w / 2.0;
    let y = key.y + key.h / 2.0;
    let dir = if reverse { 1.0 } else { -1.0 };
    let seed = noise(index, 1) * 360.0;
    let any = if random { hsv((seed + clock * 25.0) % 360.0) } else { base };

    let mut since = 9.0_f32;
    let mut rings = 0.0_f32;
    if matches!(mode, 4 | 5 | 6 | 13) {
        for press in presses {
            let age = now - press.at;
            if age > 1.6 || press.index >= keys.len() { continue; }
            if matches!(mode, 5 | 13) && press.index == index {
                since = since.min(age);
            }
            if matches!(mode, 4 | 6) {
                let origin = &keys[press.index];
                let ox = origin.x + origin.w / 2.0;
                let oy = origin.y + origin.h / 2.0;
                let distance = ((x - ox).powi(2) + (y - oy).powi(2)).sqrt();
                let width = if mode == 4 { 1.0 } else { 3.0 };
                let ring = (1.0 - (distance - age * 9.0).abs() / width).max(0.0)
                    * (1.0 - age / 1.6).max(0.0);
                rings = rings.max(ring);
            }
        }
    }

    let (rgb, level) = match mode {
        0 => ([0, 0, 0], 0.0),
        1 => (hsv((clock * 45.0) % 360.0), 1.0),
        2 => {
            let c = if random { hsv((clock / 3.14).floor() * 67.0) } else { base };
            (c, clock.sin().abs())
        }
        3 => (base, 1.0),
        4 => (any, rings),
        5 => (any, (1.0 - since / 0.9).max(0.0)),
        6 => (any, rings),
        7 => (any, (1.0 - (y - 3.2 - (x * 0.55 - clock * 3.0).sin() * 2.6).abs() / 1.4).max(0.0)),
        8 => {
            let phase = clock * 0.8 + noise(index, 2) * 3.0;
            let p = phase % 3.0;
            let step = phase.floor() as i32;
            let active = noise(index, step) > 0.35 && p % 1.0 < 0.6;
            (any, if active { 1.0 - (p % 1.0) / 0.6 } else { 0.0 })
        }
        9 => (hsv((x * 16.0 + dir * clock * 110.0).rem_euclid(360.0)), 1.0),
        10 => {
            let angle = (y - 3.2).atan2(x - 8.0) * (180.0 / PI);
            (hsv((angle + dir * clock * 110.0).rem_euclid(360.0)), 1.0)
        }
        11 => {
            let band = ((x + y * 2.0 + clock * 4.0) / 3.0).floor();
            (hsv((band * 60.0).rem_euclid(360.0)), 1.0)
        }
        12 => (any, (clock * 2.0 + noise(index, 3) * 40.0).sin().max(0.0).powi(8)),
        13 => (any, (since / 1.2).min(1.0)),
        14 => {
            let order = keys.len() as f32;
            let rank = index as f32;
            let d = ((clock * 14.0).floor() - rank).rem_euclid(order);
            (any, if d < 9.0 { 1.0 - d / 10.0 } else { 0.0 })
        }
        _ => ([0, 0, 0], 0.0),
    };

    let dim = 0.36 + brightness as f32 * 0.16;
    let intensity = (level * dim).clamp(0.0, 1.0);
    if intensity < 0.02 {
        Color32::from_rgb(45, 47, 57)
    } else {
        Color32::from_rgba_unmultiplied(
            rgb[0], rgb[1], rgb[2], (intensity * 255.0).round() as u8,
        )
    }
}

pub fn apply_device_mode(mode: &crate::device::ModeState, brightness: &mut u8, speed: &mut u8, reverse: &mut bool, random: &mut bool, color: &mut [u8; 3]) {
    *speed = mode.speed.min(4);
    *brightness = mode.brightness.min(4);
    *reverse = mode.left;
    *random = mode.random;
    if let Some(hex) = mode.color.as_deref() {
        if let Some(rgb) = parse_hex(hex) {
            // Hardware stores the LED values; lift green back for the on-screen preview.
            let corrected = green_compensated(&format_hex(rgb), 1.0 / 3.0)
                .and_then(|value| parse_hex(&value))
                .unwrap_or(rgb);
            *color = corrected;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_hex_colours_and_compensates_green() {
        assert_eq!(parse_hex("#ff8800"), Some([255, 136, 0]));
        assert_eq!(green_compensated("#808080", 3.0), Some("#802020".to_owned()));
        assert_eq!(parse_hex("bad"), None);
    }

    #[test]
    fn all_fifteen_effects_are_present() {
        assert_eq!(EFFECTS.len(), 15);
        assert_eq!(EFFECTS[3].0, "Static");
        assert_eq!(EFFECTS[14].0, "Snake");
    }
}
