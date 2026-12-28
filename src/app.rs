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

const BG: Color32 = Color32::from_rgb(10, 11, 15);
const SURFACE: Color32 = Color32::from_rgb(16, 17, 23);
const STAGE: Color32 = Color32::from_rgb(18, 19, 26);
const PANEL: Color32 = Color32::from_rgb(22, 23, 31);
const PANEL_HOVER: Color32 = Color32::from_rgb(31, 32, 42);
const LINE: Color32 = Color32::from_rgb(43, 44, 55);
const TEXT: Color32 = Color32::from_rgb(239, 237, 246);
const MUTED: Color32 = Color32::from_rgb(143, 143, 157);
const SUBTLE: Color32 = Color32::from_rgb(99, 101, 117);
const ACCENT: Color32 = Color32::from_rgb(199, 181, 238);
const GREEN: Color32 = Color32::from_rgb(110, 216, 157);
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
    gpu_label: String,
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
        configure_theme(&cc.egui_ctx);

        let gpu_label = cc
            .wgpu_render_state
            .as_ref()
            .map(|state| {
                let info = state.adapter.get_info();
                let kind = if format!("{:?}", info.device_type).contains("Cpu") {
                    "CPU fallback"
                } else {
                    "GPU"
                };
                format!("{kind} · {}", info.name)
            })
            .unwrap_or_else(|| "WGPU renderer".to_owned());

        let worker = device::start_worker(cc.egui_ctx.clone());
        let now = Instant::now();

        Self {
            worker,
            keys: keyboard_layout(),
            device_state: None,
            connected: false,
            gpu_label,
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

    fn show_header(&self, ui: &mut egui::Ui) {
        let ctx = ui.ctx().clone();
        egui::Panel::top("signal-header")
            .exact_size(68.0)
            .frame(
                Frame::new()
                    .fill(SURFACE)
                    .stroke(Stroke::new(1.0, LINE))
                    .inner_margin(Margin::symmetric(24, 10)),
            )
            .show(ui, |ui| {
                ui.horizontal_centered(|ui| {
                    let (logo_rect, _) = ui.allocate_exact_size(Vec2::splat(38.0), Sense::hover());
                    let painter = ui.painter();
                    painter.rect_filled(logo_rect, CornerRadius::same(11), PANEL);
                    painter.rect_stroke(logo_rect, CornerRadius::same(11), Stroke::new(1.0, LINE), StrokeKind::Inside);
                    painter.line_segment(
                        [Pos2::new(logo_rect.left() + 12.0, logo_rect.top() + 9.0), Pos2::new(logo_rect.left() + 12.0, logo_rect.bottom() - 9.0)],
                        Stroke::new(2.3, ACCENT),
                    );
                    painter.line_segment(
                        [Pos2::new(logo_rect.left() + 13.0, logo_rect.center().y), Pos2::new(logo_rect.right() - 9.0, logo_rect.top() + 9.0)],
                        Stroke::new(2.3, ACCENT),
                    );
                    painter.line_segment(
                        [Pos2::new(logo_rect.left() + 13.0, logo_rect.center().y), Pos2::new(logo_rect.right() - 8.0, logo_rect.bottom() - 9.0)],
                        Stroke::new(2.3, ACCENT),
                    );

                    ui.add_space(10.0);
                    ui.vertical(|ui| {
                        ui.label(RichText::new("K E Y S").size(15.0).strong().color(TEXT));
                        ui.label(RichText::new("S I G N A L  /  LIGHTING STUDIO").size(8.0).strong().color(SUBTLE));
                    });

                    ui.add_space(24.0);
                    ui.label(RichText::new("HV-KB432L").size(10.0).color(MUTED));
                    ui.add_space(4.0);
                    ui.label(RichText::new("·").size(13.0).color(SUBTLE));
                    ui.add_space(4.0);
                    ui.label(RichText::new("258A : 0016").monospace().size(9.0).color(SUBTLE));

                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        let focus_text = RichText::new("FOCUS").size(9.0).strong().color(MUTED);
                        let focus = ui.add(Button::new(focus_text).fill(PANEL).stroke(Stroke::new(1.0, LINE)));
                        if focus.clicked() {
                            let current = ctx.input(|i| i.viewport().fullscreen.unwrap_or(false));
                            ctx.send_viewport_cmd(egui::ViewportCommand::Fullscreen(!current));
                        }

                        ui.add_space(12.0);
                        ui.horizontal_centered(|ui| {
                            led(ui, true);
                            ui.label(RichText::new(&self.gpu_label).size(9.0).color(MUTED));
                        });

                        ui.add_space(18.0);
                        ui.horizontal_centered(|ui| {
                            led(ui, self.connected);
                            ui.label(
                                RichText::new(if self.connected { "DEVICE CONNECTED" } else { "DEVICE OFFLINE" })
                                    .size(9.0)
                                    .strong()
                                    .color(if self.connected { GREEN } else { MUTED }),
                            );
                        });
                    });
                });
            });
    }

    fn show_effect_library(&mut self, ui: &mut egui::Ui) {
        egui::Panel::bottom("effect-library")
            .exact_size(166.0)
            .frame(
                Frame::new()
                    .fill(SURFACE)
                    .stroke(Stroke::new(1.0, LINE))
                    .inner_margin(Margin::symmetric(24, 11)),
            )
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    eyebrow(ui, "EFFECT LIBRARY");
                    ui.add_space(12.0);
                    ui.label(RichText::new(format!("{:02} / 15", self.mode + 1)).monospace().size(9.0).color(SUBTLE));
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        ui.label(RichText::new("SELECT A LOOK").size(8.0).strong().color(SUBTLE));
                    });
                });
                ui.add_space(8.0);

                let spacing = 7.0;
                let item_width = ((ui.available_width() - spacing * 4.0) / 5.0).max(120.0);
                for row in 0..3 {
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = spacing;
                        for col in 0..5 {
                            let index = row * 5 + col;
                            let (name, _) = preview::EFFECTS[index];
                            let selected = self.mode == index;
                            let fill = if selected { Color32::from_rgb(207, 194, 232) } else { PANEL };
                            let text = if selected { Color32::from_rgb(20, 18, 25) } else { TEXT };
                            let label = format!("{:02}   {}", index + 1, name);
                            let button = ui.add_sized(
                                Vec2::new(item_width, 31.0),
                                Button::new(RichText::new(label).size(10.0).color(text).strong())
                                    .fill(fill)
                                    .stroke(Stroke::new(1.0, if selected { ACCENT } else { LINE })),
                            );
                            if button.clicked() {
                                self.choose_mode(index);
                            }
                        }
                    });
                    if row != 2 {
                        ui.add_space(5.0);
                    }
                }
            });
    }

    fn show_controls(&mut self, ui: &mut egui::Ui) {
        egui::Panel::right("control-rail")
            .exact_size(322.0)
            .resizable(false)
            .frame(
                Frame::new()
                    .fill(SURFACE)
                    .stroke(Stroke::new(1.0, LINE))
                    .inner_margin(Margin::same(20)),
            )
            .show(ctx, |ui| {
                ui.vertical(|ui| {
                    eyebrow(ui, "CONTROL DECK");
                    ui.add_space(10.0);

                    let (effect_name, effect_description) = preview::EFFECTS[self.mode];
                    ui.label(RichText::new(effect_name).size(25.0).color(TEXT));
                    ui.label(RichText::new(effect_description).size(10.0).color(MUTED));
                    ui.add_space(17.0);
                    rule(ui);

                    ui.add_space(15.0);
                    section_title(ui, "MOTION");
                    ui.add_space(8.0);

                    if preview::effect_has_speed(self.mode) {
                        let speed_changed = slider_row(ui, "SPEED", &mut self.speed, 0..=4, |value| value);
                        let brightness_changed = slider_row(ui, "BRIGHTNESS", &mut self.brightness, 0..=4, |value| value);
                        if speed_changed || brightness_changed {
                            self.mark_dirty();
                        }
                        if !self.dirty && self.device_state.is_none() {
                            ui.label(RichText::new("Preview values are local until applied.").size(8.0).color(SUBTLE));
                        }
                    } else {
                        if slider_row(ui, "BRIGHTNESS", &mut self.brightness, 0..=4, |value| value) {
                            self.mark_dirty();
                        }
                    }

                    if preview::effect_has_direction(self.mode) {
                        ui.add_space(9.0);
                        if ui.checkbox(&mut self.reverse, "Reverse direction").changed() {
                            self.mark_dirty();
                        }
                    }

                    ui.add_space(14.0);
                    rule(ui);
                    ui.add_space(14.0);

                    if preview::effect_has_colour(self.mode) {
                        section_title(ui, "COLOUR");
                        ui.add_space(9.0);

                        ui.horizontal_wrapped(|ui| {
                            for swatch in SWATCHES {
                                let colour = Color32::from_rgb(swatch[0], swatch[1], swatch[2]);
                                let selected = self.selected_color() == swatch;
                                let button = ui.add_sized(
                                    Vec2::splat(24.0),
                                    Button::new("")
                                        .fill(colour)
                                        .stroke(Stroke::new(if selected { 2.0 } else { 1.0 }, if selected { TEXT } else { LINE })),
                                );
                                if button.clicked() {
                                    self.set_color(swatch);
                                }
                            }
                        });

                        ui.add_space(7.0);
                        ui.horizontal(|ui| {
                            let picker = ui.color_edit_button_srgba(&mut self.color);
                            if picker.changed() {
                                self.color_touched = true;
                                self.random = false;
                                self.hex_input = format!("#{:02X}{:02X}{:02X}", self.color.r(), self.color.g(), self.color.b());
                                self.mark_dirty();
                            }

                            let hex_response = ui.add_sized(
                                Vec2::new(82.0, 24.0),
                                egui::TextEdit::singleline(&mut self.hex_input)
                                    .font(egui::TextStyle::Monospace)
                                    .desired_width(82.0),
                            );
                            if hex_response.lost_focus()
                                && ui.input(|i| i.key_pressed(egui::Key::Enter))
                            {
                                if let Some(rgb) = preview::parse_hex(&self.hex_input) {
                                    if preview::format_hex(rgb) != preview::format_hex(self.selected_color()) {
                                        self.set_color(rgb);
                                    }
                                }
                            }

                            let cycle = ui.add(Button::new(RichText::new("CYCLE").size(9.0).strong()).fill(PANEL).stroke(Stroke::new(1.0, LINE)));
                            if cycle.clicked() && preview::effect_allows_random(self.mode) {
                                self.random = !self.random;
                                self.color_touched = true;
                                self.mark_dirty();
                            }
                        });

                        if ui.checkbox(&mut self.match_green, "Compensate green LED strength").changed() {
                            if self.color_touched {
                                self.mark_dirty();
                            }
                        }
                    } else {
                        section_title(ui, "COLOUR");
                        ui.add_space(5.0);
                        ui.label(RichText::new("This effect uses its own colour pattern.").size(9.0).color(SUBTLE));
                    }

                    ui.add_space(14.0);
                    rule(ui);
                    ui.add_space(12.0);

                    if ui.checkbox(&mut self.live_apply, "Apply changes automatically").changed() {
                        self.pending_apply = if self.live_apply && self.dirty {
                            Some(Instant::now() + Duration::from_millis(450))
                        } else {
                            None
                        };
                    }

                    ui.add_space(10.0);
                    ui.horizontal(|ui| {
                        let restore = ui.add_enabled(
                            self.connected && !self.busy,
                            Button::new(RichText::new("RESTORE").size(9.0).strong().color(MUTED))
                                .fill(PANEL)
                                .stroke(Stroke::new(1.0, LINE)),
                        );
                        if restore.clicked() {
                            self.send_restore();
                        }

                        let apply_label = if self.busy { "SENDING…" } else { "APPLY CHANGES  ↗" };
                        let apply = ui.add_enabled(
                            self.connected && !self.busy && self.dirty,
                            Button::new(RichText::new(apply_label).size(9.0).strong().color(Color32::from_rgb(25, 22, 31)))
                                .fill(ACCENT)
                                .stroke(Stroke::new(1.0, ACCENT)),
                        );
                        if apply.clicked() {
                            self.send_apply();
                        }
                    });

                    ui.add_space(10.0);
                    ui.horizontal(|ui| {
                        led(ui, self.connected && !self.busy);
                        ui.label(RichText::new(&self.status).size(9.0).color(MUTED));
                    });
                    if let Some(state) = &self.device_state {
                        if state.custom {
                            ui.label(RichText::new(format!("HARDWARE PROFILE {}", state.profile)).size(8.0).color(ACCENT));
                        }
                    }
                });
            });
    }

    fn show_stage(&mut self, ui: &mut egui::Ui, now: f32) {
        egui::CentralPanel::default()
            .frame(Frame::new().fill(BG).inner_margin(Margin::same(20)))
            .show(ui, |ui| {
                ui.vertical(|ui| {
                    ui.horizontal(|ui| {
                        eyebrow(ui, "LIVE PREVIEW");
                        ui.add_space(8.0);
                        ui.label(RichText::new("·").color(SUBTLE));
                        ui.label(RichText::new("104-KEY ANSI LAYOUT").size(8.0).strong().color(SUBTLE));
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            ui.label(RichText::new(if self.dirty { "UNAPPLIED CHANGES" } else { "HARDWARE MIRROR" }).size(8.0).strong().color(if self.dirty { ACCENT } else { SUBTLE }));
                        });
                    });

                    ui.add_space(10.0);
                    ui.horizontal(|ui| {
                        ui.label(RichText::new(preview::EFFECTS[self.mode].0).size(31.0).color(TEXT));
                        ui.add_space(7.0);
                        ui.label(RichText::new(format!("{:02}", self.mode + 1)).monospace().size(11.0).color(ACCENT));
                    });
                    ui.add_space(5.0);

                    self.draw_keyboard(ui, now);
                    ui.add_space(7.0);
                    ui.horizontal(|ui| {
                        ui.label(RichText::new("TYPE OR TAP A KEY TO TEST REACTIVE EFFECTS").size(8.0).strong().color(SUBTLE));
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            ui.label(RichText::new("258A : 0016").monospace().size(8.0).color(SUBTLE));
                        });
                    });
                });
            });
    }

    fn draw_keyboard(&mut self, ui: &mut egui::Ui, now: f32) {
        let available = ui.available_size();
        let stage_height = available.y.max(260.0);
        let (stage_rect, _) = ui.allocate_exact_size(Vec2::new(available.x, stage_height), Sense::hover());
        let painter = ui.painter_at(stage_rect);

        painter.rect_filled(stage_rect, CornerRadius::same(15), STAGE);
        painter.rect_stroke(stage_rect, CornerRadius::same(15), Stroke::new(1.0, LINE), StrokeKind::Inside);

        // Fine guide lines add depth without becoming a visual effect of their own.
        let grid_color = Color32::from_rgba_unmultiplied(255, 255, 255, 5);
        let grid_step = 38.0;
        let mut x = stage_rect.left() + 18.0;
        while x < stage_rect.right() {
            painter.line_segment(
                [Pos2::new(x, stage_rect.top() + 1.0), Pos2::new(x, stage_rect.bottom() - 1.0)],
                Stroke::new(1.0, grid_color),
            );
            x += grid_step;
        }
        let mut y = stage_rect.top() + 18.0;
        while y < stage_rect.bottom() {
            painter.line_segment(
                [Pos2::new(stage_rect.left() + 1.0, y), Pos2::new(stage_rect.right() - 1.0, y)],
                Stroke::new(1.0, grid_color),
            );
            y += grid_step;
        }

        let unit = ((stage_rect.width() - 90.0) / BOARD_WIDTH)
            .min((stage_rect.height() - 142.0) / (BOARD_HEIGHT + 1.8))
            .clamp(14.0, 38.0);
        let deck_width = BOARD_WIDTH * unit;
        let board_width = deck_width + 34.0;
        let board_height = (BOARD_HEIGHT + 1.0) * unit + 53.0;
        let board_rect = Rect::from_min_size(
            Pos2::new(stage_rect.center().x - board_width / 2.0, stage_rect.center().y - board_height / 2.0 + 8.0),
            Vec2::new(board_width, board_height),
        );

        painter.rect_filled(board_rect, CornerRadius::same(13), Color32::from_rgb(26, 27, 35));
        painter.rect_stroke(board_rect, CornerRadius::same(13), Stroke::new(1.0, Color32::from_rgb(62, 63, 77)), StrokeKind::Inside);
        painter.text(
            Pos2::new(board_rect.left() + 18.0, board_rect.top() + 14.0),
            Align2::LEFT_CENTER,
            "HAVIT",
            FontId::proportional(8.0),
            SUBTLE,
        );

        for i in 0..3 {
            painter.circle_filled(
                Pos2::new(board_rect.right() - 27.0 - i as f32 * 15.0, board_rect.top() + 14.0),
                2.3,
                Color32::from_rgb(66, 68, 82),
            );
        }

        let deck_origin = Pos2::new(board_rect.left() + 17.0, board_rect.top() + 31.0);
        let base_color = self.selected_color();
        let mut clicked_keys = Vec::new();
        for (index, key) in self.keys.iter().enumerate() {
            let key_rect = Rect::from_min_size(
                Pos2::new(deck_origin.x + key.x * unit, deck_origin.y + key.y * unit),
                Vec2::new((key.w * unit - 3.0).max(8.0), (key.h * unit - 3.0).max(8.0)),
            );

            let key_response = ui.interact(key_rect, Id::new(("signal-key", index)), Sense::click());
            if key_response.clicked() {
                clicked_keys.push(index);
            }

            let shade = preview::preview_color(
                index,
                key,
                &self.keys,
                self.mode,
                self.clock,
                now,
                base_color,
                self.brightness,
                self.reverse,
                self.random,
                &self.presses,
            );

            painter.rect_filled(key_rect, CornerRadius::same(4), Color32::from_rgb(35, 36, 46));
            if shade.a() > 0 {
                let overlay = Color32::from_rgba_unmultiplied(
                    shade.r(),
                    shade.g(),
                    shade.b(),
                    ((shade.a() as f32) * 0.62).round() as u8,
                );
                painter.rect_filled(key_rect.shrink(1.0), CornerRadius::same(3), overlay);
            }

            let border = if key_response.hovered() {
                Color32::from_rgb(225, 218, 242)
            } else if shade.a() > 150 {
                Color32::from_rgba_unmultiplied(shade.r(), shade.g(), shade.b(), 140)
            } else {
                Color32::from_rgb(62, 63, 76)
            };
            painter.rect_stroke(key_rect, CornerRadius::same(4), Stroke::new(1.0, border), StrokeKind::Inside);

            if !key.label.is_empty() {
                let text_color = if shade.a() > 180 {
                    Color32::from_rgb(20, 18, 25)
                } else {
                    Color32::from_rgb(199, 198, 211)
                };
                let font_size = if key.w > 1.7 { 8.4 } else if key.w > 1.25 { 8.0 } else { 9.2 };
                painter.text(
                    key_rect.center(),
                    Align2::CENTER_CENTER,
                    key.label,
                    FontId::proportional(font_size),
                    text_color,
                );
            }
        }
        for index in clicked_keys {
            self.press_key(index, now);
        }

        let wrist_rect = Rect::from_min_size(
            Pos2::new(board_rect.left() + 22.0, deck_origin.y + BOARD_HEIGHT * unit + 8.0),
            Vec2::new(deck_width - 10.0, 30.0),
        );
        painter.rect_filled(wrist_rect, CornerRadius::same(7), Color32::from_rgb(22, 23, 30));
        painter.rect_stroke(wrist_rect, CornerRadius::same(7), Stroke::new(1.0, Color32::from_rgb(48, 49, 61)), StrokeKind::Inside);
        painter.line_segment(
            [Pos2::new(wrist_rect.left() + 12.0, wrist_rect.center().y), Pos2::new(wrist_rect.right() - 12.0, wrist_rect.center().y)],
            Stroke::new(1.0, Color32::from_rgba_unmultiplied(255, 255, 255, 10)),
        );
    }
}

impl eframe::App for SignalApp {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        self.collect_device_events();

        let now = self.elapsed();
        let dt = (self.last_tick.elapsed().as_secs_f32()).clamp(0.0, 0.1);
        self.clock += dt * (0.3 + self.speed as f32 * 0.4);
        self.last_tick = Instant::now();
        self.presses.retain(|press| now - press.at < 1.85);

        self.process_text_preview(&ctx, now);

        if self.pending_apply.is_some_and(|when| Instant::now() >= when) {
            self.send_apply();
        }

        self.show_header(ui);
        self.show_effect_library(ui);
        self.show_controls(ui);
        self.show_stage(ui, now);

        if self.should_animate(now) {
            ctx.request_repaint_after(Duration::from_millis(33));
        }
    }
}

fn configure_theme(ctx: &egui::Context) {
    let mut visuals = egui::Visuals::dark();
    visuals.panel_fill = BG;
    visuals.window_fill = SURFACE;
    visuals.faint_bg_color = PANEL;
    visuals.extreme_bg_color = Color32::from_rgb(9, 10, 14);
    visuals.override_text_color = Some(TEXT);
    visuals.selection.bg_fill = Color32::from_rgb(104, 88, 137);
    visuals.selection.stroke = Stroke::new(1.0, ACCENT);
    visuals.widgets.noninteractive.bg_fill = SURFACE;
    visuals.widgets.noninteractive.fg_stroke = Stroke::new(1.0, MUTED);
    visuals.widgets.inactive.bg_fill = PANEL;
    visuals.widgets.inactive.weak_bg_fill = PANEL;
    visuals.widgets.inactive.fg_stroke = Stroke::new(1.0, TEXT);
    visuals.widgets.hovered.bg_fill = PANEL_HOVER;
    visuals.widgets.hovered.fg_stroke = Stroke::new(1.0, TEXT);
    visuals.widgets.active.bg_fill = ACCENT;
    visuals.widgets.active.fg_stroke = Stroke::new(1.0, Color32::from_rgb(24, 21, 31));
    visuals.window_stroke = Stroke::new(1.0, LINE);
    ctx.set_visuals(visuals);

    let mut style = (*ctx.style_of(egui::Theme::Dark)).clone();
    style.spacing.item_spacing = Vec2::new(8.0, 8.0);
    style.spacing.button_padding = Vec2::new(10.0, 7.0);
    style.spacing.slider_width = 150.0;
    ctx.set_style_of(egui::Theme::Dark, style);
}

fn eyebrow(ui: &mut egui::Ui, text: &str) {
    ui.label(RichText::new(text).size(8.0).strong().color(SUBTLE));
}

fn section_title(ui: &mut egui::Ui, text: &str) {
    ui.label(RichText::new(text).size(9.0).strong().color(MUTED));
}

fn rule(ui: &mut egui::Ui) {
    let (rect, _) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 1.0), Sense::hover());
    ui.painter().line_segment(
        [rect.left_center(), rect.right_center()],
        Stroke::new(1.0, LINE),
    );
}

fn led(ui: &mut egui::Ui, active: bool) {
    let color = if active { GREEN } else { RED };
    let (rect, _) = ui.allocate_exact_size(Vec2::splat(8.0), Sense::hover());
    ui.painter().circle_filled(rect.center(), 3.0, color);
}

fn slider_row(
    ui: &mut egui::Ui,
    label: &str,
    value: &mut u8,
    range: std::ops::RangeInclusive<u8>,
    display: impl Fn(u8) -> u8,
) -> bool {
    let mut changed = false;
    ui.horizontal(|ui| {
        ui.label(RichText::new(label).size(8.0).strong().color(MUTED));
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            ui.label(RichText::new(display(*value).to_string()).monospace().size(9.0).color(TEXT));
            changed = ui.add_sized(
                Vec2::new(135.0, 18.0),
                egui::Slider::new(value, range).show_value(false),
            ).changed();
        });
    });
    changed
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
