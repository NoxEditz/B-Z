use std::{
    collections::HashMap,
    ffi::CStr,
    fs,
    path::PathBuf,
    sync::mpsc::{self, Receiver, RecvTimeoutError, Sender},
    thread,
    time::{Duration, SystemTime, UNIX_EPOCH},
};

use eframe::egui;
use hidapi::{HidApi, HidDevice, MAX_REPORT_DESCRIPTOR_SIZE};

use crate::preview::parse_hex;

const VID: u16 = 0x258A;
const PID: u16 = 0x0016;
const COMMAND_REPORT_ID: u8 = 0x05;
const DATA_REPORT_ID: u8 = 0x06;
const COMMAND_REPORT_LEN: usize = 6;
const DATA_REPORT_LEN: usize = 1032;
const BACKUP_FOLDER: &str = "kb432l-backup";

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ModeState {
    pub speed: u8,
    pub brightness: u8,
    pub left: bool,
    pub random: bool,
    pub color: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DeviceState {
    pub mode: usize,
    pub custom: bool,
    pub profile: u8,
    pub modes: Vec<ModeState>,
}

#[derive(Clone, Debug)]
pub struct ApplySettings {
    pub mode: usize,
    pub speed: u8,
    pub brightness: u8,
    pub left: bool,
    pub color: Option<String>,
}

pub enum WorkerCommand {
    Apply(ApplySettings),
    Restore,
    Shutdown,
}

pub enum WorkerEvent {
    Connected(DeviceState),
    State(DeviceState),
    ActionComplete { state: DeviceState, message: &'static str },
    Disconnected(String),
    ActionFailed(String),
}

pub struct DeviceWorker {
    pub commands: Sender<WorkerCommand>,
    pub events: Receiver<WorkerEvent>,
}

impl Drop for DeviceWorker {
    fn drop(&mut self) {
        let _ = self.commands.send(WorkerCommand::Shutdown);
    }
}

pub fn start_worker(ctx: egui::Context) -> DeviceWorker {
    let (command_tx, command_rx) = mpsc::channel();
    let (event_tx, event_rx) = mpsc::channel();

    let _ = thread::Builder::new()
        .name("keys-hid-worker".to_owned())
        .spawn(move || worker_loop(ctx, command_rx, event_tx));

    DeviceWorker {
        commands: command_tx,
        events: event_rx,
    }
}

fn publish(ctx: &egui::Context, tx: &Sender<WorkerEvent>, event: WorkerEvent) {
    if tx.send(event).is_ok() {
        ctx.request_repaint();
    }
}

fn worker_loop(
    ctx: egui::Context,
    commands: Receiver<WorkerCommand>,
    events: Sender<WorkerEvent>,
) {
    let mut api: Option<HidApi> = None;
    let mut keyboard: Option<KeyboardDevice> = None;
    let mut poll_count = 0_u32;
    let mut last_connection_error = String::new();

    loop {
        match commands.recv_timeout(Duration::from_secs(2)) {
            Ok(WorkerCommand::Shutdown) => break,
            Ok(WorkerCommand::Apply(settings)) => {
                if keyboard.is_none() {
                    match ensure_connected(&mut api) {
                        Ok((device, state)) => {
                            keyboard = Some(device);
                            last_connection_error.clear();
                            publish(&ctx, &events, WorkerEvent::Connected(state));
                        }
                        Err(error) => {
                            if last_connection_error != error {
                                last_connection_error.clone_from(&error);
                                publish(&ctx, &events, WorkerEvent::Disconnected(error));
                            }
                        }
                    }
                }

                if let Some(device) = keyboard.as_mut() {
                    match device.apply(settings) {
                        Ok(state) => publish(
                            &ctx,
                            &events,
                            WorkerEvent::ActionComplete {
                                state,
                                message: "Changes written and verified by the keyboard.",
                            },
                        ),
                        Err(error) => {
                            keyboard = None;
                            publish(&ctx, &events, WorkerEvent::ActionFailed(error));
                        }
                    }
                } else {
                    publish(
                        &ctx,
                        &events,
                        WorkerEvent::ActionFailed("Keyboard not connected.".to_owned()),
                    );
                }
            }
            Ok(WorkerCommand::Restore) => {
                if keyboard.is_none() {
                    match ensure_connected(&mut api) {
                        Ok((device, state)) => {
                            keyboard = Some(device);
                            last_connection_error.clear();
                            publish(&ctx, &events, WorkerEvent::Connected(state));
                        }
                        Err(error) => {
                            if last_connection_error != error {
                                last_connection_error.clone_from(&error);
                            }
                            publish(&ctx, &events, WorkerEvent::ActionFailed(error));
                        }
                    }
                }

                if let Some(device) = keyboard.as_mut() {
                    match device.restore() {
                        Ok(state) => publish(
                            &ctx,
                            &events,
                            WorkerEvent::ActionComplete {
                                state,
                                message: "Original keyboard lighting restored.",
                            },
                        ),
                        Err(error) => {
                            keyboard = None;
                            publish(&ctx, &events, WorkerEvent::ActionFailed(error));
                        }
                    }
                }
            }
            Err(RecvTimeoutError::Disconnected) => break,
            Err(RecvTimeoutError::Timeout) => {
                if keyboard.is_none() {
                    match ensure_connected(&mut api) {
                        Ok((device, state)) => {
                            keyboard = Some(device);
                            last_connection_error.clear();
                            publish(&ctx, &events, WorkerEvent::Connected(state));
                        }
                        Err(error) => {
                            if last_connection_error != error {
                                last_connection_error.clone_from(&error);
                                publish(&ctx, &events, WorkerEvent::Disconnected(error));
                            }
                        }
                    }
                } else if let Some(device) = keyboard.as_mut() {
                    poll_count += 1;
                    let read_colours = poll_count % 5 == 0;
                    match device.read_state(read_colours) {
                        Ok(state) => publish(&ctx, &events, WorkerEvent::State(state)),
                        Err(error) => {
                            keyboard = None;
                            last_connection_error.clone_from(&error);
                            publish(&ctx, &events, WorkerEvent::Disconnected(error));
                        }
                    }
                }
            }
        }
    }
}

fn ensure_connected(api: &mut Option<HidApi>) -> Result<(KeyboardDevice, DeviceState), String> {
    if api.is_none() {
        *api = Some(HidApi::new().map_err(|e| format!("HID initialisation failed: {e}"))?);
    }
    let hid = api.as_mut().expect("HID API was just initialised");
    let mut keyboard = KeyboardDevice::connect(hid)?;
    let config = keyboard.read_config()?;
    keyboard.colors = keyboard.read_colors()?;
    keyboard.ensure_initial_backup(&config)?;
    let state = keyboard.state_from_config(&config);
    Ok((keyboard, state))
}

struct KeyboardDevice {
    command: HidDevice,
    data: HidDevice,
    colors: Vec<u8>,
    backup_dir: PathBuf,
}

impl KeyboardDevice {
    fn connect(api: &mut HidApi) -> Result<Self, String> {
        api.refresh_devices().map_err(|e| format!("Could not scan HID devices: {e}"))?;

        let mut command_path: Option<Vec<u8>> = None;
        let mut data_path: Option<Vec<u8>> = None;

        for info in api.device_list().filter(|d| d.vendor_id() == VID && d.product_id() == PID) {
            let device = match info.open_device(api) {
                Ok(device) => device,
                Err(_) => continue,
            };
            let mut descriptor = vec![0_u8; MAX_REPORT_DESCRIPTOR_SIZE];
            let length = match device.get_report_descriptor(&mut descriptor) {
                Ok(length) => length,
                Err(_) => continue,
            };
            let report_lengths = feature_report_lengths(&descriptor[..length]);

            if report_lengths.get(&COMMAND_REPORT_ID) == Some(&COMMAND_REPORT_LEN) {
                command_path = Some(info.path().to_bytes_with_nul().to_vec());
            }
            if report_lengths.get(&DATA_REPORT_ID) == Some(&DATA_REPORT_LEN) {
                data_path = Some(info.path().to_bytes_with_nul().to_vec());
            }
        }

        let command_path = command_path.ok_or_else(|| {
            "Keyboard command interface not found (258A:0016).".to_owned()
        })?;
        let data_path = data_path.ok_or_else(|| {
            "Keyboard lighting interface not found (258A:0016).".to_owned()
        })?;

        let command_path = CStr::from_bytes_with_nul(&command_path)
            .map_err(|e| format!("Invalid HID command path: {e}"))?;
        let data_path = CStr::from_bytes_with_nul(&data_path)
            .map_err(|e| format!("Invalid HID data path: {e}"))?;

        let command = api
            .open_path(command_path)
            .map_err(|e| format!("Could not open keyboard command channel: {e}"))?;
        let data = api
            .open_path(data_path)
            .map_err(|e| format!("Could not open keyboard data channel: {e}"))?;

        Ok(Self {
            command,
            data,
            colors: vec![0; DATA_REPORT_LEN],
            backup_dir: backup_directory(),
        })
    }

    fn send_command(&self, packet: &[u8]) -> Result<(), String> {
        self.command
            .send_feature_report(packet)
            .map_err(|e| format!("Keyboard command failed: {e}"))?;
        thread::sleep(Duration::from_millis(20));
        Ok(())
    }

    fn read_page(&self, request: [u8; COMMAND_REPORT_LEN]) -> Result<Vec<u8>, String> {
        self.send_command(&request)?;
        let mut report = vec![0_u8; DATA_REPORT_LEN];
        report[0] = DATA_REPORT_ID;
        let length = self
            .data
            .get_feature_report(&mut report)
            .map_err(|e| format!("Could not read keyboard settings: {e}"))?;
        if length < DATA_REPORT_LEN {
            return Err(format!(
                "Keyboard returned a short settings report ({length}/{DATA_REPORT_LEN})."
            ));
        }
        Ok(report)
    }

    fn read_config(&self) -> Result<Vec<u8>, String> {
        let config = self.read_page([0x05, 0x83, 0, 0, 0, 0])?;
        if config[14] != 0x5A || config[15] != 0xA5 {
            return Err("Unexpected data from the keyboard. No settings were changed.".to_owned());
        }
        Ok(config)
    }

    fn read_colors(&self) -> Result<Vec<u8>, String> {
        let colors = self.read_page([0x05, 0x88, 0xA8, 0, 0x40, 0])?;
        if colors[0] != DATA_REPORT_ID || colors[71..92].iter().all(|value| *value == 0) {
            return Err("Unexpected keyboard colour data. No settings were changed.".to_owned());
        }
        Ok(colors)
    }

    fn ensure_initial_backup(&self, config: &[u8]) -> Result<(), String> {
        fs::create_dir_all(&self.backup_dir)
            .map_err(|e| format!("Could not create backup folder: {e}"))?;
        if !has_backup(&self.backup_dir, "config-") {
            save_backup(&self.backup_dir, "", config, &self.colors)?;
        }
        Ok(())
    }

    fn state_from_config(&self, config: &[u8]) -> DeviceState {
        let modes = (0..15)
            .map(|mode| {
                let control = config[32 + 2 * mode];
                let slot = control & 7;
                let color = if slot < 7 {
                    let offset = 8 + 21 * mode + 3 * slot as usize;
                    Some(format!(
                        "#{:02X}{:02X}{:02X}",
                        self.colors[offset + 2],
                        self.colors[offset + 1],
                        self.colors[offset],
                    ))
                } else {
                    None
                };
                let settings = config[33 + 2 * mode];
                ModeState {
                    speed: (settings >> 4).min(4),
                    brightness: (settings & 15).min(4),
                    left: control & 0x80 != 0,
                    random: slot == 7,
                    color,
                }
            })
            .collect();

        DeviceState {
            mode: config[21] as usize,
            custom: config[20] != 0 || config[21] > 14,
            profile: (config[22] & 15) + 1,
            modes,
        }
    }

    fn read_state(&mut self, full: bool) -> Result<DeviceState, String> {
        let config = self.read_config()?;
        if full {
            self.colors = self.read_colors()?;
        }
        Ok(self.state_from_config(&config))
    }

    fn apply(&mut self, settings: ApplySettings) -> Result<DeviceState, String> {
        if settings.mode > 14 {
            return Err("Unknown lighting effect.".to_owned());
        }

        let mut config = self.read_config()?;
        let mut colors = self.read_colors()?;

        if !has_backup(&self.backup_dir, "before-config-") {
            save_backup(&self.backup_dir, "before-", &config, &colors)?;
        }

        config[20] = 0;
        config[21] = settings.mode as u8;
        let mut write_colors = false;

        if settings.mode != 0 {
            let control_index = 32 + 2 * settings.mode;
            let speed = settings.speed.min(4);
            let brightness = settings.brightness.min(4);
            config[control_index + 1] = (speed << 4) | brightness;

            if matches!(settings.mode, 9 | 10) {
                config[control_index] = (config[control_index] & 0x7F)
                    | if settings.left { 0x80 } else { 0 };
            }

            if matches!(settings.mode, 2 | 3 | 5 | 7 | 8 | 12 | 13 | 14) {
                if settings.color.as_deref() == Some("random") && settings.mode != 3 {
                    config[control_index] |= 7;
                } else if let Some(value) = settings.color.as_deref() {
                    if let Some([red, green, blue]) = parse_hex(value) {
                        let offset = 8 + 21 * settings.mode;
                        colors[offset] = blue;
                        colors[offset + 1] = green;
                        colors[offset + 2] = red;
                        config[control_index] &= 0xF8;
                        write_colors = true;
                    } else if value != "random" {
                        return Err("Colour must be a six-digit HEX value.".to_owned());
                    }
                }
            }
        }

        let config = if write_colors {
            let (checked, _) = self.write_lighting(&mut config, Some(colors))?;
            self.colors = self.read_colors()?;
            checked
        } else {
            self.write_lighting(&mut config, None)?.0
        };

        Ok(self.state_from_config(&config))
    }

    fn restore(&mut self) -> Result<DeviceState, String> {
        fs::create_dir_all(&self.backup_dir)
            .map_err(|e| format!("Could not access backup folder: {e}"))?;
        let config_path = find_backup(&self.backup_dir, "config-")
            .ok_or_else(|| "No original keyboard backup was found.".to_owned())?;
        let file_name = config_path
            .file_name()
            .and_then(|name| name.to_str())
            .ok_or_else(|| "The keyboard backup filename is invalid.".to_owned())?;
        let colors_name = file_name.replacen("config-", "colors-", 1);
        let colors_path = self.backup_dir.join(colors_name);

        let mut config = fs::read(&config_path)
            .map_err(|e| format!("Could not read keyboard backup: {e}"))?;
        let colors = fs::read(&colors_path)
            .map_err(|e| format!("Could not read keyboard colour backup: {e}"))?;

        if config.len() != DATA_REPORT_LEN
            || colors.len() != DATA_REPORT_LEN
            || config[14] != 0x5A
            || config[15] != 0xA5
        {
            return Err("The keyboard backup is damaged or incomplete.".to_owned());
        }

        let (checked, _) = self.write_lighting(&mut config, Some(colors))?;
        self.colors = self.read_colors()?;
        Ok(self.state_from_config(&checked))
    }

    fn write_lighting(
        &self,
        config: &mut Vec<u8>,
        mut colors: Option<Vec<u8>>,
    ) -> Result<(Vec<u8>, Option<Vec<u8>>), String> {
        config[..6].copy_from_slice(&[0x06, 0x03, 0, 0, 0, 0]);
        self.send_command(&[0x05, 0x01, 0xAA, 0xBB, 0x2F, 0x3E])?;

        if let Some(color_data) = colors.as_mut() {
            color_data[..6].copy_from_slice(&[0x06, 0x08, 0xA8, 0, 0x40, 0]);
            self.data
                .send_feature_report(color_data)
                .map_err(|e| format!("Could not write keyboard colours: {e}"))?;
            thread::sleep(Duration::from_millis(20));
        }

        self.data
            .send_feature_report(config)
            .map_err(|e| format!("Could not write keyboard lighting: {e}"))?;
        thread::sleep(Duration::from_millis(20));

        let checked = self.read_config()?;
        let mode = config[21] as usize;
        let mut positions = vec![20_usize, 21_usize];
        if (1..=14).contains(&mode) {
            positions.push(32 + 2 * mode);
            positions.push(33 + 2 * mode);
        }
        if positions.iter().any(|position| checked[*position] != config[*position]) {
            return Err("The keyboard did not accept the change. Check its connection.".to_owned());
        }

        if let Some(color_data) = colors.as_ref() {
            let read_back = self.read_colors()?;
            if read_back[8..323] != color_data[8..323] {
                return Err("The keyboard did not accept the colour change.".to_owned());
            }
        }

        Ok((checked, colors))
    }
}

fn backup_directory() -> PathBuf {
    dirs::desktop_dir()
        .or_else(dirs::home_dir)
        .unwrap_or_else(std::env::temp_dir)
        .join(BACKUP_FOLDER)
}

fn timestamp() -> String {
    let millis = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis();
    millis.to_string()
}

fn save_backup(
    directory: &PathBuf,
    prefix: &str,
    config: &[u8],
    colors: &[u8],
) -> Result<(), String> {
    fs::create_dir_all(directory).map_err(|e| format!("Could not create backup folder: {e}"))?;
    let stamp = timestamp();
    fs::write(directory.join(format!("{prefix}config-{stamp}.bin")), config)
        .map_err(|e| format!("Could not save keyboard backup: {e}"))?;
    fs::write(directory.join(format!("{prefix}colors-{stamp}.bin")), colors)
        .map_err(|e| format!("Could not save keyboard colour backup: {e}"))?;
    Ok(())
}

fn has_backup(directory: &PathBuf, prefix: &str) -> bool {
    fs::read_dir(directory)
        .map(|entries| {
            entries.flatten().any(|entry| {
                entry.file_name().to_string_lossy().starts_with(prefix)
            })
        })
        .unwrap_or(false)
}

fn find_backup(directory: &PathBuf, prefix: &str) -> Option<PathBuf> {
    let mut entries: Vec<PathBuf> = fs::read_dir(directory)
        .ok()?
        .flatten()
        .map(|entry| entry.path())
        .filter(|path| {
            path.file_name()
                .map(|name| name.to_string_lossy().starts_with(prefix))
                .unwrap_or(false)
        })
        .collect();
    entries.sort();
    entries.into_iter().next()
}

// HID report descriptors are short-item streams. Feature report lengths are
// derived per report ID so the two keyboard interfaces can be found directly.
fn feature_report_lengths(descriptor: &[u8]) -> HashMap<u8, usize> {
    let mut lengths: HashMap<u8, usize> = HashMap::new();
    let mut report_size = 0_usize;
    let mut report_count = 0_usize;
    let mut report_id = 0_u8;
    let mut global_stack: Vec<(usize, usize, u8)> = Vec::new();

    let mut index = 0;
    while index < descriptor.len() {
        let prefix = descriptor[index];
        index += 1;

        if prefix == 0xFE {
            if index + 1 >= descriptor.len() { break; }
            let data_len = descriptor[index] as usize;
            index = (index + 2 + data_len).min(descriptor.len());
            continue;
        }

        let size = match prefix & 0x03 {
            0 => 0,
            1 => 1,
            2 => 2,
            _ => 4,
        };
        if index + size > descriptor.len() { break; }
        let mut value = 0_u32;
        for byte in 0..size {
            value |= (descriptor[index + byte] as u32) << (byte * 8);
        }
        index += size;

        let item_type = (prefix >> 2) & 0x03;
        let tag = prefix >> 4;

        if item_type == 1 {
            match tag {
                7 => report_size = value as usize,
                8 => report_id = value as u8,
                9 => report_count = value as usize,
                10 => global_stack.push((report_size, report_count, report_id)),
                11 => {
                    if let Some((old_size, old_count, old_id)) = global_stack.pop() {
                        report_size = old_size;
                        report_count = old_count;
                        report_id = old_id;
                    }
                }
                _ => {}
            }
        } else if item_type == 0 && tag == 11 {
            *lengths.entry(report_id).or_default() += report_size.saturating_mul(report_count);
        }
    }

    lengths
        .into_iter()
        .map(|(id, bits)| {
            let payload = bits.saturating_add(7) / 8;
            (id, payload + usize::from(id != 0))
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finds_the_keyboard_command_and_data_feature_report_sizes() {
        let descriptor = [
            0x75, 0x08,             // Report size: 8 bits
            0x95, 0x05,             // Report count: 5 bytes
            0x85, 0x05,             // Report ID: 5
            0xB1, 0x02,             // Feature
            0x96, 0x07, 0x04,       // Report count: 1031 bytes
            0x85, 0x06,             // Report ID: 6
            0xB1, 0x02,             // Feature
        ];
        let lengths = feature_report_lengths(&descriptor);
        assert_eq!(lengths.get(&5), Some(&6));
        assert_eq!(lengths.get(&6), Some(&1032));
    }

    #[test]
    fn ignores_non_feature_reports() {
        let descriptor = [0x75, 0x08, 0x95, 0x08, 0x85, 0x02, 0x81, 0x02];
        assert!(feature_report_lengths(&descriptor).is_empty());
    }
}
