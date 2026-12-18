#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use eframe::egui;
use serde::{Deserialize, Serialize};
use std::{
    fs,
    path::PathBuf,
    time::{Duration, Instant},
};

#[cfg(windows)]
use std::sync::mpsc::Receiver;

#[cfg(windows)]
enum TrayAction {
    Show,
    Exit,
}

// The named mutex guarantees one process per signed-in Windows session.
// The named event lets a second launch ask the existing process to show its window.
#[cfg(windows)]
struct WindowsInstanceGuard {
    mutex: windows_sys::Win32::Foundation::HANDLE,
    activation_event: windows_sys::Win32::Foundation::HANDLE,
}

#[cfg(windows)]
impl WindowsInstanceGuard {
    fn activation_requested(&self) -> bool {
        use windows_sys::Win32::System::Threading::{WaitForSingleObject, WAIT_OBJECT_0};
        unsafe { WaitForSingleObject(self.activation_event, 0) == WAIT_OBJECT_0 }
    }
}

#[cfg(windows)]
impl Drop for WindowsInstanceGuard {
    fn drop(&mut self) {
        use windows_sys::Win32::Foundation::CloseHandle;
        unsafe {
            CloseHandle(self.activation_event);
            CloseHandle(self.mutex);
        }
    }
}

const COFFEE_URL: &str = "https://buymeacoffee.com/akextensions";
const APP_DATA_FOLDER: &str = "HourlyTodo";
const APP_DATA_FILE: &str = "tasks.json";

#[derive(Clone, Serialize, Deserialize)]
struct Task {
    text: String,
    done: bool,
}

#[derive(Clone, Serialize, Deserialize)]
#[serde(default)]
struct Settings {
    reminder_interval_minutes: u32,
    snooze_minutes: u32,
    font_size: u32,
    close_to_tray: bool,
    start_with_windows: bool,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            reminder_interval_minutes: 60,
            snooze_minutes: 15,
            font_size: 16,
            close_to_tray: true,
            start_with_windows: false,
        }
    }
}

#[derive(Serialize, Deserialize, Default)]
struct SavedData {
    tasks: Vec<Task>,
    #[serde(default)]
    settings: Settings,
}

struct HourlyTodoApp {
    tasks: Vec<Task>,
    settings: Settings,
    new_task: String,
    show_completed: bool,
    show_settings: bool,
    last_reminder: Instant,
    snooze_until: Option<Instant>,
    reminder_open: bool,
    storage_path: PathBuf,
    status: String,
    exit_requested: bool,
    #[cfg(windows)]
    _tray_icon: Option<tray_icon::TrayIcon>,
    #[cfg(windows)]
    tray_actions: Receiver<TrayAction>,
    #[cfg(windows)]
    _instance_guard: WindowsInstanceGuard,
}

impl HourlyTodoApp {
    fn storage_path() -> PathBuf {
        let base = dirs::data_local_dir().unwrap_or_else(|| std::env::current_dir().unwrap_or_default());
        base.join(APP_DATA_FOLDER).join(APP_DATA_FILE)
    }

    fn load() -> (Vec<Task>, Settings, PathBuf) {
        let path = Self::storage_path();
        let saved = fs::read_to_string(&path)
            .ok()
            .and_then(|contents| serde_json::from_str::<SavedData>(&contents).ok())
            .unwrap_or_default();
        let mut settings = saved.settings;

        // The registry is the source of truth for this Windows-only setting.
        #[cfg(windows)]
        {
            settings.start_with_windows = windows_startup_enabled();
        }

        (saved.tasks, settings, path)
    }

    fn new(
        cc: &eframe::CreationContext<'_>,
        #[cfg(windows)] instance_guard: WindowsInstanceGuard,
    ) -> Self {
        let (tasks, settings, storage_path) = Self::load();
        apply_font_size(&cc.egui_ctx, settings.font_size);

        // Keep the GUI timer ticking even when the main window is hidden in the tray.
        // egui's Context is thread-safe and request_repaint wakes the native event loop.
        let repaint_ctx = cc.egui_ctx.clone();
        std::thread::spawn(move || loop {
            std::thread::sleep(Duration::from_secs(1));
            repaint_ctx.request_repaint();
        });

        #[cfg(windows)]
        let tray_actions = {
            use tray_icon::{menu::MenuEvent, MouseButton, TrayIconEvent};
            let (sender, receiver) = std::sync::mpsc::channel::<TrayAction>();

            // Wake egui from the callback instead of depending on polling while hidden.
            let click_sender = sender.clone();
            let click_ctx = cc.egui_ctx.clone();
            TrayIconEvent::set_event_handler(Some(move |event| {
                if matches!(
                    event,
                    TrayIconEvent::Click { button: MouseButton::Left, .. }
                        | TrayIconEvent::DoubleClick { button: MouseButton::Left, .. }
                ) {
                    let _ = click_sender.send(TrayAction::Show);
                    click_ctx.request_repaint();
                }
            }));

            let menu_ctx = cc.egui_ctx.clone();
            MenuEvent::set_event_handler(Some(move |event| {
                let action = match event.id.as_ref() {
                    "open" => TrayAction::Show,
                    "exit" => TrayAction::Exit,
                    _ => return,
                };
                let _ = sender.send(action);
                menu_ctx.request_repaint();
            }));

            receiver
        };

        #[cfg(windows)]
        let (tray_icon, status) = match create_tray_icon() {
            Ok(icon) => (Some(icon), "Ready".to_string()),
            Err(error) => {
                // Do not leave a startup-hidden app invisible if Windows rejects the tray icon.
                cc.egui_ctx.send_viewport_cmd(egui::ViewportCommand::Visible(true));
                (None, format!("System tray unavailable: {error}"))
            }
        };
        #[cfg(not(windows))]
        let status = "Ready".to_string();

        Self {
            tasks,
            settings,
            new_task: String::new(),
            show_completed: true,
            show_settings: false,
            last_reminder: Instant::now(),
            snooze_until: None,
            reminder_open: false,
            storage_path,
            status,
            exit_requested: false,
            #[cfg(windows)]
            _tray_icon: tray_icon,
            #[cfg(windows)]
            tray_actions,
            #[cfg(windows)]
            _instance_guard: instance_guard,
        }
    }

    fn save(&mut self) {
        if let Some(parent) = self.storage_path.parent() {
            if let Err(error) = fs::create_dir_all(parent) {
                self.status = format!("Could not create the data folder: {error}");
                return;
            }
        }

        let data = SavedData {
            tasks: self.tasks.clone(),
            settings: self.settings.clone(),
        };
        self.status = match serde_json::to_string_pretty(&data) {
            Ok(json) => match fs::write(&self.storage_path, json) {
                Ok(()) => "Saved".to_string(),
                Err(error) => format!("Could not save data: {error}"),
            },
            Err(error) => format!("Could not serialize data: {error}"),
        };
    }

    fn pending_count(&self) -> usize {
        self.tasks.iter().filter(|task| !task.done).count()
    }

    fn reminder_interval(&self) -> Duration {
        Duration::from_secs(u64::from(self.settings.reminder_interval_minutes) * 60)
    }

    fn snooze_interval(&self) -> Duration {
        Duration::from_secs(u64::from(self.settings.snooze_minutes) * 60)
    }

    fn show_window(&mut self, ctx: &egui::Context) {
        ctx.send_viewport_cmd(egui::ViewportCommand::Visible(true));
        ctx.send_viewport_cmd(egui::ViewportCommand::Minimized(false));
        ctx.send_viewport_cmd(egui::ViewportCommand::Focus);
    }

    fn request_exit(&mut self, ctx: &egui::Context) {
        self.exit_requested = true;
        ctx.send_viewport_cmd(egui::ViewportCommand::Close);
    }

    fn set_startup_setting(&mut self, enabled: bool) {
        #[cfg(windows)]
        {
            match set_windows_startup(enabled) {
                Ok(()) => {
                    self.settings.start_with_windows = enabled;
                    self.save();
                }
                Err(error) => {
                    self.status = format!("Could not update Windows startup: {error}");
                }
            }
        }
        #[cfg(not(windows))]
        {
            let _ = enabled;
            self.status = "Windows startup is available in the Windows version.".into();
        }
    }

    fn draw_tasks_page(&mut self, ui: &mut egui::Ui) {
        ui.add_space(8.0);
        ui.horizontal(|ui| {
            let response = ui.add(
                egui::TextEdit::singleline(&mut self.new_task)
                    .hint_text("What do you need to do?")
                    .desired_width(f32::INFINITY),
            );
            let add_clicked = ui.button("＋ Add task").clicked()
                || (response.lost_focus() && ui.input(|input| input.key_pressed(egui::Key::Enter)));
            if add_clicked && !self.new_task.trim().is_empty() {
                let had_pending_tasks = self.pending_count() > 0;
                self.tasks.push(Task {
                    text: self.new_task.trim().to_string(),
                    done: false,
                });
                if !had_pending_tasks {
                    self.last_reminder = Instant::now();
                    self.snooze_until = None;
                }
                self.new_task.clear();
                self.save();
            }
        });

        ui.add_space(12.0);
        ui.horizontal(|ui| {
            ui.heading(format!("{} pending", self.pending_count()));
            ui.separator();
            ui.checkbox(&mut self.show_completed, "Show completed");
            if ui.button("Save").clicked() {
                self.save();
            }
        });
        ui.separator();

        let mut changed = false;
        let mut delete_at: Option<usize> = None;
        egui::ScrollArea::vertical().show(ui, |ui| {
            if self.tasks.is_empty() {
                ui.add_space(28.0);
                ui.vertical_centered(|ui| {
                    ui.label(egui::RichText::new("Your list is clear.").size(20.0).strong());
                    ui.label("Add a task above and Hourly To-Do will remind you about it.");
                });
            }

            for (index, task) in self.tasks.iter_mut().enumerate() {
                if !self.show_completed && task.done {
                    continue;
                }
                ui.horizontal(|ui| {
                    if ui.checkbox(&mut task.done, "").changed() {
                        changed = true;
                    }
                    let label = egui::RichText::new(&task.text);
                    if task.done {
                        ui.label(label.strikethrough().color(egui::Color32::GRAY));
                    } else {
                        ui.label(label);
                    }
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if ui.small_button("Delete").clicked() {
                            delete_at = Some(index);
                        }
                    });
                });
                ui.separator();
            }
        });

        if let Some(index) = delete_at {
            self.tasks.remove(index);
            changed = true;
        }
        if changed {
            self.save();
        }

        ui.add_space(8.0);
        ui.horizontal(|ui| {
            if ui.button(format!("Snooze {} min", self.settings.snooze_minutes)).clicked() {
                self.snooze_until = Some(Instant::now() + self.snooze_interval());
                self.reminder_open = false;
                self.status = format!("Reminder snoozed for {} minutes", self.settings.snooze_minutes);
            }
            if ui.button("Dismiss reminder").clicked() {
                self.reminder_open = false;
                self.last_reminder = Instant::now();
                self.snooze_until = None;
            }
            if ui.button("☕ Buy me a coffee").clicked() {
                match webbrowser::open(COFFEE_URL) {
                    Ok(()) => self.status = "Thanks for supporting the project!".into(),
                    Err(error) => self.status = format!("Could not open the support link: {error}"),
                }
            }
        });
    }

    fn draw_settings_page(&mut self, ui: &mut egui::Ui, ctx: &egui::Context) {
        ui.add_space(10.0);
        ui.heading("Reminder settings");
        ui.label("Choose how often Hourly To-Do should bring your pending tasks back to your attention.");
        ui.add_space(14.0);

        let mut interval = self.settings.reminder_interval_minutes as f32;
        ui.label(egui::RichText::new(format!("Reminder interval: {}", format_duration(self.settings.reminder_interval_minutes))).strong());
        if ui.add(egui::Slider::new(&mut interval, 5.0..=240.0).step_by(5.0).text("minutes")).changed() {
            self.settings.reminder_interval_minutes = interval.round() as u32;
            self.last_reminder = Instant::now();
            self.snooze_until = None;
            self.save();
        }

        ui.add_space(12.0);
        let mut snooze = self.settings.snooze_minutes as f32;
        ui.label(egui::RichText::new(format!("Snooze duration: {}", format_duration(self.settings.snooze_minutes))).strong());
        if ui.add(egui::Slider::new(&mut snooze, 5.0..=120.0).step_by(5.0).text("minutes")).changed() {
            self.settings.snooze_minutes = snooze.round() as u32;
            self.save();
        }

        ui.add_space(12.0);
        let mut font_size = self.settings.font_size as f32;
        ui.label(egui::RichText::new(format!("Text size: {} pt", self.settings.font_size)).strong());
        if ui.add(egui::Slider::new(&mut font_size, 12.0..=28.0).step_by(1.0).text("size")).changed() {
            self.settings.font_size = font_size.round() as u32;
            apply_font_size(ctx, self.settings.font_size);
            self.save();
        }

        ui.add_space(16.0);
        ui.separator();
        ui.heading("Windows behavior");

        let mut close_to_tray = self.settings.close_to_tray;
        if ui.checkbox(&mut close_to_tray, "Keep running in the system tray when I click X").changed() {
            self.settings.close_to_tray = close_to_tray;
            self.save();
        }
        ui.label("When this is enabled, the X button hides the window. The app keeps running and can still remind you.");

        let mut startup = self.settings.start_with_windows;
        if ui.checkbox(&mut startup, "Start Hourly To-Do when I sign in to Windows").changed() {
            self.set_startup_setting(startup);
        }
        ui.label("When enabled, the app starts quietly in the system tray after you sign in.");

        ui.add_space(16.0);
        ui.separator();
        ui.horizontal(|ui| {
            if ui.button("Save settings").clicked() {
                self.save();
            }
            if ui.button("Exit Hourly To-Do").clicked() {
                self.request_exit(ctx);
            }
        });
        ui.label("Important: choosing Exit stops reminders. Keep the app in the tray if you want reminders to continue.");
    }
}

impl eframe::App for HourlyTodoApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        apply_font_size(ctx, self.settings.font_size);

        // The X button hides the window instead of ending the process by default.
        if ctx.input(|input| input.viewport().close_requested()) && !self.exit_requested {
            if self.settings.close_to_tray {
                ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
                ctx.send_viewport_cmd(egui::ViewportCommand::Visible(false));
                self.status = "Hourly To-Do is still running in the system tray.".into();
            }
        }

        #[cfg(windows)]
        {
            // A second launch (for example, from the Start menu) signals this
            // process instead of creating another copy.
            if self._instance_guard.activation_requested() {
                self.show_window(ctx);
            }

            while let Ok(action) = self.tray_actions.try_recv() {
                match action {
                    TrayAction::Show => self.show_window(ctx),
                    TrayAction::Exit => self.request_exit(ctx),
                }
            }
        }

        let now = Instant::now();
        let interval_due = now.duration_since(self.last_reminder) >= self.reminder_interval();
        let snooze_due = self.snooze_until.map(|until| now >= until).unwrap_or(false);
        if interval_due || snooze_due {
            self.last_reminder = now;
            self.snooze_until = None;
            if self.pending_count() > 0 {
                self.reminder_open = true;
                self.show_window(ctx);
            }
        }
        ctx.request_repaint_after(Duration::from_secs(1));

        egui::TopBottomPanel::top("header").show(ctx, |ui| {
            ui.horizontal(|ui| {
                ui.heading("Hourly To-Do");
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    ui.label(format!("Reminder: every {}", format_duration(self.settings.reminder_interval_minutes)));
                });
            });
            ui.horizontal(|ui| {
                if ui.selectable_label(!self.show_settings, "Tasks").clicked() {
                    self.show_settings = false;
                }
                if ui.selectable_label(self.show_settings, "Settings").clicked() {
                    self.show_settings = true;
                }
            });
        });

        egui::CentralPanel::default().show(ctx, |ui| {
            if self.show_settings {
                self.draw_settings_page(ui, ctx);
            } else {
                self.draw_tasks_page(ui);
            }
            ui.add_space(12.0);
            ui.separator();
            ui.label(egui::RichText::new(&self.status).small().color(egui::Color32::GRAY));
            ui.label(egui::RichText::new("Tasks and settings are stored locally on this PC.").small());
        });

        if self.reminder_open && self.pending_count() > 0 {
            egui::Window::new("Your pending tasks")
                .collapsible(false)
                .resizable(true)
                .default_width(440.0)
                .show(ctx, |ui| {
                    ui.label("These tasks are still waiting for you:");
                    ui.separator();
                    for task in self.tasks.iter().filter(|task| !task.done) {
                        ui.label(format!("• {}", task.text));
                    }
                    ui.add_space(10.0);
                    ui.horizontal(|ui| {
                        if ui.button(format!("Snooze {} minutes", self.settings.snooze_minutes)).clicked() {
                            self.snooze_until = Some(Instant::now() + self.snooze_interval());
                            self.reminder_open = false;
                        }
                        if ui.button("Dismiss").clicked() {
                            self.reminder_open = false;
                            self.last_reminder = Instant::now();
                        }
                    });
                });
        } else if self.pending_count() == 0 {
            self.reminder_open = false;
        }
    }
}

fn apply_font_size(ctx: &egui::Context, size: u32) {
    let mut style = egui::Style::default();
    let scale = size as f32 / 16.0;
    for font_id in style.text_styles.values_mut() {
        font_id.size *= scale;
    }
    style.spacing.item_spacing = egui::vec2(10.0, 9.0);
    style.spacing.button_padding = egui::vec2(12.0, 7.0);
    ctx.set_style(style);
}

fn format_duration(minutes: u32) -> String {
    if minutes >= 60 && minutes % 60 == 0 {
        let hours = minutes / 60;
        if hours == 1 { "1 hour".into() } else { format!("{hours} hours") }
    } else {
        format!("{minutes} minutes")
    }
}

#[cfg(windows)]
fn create_tray_icon() -> Result<tray_icon::TrayIcon, String> {
    use tray_icon::{menu::{Menu, MenuItem}, Icon, TrayIconBuilder};

    let icon_data = eframe::icon_data::from_png_bytes(include_bytes!("../assets/app_icon.png"))
        .map_err(|error| format!("Could not load app icon: {error}"))?;
    let icon = Icon::from_rgba(icon_data.rgba, icon_data.width, icon_data.height)
        .map_err(|error| format!("Could not create tray icon: {error}"))?;

    let open_item = MenuItem::with_id("open", "Open Hourly To-Do", true, None);
    let exit_item = MenuItem::with_id("exit", "Exit", true, None);
    let menu = Menu::new();
    menu.append(&open_item).map_err(|error| error.to_string())?;
    menu.append(&exit_item).map_err(|error| error.to_string())?;

    TrayIconBuilder::new()
        .with_menu(Box::new(menu))
        .with_tooltip("Hourly To-Do — reminders are active")
        .with_icon(icon)
        .build()
        .map_err(|error| error.to_string())
}

#[cfg(windows)]
fn windows_startup_enabled() -> bool {
    use winreg::{enums::HKEY_CURRENT_USER, RegKey};
    let hkcu = RegKey::predef(HKEY_CURRENT_USER);
    hkcu.open_subkey("Software\\Microsoft\\Windows\\CurrentVersion\\Run")
        .and_then(|key| key.get_value::<String, _>("HourlyToDo"))
        .is_ok()
}

#[cfg(windows)]
fn set_windows_startup(enabled: bool) -> Result<(), String> {
    use winreg::{enums::HKEY_CURRENT_USER, RegKey};
    let hkcu = RegKey::predef(HKEY_CURRENT_USER);
    let (key, _) = hkcu
        .create_subkey("Software\\Microsoft\\Windows\\CurrentVersion\\Run")
        .map_err(|error| error.to_string())?;

    if enabled {
        let exe = std::env::current_exe().map_err(|error| error.to_string())?;
        let command = format!("\"{}\" --background", exe.display());
        key.set_value("HourlyToDo", &command).map_err(|error| error.to_string())
    } else {
        match key.delete_value("HourlyToDo") {
            Ok(()) => Ok(()),
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(()),
            Err(error) => Err(error.to_string()),
        }
    }
}

#[cfg(windows)]
fn acquire_single_instance() -> Result<Option<WindowsInstanceGuard>, String> {
    use std::{ffi::OsStr, os::windows::ffi::OsStrExt, ptr::null};
    use windows_sys::Win32::{
        Foundation::{CloseHandle, GetLastError, ERROR_ALREADY_EXISTS},
        System::Threading::{CreateEventW, CreateMutexW, SetEvent},
    };

    const MUTEX_NAME: &str = "Local\\HourlyTodo.SingleInstance.Mutex";
    const EVENT_NAME: &str = "Local\\HourlyTodo.SingleInstance.Activate";
    let mutex_name: Vec<u16> = OsStr::new(MUTEX_NAME).encode_wide().chain(Some(0)).collect();
    let event_name: Vec<u16> = OsStr::new(EVENT_NAME).encode_wide().chain(Some(0)).collect();

    unsafe {
        // Create/open the event first. Both the original and any simultaneous
        // second launch can then use the same event handle.
        let activation_event = CreateEventW(null(), 0, 0, event_name.as_ptr());
        if activation_event.is_null() {
            return Err("Windows could not create the app activation event".into());
        }

        let mutex = CreateMutexW(null(), 0, mutex_name.as_ptr());
        if mutex.is_null() {
            CloseHandle(activation_event);
            return Err("Windows could not create the single-instance mutex".into());
        }

        if GetLastError() == ERROR_ALREADY_EXISTS {
            SetEvent(activation_event);
            CloseHandle(activation_event);
            CloseHandle(mutex);
            return Ok(None);
        }

        Ok(Some(WindowsInstanceGuard { mutex, activation_event }))
    }
}

fn main() -> eframe::Result<()> {
    #[cfg(windows)]
    let instance_guard = match acquire_single_instance() {
        Ok(Some(guard)) => guard,
        Ok(None) => return Ok(()),
        Err(error) => {
            eprintln!("Single-instance protection could not start: {error}");
            std::process::exit(1);
        }
    };

    let start_hidden = std::env::args().any(|argument| argument == "--background");
    let icon = eframe::icon_data::from_png_bytes(include_bytes!("../assets/app_icon.png"))
        .expect("The bundled application icon must be a valid PNG");

    let mut viewport = egui::ViewportBuilder::default()
        .with_inner_size([820.0, 660.0])
        .with_min_inner_size([580.0, 460.0])
        .with_title("Hourly To-Do")
        .with_icon(icon);
    if start_hidden {
        viewport = viewport.with_visible(false);
    }

    let options = eframe::NativeOptions {
        viewport,
        ..Default::default()
    };

    eframe::run_native(
        "Hourly To-Do",
        options,
        Box::new(move |cc| {
            #[cfg(windows)]
            {
                Ok(Box::new(HourlyTodoApp::new(cc, instance_guard)))
            }
            #[cfg(not(windows))]
            {
                Ok(Box::new(HourlyTodoApp::new(cc)))
            }
        }),
    )
}
