use std::{
    sync::mpsc::TryRecvError,
    time::{Duration, Instant},
};

use eframe::egui::{
    self, Align, Align2, Button, Color32, CornerRadius, FontId, Frame, Id, Layout, Margin,
    Pos2, Rect, RichText, Sense, Stroke, StrokeKind, Vec2,
};

use crate::{
    device::{self, ApplySettings, DeviceState, DeviceWorker, WorkerEvent, WorkerCommand},
    layout::{keyboard_layout, KeySpec, BOARD_HEIGHT, BOARD_WIDTH},
    preview::{self, KeyPress},
};

const BG: Color32 = Color32::from_rgb(10, 9, 18);
const PANEL: Color32 = Color32::from_rgb(23, 22, 35);
const LINE: Color32 = Color32::from_rgb(46, 44, 66);
const TEXT: Color32 = Color32::from_rgb(239, 237, 246);
const MUTED: Color32 = Color32::from_rgb(143, 143, 160);
const PURPLE: Color32 = Color32::from_rgb(128, 55, 245);
const BLUE: Color32 = Color32::from_rgb(40, 90, 240);
const GREEN: Color32 = Color32::from_rgb(60, 220, 140);
const RED: Color32 = Color32::from_rgb(228, 125, 123);

const SWATCHES: [[u8; 3]; 8] = [
    [255, 74, 88],
    [255, 143, 74],
    [248, 205, 89],
    [103, 204, 144],
    [81, 180, 226],
    [104, 126, 255],
    [184, 133, 244],
    [245, 243, 250],
];

pub struct SignalApp {
    worker: DeviceWorker,
    keys: Vec<KeySpec>,
    device_state: Option<DeviceState>,
    connected: bool,
    colour_open: bool,
    settings_open: bool,
    status: String,

    mode: usize,
    speed: u8,
    brightness: u8,
    reverse: bool,
    color: Color32,
    random: bool,
    color_touched: bool,
    match_green: bool,
    hex_input: String,
    live_apply: bool,
    dirty: bool,
    busy: bool,
    pending_apply: Option<Instant>,

    presses: Vec<KeyPress>,
    started: Instant,
    last_tick: Instant,
    clock: f32,
}

impl SignalApp {
    pub fn new(cc: &eframe::CreationContext<'_>) -> Self {
        cc.egui_ctx.set_visuals(egui::Visuals::dark());

        let worker = device::start_worker(cc.egui_ctx.clone());
        let now = Instant::now();

        Self {
            worker,
            keys: keyboard_layout(),
            device_state: None,
            connected: false,
            colour_open: false,
            settings_open: false,
            status: "Looking for the Havit keyboard…".to_owned(),

            mode: 3,
            speed: 2,
            brightness: 4,
            reverse: false,
            color: Color32::from_rgb(255, 136, 0),
            random: false,
            color_touched: false,
            match_green: true,
            hex_input: "#FF8800".to_owned(),
            live_apply: false,
            dirty: false,
            busy: false,
            pending_apply: None,

            presses: Vec::with_capacity(20),
            started: now,
            last_tick: now,
            clock: 0.0,
        }
    }

    fn elapsed(&self) -> f32 {
        self.started.elapsed().as_secs_f32()
    }

    fn collect_device_events(&mut self) {
        loop {
            match self.worker.events.try_recv() {
                Ok(WorkerEvent::Connected(state)) => {
                    self.connected = true;
                    self.load_device_state(state);
                    self.status = "Keyboard connected · settings read from hardware.".to_owned();
                }
                Ok(WorkerEvent::State(state)) => {
                    let changed = self.device_state.as_ref().map_or(true, |previous| {
                        previous.mode != state.mode
                            || previous.custom != state.custom
                            || previous.profile != state.profile
                            || previous.modes.get(state.mode) != state.modes.get(state.mode)
                    });
                    self.device_state = Some(state.clone());
                    self.connected = true;
                    if !self.dirty && changed {
                        self.load_device_state(state);
                        self.status = "Keyboard shortcut detected · preview synced.".to_owned();
                    }
                }
                Ok(WorkerEvent::ActionComplete { state, message }) => {
                    self.connected = true;
                    self.device_state = Some(state.clone());
                    self.load_device_state(state);
                    self.dirty = false;
                    self.busy = false;
                    self.pending_apply = None;
                    self.status = message.to_owned();
                }
                Ok(WorkerEvent::Disconnected(error)) => {
                    self.connected = false;
                    self.device_state = None;
                    self.busy = false;
                    self.status = error;
                }
                Ok(WorkerEvent::ActionFailed(error)) => {
                    self.busy = false;
                    self.pending_apply = None;
                    self.status = error;
                }
                Err(TryRecvError::Empty) => break,
                Err(TryRecvError::Disconnected) => {
                    self.connected = false;
                    self.status = "The keyboard worker stopped unexpectedly.".to_owned();
                    break;
                }
            }
        }
    }

    fn load_device_state(&mut self, state: DeviceState) {
        self.mode = if state.mode < 15 { state.mode } else { 3 };
        if let Some(mode) = state.modes.get(self.mode) {
            let mut rgb = self.selected_color();
            preview::apply_device_mode(
                mode,
                &mut self.brightness,
                &mut self.speed,
                &mut self.reverse,
                &mut self.random,
                &mut rgb,
            );
            self.color = Color32::from_rgb(rgb[0], rgb[1], rgb[2]);
            self.hex_input = format!("#{:02X}{:02X}{:02X}", self.color.r(), self.color.g(), self.color.b());
        }
        self.device_state = Some(state);
        self.color_touched = false;
        self.dirty = false;
    }

    fn mark_dirty(&mut self) {
        self.dirty = true;
        if self.live_apply {
            self.pending_apply = Some(Instant::now() + Duration::from_millis(500));
        }
    }

    fn choose_mode(&mut self, mode: usize) {
        if mode >= preview::EFFECTS.len() || self.mode == mode {
            return;
        }
        self.mode = mode;
        self.color_touched = false;
        self.random = false;
        if let Some(device_state) = &self.device_state {
            if let Some(mode_state) = device_state.modes.get(mode) {
                self.speed = mode_state.speed;
                self.reverse = mode_state.left;
                self.random = mode_state.random;
                if let Some(hex) = mode_state.color.as_deref() {
                    if let Some([r, g, b]) = preview::parse_hex(hex) {
                        let lifted = preview::green_compensated(hex, 1.0 / 3.0)
                            .and_then(|s| preview::parse_hex(&s))
                            .unwrap_or([r, g, b]);
                        self.set_color(lifted);
                        self.color_touched = false;
                    }
                }
            }
        }
        self.mark_dirty();
    }

    fn set_color(&mut self, rgb: [u8; 3]) {
        self.color = Color32::from_rgb(rgb[0], rgb[1], rgb[2]);
        self.hex_input = preview::format_hex(rgb);
        self.random = false;
        self.color_touched = true;
        self.mark_dirty();
    }

    fn selected_color(&self) -> [u8; 3] {
        [self.color.r(), self.color.g(), self.color.b()]
    }

    fn apply_settings(&self) -> ApplySettings {
        let color = if preview::effect_has_colour(self.mode) && self.color_touched {
            if self.random && self.mode != 3 {
                Some("random".to_owned())
            } else {
                let hex = preview::format_hex(self.selected_color());
                let output = if self.match_green {
                    preview::green_compensated(&hex, 3.0).unwrap_or(hex)
                } else {
                    hex
                };
                Some(output)
            }
        } else {
            None
        };

        ApplySettings {
            mode: self.mode,
            speed: self.speed,
            brightness: self.brightness,
            left: self.reverse,
            color,
        }
    }

    fn send_apply(&mut self) {
        if self.busy {
            return;
        }
        self.pending_apply = None;
        self.busy = true;
        self.status = "Writing settings to the keyboard…".to_owned();
        if self.worker.commands.send(WorkerCommand::Apply(self.apply_settings())).is_err() {
            self.busy = false;
            self.status = "The keyboard worker is unavailable.".to_owned();
        }
    }

    fn send_restore(&mut self) {
        if self.busy {
            return;
        }
        self.busy = true;
        self.dirty = false;
        self.pending_apply = None;
        self.status = "Restoring the original keyboard profile…".to_owned();
        if self.worker.commands.send(WorkerCommand::Restore).is_err() {
            self.busy = false;
            self.status = "The keyboard worker is unavailable.".to_owned();
        }
    }

    fn process_text_preview(&mut self, ctx: &egui::Context, now: f32) {
        if ctx.egui_wants_keyboard_input() {
            return;
        }
        let events = ctx.input(|input| input.events.clone());
        for event in events {
            if let egui::Event::Text(text) = event {
                for character in text.chars() {
                    if let Some(code) = code_for_character(character) {
                        if let Some(index) = self.keys.iter().position(|key| key.code == code) {
                            self.press_key(index, now);
                        }
                    }
                }
            }
        }
    }

    fn press_key(&mut self, index: usize, now: f32) {
        if index >= self.keys.len() {
            return;
        }
        self.presses.push(KeyPress { index, at: now });
        if self.presses.len() > 24 {
            self.presses.remove(0);
        }
    }

    fn should_animate(&self, now: f32) -> bool {
        if matches!(self.mode, 1 | 2 | 7 | 8 | 9 | 10 | 11 | 12 | 14) {
            return true;
        }
        if matches!(self.mode, 4 | 5 | 6 | 13) {
            return self.presses.iter().any(|press| now - press.at < 1.75);
        }
        false
    }
}

const W: f32 = 1672.0;
const H: f32 = 471.0;

// Everything is laid out in the mockup's pixels, then scaled to the window.
#[derive(Clone, Copy)]
struct View { o: Pos2, s: f32 }
impl View {
    fn p(self, x: f32, y: f32) -> Pos2 { Pos2::new(self.o.x + x * self.s, self.o.y + y * self.s) }
    fn r(self, x: f32, y: f32, w: f32, h: f32) -> Rect { Rect::from_min_size(self.p(x, y), Vec2::new(w, h) * self.s) }
    fn text(self, p: &egui::Painter, x: f32, y: f32, a: Align2, t: &str, size: f32, c: Color32) {
        p.text(self.p(x, y), a, t, FontId::proportional(size * self.s), c);
    }
    fn line(self, p: &egui::Painter, c: Pos2, pts: &[(f32, f32)], col: Color32) {
        let v = pts.iter().map(|q| c + Vec2::new(q.0, q.1) * self.s).collect();
        p.add(egui::Shape::line(v, Stroke::new(2.0 * self.s, col)));
    }
    fn hit(self, ui: &mut egui::Ui, r: Rect, id: &str) -> egui::Response {
        ui.interact(r, Id::new(id), Sense::click_and_drag()).on_hover_cursor(egui::CursorIcon::PointingHand)
    }
}

fn arc(c: Pos2, r: f32, t: f32) -> Vec<Pos2> {
    (0..=48).map(|i| c + Vec2::angled((135.0 + 270.0 * t * i as f32 / 48.0).to_radians()) * r).collect()
}

fn ring(n: usize, r: f32) -> Vec<(f32, f32)> {
    (0..=n).map(|i| { let a = i as f32 / n as f32 * std::f32::consts::TAU; (a.cos() * r, a.sin() * r) }).collect()
}

fn icon(v: View, p: &egui::Painter, c: Pos2, mode: usize, col: Color32) {
    let l = |pts: &[(f32, f32)]| v.line(p, c, pts, col);
    let dot = |x: f32, y: f32| { p.circle_filled(c + Vec2::new(x, y) * v.s, 2.2 * v.s, col); };
    match mode {
        0 => { l(&ring(24, 10.0)); l(&[(0.0, -13.0), (0.0, -2.0)]) }
        1 => { dot(0.0, -8.0); dot(-7.0, 5.0); dot(7.0, 5.0); l(&ring(24, 12.0)) }
        2 => l(&[(-12.0, 0.0), (-6.0, 0.0), (-2.0, -9.0), (3.0, 9.0), (6.0, 0.0), (12.0, 0.0)]),
        3 => { p.circle_filled(c, 8.0 * v.s, col); }
        4 => { l(&ring(24, 5.0)); l(&ring(24, 12.0)) }
        5 => l(&[(3.0, -12.0), (-7.0, 2.0), (0.0, 2.0), (-3.0, 12.0), (7.0, -2.0), (0.0, -2.0), (3.0, -12.0)]),
        6 => for i in 0..8 { let d = Vec2::angled(i as f32 * 0.785); l(&[(d.x * 5.0, d.y * 5.0), (d.x * 12.0, d.y * 12.0)]) },
        7 => for y in [-6.0, 0.0, 6.0] { l(&[(-12.0, y), (-6.0, y - 3.0), (0.0, y), (6.0, y + 3.0), (12.0, y)]) },
        8 => for x in [-8.0, 0.0, 8.0] { l(&[(x, -9.0 + x.abs() / 2.0), (x, 3.0)]); dot(x, 9.0) },
        9 => for y in [-7.0, 0.0, 7.0] { l(&[(-10.0, y), (10.0, y)]) },
        10 => for (i, hue) in [[255, 80, 80], [255, 200, 60], [80, 220, 120], [60, 190, 255], [130, 100, 255], [240, 80, 200]].iter().enumerate() {
            let pts = (0..=6).map(|j| c + Vec2::angled((i as f32 + j as f32 / 6.0) * 1.047) * 14.0 * v.s).collect();
            p.add(egui::Shape::line(pts, Stroke::new(6.0 * v.s, Color32::from_rgb(hue[0], hue[1], hue[2]))));
        },
        11 => for (x, h) in [(-8.0, 6.0), (0.0, 11.0), (8.0, 8.0)] { l(&[(x, -h), (x, h)]) },
        12 => l(&[(0.0, -12.0), (3.0, -3.0), (12.0, -3.0), (5.0, 3.0), (8.0, 12.0), (0.0, 6.0), (-8.0, 12.0), (-5.0, 3.0), (-12.0, -3.0), (-3.0, -3.0), (0.0, -12.0)]),
        13 => l(&[(3.0, -11.0), (-7.0, -7.0), (-10.0, 2.0), (-4.0, 10.0), (6.0, 10.0), (11.0, 4.0), (1.0, 3.0), (-2.0, -4.0), (3.0, -11.0)]),
        _ => l(&[(-12.0, 8.0), (-4.0, 8.0), (-4.0, -8.0), (4.0, -8.0), (4.0, 8.0), (12.0, 8.0)]),
    }
}

impl SignalApp {
    fn dial(&mut self, ui: &mut egui::Ui, v: View, x: f32, is_speed: bool) {
        let enabled = !is_speed || preview::effect_has_speed(self.mode);
        let c = v.p(x, 228.0);
        let hit = v.hit(ui, Rect::from_center_size(c, Vec2::splat(190.0 * v.s)), if is_speed { "speed" } else { "bright" });
        let mut value = if is_speed { self.speed } else { self.brightness };
        if enabled && (hit.clicked() || hit.dragged()) {
            if let Some(m) = hit.interact_pointer_pos() {
                let deg = ((m - c).angle().to_degrees() - 135.0).rem_euclid(360.0);
                let t = if deg > 315.0 { 0.0 } else { (deg / 270.0).min(1.0) };
                let next = (t * 4.0).round() as u8;
                if next != value {
                    value = next;
                    if is_speed { self.speed = next } else { self.brightness = next }
                    self.mark_dirty();
                }
            }
        }
        let p = ui.painter();
        let col = if !enabled { LINE } else if is_speed { PURPLE } else { BLUE };
        p.add(egui::Shape::line(arc(c, 78.0 * v.s, 1.0), Stroke::new(9.0 * v.s, PANEL)));
        let filled = arc(c, 78.0 * v.s, value as f32 / 4.0);
        let knob = filled[filled.len() - 1];
        p.add(egui::Shape::line(filled, Stroke::new(9.0 * v.s, col)));
        if enabled { p.circle_filled(knob, 9.0 * v.s, Color32::WHITE); }
        let shown = if enabled { value.to_string() } else { "–".to_owned() };
        v.text(p, x, 240.0, Align2::CENTER_CENTER, &shown, 32.0, TEXT);
        v.text(p, x, 270.0, Align2::CENTER_CENTER, if is_speed { "Speed" } else { "Brightness" }, 14.0, MUTED);
        let ic = v.p(x, 200.0);
        if is_speed { icon(v, p, ic, 5, TEXT) } else { icon(v, p, ic, 6, TEXT) }
    }

    fn keyboard(&mut self, ui: &mut egui::Ui, v: View, now: f32) {
        let p = ui.painter().clone();
        // Slight perspective: rows get narrower towards the back.
        let at = |kx: f32, ky: f32| {
            let t = ky / BOARD_HEIGHT;
            v.p(836.0 + (kx / BOARD_WIDTH - 0.5) * (740.0 + 50.0 * t), 126.0 + 200.0 * t)
        };
        let quad = |x: f32, y: f32, w: f32, h: f32| vec![at(x, y), at(x + w, y), at(x + w, y + h), at(x, y + h)];
        p.add(egui::Shape::convex_polygon(quad(-0.6, -0.6, BOARD_WIDTH + 1.2, BOARD_HEIGHT + 1.2),
            Color32::from_rgb(19, 19, 26), Stroke::new(1.5 * v.s, LINE)));
        let mut pressed = None;
        for (i, key) in self.keys.iter().enumerate() {
            let q = quad(key.x + 0.06, key.y + 0.06, key.w - 0.12, key.h - 0.12);
            if ui.interact(Rect::from_points(&q), Id::new(("key", i)), Sense::click()).clicked() { pressed = Some(i); }
            let c = preview::preview_color(i, key, &self.keys, self.mode, self.clock, now,
                self.selected_color(), self.brightness, self.reverse, self.random, &self.presses);
            let lit = self.mode != 0 && c != Color32::from_rgb(45, 47, 57);
            let glow = if lit { c } else { Color32::TRANSPARENT };
            p.add(egui::Shape::closed_line(q.clone(), Stroke::new(6.0 * v.s, glow.gamma_multiply(0.25))));
            p.add(egui::Shape::convex_polygon(q, Color32::from_rgb(12, 12, 17), Stroke::new(1.3 * v.s, glow)));
            let label = key.label.replace('\n', " ");
            p.text(at(key.x + key.w / 2.0, key.y + key.h / 2.0), Align2::CENTER_CENTER, label,
                FontId::proportional(8.0 * v.s), if lit { c.to_opaque() } else { MUTED });
        }
        if let Some(i) = pressed { self.press_key(i, now); }
    }

    fn screen(&mut self, ui: &mut egui::Ui, now: f32) {
        let area = ui.max_rect();
        let s = (area.width() / W).min(area.height() / H);
        let v = View { o: area.center() - Vec2::new(W, H) * s / 2.0, s };
        let p = ui.painter().clone();
        p.circle_stroke(v.p(836.0, -520.0), 760.0 * s, Stroke::new(1.0, LINE));
        p.circle_filled(v.p(1650.0, 520.0), 190.0 * s, PURPLE.gamma_multiply(0.06));

        for (x, y) in [(46.0, 41.0), (61.0, 41.0), (46.0, 55.0), (61.0, 55.0)] { p.circle_filled(v.p(x, y), 6.5 * s, PURPLE); }
        v.text(&p, 89.0, 48.0, Align2::LEFT_CENTER, "K E Y S", 18.0, TEXT);

        let title = format!("{} · speed {} · brightness {}", preview::EFFECTS[self.mode].0, self.speed, self.brightness);
        v.text(&p, 836.0, 30.0, Align2::CENTER_CENTER, if self.dirty { "Not applied yet" } else { "On Your Keyboard" }, 15.0, MUTED);
        v.text(&p, 836.0, 59.0, Align2::CENTER_CENTER, &title, 19.0, TEXT);
        for (x, step, d) in [(599.0, 14, 1.0), (1073.0, 1, -1.0)] {
            v.line(&p, v.p(x, 58.0), &[(5.0 * d, -10.0), (-5.0 * d, 0.0), (5.0 * d, 10.0)], TEXT);
            if v.hit(ui, v.r(x - 18.0, 40.0, 36.0, 36.0), if step == 1 { "next" } else { "prev" }).clicked() {
                self.choose_mode((self.mode + step) % 15);
            }
        }

        p.circle_filled(v.p(1451.0, 46.0), 5.0 * s, if self.connected { GREEN } else { RED });
        v.text(&p, 1586.0, 46.0, Align2::RIGHT_CENTER, if self.connected { "Keyboard connected" } else { "Keyboard offline" }, 12.0, MUTED);
        v.text(&p, 1640.0, 82.0, Align2::RIGHT_CENTER, &self.status, 11.0, MUTED);
        let gear = v.p(1621.0, 47.0);
        p.circle_stroke(gear, 17.0 * s, Stroke::new(1.0, LINE));
        v.line(&p, gear, &ring(8, 8.0), TEXT);
        v.line(&p, gear, &ring(12, 3.0), TEXT);
        if v.hit(ui, v.r(1603.0, 29.0, 36.0, 36.0), "gear").clicked() { self.settings_open = !self.settings_open; }

        self.dial(ui, v, 214.0, true);
        self.keyboard(ui, v, now);
        self.dial(ui, v, 1464.0, false);

        for mode in 0..15 {
            let x = 332.0 + mode as f32 * 72.0;
            let c = v.p(x, 410.0);
            let on = mode == self.mode;
            p.circle_filled(c, if on { 31.0 } else { 27.0 } * s, PANEL);
            p.circle_stroke(c, if on { 31.0 } else { 27.0 } * s, Stroke::new(if on { 3.0 } else { 1.0 } * s, if on { PURPLE } else { LINE }));
            icon(v, &p, c, mode, TEXT);
            if on { v.text(&p, x, 457.0, Align2::CENTER_CENTER, preview::EFFECTS[mode].0, 14.0, TEXT); }
            let hit = ui.interact(v.r(x - 30.0, 380.0, 60.0, 60.0), Id::new(("fx", mode)), Sense::click());
            if hit.on_hover_text(preview::EFFECTS[mode].0).clicked() { self.choose_mode(mode); }
        }

        let has_colour = preview::effect_has_colour(self.mode);
        let pill = v.r(39.0, 398.0, 203.0, 51.0);
        p.rect_filled(pill, CornerRadius::same((25.0 * s) as u8), PANEL);
        p.circle_filled(v.p(75.0, 423.0), 11.0 * s, if has_colour && !self.random { self.color } else { PURPLE });
        let label = if !has_colour { "Built-in colours" } else if self.random { "Colour cycle" } else { &self.hex_input };
        v.text(&p, 106.0, 423.0, Align2::LEFT_CENTER, label, 14.0, TEXT);
        v.line(&p, v.p(214.0, 423.0), &[(-4.0, -7.0), (3.0, 0.0), (-4.0, 7.0)], TEXT);
        if v.hit(ui, pill, "colour").clicked() && has_colour { self.colour_open = !self.colour_open; }

        let ready = self.connected && !self.busy && self.dirty;
        let apply = v.r(1460.0, 405.0, 178.0, 46.0);
        p.rect_filled(apply, CornerRadius::same((23.0 * s) as u8), if ready { BLUE } else { PANEL });
        v.text(&p, 1549.0, 428.0, Align2::CENTER_CENTER, if self.busy { "Sending…" } else { "Apply to keyboard" }, 14.0, if ready { Color32::WHITE } else { MUTED });
        if v.hit(ui, apply, "apply").clicked() && ready { self.send_apply(); }
    }

    fn popups(&mut self, ctx: &egui::Context) {
        let mut open = self.colour_open && preview::effect_has_colour(self.mode);
        egui::Window::new("Colour").open(&mut open).resizable(false).collapsible(false)
            .anchor(Align2::LEFT_BOTTOM, Vec2::new(20.0, -70.0))
            .show(ctx, |ui| {
                let mut rgb = self.selected_color();
                if ui.color_edit_button_srgb(&mut rgb).changed() { self.set_color(rgb); }
                ui.horizontal(|ui| {
                    for swatch in SWATCHES {
                        let fill = Color32::from_rgb(swatch[0], swatch[1], swatch[2]);
                        if ui.add_sized(Vec2::splat(24.0), Button::new("").fill(fill)).clicked() { self.set_color(swatch); }
                    }
                });
                let hex = ui.text_edit_singleline(&mut self.hex_input);
                if hex.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)) {
                    if let Some(rgb) = preview::parse_hex(&self.hex_input) { self.set_color(rgb); }
                }
                if preview::effect_allows_random(self.mode) && ui.checkbox(&mut self.random, "Colour cycle").changed() {
                    self.color_touched = true;
                    self.mark_dirty();
                }
                if ui.checkbox(&mut self.match_green, "Compensate green LED").changed() && self.color_touched { self.mark_dirty(); }
            });
        self.colour_open = open;

        let mut open = self.settings_open;
        egui::Window::new("Settings").open(&mut open).resizable(false).collapsible(false)
            .anchor(Align2::RIGHT_TOP, Vec2::new(-20.0, 70.0))
            .show(ctx, |ui| {
                if ui.checkbox(&mut self.live_apply, "Apply changes automatically").changed() {
                    self.pending_apply = (self.live_apply && self.dirty).then(Instant::now);
                }
                if preview::effect_has_direction(self.mode) && ui.checkbox(&mut self.reverse, "Reverse direction").changed() { self.mark_dirty(); }
                if ui.add_enabled(self.connected && !self.busy, Button::new("Restore original lighting")).clicked() { self.send_restore(); }
            });
        self.settings_open = open;
    }
}

impl eframe::App for SignalApp {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        self.collect_device_events();
        let now = self.elapsed();
        let dt = self.last_tick.elapsed().as_secs_f32().clamp(0.0, 0.1);
        self.clock += dt * (0.3 + self.speed as f32 * 0.4);
        self.last_tick = Instant::now();
        self.presses.retain(|press| now - press.at < 1.85);
        self.process_text_preview(&ctx, now);

        if let Some(when) = self.pending_apply {
            if Instant::now() >= when { self.send_apply(); }
            else { ctx.request_repaint_after(when - Instant::now()); }
        }

        egui::CentralPanel::default().frame(Frame::new().fill(BG)).show(ui, |ui| self.screen(ui, now));
        self.popups(&ctx);

        if self.should_animate(now) {
            ctx.request_repaint_after(Duration::from_millis(33));
        }
    }
}

fn code_for_character(character: char) -> Option<&'static str> {
    match character.to_ascii_lowercase() {
        'a' => Some("KeyA"), 'b' => Some("KeyB"), 'c' => Some("KeyC"),
        'd' => Some("KeyD"), 'e' => Some("KeyE"), 'f' => Some("KeyF"),
        'g' => Some("KeyG"), 'h' => Some("KeyH"), 'i' => Some("KeyI"),
        'j' => Some("KeyJ"), 'k' => Some("KeyK"), 'l' => Some("KeyL"),
        'm' => Some("KeyM"), 'n' => Some("KeyN"), 'o' => Some("KeyO"),
        'p' => Some("KeyP"), 'q' => Some("KeyQ"), 'r' => Some("KeyR"),
        's' => Some("KeyS"), 't' => Some("KeyT"), 'u' => Some("KeyU"),
        'v' => Some("KeyV"), 'w' => Some("KeyW"), 'x' => Some("KeyX"),
        'y' => Some("KeyY"), 'z' => Some("KeyZ"),
        '0' => Some("Digit0"), '1' => Some("Digit1"), '2' => Some("Digit2"),
        '3' => Some("Digit3"), '4' => Some("Digit4"), '5' => Some("Digit5"),
        '6' => Some("Digit6"), '7' => Some("Digit7"), '8' => Some("Digit8"),
        '9' => Some("Digit9"), ' ' => Some("Space"),
        _ => None,
    }
}
