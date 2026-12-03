use anyhow::{anyhow, Result};
use eframe::egui;
use std::fs;

use crate::config::{self, AppConfig};
use crate::sandbox;
use crate::shortcut;
use crate::vault;

pub fn run_gui() -> Result<()> {
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_inner_size([540.0, 600.0])
            .with_title("App Locker"),
        ..Default::default()
    };

    eframe::run_native(
        "App Locker",
        options,
        Box::new(|cc| {
            configure_style(&cc.egui_ctx);
            Ok(Box::new(AppLockerGui::default()))
        }),
    )
    .map_err(|e| anyhow!("GUI Error: {}", e))
}

fn configure_style(ctx: &egui::Context) {
    let mut style = (*ctx.style()).clone();
    style.spacing.item_spacing = egui::vec2(10.0, 8.0);
    style.spacing.button_padding = egui::vec2(12.0, 6.0);
    style.visuals.window_rounding = egui::Rounding::same(10.0);
    style.visuals.widgets.noninteractive.rounding = egui::Rounding::same(8.0);
    style.visuals.widgets.inactive.rounding = egui::Rounding::same(6.0);
    style.visuals.widgets.hovered.rounding = egui::Rounding::same(6.0);
    style.visuals.widgets.active.rounding = egui::Rounding::same(6.0);
    ctx.set_style(style);
}

#[derive(Default)]
struct AppLockerGui {
    config: Option<AppConfig>,
    config_error: Option<String>,
    passphrase_input: String,
    selected_app: Option<String>,
    confirm_remove_app: Option<String>,
    status_msg: String,

    // New Vault Modal State
    show_new_modal: bool,
    new_app_name: String,
    new_passphrase: String,
    new_confirm_passphrase: String,
    new_move_existing: bool,
    new_delete_original: bool,

    // Import Host Data Panel State
    import_app: Option<String>,
    import_passphrase: String,
    import_target_dir: String,
    import_delete_original: bool,
}

impl eframe::App for AppLockerGui {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        if self.config.is_none() && self.config_error.is_none() {
            match AppConfig::new() {
                Ok(c) => self.config = Some(c),
                Err(e) => self.config_error = Some(e.to_string()),
            }
        }

        if let Some(ref err) = self.config_error {
            egui::CentralPanel::default().show(ctx, |ui| {
                ui.heading("Error initializing AppLocker configuration");
                ui.label(err);
            });
            return;
        }

        let config = self.config.as_ref().unwrap().clone();

        egui::CentralPanel::default().show(ctx, |ui| {
            ui.horizontal(|ui| {
                ui.heading("🔒 App Locker");
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if ui.button("➕ New Vault").clicked() {
                        self.show_new_modal = true;
                    }
                });
            });
            ui.label("Isolated, encrypted application launcher");
            ui.separator();

            // Status message display
            if !self.status_msg.is_empty() {
                ui.colored_label(egui::Color32::LIGHT_BLUE, &self.status_msg);
                ui.add_space(4.0);
            }

            // List existing vaults
            let mut vaults = Vec::new();
            if config.vaults_dir.exists() {
                if let Ok(entries) = fs::read_dir(&config.vaults_dir) {
                    for entry in entries.flatten() {
                        if entry.path().is_dir() {
                            let name = entry.file_name().to_string_lossy().to_string();
                            let mount_path = config.get_mount_path(&name);
                            let is_mounted = vault::is_mounted(&mount_path);
                            vaults.push((name, is_mounted));
                        }
                    }
                }
            }

            vaults.sort_by(|a, b| a.0.cmp(&b.0));

            if vaults.is_empty() {
                ui.add_space(20.0);
                ui.label("No vaults created yet. Click '➕ New Vault' to get started.");
            } else {
                egui::ScrollArea::vertical()
                    .max_height(260.0)
                    .show(ui, |ui| {
                        for (app_name, is_mounted) in vaults {
                            ui.group(|ui| {
                                ui.horizontal(|ui| {
                                    ui.label(egui::RichText::new(&app_name).strong());

                                    if is_mounted {
                                        ui.colored_label(egui::Color32::GREEN, "● UNLOCKED");
                                    } else {
                                        ui.colored_label(egui::Color32::GRAY, "🔒 LOCKED");
                                    }

                                    ui.with_layout(
                                        egui::Layout::right_to_left(egui::Align::Center),
                                        |ui| {
                                            if ui.button("🗑️ Remove").clicked() {
                                                self.confirm_remove_app = Some(app_name.clone());
                                            }

                                            if ui.button("📌 Shortcut").clicked() {
                                                match shortcut::create_desktop_shortcut(
                                                    &app_name, None,
                                                ) {
                                                    Ok(p) => {
                                                        self.status_msg = format!(
                                                            "Desktop launcher created: {}",
                                                            p.display()
                                                        )
                                                    }
                                                    Err(e) => {
                                                        self.status_msg = format!(
                                                            "Error creating shortcut: {}",
                                                            e
                                                        )
                                                    }
                                                }
                                            }

                                            if is_mounted {
                                                if ui.button("Lock").clicked() {
                                                    let mount_path =
                                                        config.get_mount_path(&app_name);
                                                    let mut guard =
                                                        vault::VaultGuard::new(mount_path);
                                                    match guard.unmount() {
                                                        Ok(_) => {
                                                            self.status_msg =
                                                                format!("Locked '{}'", app_name)
                                                        }
                                                        Err(e) => {
                                                            self.status_msg = format!(
                                                                "Error locking '{}': {}",
                                                                app_name, e
                                                            )
                                                        }
                                                    }
                                                }
                                            } else {
                                                if ui.button("📥 Import").clicked() {
                                                    self.import_app = Some(app_name.clone());
                                                    self.import_passphrase.clear();
                                                    self.import_target_dir =
                                                        sandbox::resolve_known_app_dir(
                                                            &app_name, &app_name,
                                                        );
                                                    self.import_delete_original = false;
                                                }
                                                if ui.button("Unlock & Launch").clicked() {
                                                    self.selected_app = Some(app_name.clone());
                                                    self.passphrase_input.clear();
                                                }
                                            }
                                        },
                                    );
                                });
                            });
                            ui.add_space(4.0);
                        }
                    });
            }

            // Inline Delete Confirmation Section
            if let Some(ref app) = self.confirm_remove_app.clone() {
                ui.add_space(8.0);
                ui.separator();
                ui.colored_label(
                    egui::Color32::LIGHT_RED,
                    format!(
                        "⚠️ Permanently delete vault & encrypted data for '{}'?",
                        app
                    ),
                );
                ui.horizontal(|ui| {
                    if ui.button("Yes, Delete Vault").clicked() {
                        match vault::remove_vault(&config, app) {
                            Ok(_) => {
                                self.status_msg = format!("Vault '{}' permanently deleted.", app)
                            }
                            Err(e) => self.status_msg = format!("Error deleting vault: {}", e),
                        }
                        self.confirm_remove_app = None;
                    }

                    if ui.button("Cancel").clicked() {
                        self.confirm_remove_app = None;
                    }
                });
            }

            // Inline Unlock / Launch Section
            if let Some(ref app) = self.selected_app.clone() {
                ui.add_space(10.0);
                ui.separator();
                ui.heading(format!("Unlock & Launch '{}'", app));

                ui.horizontal(|ui| {
                    ui.label("Passphrase:");
                    let text_edit = ui.add(
                        egui::TextEdit::singleline(&mut self.passphrase_input)
                            .password(true)
                            .hint_text("Enter vault passphrase"),
                    );
                    if text_edit.lost_focus() && ctx.input(|i| i.key_pressed(egui::Key::Enter)) {
                        self.trigger_launch(&config, app);
                    }
                });

                ui.horizontal(|ui| {
                    if ui.button("🚀 Launch").clicked() {
                        self.trigger_launch(&config, app);
                    }

                    if ui.button("Cancel").clicked() {
                        self.selected_app = None;
                        self.passphrase_input.clear();
                    }
                });
            }

            // New Vault Modal / Panel
            if self.show_new_modal {
                ui.add_space(10.0);
                egui::Frame::group(ui.style())
                    .inner_margin(egui::Margin::same(14.0))
                    .show(ui, |ui| {
                        ui.heading("Create New App Vault");
                        ui.add_space(6.0);

                        egui::Grid::new("new_vault_grid")
                            .num_columns(2)
                            .spacing([12.0, 8.0])
                            .show(ui, |ui| {
                                ui.label("App Name:");
                                ui.add(
                                    egui::TextEdit::singleline(&mut self.new_app_name)
                                        .desired_width(240.0)
                                        .hint_text("e.g. brave, code, gedit"),
                                );
                                ui.end_row();

                                ui.label("Passphrase:");
                                ui.add(
                                    egui::TextEdit::singleline(&mut self.new_passphrase)
                                        .password(true)
                                        .desired_width(240.0),
                                );
                                ui.end_row();

                                ui.label("Confirm:");
                                ui.add(
                                    egui::TextEdit::singleline(&mut self.new_confirm_passphrase)
                                        .password(true)
                                        .desired_width(240.0),
                                );
                                ui.end_row();
                            });

                        ui.add_space(4.0);
                        ui.checkbox(
                            &mut self.new_move_existing,
                            "Move / import existing host app data into this vault",
                        );
                        if self.new_move_existing {
                            ui.indent("move_existing_indent", |ui| {
                                ui.checkbox(
                                    &mut self.new_delete_original,
                                    "Delete original unencrypted host files after import",
                                );
                            });
                        }

                        ui.add_space(8.0);
                        ui.horizontal(|ui| {
                            let create_btn = egui::Button::new(
                                egui::RichText::new("Create Vault & Shortcut").strong(),
                            )
                            .fill(egui::Color32::from_rgb(37, 99, 235));
                            if ui.add(create_btn).clicked() {
                                let name = self.new_app_name.trim().to_string();
                                if let Err(e) = config::validate_app_name(&name) {
                                    self.status_msg = e.to_string();
                                } else if self.new_passphrase.is_empty() {
                                    self.status_msg = "Passphrase cannot be empty.".to_string();
                                } else if self.new_passphrase != self.new_confirm_passphrase {
                                    self.status_msg = "Passphrases do not match.".to_string();
                                } else {
                                    let vault_path = config.get_vault_path(&name);
                                    let mount_path = config.get_mount_path(&name);
                                    match vault::init_vault_with_passphrase(
                                        &vault_path,
                                        &self.new_passphrase,
                                    ) {
                                        Ok(_) => {
                                            if self.new_move_existing {
                                                let target_subpath =
                                                    sandbox::resolve_known_app_dir(&name, &name);
                                                match vault::mount_vault_with_passphrase(
                                                    &vault_path,
                                                    &mount_path,
                                                    &self.new_passphrase,
                                                ) {
                                                    Ok(guard) => {
                                                        let _ = vault::import_app_data(
                                                            &guard.mount_path,
                                                            &target_subpath,
                                                            self.new_delete_original,
                                                        );
                                                        drop(guard);
                                                    }
                                                    Err(e) => {
                                                        self.status_msg = format!(
                                                            "Vault created, but import failed: {}",
                                                            e
                                                        );
                                                    }
                                                }
                                            }
                                            let _ = shortcut::create_desktop_shortcut(&name, None);
                                            self.status_msg = format!(
                                                "Vault '{}' & Desktop Shortcut created successfully!",
                                                name
                                            );
                                            self.show_new_modal = false;
                                            self.new_app_name.clear();
                                            self.new_passphrase.clear();
                                            self.new_confirm_passphrase.clear();
                                            self.new_move_existing = false;
                                            self.new_delete_original = false;
                                        }
                                        Err(e) => {
                                            self.status_msg =
                                                format!("Error creating vault: {}", e);
                                        }
                                    }
                                }
                            }

                            if ui.button("Cancel").clicked() {
                                self.show_new_modal = false;
                            }
                        });
                    });
            }

            // Import Host Data Panel
            if let Some(ref app) = self.import_app.clone() {
                ui.add_space(10.0);
                ui.separator();
                ui.heading(format!("Import Host Data into '{}'", app));

                ui.horizontal(|ui| {
                    ui.label("Passphrase:");
                    ui.add(
                        egui::TextEdit::singleline(&mut self.import_passphrase)
                            .password(true)
                            .hint_text("Enter vault passphrase"),
                    );
                });

                ui.horizontal(|ui| {
                    ui.label("Host Dir:");
                    ui.text_edit_singleline(&mut self.import_target_dir);
                });

                ui.checkbox(
                    &mut self.import_delete_original,
                    "Delete original unencrypted host files after import",
                );

                ui.horizontal(|ui| {
                    if ui.button("📥 Import Data").clicked() {
                        let vault_path = config.get_vault_path(app);
                        let mount_path = config.get_mount_path(app);
                        let target_subpath = self.import_target_dir.trim().to_string();
                        if target_subpath.is_empty() {
                            self.status_msg = "Host directory name cannot be empty.".to_string();
                        } else {
                            match vault::mount_vault_with_passphrase(
                                &vault_path,
                                &mount_path,
                                &self.import_passphrase,
                            ) {
                                Ok(guard) => {
                                    match vault::import_app_data(
                                        &guard.mount_path,
                                        &target_subpath,
                                        self.import_delete_original,
                                    ) {
                                        Ok(_) => {
                                            self.status_msg = format!(
                                                "Imported '{}' data into vault '{}'.",
                                                target_subpath, app
                                            );
                                            self.import_app = None;
                                            self.import_passphrase.clear();
                                        }
                                        Err(e) => {
                                            self.status_msg = format!("Import failed: {}", e);
                                        }
                                    }
                                    drop(guard);
                                }
                                Err(e) => {
                                    self.status_msg = format!("Mount failed: {}", e);
                                }
                            }
                        }
                    }

                    if ui.button("Cancel").clicked() {
                        self.import_app = None;
                        self.import_passphrase.clear();
                    }
                });
            }
        });
    }
}

impl AppLockerGui {
    fn trigger_launch(&mut self, config: &AppConfig, app_name: &str) {
        let vault_path = config.get_vault_path(app_name);
        let mount_path = config.get_mount_path(app_name);
        let passphrase = self.passphrase_input.clone();
        let app = app_name.to_string();

        match vault::mount_vault_with_passphrase(&vault_path, &mount_path, &passphrase) {
            Ok(guard) => {
                self.status_msg = format!("Vault '{}' mounted. Spawning sandboxed app...", app);
                let app_exec = app.clone();
                std::thread::spawn(move || {
                    let _ = sandbox::run_sandboxed_app(
                        &app,
                        &app_exec,
                        &[],
                        &guard.mount_path,
                        None,
                        false,
                    );
                    drop(guard);
                });
                self.selected_app = None;
                self.passphrase_input.clear();
            }
            Err(e) => {
                self.status_msg = format!("Mount failed: {}", e);
            }
        }
    }
}
