use eframe::egui;
use serde::{Deserialize, Serialize};
use std::{
    fs,
    path::PathBuf,
    time::{Duration, Instant},
};

const COFFEE_URL: &str = "https://buymeacoffee.com/akextensions";
const REMINDER_INTERVAL: Duration = Duration::from_secs(60 * 60);
const SNOOZE_INTERVAL: Duration = Duration::from_secs(15 * 60);

#[derive(Clone, Serialize, Deserialize)]
struct Task {
    text: String,
    done: bool,
}

#[derive(Serialize, Deserialize, Default)]
struct SavedData {
    tasks: Vec<Task>,
}

struct HourlyTodoApp {
    tasks: Vec<Task>,
    new_task: String,
    show_completed: bool,
    last_reminder: Instant,
    snooze_until: Option<Instant>,
    reminder_open: bool,
    storage_path: PathBuf,
    status: String,
}

impl HourlyTodoApp {
    fn storage_path() -> PathBuf {
        let base = dirs::data_local_dir()
            .unwrap_or_else(|| std::env::current_dir().unwrap_or_default());
        base.join("HourlyTodo").join("tasks.json")
    }

    fn load() -> (Vec<Task>, PathBuf) {
        let path = Self::storage_path();
        let tasks = fs::read_to_string(&path)
            .ok()
            .and_then(|s| serde_json::from_str::<SavedData>(&s).ok())
            .map(|d| d.tasks)
            .unwrap_or_default();
        (tasks, path)
    }

    fn save(&mut self) {
        if let Some(parent) = self.storage_path.parent() {
            let _ = fs::create_dir_all(parent);
        }
        let data = SavedData { tasks: self.tasks.clone() };
        self.status = match serde_json::to_string_pretty(&data) {
            Ok(json) => match fs::write(&self.storage_path, json) {
                Ok(_) => "Saved".to_string(),
                Err(e) => format!("Could not save tasks: {e}"),
            },
            Err(e) => format!("Could not serialize tasks: {e}"),
        };
    }

    fn pending_count(&self) -> usize {
        self.tasks.iter().filter(|t| !t.done).count()
    }

    fn open_reminder(&mut self, ctx: &egui::Context) {
        if self.pending_count() > 0 {
            self.reminder_open = true;
            ctx.send_viewport_cmd(egui::ViewportCommand::Visible(true));
            ctx.send_viewport_cmd(egui::ViewportCommand::Minimized(false));
            ctx.send_viewport_cmd(egui::ViewportCommand::Focus);
        }
    }
}

impl Default for HourlyTodoApp {
    fn default() -> Self {
        let (tasks, storage_path) = Self::load();
        Self {
            tasks,
            new_task: String::new(),
            show_completed: true,
            last_reminder: Instant::now(),
            snooze_until: None,
            reminder_open: false,
            storage_path,
            status: "Ready".into(),
        }
    }
}

impl eframe::App for HourlyTodoApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        let now = Instant::now();
        let due = self.snooze_until.map(|t| now >= t).unwrap_or(false)
            || (self.snooze_until.is_none() && now.duration_since(self.last_reminder) >= REMINDER_INTERVAL);
        if due {
            self.open_reminder(ctx);
            self.last_reminder = now;
            self.snooze_until = None;
        }
        ctx.request_repaint_after(Duration::from_secs(1));

        egui::TopBottomPanel::top("top").show(ctx, |ui| {
            ui.horizontal(|ui| {
                ui.heading("Hourly To-Do");
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    ui.label("Reminders: every 60 minutes");
                });
            });
        });

        egui::CentralPanel::default().show(ctx, |ui| {
            ui.add_space(8.0);
            ui.horizontal(|ui| {
                let response = ui.add(
                    egui::TextEdit::singleline(&mut self.new_task)
                        .hint_text("Add a task…")
                        .desired_width(f32::INFINITY),
                );
                let add = ui.button("＋ Add task").clicked()
                    || (response.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)));
                if add && !self.new_task.trim().is_empty() {
                    self.tasks.push(Task { text: self.new_task.trim().to_string(), done: false });
                    self.new_task.clear();
                    self.save();
                }
            });
            ui.add_space(10.0);
            ui.horizontal(|ui| {
                ui.label(format!("{} pending", self.pending_count()));
                ui.separator();
                ui.checkbox(&mut self.show_completed, "Show completed");
                if ui.button("Save").clicked() { self.save(); }
            });
            ui.separator();

            let mut changed = false;
            let mut delete_at: Option<usize> = None;
            egui::ScrollArea::vertical().show(ui, |ui| {
                for (index, task) in self.tasks.iter_mut().enumerate() {
                    if !self.show_completed && task.done { continue; }
                    ui.horizontal(|ui| {
                        if ui.checkbox(&mut task.done, "").changed() { changed = true; }
                        if task.done {
                            ui.label(egui::RichText::new(&task.text).strikethrough().color(egui::Color32::GRAY));
                        } else {
                            ui.label(&task.text);
                        }
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            if ui.small_button("Delete").clicked() { delete_at = Some(index); }
                        });
                    });
                    ui.separator();
                }
            });
            if let Some(i) = delete_at { self.tasks.remove(i); changed = true; }
            if changed { self.save(); }

            ui.add_space(8.0);
            ui.horizontal(|ui| {
                if ui.button("Snooze 15 minutes").clicked() {
                    self.snooze_until = Some(Instant::now() + SNOOZE_INTERVAL);
                    self.reminder_open = false;
                    self.status = "Reminder snoozed for 15 minutes".into();
                }
                if ui.button("Dismiss reminder").clicked() {
                    self.reminder_open = false;
                    self.last_reminder = Instant::now();
                }
                if ui.button("☕ Buy me a coffee").clicked() {
                    let _ = webbrowser_fallback_open(COFFEE_URL);
                }
            });
            ui.label(egui::RichText::new(&self.status).small().color(egui::Color32::GRAY));
            ui.label(egui::RichText::new("Tasks are stored locally on this PC. Keep the app running (minimized is fine) for hourly reminders.").small());
        });

        if self.reminder_open {
            egui::Window::new("Your pending tasks")
                .collapsible(false)
                .resizable(true)
                .default_width(420.0)
                .show(ctx, |ui| {
                    ui.label("Here are the tasks you haven't completed yet:");
                    ui.separator();
                    for task in self.tasks.iter().filter(|t| !t.done) {
                        ui.label(format!("• {}", task.text));
                    }
                    ui.add_space(8.0);
                    ui.horizontal(|ui| {
                        if ui.button("Snooze 15 minutes").clicked() {
                            self.snooze_until = Some(Instant::now() + SNOOZE_INTERVAL);
                            self.reminder_open = false;
                        }
                        if ui.button("Close").clicked() {
                            self.reminder_open = false;
                            self.last_reminder = Instant::now();
                        }
                    });
                });
        }
    }
}

fn webbrowser_fallback_open(url: &str) -> std::io::Result<()> {
    #[cfg(target_os = "windows")]
    { std::process::Command::new("cmd").args(["/C", "start", "", url]).spawn().map(|_| ()) }
    #[cfg(target_os = "macos")]
    { std::process::Command::new("open").arg(url).spawn().map(|_| ()) }
    #[cfg(all(unix, not(target_os = "macos")))]
    { std::process::Command::new("xdg-open").arg(url).spawn().map(|_| ()) }
}

fn main() -> eframe::Result<()> {
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_inner_size([760.0, 600.0])
            .with_min_inner_size([520.0, 420.0])
            .with_title("Hourly To-Do"),
        ..Default::default()
    };
    eframe::run_native(
        "Hourly To-Do",
        options,
        Box::new(|_cc| Ok(Box::new(HourlyTodoApp::default()))),
    )
}
