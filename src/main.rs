#![windows_subsystem = "windows"]
mod config;
mod tools_dl;
mod worker;
use config::{exe_dir, AppSettings};
use eframe::egui;
use std::path::PathBuf;
use std::sync::mpsc::{self, Receiver, Sender};
use worker::WorkerMsg;
#[derive(PartialEq, Clone, Copy)]
enum InputMode { SingleFile, MultipleFiles, Directory }
struct PapyrusApp {
    settings: AppSettings,
    mode: InputMode,
    selected_inputs: Vec<PathBuf>,
    log_lines: Vec<String>,
    busy: bool,
    status: String,
    tx: Sender<WorkerMsg>,
    rx: Receiver<WorkerMsg>,
}
impl PapyrusApp {
    fn new() -> Self {
        let (tx, rx) = mpsc::channel();
        Self { settings: AppSettings::load(), mode: InputMode::SingleFile, selected_inputs: Vec::new(), log_lines: vec!["Starfield Papyrus Tool v2.0.0 ready.".into()], busy: false, status: "Ready".into(), tx, rx }
    }
    fn pump_messages(&mut self) {
        while let Ok(msg) = self.rx.try_recv() {
            match msg {
                WorkerMsg::Log(line) => self.log_lines.push(line),
                WorkerMsg::ToolsDownloaded { champollion, caprica } => {
                    if let Some(ch) = champollion { self.settings.champollion_path = ch; }
                    if let Some(ca) = caprica { self.settings.compiler_path = ca; self.settings.compiler_type = "caprica".into(); }
                    self.settings.save();
                }
                WorkerMsg::Finished(summary) => { self.busy = false; self.status = summary.clone(); self.log_lines.push(summary); }
            }
        }
    }
    fn resolve_out_dir(&self) -> PathBuf {
        if self.settings.last_output_dir.is_empty() { self.selected_inputs[0].parent().map(|p| p.to_path_buf()).unwrap_or_else(exe_dir) }
        else { PathBuf::from(&self.settings.last_output_dir) }
    }
}
impl eframe::App for PapyrusApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        self.pump_messages();
        if self.busy { ctx.request_repaint_after(std::time::Duration::from_millis(80)); }
        let mut style = (*ctx.style()).clone();
        style.spacing.item_spacing = egui::vec2(8.0, 7.0);
        style.spacing.button_padding = egui::vec2(12.0, 5.0);
        ctx.set_style(style);
        egui::CentralPanel::default().frame(egui::Frame::central_panel(&ctx.style()).inner_margin(14.0)).show(ctx, |ui| {
            ui.horizontal(|ui| {
                ui.heading(egui::RichText::new("Starfield Papyrus Tool").size(20.0).strong());
                ui.label(egui::RichText::new("v2.0.0").weak());
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    let c = if self.busy { egui::Color32::from_rgb(240, 180, 60) } else if self.status.starts_with("Error") || self.status.contains("warnings") { egui::Color32::from_rgb(235, 110, 90) } else { egui::Color32::from_rgb(110, 210, 140) };
                    ui.label(egui::RichText::new(&self.status).color(c).strong());
                });
            });
            ui.add_space(6.0);
            let fw = (ui.available_width() - 225.0).max(320.0);
            egui::Frame::group(ui.style()).inner_margin(10.0).show(ui, |ui| { ui.set_min_width(ui.available_width());
                ui.label(egui::RichText::new("Tool Paths & Configuration").strong());
                egui::Grid::new("tool_grid").num_columns(3).spacing([8.0, 6.0]).show(ui, |ui| {
                    ui.label("Champollion (.exe):");
                    if ui.add(egui::TextEdit::singleline(&mut self.settings.champollion_path).desired_width(fw)).changed() { self.settings.save(); }
                    if ui.button("Browse...").clicked() { if let Some(p) = rfd::FileDialog::new().add_filter("Executable", &["exe"]).pick_file() { self.settings.champollion_path = p.to_string_lossy().into(); self.settings.save(); } }
                    ui.end_row();
                    ui.label("Compiler (.exe):");
                    if ui.add(egui::TextEdit::singleline(&mut self.settings.compiler_path).desired_width(fw)).changed() { self.settings.save(); }
                    if ui.button("Browse...").clicked() { if let Some(p) = rfd::FileDialog::new().add_filter("Executable", &["exe"]).pick_file() { let s = p.to_string_lossy().to_string(); if s.to_lowercase().contains("caprica") { self.settings.compiler_type = "caprica".into(); } else if s.to_lowercase().contains("papyruscompiler") { self.settings.compiler_type = "papyrus".into(); } self.settings.compiler_path = s; self.settings.save(); } }
                    ui.end_row();
                    ui.label("Compiler Type:");
                    ui.horizontal(|ui| {
                        if ui.radio_value(&mut self.settings.compiler_type, "caprica".into(), "Caprica (Fast)").changed() { self.settings.save(); }
                        if ui.radio_value(&mut self.settings.compiler_type, "papyrus".into(), "PapyrusCompiler (Creation Kit)").changed() { self.settings.save(); }
                    });
                    ui.label("");
                    ui.end_row();
                    ui.label("Import Source Dir:");
                    if ui.add(egui::TextEdit::singleline(&mut self.settings.import_dir).desired_width(fw)).changed() { self.settings.save(); }
                    if ui.button("Browse...").clicked() { if let Some(p) = rfd::FileDialog::new().pick_folder() { self.settings.import_dir = p.to_string_lossy().into(); self.settings.save(); } }
                    ui.end_row();
                    ui.label("Output Directory:");
                    if ui.add(egui::TextEdit::singleline(&mut self.settings.last_output_dir).hint_text("Same folder as input if empty").desired_width(fw)).changed() { self.settings.save(); }
                    if ui.button("Browse...").clicked() { if let Some(p) = rfd::FileDialog::new().pick_folder() { self.settings.last_output_dir = p.to_string_lossy().into(); self.settings.save(); } }
                    ui.end_row();
                });
                ui.add_space(4.0);
                ui.horizontal(|ui| {
                    let dl_btn = egui::Button::new(egui::RichText::new("Download Champollion & Caprica").strong()).fill(egui::Color32::from_rgb(42, 92, 150));
                    if ui.add_enabled(!self.busy, dl_btn).clicked() { self.busy = true; self.status = "Downloading tools...".into(); let td = exe_dir().join("tools"); let tx = self.tx.clone(); std::thread::spawn(move || tools_dl::download_champollion_and_caprica(td, tx)); }
                    if ui.button("Auto-Detect Paths").clicked() { self.settings.auto_detect(); self.settings.save(); self.log_lines.push("Auto-detection completed.".into()); }
                    if ui.checkbox(&mut self.settings.postprocess_starfield, "Starfield .psc post-processing").changed() { self.settings.save(); }
                });
            });
            ui.add_space(6.0);
            egui::Frame::group(ui.style()).inner_margin(10.0).show(ui, |ui| { ui.set_min_width(ui.available_width());
                ui.label(egui::RichText::new("Batch Conversion").strong());
                ui.horizontal(|ui| {
                    ui.label("Input Mode:");
                    ui.radio_value(&mut self.mode, InputMode::SingleFile, "Single File");
                    ui.radio_value(&mut self.mode, InputMode::MultipleFiles, "Multiple Files");
                    ui.radio_value(&mut self.mode, InputMode::Directory, "Whole Directory");
                    if ui.button("Select Input...").clicked() {
                        match self.mode {
                            InputMode::SingleFile => { if let Some(p) = rfd::FileDialog::new().add_filter("Papyrus", &["pex", "psc"]).pick_file() { self.selected_inputs = vec![p]; } }
                            InputMode::MultipleFiles => { if let Some(ps) = rfd::FileDialog::new().add_filter("Papyrus", &["pex", "psc"]).pick_files() { self.selected_inputs = ps; } }
                            InputMode::Directory => { if let Some(p) = rfd::FileDialog::new().pick_folder() { self.selected_inputs = vec![p]; } }
                        }
                    }
                    if ui.button("Clear Input").clicked() { self.selected_inputs.clear(); }
                });
                let summary = match self.selected_inputs.len() { 0 => egui::RichText::new("No files or folder selected.").weak(), 1 => egui::RichText::new(format!("Selected: {}", self.selected_inputs[0].display())), n => egui::RichText::new(format!("Selected {} item(s)", n)) };
                ui.label(summary);
                ui.add_space(4.0);
                ui.horizontal(|ui| {
                    let can_run = !self.busy && !self.selected_inputs.is_empty();
                    let dec_btn = egui::Button::new(egui::RichText::new("Decompile (.pex -> .psc)").strong()).fill(egui::Color32::from_rgb(46, 115, 82));
                    let cmp_btn = egui::Button::new(egui::RichText::new("Compile (.psc -> .pex)").strong()).fill(egui::Color32::from_rgb(130, 82, 42));
                    if ui.add_enabled(can_run, dec_btn).clicked() { let od = self.resolve_out_dir(); self.busy = true; self.status = "Decompiling...".into(); let (ch, inp, post, tx) = (self.settings.champollion_path.clone(), self.selected_inputs.clone(), self.settings.postprocess_starfield, self.tx.clone()); std::thread::spawn(move || worker::run_decompile(ch, inp, od, post, tx)); }
                    if ui.add_enabled(can_run, cmp_btn).clicked() { let od = self.resolve_out_dir(); self.busy = true; self.status = "Compiling...".into(); let (co, ct, im, inp, tx) = (self.settings.compiler_path.clone(), self.settings.compiler_type.clone(), self.settings.import_dir.clone(), self.selected_inputs.clone(), self.tx.clone()); std::thread::spawn(move || worker::run_compile(co, ct, im, inp, od, tx)); }
                    if ui.button("Clear Log").clicked() { self.log_lines.clear(); }
                });
            });
            ui.add_space(6.0);
            ui.label(egui::RichText::new("Output Log").strong());
            egui::Frame::group(ui.style()).inner_margin(8.0).show(ui, |ui| {
                egui::ScrollArea::vertical().auto_shrink([false, false]).stick_to_bottom(true).show(ui, |ui| {
                    let joined = self.log_lines.join("\n");
                    ui.add(egui::TextEdit::multiline(&mut joined.as_str()).font(egui::TextStyle::Monospace).desired_width(f32::INFINITY).desired_rows(16));
                });
            });
        });
    }
}
fn main() -> eframe::Result<()> {
    let options = eframe::NativeOptions { viewport: egui::ViewportBuilder::default().with_inner_size([920.0, 680.0]).with_min_inner_size([720.0, 520.0]), ..Default::default() };
    eframe::run_native("Starfield Papyrus Tool", options, Box::new(|_cc| Ok(Box::new(PapyrusApp::new()))))
}
