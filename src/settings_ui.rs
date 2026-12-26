use crate::elevation::is_process_elevated;
use crate::icons::count_cached_icons;
use crate::settings::{config_dir, local_cache_dir, CenrustSettings};
use crate::theme::{
    apply_clean_visuals, install_windows_fonts, paint_rounded_vgradient, resolve_palette,
    Appearance, Palette,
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
    RestartAsAdmin,
}

pub struct SettingsViewState {
    pub tab: SettingsTab,
    pub draft: CenrustSettings,
    pub new_extra_dir: String,
    pub new_excluded_dir: String,
    pub status_msg: Option<(bool, String)>,
    pub app_count: usize,
    pub icon_count: usize,
    pub is_elevated: bool,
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
            is_elevated: is_process_elevated(),
            fonts_installed: false,
        }
    }

    pub fn sync_stats(&mut self, app_count: usize) {
        self.app_count = app_count;
        self.icon_count = count_cached_icons();
        self.is_elevated = is_process_elevated();
    }
}

fn setting_row(
    ui: &mut egui::Ui,
    p: Palette,
    label: &str,
    description: &str,
    add_control: impl FnOnce(&mut egui::Ui),
) {
    ui.horizontal(|ui| {
        ui.vertical(|ui| {
            ui.set_max_width(250.0);
            ui.label(RichText::new(label).color(p.text_primary).size(13.0));
            ui.label(RichText::new(description).color(p.text_muted).size(11.5));
        });
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), add_control);
    });
    ui.add_space(10.0);
    let (r, _) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 1.0), egui::Sense::hover());
    ui.painter().rect_filled(r, CornerRadius::ZERO, p.divider);
    ui.add_space(10.0);
}

pub fn render_settings_ui(ctx: &egui::Context, state: &mut SettingsViewState) -> Vec<SettingsAction> {
    let mut actions = Vec::new();

    if !state.fonts_installed {
        install_windows_fonts(ctx);
        state.fonts_installed = true;
    }

    let p = resolve_palette(state.draft.appearance);
    apply_clean_visuals(ctx, p, false);

    // Bottom bar
    egui::TopBottomPanel::bottom("settings_footer")
        .frame(
            egui::Frame::new()
                .fill(p.popover_bottom)
                .inner_margin(Margin::symmetric(18, 10))
                .stroke(Stroke::new(1.0_f32, p.divider)),
        )
        .show(ctx, |ui| {
            ui.horizontal(|ui| {
                if let Some((is_err, ref text)) = state.status_msg {
                    let color = if is_err { p.danger } else { p.ok };
                    ui.label(RichText::new(text).color(color).size(12.0));
                } else {
                    ui.label(
                        RichText::new("Changes apply live when saved")
                            .color(p.text_muted)
                            .size(12.0),
                    );
                }

                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    let save_btn = egui::Button::new(
                        RichText::new("Save").color(p.text_primary).size(12.5),
                    )
                    .fill(p.lens_top)
                    .stroke(Stroke::new(1.0_f32, p.lens_stroke))
                    .corner_radius(CornerRadius::same(7))
                    .min_size(Vec2::new(76.0, 28.0));

                    if ui.add(save_btn).clicked() {
                        actions.push(SettingsAction::Save(state.draft.clone()));
                    }
                });
            });
        });

    // Sidebar
    egui::SidePanel::left("settings_sidebar")
        .exact_width(152.0)
        .resizable(false)
        .frame(
            egui::Frame::new()
                .fill(p.popover_top)
                .inner_margin(Margin::same(12))
                .stroke(Stroke::new(1.0_f32, p.divider)),
        )
        .show(ctx, |ui| {
            ui.add_space(4.0);
            ui.label(RichText::new("Cenrust").color(p.text_primary).size(14.5).strong());
            ui.label(
                RichText::new(if state.is_elevated {
                    "Settings · Admin"
                } else {
                    "Settings"
                })
                .color(p.text_muted)
                .size(11.5),
            );
            ui.add_space(16.0);

            for (tab, label) in [
                (SettingsTab::General, "General"),
                (SettingsTab::Shortcuts, "Shortcuts"),
                (SettingsTab::Search, "Search & Index"),
                (SettingsTab::About, "About"),
            ] {
                let selected = state.tab == tab;
                let (rect, resp) = ui.allocate_exact_size(
                    Vec2::new(ui.available_width(), 32.0),
                    egui::Sense::click(),
                );
                if selected {
                    paint_rounded_vgradient(
                        ui.painter(),
                        rect,
                        8.0,
                        p.lens_top,
                        None,
                        p.lens_bottom,
                    );
                    ui.painter().rect_stroke(
                        rect,
                        CornerRadius::same(8),
                        Stroke::new(1.0_f32, p.lens_stroke),
                        egui::StrokeKind::Inside,
                    );
                } else if resp.hovered() {
                    ui.painter().rect_filled(rect, CornerRadius::same(8), p.keycap_bg);
                }
                ui.painter().text(
                    egui::Pos2::new(rect.left() + 12.0, rect.center().y),
                    egui::Align2::LEFT_CENTER,
                    label,
                    egui::FontId::proportional(13.0),
                    if selected { p.text_primary } else { p.text_muted },
                );
                if resp.clicked() {
                    state.tab = tab;
                }
                ui.add_space(3.0);
            }
        });

    // Central panel with subtle optical glass vertical gradient over a clean base
    egui::CentralPanel::default()
        .frame(egui::Frame::new().fill(Color32::TRANSPARENT).inner_margin(Margin::ZERO))
        .show(ctx, |ui| {
            let full = ui.available_rect_before_wrap();
            let base = Color32::from_rgb(p.settings_bg.r(), p.settings_bg.g(), p.settings_bg.b());
            ui.painter().rect_filled(full, CornerRadius::ZERO, base);
            paint_rounded_vgradient(
                ui.painter(),
                full,
                0.0,
                p.glass_top,
                Some(p.glass_mid),
                p.glass_bottom,
            );
            ui.scope_builder(
                egui::UiBuilder::new().max_rect(full.shrink(22.0)),
                |ui| {
                    egui::ScrollArea::vertical().show(ui, |ui| match state.tab {
                        SettingsTab::General => {
                            ui.label(
                                RichText::new("General")
                                    .color(p.text_primary)
                                    .size(16.5)
                                    .strong(),
                            );
                            ui.add_space(16.0);

                            setting_row(
                                ui,
                                p,
                                "Appearance",
                                "Light, Dark, or follow Windows",
                                |ui| {
                                    egui::Frame::new()
                                        .fill(p.keycap_bg)
                                        .stroke(Stroke::new(1.0_f32, p.keycap_border))
                                        .corner_radius(CornerRadius::same(7))
                                        .inner_margin(Margin::same(2))
                                        .show(ui, |ui| {
                                            ui.horizontal(|ui| {
                                                ui.spacing_mut().item_spacing.x = 2.0;
                                                for (mode, label) in [
                                                    (Appearance::System, "System"),
                                                    (Appearance::Dark, "Dark"),
                                                    (Appearance::Light, "Light"),
                                                ] {
                                                    let selected = state.draft.appearance == mode;
                                                    let btn = egui::Button::new(
                                                        RichText::new(label)
                                                            .color(if selected {
                                                                p.text_primary
                                                            } else {
                                                                p.text_muted
                                                            })
                                                            .size(12.0),
                                                    )
                                                    .fill(if selected {
                                                        p.lens_top
                                                    } else {
                                                        Color32::TRANSPARENT
                                                    })
                                                    .stroke(if selected {
                                                        Stroke::new(1.0_f32, p.lens_stroke)
                                                    } else {
                                                        Stroke::NONE
                                                    })
                                                    .corner_radius(CornerRadius::same(5))
                                                    .min_size(Vec2::new(54.0, 24.0));
                                                    if ui.add(btn).clicked() {
                                                        state.draft.appearance = mode;
                                                    }
                                                }
                                            });
                                        });
                                },
                            );

                            setting_row(
                                ui,
                                p,
                                "Privilege level",
                                if state.is_elevated {
                                    "Elevated Administrator"
                                } else {
                                    "Standard user token"
                                },
                                |ui| {
                                    if state.is_elevated {
                                        ui.label(
                                            RichText::new("Admin")
                                                .color(p.ok)
                                                .monospace()
                                                .size(12.0),
                                        );
                                    } else if ui.button("Restart as Administrator").clicked() {
                                        actions.push(SettingsAction::RestartAsAdmin);
                                    }
                                },
                            );

                            setting_row(
                                ui,
                                p,
                                "Launch at startup",
                                "Start quietly in the system tray on sign-in",
                                |ui| {
                                    ui.checkbox(&mut state.draft.launch_at_startup, "");
                                },
                            );

                            setting_row(
                                ui,
                                p,
                                "Hide on blur",
                                "Dismiss launcher when clicking outside",
                                |ui| {
                                    ui.checkbox(&mut state.draft.hide_on_blur, "");
                                },
                            );

                            setting_row(
                                ui,
                                p,
                                "Maximum results",
                                "Visible rows in root search (3–15)",
                                |ui| {
                                    ui.label(
                                        RichText::new(state.draft.max_results.to_string())
                                            .color(p.text_primary)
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
                            ui.label(
                                RichText::new("Shortcuts")
                                    .color(p.text_primary)
                                    .size(16.5)
                                    .strong(),
                            );
                            ui.add_space(16.0);

                            setting_row(
                                ui,
                                p,
                                "Toggle launcher",
                                "Global shortcut to show or hide Cenrust",
                                |ui| {
                                    if ui.small_button("Reset").clicked() {
                                        state.draft.toggle_hotkey = "Alt+Space".to_string();
                                    }
                                    ui.add(
                                        egui::TextEdit::singleline(&mut state.draft.toggle_hotkey)
                                            .desired_width(132.0)
                                            .font(egui::FontId::monospace(12.0)),
                                    );
                                },
                            );

                            setting_row(
                                ui,
                                p,
                                "Clipboard history",
                                "Open recent copied snippets (also 'cb')",
                                |ui| {
                                    if ui.small_button("Reset").clicked() {
                                        state.draft.clipboard_hotkey = "Alt+V".to_string();
                                    }
                                    ui.add(
                                        egui::TextEdit::singleline(
                                            &mut state.draft.clipboard_hotkey,
                                        )
                                        .desired_width(132.0)
                                        .font(egui::FontId::monospace(12.0)),
                                    );
                                },
                            );

                            ui.label(
                                RichText::new(
                                    "If a shortcut is already taken by another app, Cenrust keeps your previous hotkey active and shows an error below.",
                                )
                                .color(p.text_muted)
                                .size(11.5),
                            );
                        }

                        SettingsTab::Search => {
                            ui.label(
                                RichText::new("Search & Index")
                                    .color(p.text_primary)
                                    .size(16.5)
                                    .strong(),
                            );
                            ui.add_space(16.0);

                            ui.label(
                                RichText::new("Extra file search folders")
                                    .color(p.text_primary)
                                    .size(13.0),
                            );
                            ui.label(
                                RichText::new("Searched alongside Desktop, Documents, and Downloads")
                                    .color(p.text_muted)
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
                                    ui.label(
                                        RichText::new(dir).color(p.text_muted).monospace().size(11.5),
                                    );
                                    ui.with_layout(
                                        egui::Layout::right_to_left(egui::Align::Center),
                                        |ui| {
                                            if ui.small_button("×").clicked() {
                                                rm_extra = Some(i);
                                            }
                                        },
                                    );
                                });
                            }
                            if let Some(i) = rm_extra {
                                state.draft.extra_search_dirs.remove(i);
                            }

                            ui.add_space(14.0);
                            ui.label(
                                RichText::new("Excluded folder names")
                                    .color(p.text_primary)
                                    .size(13.0),
                            );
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
                            ui.label(
                                RichText::new("Maintenance").color(p.text_primary).size(13.0),
                            );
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
                                        RichText::new("Reset Defaults").color(p.danger),
                                    ))
                                    .clicked()
                                {
                                    actions.push(SettingsAction::Reset);
                                }
                            });
                        }

                        SettingsTab::About => {
                            ui.label(
                                RichText::new("About")
                                    .color(p.text_primary)
                                    .size(16.5)
                                    .strong(),
                            );
                            ui.add_space(16.0);

                            setting_row(
                                ui,
                                p,
                                "Cenrust",
                                "Pure Rust launcher for Windows 11 (eframe / egui)",
                                |ui| {
                                    ui.label(
                                        RichText::new(format!("v{}", env!("CARGO_PKG_VERSION")))
                                            .color(p.text_muted)
                                            .monospace()
                                            .size(12.0),
                                    );
                                },
                            );
                            setting_row(
                                ui,
                                p,
                                "Privilege level",
                                if state.is_elevated {
                                    "Elevated Administrator"
                                } else {
                                    "Standard"
                                },
                                |ui| {
                                    if !state.is_elevated
                                        && ui.button("Restart as Administrator").clicked()
                                    {
                                        actions.push(SettingsAction::RestartAsAdmin);
                                    }
                                },
                            );
                            setting_row(
                                ui,
                                p,
                                "Indexed applications",
                                "Start Menu, App Paths & UWP",
                                |ui| {
                                    ui.label(
                                        RichText::new(state.app_count.to_string())
                                            .color(p.text_primary)
                                            .monospace()
                                            .size(12.5),
                                    );
                                },
                            );
                            setting_row(
                                ui,
                                p,
                                "Cached icons",
                                "Arrow-free 48×48 PNGs on disk",
                                |ui| {
                                    ui.label(
                                        RichText::new(state.icon_count.to_string())
                                            .color(p.text_primary)
                                            .monospace()
                                            .size(12.5),
                                    );
                                },
                            );
                            setting_row(
                                ui,
                                p,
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
                                p,
                                "Cache directory",
                                &local_cache_dir()
                                    .map(|d| d.to_string_lossy().to_string())
                                    .unwrap_or_else(|| r"%LOCALAPPDATA%\Cenrust".to_string()),
                                |_| {},
                            );
                        }
                    });
                },
            );
        });

    actions
}
