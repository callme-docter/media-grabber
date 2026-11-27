//! Media Grabber: a desktop app that downloads videos and music with yt-dlp, no sketchy websites.
#![windows_subsystem = "windows"]

mod engine;
mod formats;
mod job;

use eframe::egui;
use formats::Format;
use job::{Shared, Status};
use std::path::PathBuf;
use std::sync::{Arc, Mutex};

// serde(default) so settings saved by an older version still load instead of resetting.
#[derive(serde::Serialize, serde::Deserialize)]
#[serde(default)]
struct Settings {
    folder: PathBuf,
    format: Format,
    /// The exe the Start menu shortcut was last made for, so it's only redone when the app moves.
    shortcut: Option<PathBuf>,
}

impl Default for Settings {
    fn default() -> Self {
        let home = std::env::var_os("USERPROFILE").map(PathBuf::from).unwrap_or_default();
        Self { folder: home.join("Downloads"), format: Format::Mp4Best, shortcut: None }
    }
}

#[derive(Default)]
struct Engine {
    busy: bool,
    ready: bool,
    message: String,
}

struct App {
    settings: Settings,
    links: String,
    notice: String,
    jobs: Vec<Shared>,
    engine: Arc<Mutex<Engine>>,
    bin: PathBuf,
}

fn main() -> eframe::Result {
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title("Media Grabber")
            .with_inner_size([780.0, 580.0])
            .with_min_inner_size([540.0, 380.0]),
        ..Default::default()
    };
    eframe::run_native("Media Grabber", options, Box::new(|cc| Ok(Box::new(App::new(cc)))))
}

impl App {
    fn new(cc: &eframe::CreationContext) -> Self {
        let mut app = Self {
            settings: cc.storage.and_then(|s| eframe::get_value(s, eframe::APP_KEY)).unwrap_or_default(),
            links: String::new(),
            notice: String::new(),
            jobs: Vec::new(),
            engine: Default::default(),
            bin: engine::bin_dir(),
        };
        if engine::ready(&app.bin) {
            app.engine.lock().unwrap().ready = true;
        } else {
            app.run_engine(cc.egui_ctx.clone(), false);
        }
        // There's no installer, so without this Windows search can't find the app.
        if let (Ok(exe), Some(lnk)) = (std::env::current_exe(), shortcut_path()) {
            if app.settings.shortcut.as_ref() != Some(&exe) || !lnk.is_file() {
                app.settings.shortcut = Some(exe.clone());
                std::thread::spawn(move || make_shortcut(&lnk, &exe));
            }
        }
        app
    }

    /// Installs the engine, or updates yt-dlp, on a background thread.
    fn run_engine(&self, ctx: egui::Context, update: bool) {
        let (state, bin) = (self.engine.clone(), self.bin.clone());
        state.lock().unwrap().busy = true;
        std::thread::spawn(move || {
            let report = |msg: String| {
                state.lock().unwrap().message = msg;
                ctx.request_repaint();
            };
            let result = if update {
                engine::update(&bin, &report)
            } else {
                engine::install(&bin, &report).map(|_| "Engine ready.".into())
            };
            let mut s = state.lock().unwrap();
            s.busy = false;
            s.ready = engine::ready(&bin);
            s.message = result.unwrap_or_else(|e| format!("Engine problem: {e}"));
            ctx.request_repaint();
        });
    }

    fn start_downloads(&mut self, ctx: &egui::Context) {
        let mut not_links = Vec::new();
        for link in self.links.split_whitespace() {
            if !(link.starts_with("https://") || link.starts_with("http://")) {
                not_links.push(link);
                continue;
            }
            let ctx = ctx.clone();
            let job = job::start(link, self.settings.format, &self.settings.folder, &self.bin, move || ctx.request_repaint());
            self.jobs.push(job);
        }
        self.notice = if not_links.is_empty() { String::new() } else { "Left in the box: these aren't links (they must start with https://).".into() };
        self.links = not_links.join("\n");
    }

    fn top(&mut self, ui: &mut egui::Ui, ctx: &egui::Context) {
        let (busy, ready, message) = {
            let e = self.engine.lock().unwrap();
            (e.busy, e.ready, e.message.clone())
        };
        ui.horizontal(|ui| {
            ui.heading("Media Grabber");
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                let label = if ready { "Update engine" } else { "Install engine" };
                if ui.add_enabled(!busy, egui::Button::new(label)).on_hover_text("Gets the newest yt-dlp, which keeps the sites working").clicked() {
                    self.run_engine(ctx.clone(), ready);
                }
                if busy {
                    ui.spinner();
                }
                ui.weak(message);
            });
        });
        ui.add_space(6.0);
        ui.add(
            egui::TextEdit::multiline(&mut self.links)
                .hint_text("Paste links here: YouTube, TikTok, Instagram, X, SoundCloud. One per line for several.")
                .desired_rows(3)
                .desired_width(f32::INFINITY),
        );
        ui.horizontal(|ui| {
            egui::ComboBox::from_id_salt("format").width(190.0).selected_text(self.settings.format.label()).show_ui(ui, |ui| {
                for f in Format::ALL {
                    ui.selectable_value(&mut self.settings.format, f, f.label());
                }
            });
            if ui.button("Folder...").clicked() {
                if let Some(dir) = rfd::FileDialog::new().set_directory(&self.settings.folder).pick_folder() {
                    self.settings.folder = dir;
                }
            }
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                let go = egui::Button::new(egui::RichText::new("  Download  ").strong()).fill(egui::Color32::from_rgb(40, 110, 200));
                if ui.add_enabled(ready && !self.links.trim().is_empty(), go).clicked() {
                    self.start_downloads(ctx);
                }
                ui.add(egui::Label::new(egui::RichText::new(self.settings.folder.display().to_string()).weak()).truncate());
            });
        });
        if !self.notice.is_empty() {
            ui.colored_label(egui::Color32::from_rgb(230, 170, 60), &self.notice);
        }
    }

    fn queue(&mut self, ui: &mut egui::Ui) {
        ui.horizontal(|ui| {
            ui.strong(format!("Downloads ({})", self.jobs.len()));
            if ui.small_button("Clear finished").clicked() {
                self.jobs.retain(|j| j.lock().unwrap().status.active());
            }
        });
        let (mut cancel, mut remove) = (None, None);
        egui::ScrollArea::vertical().auto_shrink(false).show(ui, |ui| {
            for (i, shared) in self.jobs.iter().enumerate().rev() {
                let job = shared.lock().unwrap();
                ui.group(|ui| {
                    ui.set_width(ui.available_width());
                    ui.horizontal(|ui| {
                        let name = if job.title.is_empty() { &job.url } else { &job.title };
                        ui.add(egui::Label::new(egui::RichText::new(name).strong()).truncate());
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            if job.status.active() {
                                if ui.small_button("Cancel").clicked() {
                                    cancel = Some(i);
                                }
                            } else if ui.small_button("Remove").clicked() {
                                remove = Some(i);
                            }
                            ui.weak(job.format.label());
                        });
                    });
                    match &job.status {
                        Status::Starting => {
                            ui.add(egui::ProgressBar::new(0.0).animate(true).text("Starting..."));
                        }
                        Status::Downloading { percent, speed, eta } => {
                            let text = format!("{percent:.0}%   {speed}   {eta} left");
                            ui.add(egui::ProgressBar::new(percent / 100.0).text(text));
                        }
                        Status::Converting => {
                            ui.add(egui::ProgressBar::new(1.0).animate(true).text("Converting..."));
                        }
                        Status::Done(path) => {
                            ui.horizontal(|ui| {
                                ui.colored_label(egui::Color32::from_rgb(90, 190, 110), "Saved");
                                ui.add(egui::Label::new(path.file_name().unwrap_or_default().to_string_lossy()).truncate());
                                if ui.small_button("Show in folder").clicked() {
                                    show_in_folder(path);
                                }
                            });
                        }
                        Status::Failed(e) => {
                            ui.colored_label(egui::Color32::from_rgb(230, 90, 80), e);
                        }
                        Status::Cancelled => {
                            ui.weak("Cancelled");
                        }
                    }
                });
            }
        });
        if let Some(i) = cancel {
            job::cancel(&self.jobs[i]);
        }
        if let Some(i) = remove {
            self.jobs.remove(i);
        }
    }
}

fn shortcut_path() -> Option<PathBuf> {
    let appdata = PathBuf::from(std::env::var_os("APPDATA")?);
    Some(appdata.join(r"Microsoft\Windows\Start Menu\Programs\Media Grabber.lnk"))
}

/// Writes (or repoints) the Start menu shortcut through Windows' own WScript.Shell.
/// A failure just means no shortcut; the next launch tries again since the .lnk is missing.
fn make_shortcut(lnk: &std::path::Path, exe: &std::path::Path) {
    let dir = exe.parent().unwrap_or(exe);
    let script = format!(
        "$s = (New-Object -ComObject WScript.Shell).CreateShortcut({}); $s.TargetPath = {}; $s.WorkingDirectory = {}; $s.Description = 'Download videos and music'; $s.Save()",
        ps_quote(lnk),
        ps_quote(exe),
        ps_quote(dir)
    );
    let mut cmd = std::process::Command::new("powershell");
    cmd.args(["-NoProfile", "-NonInteractive", "-Command", &script]);
    engine::hide_window(&mut cmd);
    let _ = cmd.status();
}

/// A PowerShell single-quoted string: nothing inside is expanded, and ' is doubled.
fn ps_quote(path: &std::path::Path) -> String {
    format!("'{}'", path.display().to_string().replace('\'', "''"))
}

fn show_in_folder(path: &std::path::Path) {
    use std::os::windows::process::CommandExt;
    let arg = if path.is_file() { format!("/select,\"{}\"", path.display()) } else { format!("\"{}\"", path.display()) };
    let _ = std::process::Command::new("explorer").raw_arg(arg).spawn();
}

impl eframe::App for App {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        egui::CentralPanel::default().show(ui, |ui| {
            self.top(ui, &ctx);
            ui.separator();
            self.queue(ui);
        });
    }

    fn save(&mut self, storage: &mut dyn eframe::Storage) {
        eframe::set_value(storage, eframe::APP_KEY, &self.settings);
    }
}

// Closing the window must not leave hidden downloads running.
impl Drop for App {
    fn drop(&mut self) {
        self.jobs.iter().for_each(job::cancel);
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn quotes_paths_for_powershell() {
        let q = super::ps_quote(std::path::Path::new(r"C:\Users\O'Neil\$x\Media Grabber.exe"));
        assert_eq!(q, r"'C:\Users\O''Neil\$x\Media Grabber.exe'");
    }
}
