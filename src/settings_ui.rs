use crate::icons::count_cached_icons;
use crate::settings::{config_dir, local_cache_dir, CenrustSettings};
use crate::action_icons::{ORANGE_BRIGHT, ORANGE_DEEP};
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
    pub status_msg: Option<(bool, String)>, // (is_error, text)
    pub app_count: usize,
    pub icon_count: usize,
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
        }
    }

    pub fn sync_stats(&mut self, app_count: usize) {
        self.app_count = app_count;
        self.icon_count = count_cached_icons();
    }
}

pub fn render_settings_ui(ctx: &egui::Context, state: &mut SettingsViewState) -> Vec<SettingsAction> {
    let mut actions = Vec::new();

    let (bg, panel_bg) = match state.draft.theme.as_str() {
        "rust" => (Color32::from_rgb(22, 16, 14), Color32::from_rgb(31, 22, 19)),
        "obsidian" => (Color32::from_rgb(17, 17, 20), Color32::from_rgb(25, 25, 30)),
        _ => (Color32::from_rgb(15, 16, 24), Color32::from_rgb(23, 25, 36)),
    };

    let mut visuals = egui::Visuals::dark();
    visuals.panel_fill = bg;
    visuals.window_fill = bg;
    visuals.widgets.active.bg_fill = ORANGE_DEEP;
    visuals.selection.bg_fill = Color32::from_rgba_unmultiplied(255, 146, 48, 80);
    ctx.set_visuals(visuals);

    // Bottom save bar
    egui::TopBottomPanel::bottom("settings_footer")
        .frame(
            egui::Frame::new()
                .fill(Color32::from_rgba_unmultiplied(0, 0, 0, 90))
                .inner_margin(Margin::symmetric(16, 10))
                .stroke(Stroke::new(1.0_f32, Color32::from_white_alpha(20))),
        )
        .show(ctx, |ui| {
            ui.horizontal(|ui| {
                if let Some((is_err, ref text)) = state.status_msg {
                    let color = if is_err {
                        Color32::from_rgb(255, 128, 120)
                    } else {
                        Color32::from_rgb(134, 239, 172)
                    };
                    ui.label(RichText::new(text).color(color).size(12.0));
                } else {
                    ui.label(
                        RichText::new("Changes apply live when saved.")
                            .color(Color32::from_gray(140))
                            .size(12.0),
                    );
                }

                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    let save_btn = egui::Button::new(
                        RichText::new("Save Settings")
                            .color(Color32::WHITE)
                            .strong()
                            .size(12.5),
                    )
                    .fill(ORANGE_DEEP)
                    .corner_radius(CornerRadius::same(7))
                    .min_size(Vec2::new(108.0, 28.0));

                    if ui.add(save_btn).clicked() {
                        actions.push(SettingsAction::Save(state.draft.clone()));
                    }
                });
            });
        });

    // Left sidebar
    egui::SidePanel::left("settings_sidebar")
        .exact_width(156.0)
        .resizable(false)
        .frame(
            egui::Frame::new()
                .fill(Color32::from_rgba_unmultiplied(0, 0, 0, 65))
                .inner_margin(Margin::same(12))
                .stroke(Stroke::new(1.0_f32, Color32::from_white_alpha(18))),
        )
        .show(ctx, |ui| {
            ui.add_space(4.0);
            ui.label(RichText::new("Cenrust").color(Color32::WHITE).strong().size(15.0));
            ui.label(RichText::new("Preferences").color(Color32::from_gray(135)).size(11.0));
            ui.add_space(14.0);

            for (tab, label) in [
                (SettingsTab::General, "General"),
                (SettingsTab::Shortcuts, "Shortcuts"),
                (SettingsTab::Search, "Search & Index"),
                (SettingsTab::About, "About"),
            ] {
                let selected = state.tab == tab;
                let fill = if selected {
                    Color32::from_rgba_unmultiplied(255, 146, 48, 38)
                } else {
                    Color32::TRANSPARENT
                };
                let stroke = if selected {
                    Stroke::new(1.0_f32, Color32::from_rgba_unmultiplied(255, 146, 48, 120))
                } else {
                    Stroke::NONE
                };
                let text_col = if selected {
                    ORANGE_BRIGHT
                } else {
                    Color32::from_gray(190)
                };

                let btn = egui::Button::new(RichText::new(label).color(text_col).size(12.5))
                    .fill(fill)
                    .stroke(stroke)
                    .corner_radius(CornerRadius::same(7))
                    .min_size(Vec2::new(ui.available_width(), 30.0));

                if ui.add(btn).clicked() {
                    state.tab = tab;
                }
                ui.add_space(4.0);
            }
        });

    // Main content
    egui::CentralPanel::default()
        .frame(egui::Frame::new().fill(bg).inner_margin(Margin::same(18)))
        .show(ctx, |ui| {
            egui::ScrollArea::vertical().show(ui, |ui| match state.tab {
                SettingsTab::General => {
                    ui.heading(RichText::new("General").color(Color32::WHITE).size(17.0));
                    ui.label(
                        RichText::new("Customize appearance, startup, and result limits.")
                            .color(Color32::from_gray(150))
                            .size(12.0),
                    );
                    ui.add_space(14.0);

                    ui.label(RichText::new("Theme").color(Color32::from_gray(215)).strong().size(12.5));
                    ui.add_space(6.0);
                    ui.horizontal(|ui| {
                        for (id, label, desc, swatch) in [
                            ("glass", "Liquid Glass", "Orange rim + acrylic", Color32::from_rgb(24, 22, 34)),
                            ("obsidian", "Obsidian", "Matte charcoal", Color32::from_rgb(20, 20, 23)),
                            ("rust", "Rust", "Warm copper glow", Color32::from_rgb(38, 22, 16)),
                        ] {
                            let selected = state.draft.theme == id;
                            let stroke = if selected {
                                Stroke::new(1.5_f32, ORANGE_BRIGHT)
                            } else {
                                Stroke::new(1.0_f32, Color32::from_white_alpha(24))
                            };
                            let frame = egui::Frame::new()
                                .fill(panel_bg)
                                .stroke(stroke)
                                .corner_radius(CornerRadius::same(10))
                                .inner_margin(Margin::same(10));

                            let resp = frame
                                .show(ui, |ui| {
                                    ui.set_min_width(120.0);
                                    let (r, _) = ui.allocate_exact_size(Vec2::new(120.0, 26.0), egui::Sense::hover());
                                    ui.painter().rect_filled(r, CornerRadius::same(6), swatch);
                                    ui.painter().rect_stroke(
                                        r,
                                        CornerRadius::same(6),
                                        Stroke::new(1.0_f32, if selected { ORANGE_BRIGHT } else { Color32::from_white_alpha(30) }),
                                        egui::StrokeKind::Inside,
                                    );
                                    ui.add_space(6.0);
                                    ui.label(RichText::new(label).color(Color32::WHITE).strong().size(12.0));
                                    ui.label(RichText::new(desc).color(Color32::from_gray(145)).size(10.5));
                                })
                                .response
                                .interact(egui::Sense::click());

                            if resp.clicked() {
                                state.draft.theme = id.to_string();
                            }
                        }
                    });

                    ui.add_space(16.0);
                    egui::Frame::new()
                        .fill(panel_bg)
                        .stroke(Stroke::new(1.0_f32, Color32::from_white_alpha(18)))
                        .corner_radius(CornerRadius::same(10))
                        .inner_margin(Margin::same(14))
                        .show(ui, |ui| {
                            ui.checkbox(
                                &mut state.draft.launch_at_startup,
                                RichText::new("Launch at Windows Startup").color(Color32::WHITE).size(13.0),
                            );
                            ui.label(
                                RichText::new("Start quietly in the system tray when you sign in.")
                                    .color(Color32::from_gray(140))
                                    .size(11.0),
                            );
                            ui.add_space(10.0);
                            ui.separator();
                            ui.add_space(10.0);
                            ui.checkbox(
                                &mut state.draft.hide_on_blur,
                                RichText::new("Hide on Blur").color(Color32::WHITE).size(13.0),
                            );
                            ui.label(
                                RichText::new("Hide the launcher when clicking outside the window.")
                                    .color(Color32::from_gray(140))
                                    .size(11.0),
                            );
                        });

                    ui.add_space(14.0);
                    egui::Frame::new()
                        .fill(panel_bg)
                        .stroke(Stroke::new(1.0_f32, Color32::from_white_alpha(18)))
                        .corner_radius(CornerRadius::same(10))
                        .inner_margin(Margin::same(14))
                        .show(ui, |ui| {
                            ui.horizontal(|ui| {
                                ui.label(RichText::new("Maximum Search Results").color(Color32::WHITE).size(13.0));
                                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                    ui.label(
                                        RichText::new(state.draft.max_results.to_string())
                                            .color(ORANGE_BRIGHT)
                                            .strong(),
                                    );
                                });
                            });
                            ui.add(egui::Slider::new(&mut state.draft.max_results, 3..=15).show_value(false));
                        });
                }

                SettingsTab::Shortcuts => {
                    ui.heading(RichText::new("Shortcuts").color(Color32::WHITE).size(17.0));
                    ui.label(
                        RichText::new("Configure global hotkeys (e.g. Alt+Space, Ctrl+Shift+K).")
                            .color(Color32::from_gray(150))
                            .size(12.0),
                    );
                    ui.add_space(14.0);

                    egui::Frame::new()
                        .fill(panel_bg)
                        .stroke(Stroke::new(1.0_f32, Color32::from_white_alpha(18)))
                        .corner_radius(CornerRadius::same(10))
                        .inner_margin(Margin::same(14))
                        .show(ui, |ui| {
                            ui.horizontal(|ui| {
                                ui.label(RichText::new("Toggle Launcher").color(Color32::WHITE).strong().size(13.0));
                                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                    if ui.small_button("Use Default").clicked() {
                                        state.draft.toggle_hotkey = "Alt+Space".to_string();
                                    }
                                });
                            });
                            ui.add_space(4.0);
                            ui.add(
                                egui::TextEdit::singleline(&mut state.draft.toggle_hotkey)
                                    .desired_width(f32::INFINITY),
                            );
                            ui.label(
                                RichText::new("Shows or hides Cenrust from anywhere in Windows.")
                                    .color(Color32::from_gray(140))
                                    .size(11.0),
                            );

                            ui.add_space(14.0);
                            ui.separator();
                            ui.add_space(14.0);

                            ui.horizontal(|ui| {
                                ui.label(RichText::new("Clipboard History").color(Color32::WHITE).strong().size(13.0));
                                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                    if ui.small_button("Use Default").clicked() {
                                        state.draft.clipboard_hotkey = "Alt+V".to_string();
                                    }
                                });
                            });
                            ui.add_space(4.0);
                            ui.add(
                                egui::TextEdit::singleline(&mut state.draft.clipboard_hotkey)
                                    .desired_width(f32::INFINITY),
                            );
                            ui.label(
                                RichText::new("Opens recent copied text snippets (also via 'cb').")
                                    .color(Color32::from_gray(140))
                                    .size(11.0),
                            );
                        });

                    ui.add_space(12.0);
                    ui.label(
                        RichText::new(
                            "If a hotkey is already taken by another app, Cenrust keeps your previous shortcut active and displays an error below.",
                        )
                        .color(Color32::from_gray(145))
                        .size(11.5),
                    );
                }

                SettingsTab::Search => {
                    ui.heading(RichText::new("Search & Index").color(Color32::WHITE).size(17.0));
                    ui.label(
                        RichText::new("Manage quick file search folders (f <query>) and cached data.")
                            .color(Color32::from_gray(150))
                            .size(12.0),
                    );
                    ui.add_space(14.0);

                    // Extra search folders
                    egui::Frame::new()
                        .fill(panel_bg)
                        .stroke(Stroke::new(1.0_f32, Color32::from_white_alpha(18)))
                        .corner_radius(CornerRadius::same(10))
                        .inner_margin(Margin::same(14))
                        .show(ui, |ui| {
                            ui.label(RichText::new("Extra Search Folders").color(Color32::WHITE).strong().size(13.0));
                            ui.add_space(6.0);
                            ui.horizontal(|ui| {
                                ui.add(
                                    egui::TextEdit::singleline(&mut state.new_extra_dir)
                                        .hint_text("C:\\Users\\You\\Projects")
                                        .desired_width(ui.available_width() - 64.0),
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
                            let mut remove_idx = None;
                            for (i, dir) in state.draft.extra_search_dirs.iter().enumerate() {
                                ui.horizontal(|ui| {
                                    ui.label(RichText::new(dir).color(Color32::from_gray(205)).size(11.5));
                                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                        if ui.small_button("×").clicked() {
                                            remove_idx = Some(i);
                                        }
                                    });
                                });
                            }
                            if let Some(i) = remove_idx {
                                state.draft.extra_search_dirs.remove(i);
                            }
                        });

                    ui.add_space(12.0);

                    // Excluded dirs
                    egui::Frame::new()
                        .fill(panel_bg)
                        .stroke(Stroke::new(1.0_f32, Color32::from_white_alpha(18)))
                        .corner_radius(CornerRadius::same(10))
                        .inner_margin(Margin::same(14))
                        .show(ui, |ui| {
                            ui.label(RichText::new("Excluded Folder Names").color(Color32::WHITE).strong().size(13.0));
                            ui.add_space(6.0);
                            ui.horizontal(|ui| {
                                ui.add(
                                    egui::TextEdit::singleline(&mut state.new_excluded_dir)
                                        .hint_text("e.g. venv")
                                        .desired_width(ui.available_width() - 64.0),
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
                            let mut remove_idx = None;
                            ui.horizontal_wrapped(|ui| {
                                for (i, dir) in state.draft.excluded_dirs.iter().enumerate() {
                                    if ui.small_button(format!("{dir}  ×")).clicked() {
                                        remove_idx = Some(i);
                                    }
                                }
                            });
                            if let Some(i) = remove_idx {
                                state.draft.excluded_dirs.remove(i);
                            }
                        });

                    ui.add_space(12.0);

                    // Maintenance
                    egui::Frame::new()
                        .fill(panel_bg)
                        .stroke(Stroke::new(1.0_f32, Color32::from_white_alpha(18)))
                        .corner_radius(CornerRadius::same(10))
                        .inner_margin(Margin::same(14))
                        .show(ui, |ui| {
                            ui.label(RichText::new("Maintenance").color(Color32::WHITE).strong().size(13.0));
                            ui.add_space(8.0);
                            ui.horizontal_wrapped(|ui| {
                                if ui.button("Rebuild App Index").clicked() {
                                    actions.push(SettingsAction::Reindex);
                                }
                                if ui.button("Clear Icon Cache").clicked() {
                                    actions.push(SettingsAction::ClearIcons);
                                }
                                if ui.button("Clear Usage Stats").clicked() {
                                    actions.push(SettingsAction::ClearUsage);
                                }
                                if ui
                                    .add(
                                        egui::Button::new(
                                            RichText::new("Reset Defaults").color(Color32::from_rgb(255, 148, 140)),
                                        )
                                        .fill(Color32::from_rgba_unmultiplied(239, 68, 68, 35)),
                                    )
                                    .clicked()
                                {
                                    actions.push(SettingsAction::Reset);
                                }
                            });
                        });
                }

                SettingsTab::About => {
                    egui::Frame::new()
                        .fill(panel_bg)
                        .stroke(Stroke::new(1.0_f32, Color32::from_white_alpha(18)))
                        .corner_radius(CornerRadius::same(10))
                        .inner_margin(Margin::same(16))
                        .show(ui, |ui| {
                            ui.horizontal(|ui| {
                                ui.label(RichText::new("Cenrust").color(Color32::WHITE).strong().size(20.0));
                                ui.label(
                                    RichText::new(format!("v{}", env!("CARGO_PKG_VERSION")))
                                        .color(ORANGE_BRIGHT)
                                        .strong()
                                        .size(12.5),
                                );
                            });
                            ui.add_space(4.0);
                            ui.label(
                                RichText::new("100% pure Rust Spotlight-style application launcher for Windows 11 (eframe / egui / glow).")
                                    .color(Color32::from_gray(170))
                                    .size(12.0),
                            );
                        });

                    ui.add_space(12.0);
                    ui.horizontal(|ui| {
                        egui::Frame::new()
                            .fill(panel_bg)
                            .stroke(Stroke::new(1.0_f32, Color32::from_white_alpha(18)))
                            .corner_radius(CornerRadius::same(10))
                            .inner_margin(Margin::same(14))
                            .show(ui, |ui| {
                                ui.set_min_width(175.0);
                                ui.label(RichText::new("Indexed Apps").color(Color32::from_gray(145)).size(11.0));
                                ui.label(RichText::new(state.app_count.to_string()).color(Color32::WHITE).strong().size(20.0));
                            });
                        egui::Frame::new()
                            .fill(panel_bg)
                            .stroke(Stroke::new(1.0_f32, Color32::from_white_alpha(18)))
                            .corner_radius(CornerRadius::same(10))
                            .inner_margin(Margin::same(14))
                            .show(ui, |ui| {
                                ui.set_min_width(175.0);
                                ui.label(RichText::new("Cached Icons").color(Color32::from_gray(145)).size(11.0));
                                ui.label(RichText::new(state.icon_count.to_string()).color(Color32::WHITE).strong().size(20.0));
                            });
                    });

                    ui.add_space(12.0);
                    egui::Frame::new()
                        .fill(panel_bg)
                        .stroke(Stroke::new(1.0_f32, Color32::from_white_alpha(18)))
                        .corner_radius(CornerRadius::same(10))
                        .inner_margin(Margin::same(14))
                        .show(ui, |ui| {
                            ui.label(RichText::new("Configuration Folder").color(Color32::WHITE).strong().size(12.5));
                            ui.horizontal(|ui| {
                                let cfg_dir = config_dir()
                                    .map(|p| p.to_string_lossy().to_string())
                                    .unwrap_or_else(|| "%APPDATA%\\cenrust".to_string());
                                ui.label(RichText::new(cfg_dir).color(Color32::from_gray(155)).size(11.0));
                                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                    if ui.button("Open folder").clicked() {
                                        actions.push(SettingsAction::OpenConfigFolder);
                                    }
                                });
                            });
                            ui.add_space(10.0);
                            ui.label(RichText::new("Icon & Usage Cache").color(Color32::WHITE).strong().size(12.5));
                            let cache = local_cache_dir()
                                .map(|p| p.to_string_lossy().to_string())
                                .unwrap_or_else(|| "%LOCALAPPDATA%\\Cenrust".to_string());
                            ui.label(RichText::new(cache).color(Color32::from_gray(155)).size(11.0));
                        });
                }
            });
        });

    actions
}
