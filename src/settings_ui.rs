use crate::icons::count_cached_icons;
use crate::settings::{config_dir, local_cache_dir, CenrustSettings};
use crate::theme::{
    apply_clean_visuals, install_windows_fonts, palette_for, DANGER, TEXT_FOOTER_LABEL,
    TEXT_META, TEXT_ROW_ACTIVE, TEXT_ROW_INACTIVE,
};
use eframe::egui::{self, Color32, CornerRadius, Margin, RichText, Stroke, Vec2};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SettingsTab {
    General,
    Shortcuts,
    Search,
    About,
}

#[derive(Debug, Clone)]
pub enum SettingsAction {
    Save(CenrustSettings),
    Reset,
    Reindex,
    ClearIcons,
    ClearUsage,
    OpenConfigFolder,
}

pub struct SettingsViewState {
    pub tab: SettingsTab,
    pub draft: CenrustSettings,
    pub new_extra_dir: String,
    pub new_excluded_dir: String,
    pub status_msg: Option<(bool, String)>,
    pub app_count: usize,
    pub icon_count: usize,
    fonts_installed: bool,
}

impl SettingsViewState {
    pub fn new(initial: CenrustSettings) -> Self {
        Self {
            tab: SettingsTab::General,
            draft: initial,
            new_extra_dir: String::new(),
            new_excluded_dir: String::new(),
            status_msg: None,
            app_count: 0,
            icon_count: count_cached_icons(),
            fonts_installed: false,
        }
    }

    pub fn sync_stats(&mut self, app_count: usize) {
        self.app_count = app_count;
        self.icon_count = count_cached_icons();
    }
}

fn setting_row(
    ui: &mut egui::Ui,
    divider: Color32,
    label: &str,
    description: &str,
    add_control: impl FnOnce(&mut egui::Ui),
) {
    ui.horizontal(|ui| {
        ui.vertical(|ui| {
            ui.set_max_width(255.0);
            ui.label(RichText::new(label).color(TEXT_ROW_ACTIVE).size(13.0));
            ui.label(RichText::new(description).color(TEXT_META).size(11.5));
        });
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), add_control);
    });
    ui.add_space(10.0);
    let (r, _) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 1.0), egui::Sense::hover());
    ui.painter().rect_filled(r, CornerRadius::ZERO, divider);
    ui.add_space(10.0);
}

pub fn render_settings_ui(ctx: &egui::Context, state: &mut SettingsViewState) -> Vec<SettingsAction> {
    let mut actions = Vec::new();

    if !state.fonts_installed {
        install_windows_fonts(ctx);
        state.fonts_installed = true;
    }

    let p = palette_for(&state.draft.theme);
    apply_clean_visuals(ctx, p.settings_bg, p.accent);

    // Flat bottom save bar
    egui::TopBottomPanel::bottom("settings_footer")
        .frame(
            egui::Frame::new()
                .fill(p.settings_bg)
                .inner_margin(Margin::symmetric(18, 10))
                .stroke(Stroke::new(1.0_f32, p.footer_divider)),
        )
        .show(ctx, |ui| {
            ui.horizontal(|ui| {
                if let Some((is_err, ref text)) = state.status_msg {
                    let color = if is_err {
                        DANGER
                    } else {
                        Color32::from_rgb(134, 210, 155)
                    };
                    ui.label(RichText::new(text).color(color).size(11.5));
                } else {
                    ui.label(
                        RichText::new("Changes apply live when saved")
                            .color(TEXT_FOOTER_LABEL)
                            .size(11.5),
                    );
                }

                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    let save_btn = egui::Button::new(
                        RichText::new("Save").color(Color32::WHITE).size(12.5),
                    )
                    .fill(p.accent)
                    .stroke(Stroke::NONE)
                    .corner_radius(CornerRadius::same(6))
                    .min_size(Vec2::new(76.0, 28.0));

                    if ui.add(save_btn).clicked() {
                        actions.push(SettingsAction::Save(state.draft.clone()));
                    }
                });
            });
        });

    // Minimal sidebar
    egui::SidePanel::left("settings_sidebar")
        .exact_width(148.0)
        .resizable(false)
        .frame(
            egui::Frame::new()
                .fill(Color32::from_rgba_unmultiplied(0, 0, 0, 42))
                .inner_margin(Margin::same(12))
                .stroke(Stroke::new(1.0_f32, p.footer_divider)),
        )
        .show(ctx, |ui| {
            ui.add_space(4.0);
            ui.label(RichText::new("Cenrust").color(TEXT_ROW_ACTIVE).size(14.5).strong());
            ui.label(RichText::new("Settings").color(TEXT_META).size(11.0));
            ui.add_space(16.0);

            for (tab, label) in [
                (SettingsTab::General, "General"),
                (SettingsTab::Shortcuts, "Shortcuts"),
                (SettingsTab::Search, "Search & Index"),
                (SettingsTab::About, "About"),
            ] {
                let selected = state.tab == tab;
                let (rect, resp) = ui.allocate_exact_size(
                    Vec2::new(ui.available_width(), 30.0),
                    egui::Sense::click(),
                );
                if selected {
                    ui.painter().rect_filled(
                        rect,
                        CornerRadius::same(6),
                        Color32::from_rgba_unmultiplied(255, 255, 255, 16),
                    );
                    let pill = egui::Rect::from_center_size(
                        egui::Pos2::new(rect.left() + 2.0, rect.center().y),
                        Vec2::new(2.0, 14.0),
                    );
                    ui.painter().rect_filled(pill, CornerRadius::same(1), p.accent);
                } else if resp.hovered() {
                    ui.painter().rect_filled(
                        rect,
                        CornerRadius::same(6),
                        Color32::from_rgba_unmultiplied(255, 255, 255, 8),
                    );
                }
                ui.painter().text(
                    egui::Pos2::new(rect.left() + 12.0, rect.center().y),
                    egui::Align2::LEFT_CENTER,
                    label,
                    egui::FontId::proportional(12.5),
                    if selected { TEXT_ROW_ACTIVE } else { TEXT_META },
                );
                if resp.clicked() {
                    state.tab = tab;
                }
                ui.add_space(2.0);
            }
        });

    // Main content
    egui::CentralPanel::default()
        .frame(egui::Frame::new().fill(p.settings_bg).inner_margin(Margin::same(22)))
        .show(ctx, |ui| {
            egui::ScrollArea::vertical().show(ui, |ui| match state.tab {
                SettingsTab::General => {
                    ui.label(RichText::new("General").color(TEXT_ROW_ACTIVE).size(16.0).strong());
                    ui.add_space(16.0);

                    setting_row(ui, p.divider, "Theme", "Surface tone for launcher & settings", |ui| {
                        for (id, label) in [
                            ("rust", "Rust"),
                            ("obsidian", "Obsidian"),
                            ("glass", "Glass"),
                        ] {
                            let selected = state.draft.theme == id;
                            let btn = egui::Button::new(
                                RichText::new(label)
                                    .color(if selected { TEXT_ROW_ACTIVE } else { TEXT_META })
                                    .size(12.0),
                            )
                            .fill(if selected {
                                Color32::from_rgba_unmultiplied(255, 255, 255, 20)
                            } else {
                                Color32::TRANSPARENT
                            })
                            .stroke(if selected {
                                Stroke::new(1.0_f32, p.accent)
                            } else {
                                Stroke::new(1.0_f32, Color32::from_white_alpha(18))
                            })
                            .corner_radius(CornerRadius::same(6));
                            if ui.add(btn).clicked() {
                                state.draft.theme = id.to_string();
                            }
                        }
                    });

                    setting_row(
                        ui,
                        p.divider,
                        "Launch at startup",
                        "Start quietly in the system tray on sign-in",
                        |ui| {
                            ui.checkbox(&mut state.draft.launch_at_startup, "");
                        },
                    );

                    setting_row(
                        ui,
                        p.divider,
                        "Hide on blur",
                        "Dismiss launcher when focus leaves the bar",
                        |ui| {
                            ui.checkbox(&mut state.draft.hide_on_blur, "");
                        },
                    );

                    setting_row(
                        ui,
                        p.divider,
                        "Maximum results",
                        "Visible rows in search palette (3–15)",
                        |ui| {
                            ui.label(
                                RichText::new(state.draft.max_results.to_string())
                                    .color(TEXT_ROW_ACTIVE)
                                    .monospace()
                                    .size(12.0),
                            );
                            ui.add(
                                egui::Slider::new(&mut state.draft.max_results, 3..=15)
                                    .show_value(false),
                            );
                        },
                    );
                }

                SettingsTab::Shortcuts => {
                    ui.label(RichText::new("Shortcuts").color(TEXT_ROW_ACTIVE).size(16.0).strong());
                    ui.add_space(16.0);

                    setting_row(
                        ui,
                        p.divider,
                        "Toggle launcher",
                        "Global shortcut to show or hide Cenrust",
                        |ui| {
                            if ui.small_button("Reset").clicked() {
                                state.draft.toggle_hotkey = "Alt+Space".to_string();
                            }
                            ui.add(
                                egui::TextEdit::singleline(&mut state.draft.toggle_hotkey)
                                    .desired_width(130.0)
                                    .font(egui::FontId::monospace(12.0)),
                            );
                        },
                    );

                    setting_row(
                        ui,
                        p.divider,
                        "Clipboard history",
                        "Open recent copied snippets (also 'cb')",
                        |ui| {
                            if ui.small_button("Reset").clicked() {
                                state.draft.clipboard_hotkey = "Alt+V".to_string();
                            }
                            ui.add(
                                egui::TextEdit::singleline(&mut state.draft.clipboard_hotkey)
                                    .desired_width(130.0)
                                    .font(egui::FontId::monospace(12.0)),
                            );
                        },
                    );

                    ui.label(
                        RichText::new(
                            "If a shortcut is already in use by another app, Cenrust keeps your previous hotkey active and shows an error below.",
                        )
                        .color(TEXT_META)
                        .size(11.5),
                    );
                }

                SettingsTab::Search => {
                    ui.label(
                        RichText::new("Search & Index")
                            .color(TEXT_ROW_ACTIVE)
                            .size(16.0)
                            .strong(),
                    );
                    ui.add_space(16.0);

                    ui.label(RichText::new("Extra file search folders").color(TEXT_ROW_ACTIVE).size(13.0));
                    ui.label(
                        RichText::new("Searched alongside Desktop, Documents, and Downloads")
                            .color(TEXT_META)
                            .size(11.5),
                    );
                    ui.add_space(6.0);
                    ui.horizontal(|ui| {
                        ui.add(
                            egui::TextEdit::singleline(&mut state.new_extra_dir)
                                .hint_text(r"C:\Users\You\Projects")
                                .font(egui::FontId::monospace(11.5))
                                .desired_width(ui.available_width() - 56.0),
                        );
                        if ui.button("Add").clicked() {
                            let t = state.new_extra_dir.trim().to_string();
                            if !t.is_empty() && !state.draft.extra_search_dirs.contains(&t) {
                                state.draft.extra_search_dirs.push(t);
                            }
                            state.new_extra_dir.clear();
                        }
                    });
                    ui.add_space(6.0);
                    let mut rm_extra = None;
                    for (i, dir) in state.draft.extra_search_dirs.iter().enumerate() {
                        ui.horizontal(|ui| {
                            ui.label(RichText::new(dir).color(TEXT_ROW_INACTIVE).monospace().size(11.5));
                            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                if ui.small_button("×").clicked() {
                                    rm_extra = Some(i);
                                }
                            });
                        });
                    }
                    if let Some(i) = rm_extra {
                        state.draft.extra_search_dirs.remove(i);
                    }

                    ui.add_space(14.0);
                    ui.label(RichText::new("Excluded folder names").color(TEXT_ROW_ACTIVE).size(13.0));
                    ui.add_space(6.0);
                    ui.horizontal(|ui| {
                        ui.add(
                            egui::TextEdit::singleline(&mut state.new_excluded_dir)
                                .hint_text("venv")
                                .font(egui::FontId::monospace(11.5))
                                .desired_width(ui.available_width() - 56.0),
                        );
                        if ui.button("Add").clicked() {
                            let t = state.new_excluded_dir.trim().to_string();
                            if !t.is_empty() && !state.draft.excluded_dirs.contains(&t) {
                                state.draft.excluded_dirs.push(t);
                            }
                            state.new_excluded_dir.clear();
                        }
                    });
                    ui.add_space(6.0);
                    let mut rm_excl = None;
                    ui.horizontal_wrapped(|ui| {
                        for (i, dir) in state.draft.excluded_dirs.iter().enumerate() {
                            if ui.small_button(format!("{dir} ×")).clicked() {
                                rm_excl = Some(i);
                            }
                        }
                    });
                    if let Some(i) = rm_excl {
                        state.draft.excluded_dirs.remove(i);
                    }

                    ui.add_space(18.0);
                    ui.label(RichText::new("Maintenance").color(TEXT_ROW_ACTIVE).size(13.0));
                    ui.add_space(8.0);
                    ui.horizontal_wrapped(|ui| {
                        if ui.button("Rebuild Index").clicked() {
                            actions.push(SettingsAction::Reindex);
                        }
                        if ui.button("Clear Icons").clicked() {
                            actions.push(SettingsAction::ClearIcons);
                        }
                        if ui.button("Clear Usage").clicked() {
                            actions.push(SettingsAction::ClearUsage);
                        }
                        if ui
                            .add(egui::Button::new(
                                RichText::new("Reset Defaults").color(DANGER),
                            ))
                            .clicked()
                        {
                            actions.push(SettingsAction::Reset);
                        }
                    });
                }

                SettingsTab::About => {
                    ui.label(RichText::new("About").color(TEXT_ROW_ACTIVE).size(16.0).strong());
                    ui.add_space(16.0);

                    setting_row(
                        ui,
                        p.divider,
                        "Cenrust",
                        "Pure Rust launcher for Windows 11 (eframe / egui)",
                        |ui| {
                            ui.label(
                                RichText::new(format!("v{}", env!("CARGO_PKG_VERSION")))
                                    .color(TEXT_META)
                                    .monospace()
                                    .size(12.0),
                            );
                        },
                    );
                    setting_row(ui, p.divider, "Indexed applications", "Start Menu, App Paths & UWP", |ui| {
                        ui.label(
                            RichText::new(state.app_count.to_string())
                                .color(TEXT_ROW_ACTIVE)
                                .monospace()
                                .size(12.5),
                        );
                    });
                    setting_row(ui, p.divider, "Cached icons", "Arrow-free 48×48 PNGs on disk", |ui| {
                        ui.label(
                            RichText::new(state.icon_count.to_string())
                                .color(TEXT_ROW_ACTIVE)
                                .monospace()
                                .size(12.5),
                        );
                    });
                    setting_row(
                        ui,
                        p.divider,
                        "Configuration",
                        &config_dir()
                            .map(|d| d.to_string_lossy().to_string())
                            .unwrap_or_else(|| r"%APPDATA%\cenrust".to_string()),
                        |ui| {
                            if ui.button("Open folder").clicked() {
                                actions.push(SettingsAction::OpenConfigFolder);
                            }
                        },
                    );
                    setting_row(
                        ui,
                        p.divider,
                        "Cache directory",
                        &local_cache_dir()
                            .map(|d| d.to_string_lossy().to_string())
                            .unwrap_or_else(|| r"%LOCALAPPDATA%\Cenrust".to_string()),
                        |_| {},
                    );
                }
            });
        });

    actions
}
