#![cfg_attr(windows, windows_subsystem = "windows")]

mod config;
mod installer;
mod poster;
mod server;
mod web;

use config::Config;

fn main() {
    if let Some(code) = installer::handle_args() {
        std::process::exit(code);
    }
    let args: Vec<String> = std::env::args().skip(1).collect();
    // Mode headless (tes / server tanpa jendela): --serve [port] [folder...]
    if args.iter().any(|a| a == "--serve") {
        let mut cfg = Config::load();
        let pos: Vec<&String> = args.iter().filter(|a| !a.starts_with("--")).collect();
        if let Some(p) = pos.first().and_then(|s| s.parse::<u16>().ok()) { cfg.port = p; }
        let folders: Vec<std::path::PathBuf> = pos.iter().skip(1).map(|s| std::path::PathBuf::from(s.as_str())).collect();
        if !folders.is_empty() { cfg.folders = folders; }
        if args.iter().any(|a| a == "--upload") { cfg.allow_upload = true; }
        match server::start(cfg.clone()) {
            Ok(h) => {
                println!("Aether Transfer {} running on port {} PIN {}", env!("CARGO_PKG_VERSION"), h.port, cfg.pin);
                for (label, url) in config::addresses(h.port) { println!("{}: {}", label, url); }
                loop { std::thread::sleep(std::time::Duration::from_secs(3600)); }
            }
            Err(e) => { eprintln!("failed to start server: {}", e); std::process::exit(1); }
        }
    }
    #[cfg(windows)]
    gui::run(args.iter().any(|a| a == "--autostart"));
    #[cfg(not(windows))]
    {
        eprintln!("The Aether Transfer GUI is Windows-only. Here, use: aether-transfer --serve [port] [folder...]");
        std::process::exit(2);
    }
}

#[cfg(windows)]
mod gui {
    use super::config::{self, Config};
    use super::{installer, server};
    use eframe::egui;


    // Identitas visual web profile: hitam kosmik, paper, aksen
    // oranye/biru, label mono uppercase, sudut tegas, orbit/planet.
    const BLACK: egui::Color32 = egui::Color32::from_rgb(0x0E, 0x0E, 0x0D);
    const PANEL: egui::Color32 = egui::Color32::from_rgb(0x16, 0x16, 0x14);
    const PANEL2: egui::Color32 = egui::Color32::from_rgb(0x1E, 0x1E, 0x1B);
    const PAPER: egui::Color32 = egui::Color32::from_rgb(0xF2, 0xF0, 0xEA);
    const MUTED: egui::Color32 = egui::Color32::from_rgb(0x9A, 0x97, 0x8E);
    const LINE: egui::Color32 = egui::Color32::from_rgb(0x3A, 0x3A, 0x36);
    const ACCENT: egui::Color32 = egui::Color32::from_rgb(0xFF, 0x3B, 0x12);
    const BLUE: egui::Color32 = egui::Color32::from_rgb(0x4D, 0x7C, 0xFE);

    fn apply_theme(ctx: &egui::Context) {
        let mut style = (*ctx.style()).clone();
        style.spacing.item_spacing = egui::vec2(8.0, 6.0);
        style.spacing.interact_size = egui::vec2(40.0, 32.0);
        style.spacing.button_padding = egui::vec2(10.0, 6.0);
        style.text_styles.insert(egui::TextStyle::Heading,
            egui::FontId::new(27.0, egui::FontFamily::Proportional));
        style.text_styles.insert(egui::TextStyle::Body,
            egui::FontId::new(14.0, egui::FontFamily::Proportional));
        style.text_styles.insert(egui::TextStyle::Button,
            egui::FontId::new(12.5, egui::FontFamily::Monospace));
        style.text_styles.insert(egui::TextStyle::Small,
            egui::FontId::new(11.5, egui::FontFamily::Monospace));
        let v = &mut style.visuals;
        v.dark_mode = true;
        v.panel_fill = BLACK;
        v.window_fill = BLACK;
        v.extreme_bg_color = egui::Color32::from_rgb(0x08, 0x08, 0x07);
        v.faint_bg_color = PANEL;
        v.code_bg_color = PANEL2;
        v.window_stroke = egui::Stroke::new(1.0_f32, LINE);
        v.window_corner_radius = egui::CornerRadius::ZERO;
        v.menu_corner_radius = egui::CornerRadius::ZERO;
        v.button_frame = true;
        v.hyperlink_color = BLUE;
        v.selection.bg_fill = egui::Color32::from_rgb(0x5A, 0x1E, 0x0E);
        v.selection.stroke = egui::Stroke::new(1.0_f32, ACCENT);
        for w in [&mut v.widgets.noninteractive, &mut v.widgets.inactive,
                  &mut v.widgets.hovered, &mut v.widgets.active, &mut v.widgets.open] {
            w.corner_radius = egui::CornerRadius::ZERO;
            w.fg_stroke = egui::Stroke::new(1.0_f32, PAPER);
        }
        v.widgets.noninteractive.bg_fill = PANEL;
        v.widgets.noninteractive.bg_stroke = egui::Stroke::new(1.0_f32, LINE);
        v.widgets.noninteractive.fg_stroke = egui::Stroke::new(1.0_f32, PAPER);
        v.widgets.inactive.bg_fill = PANEL2;
        v.widgets.inactive.weak_bg_fill = PANEL2;
        v.widgets.inactive.bg_stroke = egui::Stroke::new(1.0_f32, LINE);
        v.widgets.hovered.bg_fill = PAPER;
        v.widgets.hovered.weak_bg_fill = PAPER;
        v.widgets.hovered.bg_stroke = egui::Stroke::new(1.0_f32, PAPER);
        v.widgets.hovered.fg_stroke = egui::Stroke::new(1.0_f32, BLACK);
        v.widgets.active.bg_fill = ACCENT;
        v.widgets.active.weak_bg_fill = ACCENT;
        v.widgets.active.bg_stroke = egui::Stroke::new(1.0_f32, ACCENT);
        v.widgets.active.fg_stroke = egui::Stroke::new(1.0_f32, egui::Color32::WHITE);
        v.widgets.open.bg_fill = PANEL2;
        v.widgets.open.bg_stroke = egui::Stroke::new(1.0_f32, ACCENT);
        ctx.set_style(style);
    }


    /// Chosen Folder Orbit pixel logo, transparent PNG texture
    /// (assets/logo-128.rgba, alpha around the mark, no black square).
    fn draw_logo_mark(painter: &egui::Painter, rect: egui::Rect,
                      texture: Option<&egui::TextureHandle>) {
        if let Some(tex) = texture {
            painter.image(tex.id(), rect,
                egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0)),
                egui::Color32::WHITE);
        }
    }

    fn header(ui: &mut egui::Ui, logo: Option<&egui::TextureHandle>) {
        let (rect, _) = ui.allocate_exact_size(
            egui::vec2(ui.available_width(), 64.0), egui::Sense::hover());
        let painter = ui.painter_at(rect);
        painter.rect_filled(rect, egui::CornerRadius::ZERO, PANEL);
        painter.rect_stroke(rect, egui::CornerRadius::ZERO, egui::Stroke::new(1.0_f32, LINE), egui::StrokeKind::Inside);
        // Motif orbit/planet pixel di kanan, di belakang teks.
        let center = egui::pos2(rect.right() - 92.0, rect.center().y + 34.0);
        for (r, alpha) in [(86.0, 52u8), (58.0, 38), (34.0, 28)] {
            painter.circle_stroke(center, r, egui::Stroke::new(1.2_f32,
                egui::Color32::from_rgba_unmultiplied(242, 240, 234, alpha)));
        }
        painter.rect_filled(egui::Rect::from_center_size(
            egui::pos2(center.x - 58.0, center.y - 58.0), egui::vec2(11.0, 11.0)),
            egui::CornerRadius::ZERO, ACCENT);
        painter.rect_filled(egui::Rect::from_center_size(
            egui::pos2(center.x + 34.0, center.y - 34.0), egui::vec2(7.0, 7.0)),
            egui::CornerRadius::ZERO, BLUE);
        painter.rect_filled(egui::Rect::from_center_size(
            egui::pos2(center.x - 120.0, center.y - 18.0), egui::vec2(5.0, 5.0)),
            egui::CornerRadius::ZERO, PAPER);
        draw_logo_mark(&painter, egui::Rect::from_min_size(
            egui::pos2(rect.left() + 10.0, rect.top() + 5.0), egui::vec2(54.0, 54.0)), logo);
        painter.text(egui::pos2(rect.left() + 72.0, rect.top() + 12.0),
            egui::Align2::LEFT_TOP, "AETHER TRANSFER",
            egui::FontId::new(24.0, egui::FontFamily::Proportional), PAPER);
        painter.text(egui::pos2(rect.left() + 73.0, rect.top() + 42.0),
            egui::Align2::LEFT_TOP, "LAN FILE SERVER · HOME / PUBLIC MODE",
            egui::FontId::new(11.0, egui::FontFamily::Monospace), MUTED);
        // Aksen oranye pada kata TRANSFER ditarik sebagai garis bawah.
        painter.rect_filled(egui::Rect::from_min_size(
            egui::pos2(rect.left() + 73.0, rect.top() + 40.0), egui::vec2(118.0, 3.0)),
            egui::CornerRadius::ZERO, ACCENT);
    }

    pub struct App {
        cfg: Config,
        handle: Option<server::ServerHandle>,
        status: String,
        new_folder: String,
        client_addr: String,
        port_text: String,
        chosen_iface: usize,
        ifaces: Vec<config::Iface>,
        drives: Vec<config::Drive>,
        mode_public: bool,
        public_pin: Option<String>,
        public_deadline: Option<std::time::Instant>,
        show_picker: bool,
        firewall: installer::FirewallStatus,
        logo_texture: Option<egui::TextureHandle>,
    }

    impl App {
        fn new(autostart: bool) -> Self {
            let cfg = Config::load();
            let last_public = cfg.last_mode_public;
            let port_text = cfg.port.to_string();
            let start_port = cfg.port;
            let mut app = App { cfg, handle: None, status: String::new(),
                new_folder: String::new(), client_addr: String::new(), port_text,
                chosen_iface: 0, ifaces: config::interfaces(), drives: config::drives(),
                mode_public: last_public, public_pin: None, public_deadline: None,
                show_picker: !autostart,
                firewall: installer::firewall_status(start_port), logo_texture: None };
            if autostart { app.start_server(); }
            app
        }

        fn save(&mut self) {
            match self.cfg.save() {
                Ok(()) => {}
                Err(e) => self.status = format!("Failed to save settings: {}", e),
            }
            if !self.mode_public {
                if let Some(h) = &self.handle {
                    *h.state.cfg.lock().unwrap() = self.cfg.clone();
                }
            }
        }

        fn stop_server(&mut self, pesan: &str) {
            if let Some(h) = self.handle.take() { h.stop(); }
            self.public_pin = None;
            self.public_deadline = None;
            self.status = pesan.into();
        }

        fn set_mode(&mut self, public: bool) {
            self.cfg.last_mode_public = public;
            self.save();
            if self.mode_public == public { return; }
            // Ganti mode selalu menghentikan server dan membuang sesi.
            if self.handle.is_some() {
                self.stop_server("Server stopped to switch modes. Previous sessions are no longer valid.");
            }
            self.mode_public = public;
            if public {
                self.status = "Public Mode: only the dedicated public folder is shared, read-only, with a fresh random PIN on every start and automatic stop on the timer.".into();
            } else {
                self.status = "Home Mode: your home folders and PIN, as before.".into();
            }
        }

        fn start_server(&mut self) {
            if self.mode_public {
                // Folder publik bawaan dibuat bila belum selected.
                if self.cfg.public_folder.is_none() {
                    if let Some(d) = config::default_public_folder() {
                        let _ = std::fs::create_dir_all(&d);
                        self.cfg.public_folder = Some(d);
                        self.save();
                    }
                }
                let folder = self.cfg.public_folder.clone()
                    .or_else(config::default_public_folder);
                match folder {
                    Some(f) if f.is_dir() && !config::is_drive_root(&f) => {}
                    Some(f) if config::is_drive_root(&f) => {
                        self.status = "The public folder cannot be a drive root. Choose one dedicated folder.".into();
                        return;
                    }
                    _ => {
                        self.status = "Choose an existing public folder first, or create the default folder.".into();
                        return;
                    }
                }
                let fresh_pin = config::new_pin();
                let Some(eff) = self.cfg.public_effective(fresh_pin.clone()) else {
                    self.status = "Invalid public folder.".into();
                    return;
                };
                let minutes = self.cfg.public_minutes;
                match server::start_public(eff, minutes) {
                    Ok(h) => {
                        self.public_deadline = h.state.deadline;
                        self.public_pin = Some(fresh_pin);
                        self.firewall = installer::firewall_status(self.cfg.port);
                        self.status = format!("Public Mode runs for {} minutes, then stops itself. Give the address and PIN below to your friend. Public folder only, read-only.", minutes);
                        self.handle = Some(h);
                    }
                    Err(e) => self.status = format!("Failed to start the public server: {}. The port may be in use by another app.", e),
                }
                return;
            }
            if self.cfg.folders.iter().all(|f| !f.is_dir()) {
                self.status = "Add at least one existing folder first.".into();
                return;
            }
            match server::start(self.cfg.clone()) {
                Ok(h) => {
                    self.firewall = installer::firewall_status(self.cfg.port);
                    self.status = format!("Server running on port {}. Open the address below from another device on the same network and enter the PIN.", h.port);
                    self.handle = Some(h);
                }
                Err(e) => self.status = format!("Failed to start the server: {}. The port may be in use by another app; change the port and try again.", e),
            }
        }

        fn pick_folder_dialog(&mut self, desc: &str) -> Option<std::path::PathBuf> {
            let script = format!("Add-Type -AssemblyName System.Windows.Forms; $d=New-Object System.Windows.Forms.FolderBrowserDialog; $d.Description='{}'; if($d.ShowDialog() -eq 'OK'){{$d.SelectedPath}}", desc);
            let mut cmd = std::process::Command::new("powershell.exe");
            cmd.args(["-NoProfile", "-ExecutionPolicy", "Bypass", "-Command", &script]);
            use std::os::windows::process::CommandExt;
            cmd.creation_flags(0x0800_0000);
            match cmd.output() {
                Ok(o) => {
                    let path = String::from_utf8_lossy(&o.stdout).trim().to_string();
                    if path.is_empty() { None } else { Some(std::path::PathBuf::from(path)) }
                }
                Err(e) => { self.status = format!("Folder dialog failed: {}", e); None }
            }
        }

        fn pick_folder(&mut self) {
            if let Some(p) = self.pick_folder_dialog("Choose a photo/video folder to share") {
                if !self.cfg.folders.contains(&p) {
                    self.cfg.folders.push(p);
                    self.save();
                }
            }
        }
    }

    // ---------- Design system (0.2.0) ----------
    // Tokens mirror the web UI: cosmic black, paper, orange accent,
    // blue secondary, mono uppercase labels, sharp corners.
    fn chip(ui: &mut egui::Ui, text: &str, color: egui::Color32) {
        egui::Frame::new().fill(PANEL2)
            .stroke(egui::Stroke::new(1.0_f32, color))
            .corner_radius(egui::CornerRadius::ZERO)
            .inner_margin(egui::Margin::symmetric(7, 3))
            .show(ui, |ui| {
                ui.label(egui::RichText::new(text).monospace().strong().size(10.0).color(color));
            });
    }

    fn primary_btn(ui: &mut egui::Ui, text: &str, width: f32) -> bool {
        ui.add(egui::Button::new(
            egui::RichText::new(text).monospace().strong().size(12.5).color(egui::Color32::WHITE))
            .fill(ACCENT).stroke(egui::Stroke::new(1.0_f32, ACCENT))
            .corner_radius(egui::CornerRadius::ZERO)
            .min_size(egui::vec2(width, 38.0))).clicked()
    }

    fn ghost_btn(ui: &mut egui::Ui, text: &str) -> bool {
        ui.add(egui::Button::new(
            egui::RichText::new(text).monospace().strong().size(11.0).color(PAPER))
            .fill(PANEL2).stroke(egui::Stroke::new(1.0_f32, LINE))
            .corner_radius(egui::CornerRadius::ZERO)
            .min_size(egui::vec2(0.0, 32.0))).clicked()
    }

    fn ghost_btn_enabled(ui: &mut egui::Ui, text: &str, enabled: bool) -> bool {
        ui.add_enabled(enabled, egui::Button::new(
            egui::RichText::new(text).monospace().strong().size(11.0).color(PAPER))
            .fill(PANEL2).stroke(egui::Stroke::new(1.0_f32, LINE))
            .corner_radius(egui::CornerRadius::ZERO)
            .min_size(egui::vec2(0.0, 32.0))).clicked()
    }

    fn card<R>(ui: &mut egui::Ui, stroke: egui::Color32, add: impl FnOnce(&mut egui::Ui) -> R) -> R {
        egui::Frame::new().fill(PANEL)
            .stroke(egui::Stroke::new(1.0_f32, stroke))
            .corner_radius(egui::CornerRadius::ZERO)
            .inner_margin(egui::Margin::same(14))
            .show(ui, add).inner
    }

    fn section_title(ui: &mut egui::Ui, num: &str, title: &str, desc: &str) {
        ui.add_space(14.0);
        ui.horizontal(|ui| {
            ui.label(egui::RichText::new(num).monospace().strong().size(11.0).color(ACCENT));
            ui.label(egui::RichText::new(title).monospace().strong().size(12.5).color(PAPER));
        });
        if !desc.is_empty() {
            ui.label(egui::RichText::new(desc).size(12.5).color(MUTED));
        }
        ui.add_space(6.0);
    }

    fn field_label(ui: &mut egui::Ui, text: &str) {
        ui.label(egui::RichText::new(text).monospace().strong().size(10.5).color(MUTED));
    }

    /// Custom switch: square track, paper knob, accent when on.
    /// Returns true when clicked.
    fn switch(ui: &mut egui::Ui, on: bool, label: &str) -> bool {
        let mut clicked = false;
        ui.horizontal(|ui| {
            let (rect, resp) = ui.allocate_exact_size(egui::vec2(40.0, 20.0), egui::Sense::click());
            let p = ui.painter_at(rect);
            p.rect_filled(rect, egui::CornerRadius::ZERO, if on { ACCENT } else { PANEL2 });
            p.rect_stroke(rect, egui::CornerRadius::ZERO,
                egui::Stroke::new(1.0_f32, if on { ACCENT } else { LINE }), egui::StrokeKind::Inside);
            let knob_x = if on { rect.right() - 17.0 } else { rect.left() + 3.0 };
            p.rect_filled(egui::Rect::from_min_size(egui::pos2(knob_x, rect.top() + 3.0),
                egui::vec2(14.0, 14.0)), egui::CornerRadius::ZERO,
                if on { egui::Color32::WHITE } else { MUTED });
            if resp.clicked() { clicked = true; }
            if ui.add(egui::Label::new(egui::RichText::new(label).size(13.0).color(PAPER))
                .sense(egui::Sense::click())).clicked() { clicked = true; }
        });
        clicked
    }

    fn stat_tile(ui: &mut egui::Ui, label: &str, value: &str, color: egui::Color32, size: f32) {
        egui::Frame::new().fill(BLACK)
            .stroke(egui::Stroke::new(1.0_f32, LINE))
            .corner_radius(egui::CornerRadius::ZERO)
            .inner_margin(egui::Margin::symmetric(10, 7))
            .show(ui, |ui| {
                ui.vertical(|ui| {
                    ui.label(egui::RichText::new(label).monospace().strong().size(9.5).color(MUTED));
                    ui.label(egui::RichText::new(value).monospace().strong().size(size).color(color));
                });
            });
    }

    impl eframe::App for App {
        fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
            ctx.request_repaint_after(std::time::Duration::from_secs(
                if self.mode_public && self.handle.is_some() { 1 } else { 2 }));
            if self.mode_public {
                if let Some(d) = self.public_deadline {
                    if std::time::Instant::now() >= d && self.handle.is_some() {
                        self.handle = None;
                        self.public_pin = None;
                        self.public_deadline = None;
                        self.status = "Public Mode ended and the server stopped itself. Your friend's session is no longer valid.".into();
                    }
                }
            }
            apply_theme(ctx);
            if self.logo_texture.is_none() {
                let image = egui::ColorImage::from_rgba_unmultiplied(
                    [128, 128], include_bytes!("../assets/logo-128.rgba"));
                self.logo_texture = Some(ctx.load_texture(
                    "aether-transfer-logo", image, egui::TextureOptions::NEAREST));
            }
            egui::CentralPanel::default()
                .frame(egui::Frame::new().fill(BLACK).inner_margin(egui::Margin::symmetric(18, 14)))
                .show(ctx, |ui| {
              // Centered content column, max 920 wide.
              let avail = ui.available_width();
              if avail > 920.0 {
                  let pad = (avail - 920.0) / 2.0;
                  ui.horizontal(|ui| {
                      ui.add_space(pad);
                      ui.vertical(|ui| { ui.set_width(920.0); self.page(ui); });
                  });
              } else {
                  self.page(ui);
              }
            });
        }
    }

    impl App {
        fn page(&mut self, ui: &mut egui::Ui) {
              if self.show_picker {
                egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
                header(ui, self.logo_texture.as_ref());
                ui.add_space(18.0);
                ui.label(egui::RichText::new("SELECT MODE").monospace().strong().size(11.0).color(ACCENT));
                ui.label(egui::RichText::new("Which network are you on?").size(24.0).strong().color(PAPER));
                ui.label(egui::RichText::new("The server starts only when you press Start inside a mode. Your last mode is marked.").size(13.0).color(MUTED));
                ui.add_space(14.0);
                let mut enter: Option<bool> = None;
                ui.columns(2, |cols| {
                    // HOME MODE card
                    let last = !self.cfg.last_mode_public;
                    card(&mut cols[0], if last { ACCENT } else { LINE }, |ui| {
                        ui.set_min_height(218.0);
                        ui.horizontal(|ui| {
                            ui.label(egui::RichText::new("⌂").size(22.0).color(ACCENT));
                            ui.label(egui::RichText::new("HOME MODE").monospace().strong().size(16.0).color(PAPER));
                            if last { chip(ui, "LAST USED", ACCENT); }
                        });
                        ui.add_space(6.0);
                        ui.label(egui::RichText::new("Your own network. This computer serves your folders; your other devices open them in a browser.").size(13.0).color(PAPER));
                        ui.add_space(8.0);
                        for f in ["Shared folders you choose", "Fixed PIN you control", "Upload optional, off by default", "Runs until you stop it"] {
                            ui.label(egui::RichText::new(format!("✓  {}", f)).size(12.5).color(MUTED));
                        }
                        ui.add_space(12.0);
                        if primary_btn(ui, "ENTER HOME MODE", ui.available_width()) { enter = Some(false); }
                    });
                    // PUBLIC MODE card
                    let last = self.cfg.last_mode_public;
                    card(&mut cols[1], if last { BLUE } else { LINE }, |ui| {
                        ui.set_min_height(218.0);
                        ui.horizontal(|ui| {
                            ui.label(egui::RichText::new("◎").size(22.0).color(BLUE));
                            ui.label(egui::RichText::new("PUBLIC MODE").monospace().strong().size(16.0).color(PAPER));
                            if last { chip(ui, "LAST USED", BLUE); }
                        });
                        ui.add_space(6.0);
                        ui.label(egui::RichText::new("A shared network, such as coffee shop Wi-Fi, to hand files to a friend on the same network.").size(13.0).color(PAPER));
                        ui.add_space(8.0);
                        for f in ["One dedicated folder only", "Read-only, upload forced off", "Fresh random PIN every start", "Stops itself on a timer"] {
                            ui.label(egui::RichText::new(format!("✓  {}", f)).size(12.5).color(MUTED));
                        }
                        ui.add_space(12.0);
                        if ui.add(egui::Button::new(
                            egui::RichText::new("ENTER PUBLIC MODE").monospace().strong().size(12.5).color(egui::Color32::WHITE))
                            .fill(BLUE).stroke(egui::Stroke::new(1.0_f32, BLUE))
                            .corner_radius(egui::CornerRadius::ZERO)
                            .min_size(egui::vec2(ui.available_width(), 38.0))).clicked() { enter = Some(true); }
                    });
                });
                if let Some(public) = enter { self.set_mode(public); self.show_picker = false; }
                ui.add_space(14.0);
                ui.label(egui::RichText::new(format!("AETHER TRANSFER {} · NO ACCOUNT · NO PRO FEATURES · PIN REQUIRED", env!("CARGO_PKG_VERSION"))).monospace().size(10.5).color(MUTED));
                ui.label(egui::RichText::new("Conceived, designed, and directed by Imanuel. Developed with AI assistance, tested on real hardware.").size(11.5).color(MUTED));
                });
                return;
              }
              egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
                header(ui, self.logo_texture.as_ref());
                // ---- Status hero ----
                ui.add_space(12.0);
                let running = self.handle.is_some();
                card(ui, if running { BLUE } else { LINE }, |ui| {
                    ui.horizontal(|ui| {
                        ui.vertical(|ui| {
                            ui.horizontal(|ui| {
                                chip(ui, if self.mode_public { "PUBLIC MODE" } else { "HOME MODE" },
                                    if self.mode_public { BLUE } else { ACCENT });
                                ui.label(egui::RichText::new(if running { "● RUNNING" } else { "○ STOPPED" })
                                    .monospace().strong().size(13.0)
                                    .color(if running { BLUE } else { MUTED }));
                            });
                            ui.add_space(4.0);
                            ui.label(egui::RichText::new(if running {
                                if self.mode_public { "Sharing the public folder, read-only." }
                                else { "Serving your shared folders on this network." }
                            } else if self.mode_public {
                                "Pick a folder and a time limit, then start."
                            } else {
                                "Choose folders below, then start the server."
                            }).size(13.0).color(MUTED));
                        });
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            if ghost_btn(ui, "SWITCH MODE") {
                                if self.handle.is_some() {
                                    self.stop_server("Server stopped to switch modes. Previous sessions are no longer valid.");
                                }
                                self.show_picker = true;
                            }
                        });
                    });
                    if running {
                        ui.add_space(10.0);
                        ui.horizontal_wrapped(|ui| {
                            if let Some(iface) = self.ifaces.get(self.chosen_iface) {
                                stat_tile(ui, "ADDRESS", &iface.url(self.cfg.port), PAPER, 17.0);
                            }
                            let pin = if self.mode_public {
                                self.public_pin.clone().unwrap_or_else(|| "------".into())
                            } else { self.cfg.pin.clone() };
                            stat_tile(ui, "PIN", &pin, ACCENT, 17.0);
                            if self.mode_public {
                                if let Some(d) = self.public_deadline {
                                    let sisa = d.saturating_duration_since(std::time::Instant::now()).as_secs();
                                    stat_tile(ui, "AUTO-STOP IN", &format!("{:02}:{:02}", sisa / 60, sisa % 60), ACCENT, 17.0);
                                }
                            }
                            stat_tile(ui, "FIREWALL", &self.firewall.label().to_uppercase(),
                                match self.firewall {
                                    installer::FirewallStatus::Allowed(_) => BLUE,
                                    installer::FirewallStatus::NotAllowed => ACCENT,
                                    installer::FirewallStatus::Unknown => MUTED,
                                }, 12.5);
                        });
                    }
                });

                if self.mode_public {
                section_title(ui, "01", "DEDICATED PUBLIC FOLDER",
                    "Only this folder is visible to your friend. Your home folders are not shared, and a whole drive can never be the public folder.");
                card(ui, LINE, |ui| {
                let folder = self.cfg.public_folder.clone()
                    .or_else(config::default_public_folder);
                if let Some(f) = &folder {
                    ui.horizontal(|ui| {
                        chip(ui, if f.is_dir() { "READY" } else { "NOT CREATED" },
                            if f.is_dir() { BLUE } else { ACCENT });
                        ui.label(egui::RichText::new(f.display().to_string()).size(13.5).color(PAPER));
                    });
                }
                ui.add_space(8.0);
                ui.horizontal_wrapped(|ui| {
                    if ghost_btn_enabled(ui, "CHOOSE FOLDER...", !running) {
                        if let Some(p) = self.pick_folder_dialog("Choose the dedicated Public Mode folder") {
                            if config::is_drive_root(&p) {
                                self.status = "That is a drive root, which Public Mode does not allow. Choose one dedicated folder.".into();
                            } else {
                                self.cfg.public_folder = Some(p);
                                self.save();
                            }
                        }
                    }
                    if ghost_btn_enabled(ui, "USE DEFAULT FOLDER", !running) {
                        if let Some(d) = config::default_public_folder() {
                            match std::fs::create_dir_all(&d) {
                                Ok(()) => { self.cfg.public_folder = Some(d); self.save();
                                    self.status = "Default public folder is ready. Put the files you want to send your friend in that folder.".into(); }
                                Err(e) => self.status = format!("Failed to create the public folder: {}", e),
                            }
                        }
                    }
                    if ghost_btn(ui, "OPEN FOLDER") {
                        if let Some(f) = &folder {
                            let _ = std::fs::create_dir_all(f);
                            let _ = std::process::Command::new("explorer").arg(f).spawn();
                        }
                    }
                });
                ui.add_space(10.0);
                ui.horizontal(|ui| {
                    field_label(ui, "AUTO-STOP AFTER");
                    for m in [15u64, 30, 60] {
                        let sel = self.cfg.public_minutes == m;
                        if ui.add_enabled(!running, egui::Button::new(
                            egui::RichText::new(format!("{} MIN", m)).monospace().strong().size(11.0)
                                .color(if sel { egui::Color32::WHITE } else { PAPER }))
                            .fill(if sel { BLUE } else { PANEL2 })
                            .stroke(egui::Stroke::new(1.0_f32, if sel { BLUE } else { LINE }))
                            .corner_radius(egui::CornerRadius::ZERO)
                            .min_size(egui::vec2(72.0, 32.0))).clicked() {
                            self.cfg.public_minutes = m; self.save();
                        }
                    }
                });
                });
                ui.add_space(10.0);
                card(ui, ACCENT, |ui| {
                    ui.label(egui::RichText::new("⚠ PUBLIC NETWORK WARNING").monospace().strong().size(11.0).color(ACCENT));
                    ui.add_space(4.0);
                    ui.label(egui::RichText::new("Plain HTTP, not HTTPS: on a shared network the PIN and files could in theory be intercepted. Do not share sensitive files. Hotspot client isolation may block your friend from opening the address; that is the network's rule, not the app's.").size(12.5).color(PAPER));
                });
                } else {
                section_title(ui, "01", "SHARED FOLDERS",
                    "Folders on this computer that other devices can browse after entering the PIN.");
                card(ui, LINE, |ui| {
                let mut remove: Option<usize> = None;
                if self.cfg.folders.is_empty() {
                    ui.label(egui::RichText::new("No folders yet. Add one below.").size(13.0).color(MUTED));
                }
                for (i, f) in self.cfg.folders.iter().enumerate() {
                    ui.horizontal(|ui| {
                        chip(ui, if f.is_dir() { "SHARED" } else { "NOT FOUND" },
                            if f.is_dir() { BLUE } else { ACCENT });
                        ui.label(egui::RichText::new(f.display().to_string()).size(13.5).color(PAPER));
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            if ghost_btn(ui, "REMOVE") { remove = Some(i); }
                        });
                    });
                    ui.add_space(4.0);
                }
                if let Some(i) = remove { self.cfg.folders.remove(i); self.save(); }
                ui.add_space(6.0);
                ui.horizontal(|ui| {
                    if ghost_btn(ui, "+ ADD FOLDER...") { self.pick_folder(); }
                    ui.add(egui::TextEdit::singleline(&mut self.new_folder)
                        .desired_width(300.0).hint_text("or paste a folder path"));
                    if ghost_btn(ui, "ADD PATH") {
                        let p = std::path::PathBuf::from(self.new_folder.trim());
                        if p.is_dir() {
                            if !self.cfg.folders.contains(&p) { self.cfg.folders.push(p); }
                            self.new_folder.clear();
                            self.save();
                        } else {
                            self.status = "That path is not an existing folder.".into();
                        }
                    }
                });
                if !self.drives.is_empty() {
                    ui.add_space(10.0);
                    field_label(ui, "QUICK ADD A DRIVE");
                    ui.add_space(4.0);
                    ui.horizontal_wrapped(|ui| {
                        for d in self.drives.clone() {
                            let teks = format!("+ {} {} · {:.0} GB FREE", d.letter, d.label, d.free_gb);
                            if ghost_btn(ui, &teks) {
                                let p = std::path::PathBuf::from(format!("{}\\", d.letter));
                                if p.is_dir() && !self.cfg.folders.contains(&p) {
                                    self.cfg.folders.push(p);
                                    self.save();
                                }
                            }
                        }
                    });
                }
                });
                }

                section_title(ui, "02", "SERVER", "");
                card(ui, LINE, |ui| {
                ui.horizontal(|ui| {
                    ui.vertical(|ui| {
                        field_label(ui, "PORT");
                        ui.horizontal(|ui| {
                            ui.add(egui::TextEdit::singleline(&mut self.port_text).desired_width(76.0));
                            if ghost_btn(ui, "APPLY") {
                                match self.port_text.trim().parse::<u16>() {
                                    Ok(p) if p >= 1 => { self.cfg.port = p; self.save();
                                        self.firewall = installer::firewall_status(p);
                                        self.status = "Port saved. Stop and restart the server to use it.".into(); }
                                    _ => self.status = "Port must be a number from 1 to 65535.".into(),
                                }
                            }
                        });
                        ui.label(egui::RichText::new("Port 80 needs no port typed in the browser.").size(11.5).color(MUTED));
                    });
                    ui.add_space(28.0);
                    ui.vertical(|ui| {
                        field_label(ui, if self.mode_public { "PIN (FRESH EVERY START)" } else { "PIN" });
                        ui.horizontal(|ui| {
                            let shown_pin = if self.mode_public {
                                self.public_pin.clone().unwrap_or_else(|| "------".into())
                            } else { self.cfg.pin.clone() };
                            ui.label(egui::RichText::new(&shown_pin).monospace().strong().size(24.0).color(ACCENT));
                            if !self.mode_public && ghost_btn(ui, "NEW PIN") {
                                self.cfg.pin = config::new_pin();
                                self.save();
                                self.status = "PIN changed. Existing sessions stay valid until the server stops.".into();
                            }
                        });
                        ui.label(egui::RichText::new(if self.mode_public {
                            "Random on every public start, never saved."
                        } else { "Six digits, entered once per device." }).size(11.5).color(MUTED));
                    });
                });
                ui.add_space(12.0);
                if self.mode_public {
                    ui.horizontal(|ui| {
                        chip(ui, "READ-ONLY", BLUE);
                        ui.label(egui::RichText::new("Upload is forced off. Your friend can view and download only; nothing can be changed or deleted.").size(12.5).color(MUTED));
                    });
                } else {
                    if switch(ui, self.cfg.allow_upload, "Allow uploads from other devices to this computer") {
                        self.cfg.allow_upload = !self.cfg.allow_upload; self.save();
                    }
                    ui.add_space(6.0);
                    if switch(ui, self.cfg.autostart, "Start automatically at Windows sign-in (last mode)") {
                        let auto = !self.cfg.autostart;
                        match installer::set_autostart(auto) {
                            Ok(()) => { self.cfg.autostart = auto; self.save(); }
                            Err(e) => self.status = format!("Auto-start failed: {}", e),
                        }
                    }
                    ui.add_space(6.0);
                    ui.label(egui::RichText::new("Read-only by default: other devices can view and download, but not modify or delete. There is no delete feature.").size(12.5).color(MUTED));
                }
                ui.add_space(14.0);
                ui.horizontal_wrapped(|ui| {
                    if self.handle.is_none() {
                        if primary_btn(ui, if self.mode_public { "▶ START PUBLIC MODE" } else { "▶ START SERVER" }, 220.0) { self.start_server(); }
                    } else {
                        if primary_btn(ui, "■ STOP SERVER", 190.0) {
                            self.stop_server("Server stopped. Previous sessions are no longer valid.");
                        }
                    }
                    ui.add_space(10.0);
                    ui.label(egui::RichText::new(format!("FIREWALL: {}", self.firewall.label().to_uppercase()))
                        .monospace().strong().size(11.0)
                        .color(match self.firewall {
                            installer::FirewallStatus::Allowed(_) => BLUE,
                            installer::FirewallStatus::NotAllowed => ACCENT,
                            installer::FirewallStatus::Unknown => MUTED,
                        }));
                    if ghost_btn(ui, "REFRESH") {
                        self.firewall = installer::firewall_status(self.cfg.port);
                    }
                    if !matches!(self.firewall, installer::FirewallStatus::Allowed(_))
                        && ghost_btn(ui, "ALLOW IN WINDOWS FIREWALL") {
                        match installer::add_firewall_rule(self.cfg.port) {
                            Ok(()) => self.status = "Firewall permission request sent. Approve the UAC prompt, then press Refresh.".into(),
                            Err(e) => self.status = format!("Firewall: {}", e),
                        }
                    }
                });
                });

                if self.handle.is_some() {
                    section_title(ui, "03",
                        if self.mode_public { "GIVE THIS TO YOUR FRIEND" } else { "OPEN FROM ANOTHER DEVICE" },
                        "Same network, any modern browser. Nothing to install on the other device.");
                    card(ui, ACCENT, |ui| {
                        if self.ifaces.len() > 1 {
                            ui.horizontal_wrapped(|ui| {
                                field_label(ui, "NETWORK");
                                for (i, iface) in self.ifaces.clone().iter().enumerate() {
                                    let sel = self.chosen_iface == i;
                                    if ui.add(egui::Button::new(
                                        egui::RichText::new(iface.label()).monospace().strong().size(11.0)
                                            .color(if sel { egui::Color32::WHITE } else { PAPER }))
                                        .fill(if sel { BLUE } else { PANEL2 })
                                        .stroke(egui::Stroke::new(1.0_f32, if sel { BLUE } else { LINE }))
                                        .corner_radius(egui::CornerRadius::ZERO)
                                        .min_size(egui::vec2(0.0, 32.0))).clicked() {
                                        self.chosen_iface = i;
                                    }
                                }
                                if ghost_btn(ui, "RE-DETECT") {
                                    self.ifaces = config::interfaces();
                                    self.chosen_iface = 0;
                                }
                            });
                            ui.add_space(10.0);
                        }
                        if let Some(iface) = self.ifaces.get(self.chosen_iface) {
                            let url = iface.url(self.cfg.port);
                            ui.horizontal_wrapped(|ui| {
                                ui.vertical(|ui| {
                                    field_label(ui, "ADDRESS");
                                    ui.label(egui::RichText::new(&url).monospace().strong().size(21.0).color(PAPER));
                                });
                                ui.add_space(20.0);
                                ui.vertical(|ui| {
                                    field_label(ui, "PIN");
                                    let panel_pin = if self.mode_public {
                                        self.public_pin.clone().unwrap_or_else(|| "------".into())
                                    } else { self.cfg.pin.clone() };
                                    ui.label(egui::RichText::new(&panel_pin).monospace().strong().size(21.0).color(ACCENT));
                                });
                                if self.mode_public {
                                    if let Some(d) = self.public_deadline {
                                        let sisa = d.saturating_duration_since(std::time::Instant::now()).as_secs();
                                        ui.add_space(20.0);
                                        ui.vertical(|ui| {
                                            field_label(ui, "REMAINING");
                                            ui.label(egui::RichText::new(format!("{:02}:{:02}", sisa / 60, sisa % 60)).monospace().strong().size(21.0).color(PAPER));
                                        });
                                    }
                                }
                            });
                            ui.add_space(10.0);
                            ui.horizontal(|ui| {
                                if ghost_btn(ui, "COPY ADDRESS") { ui.ctx().copy_text(url.clone()); }
                                if ghost_btn(ui, "OPEN HERE") {
                                    let _ = std::process::Command::new("cmd").args(["/c", "start", "", &url]).spawn();
                                }
                                if self.ifaces.len() <= 1 && ghost_btn(ui, "RE-DETECT NETWORK") {
                                    self.ifaces = config::interfaces();
                                    self.chosen_iface = 0;
                                }
                            });
                        }
                    });
                }

                section_title(ui, "04", "CONNECT TO ANOTHER SERVER",
                    "Optional. The other device needs only a browser; this is just a quick-open shortcut.");
                card(ui, LINE, |ui| {
                ui.horizontal(|ui| {
                    ui.add(egui::TextEdit::singleline(&mut self.client_addr).desired_width(280.0)
                        .hint_text("192.168.1.10"));
                    if ghost_btn(ui, "OPEN IN BROWSER") {
                        let mut url = self.client_addr.trim().to_string();
                        if !url.is_empty() {
                            if !url.starts_with("http") { url = format!("http://{}", url); }
                            let _ = std::process::Command::new("cmd").args(["/c", "start", "", &url]).spawn();
                        }
                    }
                });
                });

                if !self.status.is_empty() {
                    ui.add_space(14.0);
                    card(ui, BLUE, |ui| {
                        ui.horizontal(|ui| {
                            ui.label(egui::RichText::new("ℹ").size(14.0).color(BLUE));
                            ui.label(egui::RichText::new(&self.status).size(13.0).color(PAPER));
                        });
                    });
                }
                ui.add_space(16.0);
                ui.horizontal(|ui| {
                    ui.label(egui::RichText::new(format!("AETHER TRANSFER {}", env!("CARGO_PKG_VERSION"))).monospace().strong().size(10.5).color(MUTED));
                    ui.label(egui::RichText::new("· HOME / PUBLIC MODE · PIN REQUIRED · NO DELETE FEATURE").monospace().size(10.5).color(MUTED));
                });
                ui.label(egui::RichText::new("Conceived, designed, and directed by Imanuel. Developed with AI assistance, tested on real hardware.").size(11.5).color(MUTED));
                ui.add_space(8.0);
              });
        }
    }

    pub fn run(autostart: bool) {
        let options = eframe::NativeOptions {
            viewport: egui::ViewportBuilder::default()
                .with_inner_size([920.0, 680.0])
                .with_min_inner_size([760.0, 540.0])
                .with_title("Aether Transfer")
                .with_icon(egui::IconData {
                    rgba: include_bytes!("../assets/icon-64.rgba").to_vec(),
                    width: 64,
                    height: 64,
                }),
            ..Default::default()
        };
        let _ = eframe::run_native("Aether Transfer", options,
            Box::new(move |_cc| Ok(Box::new(App::new(autostart)))));
    }
}
