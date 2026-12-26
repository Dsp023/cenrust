use crate::elevation::is_process_elevated;
use crate::files::{browse_for_exe, resolve_rustyfiles_exe};
use crate::icons::count_cached_icons;
use crate::indexer::AppEntry;
use crate::settings::{config_dir, local_cache_dir, CenrustSettings, FileManager};
use crate::theme::{install_windows_fonts, resolve_palette, Appearance};
use eframe::egui::{self, Align2, Color32, CornerRadius, FontId, Margin, RichText, Stroke, Vec2};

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

#[derive(Debug, Clone, Copy)]
struct SettingsPalette {
    is_dark: bool,
    bg: Color32,
    sidebar: Color32,
    card: Color32,
    text: Color32,
    muted: Color32,
    line: Color32,
    selected: Color32,
    switch_off: Color32,
    orange: Color32,
    on_orange: Color32,
    danger: Color32,
    ok: Color32,
}

impl SettingsPalette {
    fn dark() -> Self {
        Self {
            is_dark: true,
            bg: Color32::from_rgb(0x16, 0x16, 0x17),
            sidebar: Color32::from_rgb(0x1D, 0x1D, 0x1F),
            card: Color32::from_rgb(0x20, 0x20, 0x23),
            text: Color32::from_rgb(0xED, 0xED, 0xEE),
            muted: Color32::from_rgb(0x98, 0x98, 0x9D),
            line: Color32::from_rgb(0x2E, 0x2E, 0x32),
            selected: Color32::from_rgb(0x33, 0x33, 0x37),
            switch_off: Color32::from_rgb(0x48, 0x48, 0x4D),
            orange: Color32::from_rgb(0xFF, 0x8A, 0x3D),
            on_orange: Color32::from_rgb(0x1A, 0x0F, 0x08),
            danger: Color32::from_rgb(0xF8, 0x71, 0x71),
            ok: Color32::from_rgb(0x86, 0xEF, 0xAC),
        }
    }

    fn light() -> Self {
        Self {
            is_dark: false,
            bg: Color32::from_rgb(0xF4, 0xF4, 0xF5),
            sidebar: Color32::from_rgb(0xEA, 0xEA, 0xEC),
            card: Color32::from_rgb(0xFF, 0xFF, 0xFF),
            text: Color32::from_rgb(0x18, 0x18, 0x1A),
            muted: Color32::from_rgb(0x66, 0x66, 0x6B),
            line: Color32::from_rgb(0xE8, 0xE8, 0xEA),
            selected: Color32::from_rgb(0xE0, 0xE0, 0xE3),
            switch_off: Color32::from_rgb(0xC4, 0xC4, 0xC9),
            orange: Color32::from_rgb(0xB8, 0x47, 0x00),
            on_orange: Color32::from_rgb(0xFF, 0xFF, 0xFF),
            danger: Color32::from_rgb(0xDC, 0x26, 0x26),
            ok: Color32::from_rgb(0x15, 0x80, 0x3D),
        }
    }

    fn for_appearance(appearance: Appearance) -> Self {
        if resolve_palette(appearance).is_dark {
            Self::dark()
        } else {
            Self::light()
        }
    }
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
    pub rustyfiles_detected: bool,
    pub rustyfiles_path_input: String,
    fonts_installed: bool,
}

impl SettingsViewState {
    pub fn new(initial: CenrustSettings) -> Self {
        let rf_input = initial.rustyfiles_path.clone().unwrap_or_default();
        Self {
            tab: SettingsTab::General,
            draft: initial,
            new_extra_dir: String::new(),
            new_excluded_dir: String::new(),
            status_msg: None,
            app_count: 0,
            icon_count: count_cached_icons(),
            is_elevated: is_process_elevated(),
            rustyfiles_detected: false,
            rustyfiles_path_input: rf_input,
            fonts_installed: false,
        }
    }

    pub fn sync_stats(&mut self, apps: &[AppEntry]) {
        self.app_count = apps.len();
        self.icon_count = count_cached_icons();
        self.is_elevated = is_process_elevated();
        self.rustyfiles_detected =
            resolve_rustyfiles_exe(self.draft.rustyfiles_path.as_deref(), apps).is_some();
        self.rustyfiles_path_input = self.draft.rustyfiles_path.clone().unwrap_or_default();
    }
}

fn apply_local_visuals(ui: &mut egui::Ui, sp: SettingsPalette) {
    let mut v = if sp.is_dark {
        egui::Visuals::dark()
    } else {
        egui::Visuals::light()
    };
    v.panel_fill = sp.bg;
    v.window_fill = sp.bg;
    v.extreme_bg_color = sp.bg;
    v.window_stroke = Stroke::NONE;
    v.window_shadow = egui::Shadow::NONE;
    v.popup_shadow = egui::Shadow::NONE;
    v.override_text_color = Some(sp.text);
    v.text_cursor.stroke = Stroke::new(1.5_f32, sp.orange);
    v.selection.bg_fill = sp.selected;
    v.selection.stroke = Stroke::NONE;

    v.widgets.noninteractive.bg_fill = Color32::TRANSPARENT;
    v.widgets.noninteractive.weak_bg_fill = Color32::TRANSPARENT;
    v.widgets.noninteractive.bg_stroke = Stroke::NONE;
    v.widgets.noninteractive.fg_stroke = Stroke::new(1.0_f32, sp.text);
    v.widgets.noninteractive.corner_radius = CornerRadius::same(6);

    v.widgets.inactive.bg_fill = sp.selected;
    v.widgets.inactive.weak_bg_fill = sp.selected;
    v.widgets.inactive.bg_stroke = Stroke::NONE;
    v.widgets.inactive.fg_stroke = Stroke::new(1.0_f32, sp.text);
    v.widgets.inactive.corner_radius = CornerRadius::same(6);

    v.widgets.hovered.bg_fill = sp.selected;
    v.widgets.hovered.weak_bg_fill = sp.selected;
    v.widgets.hovered.bg_stroke = Stroke::NONE;
    v.widgets.hovered.fg_stroke = Stroke::new(1.0_f32, sp.text);
    v.widgets.hovered.corner_radius = CornerRadius::same(6);

    v.widgets.active.bg_fill = sp.selected;
    v.widgets.active.weak_bg_fill = sp.selected;
    v.widgets.active.bg_stroke = Stroke::NONE;
    v.widgets.active.fg_stroke = Stroke::new(1.0_f32, sp.text);
    v.widgets.active.corner_radius = CornerRadius::same(6);

    *ui.visuals_mut() = v;
}

fn switch(ui: &mut egui::Ui, on: &mut bool, on_fill: Color32, off_fill: Color32) -> egui::Response {
    let (rect, mut resp) = ui.allocate_exact_size(Vec2::new(40.0, 22.0), egui::Sense::click());
    let kb_toggle = resp.has_focus()
        && ui.input(|i| i.key_pressed(egui::Key::Space) || i.key_pressed(egui::Key::Enter));
    if resp.clicked() || kb_toggle {
        *on = !*on;
        resp.mark_changed();
    }
    ui.painter()
        .rect_filled(rect, CornerRadius::same(11), if *on { on_fill } else { off_fill });
    let x = if *on {
        rect.right() - 11.0
    } else {
        rect.left() + 11.0
    };
    ui.painter()
        .circle_filled(egui::pos2(x, rect.center().y), 8.0, Color32::WHITE);
    if resp.has_focus() {
        ui.painter().rect_stroke(
            rect.expand(2.0),
            CornerRadius::same(13),
            Stroke::new(1.0_f32, on_fill),
            egui::StrokeKind::Outside,
        );
    }
    resp
}

fn secondary_button(ui: &mut egui::Ui, sp: SettingsPalette, label: &str) -> egui::Response {
    let btn = egui::Button::new(RichText::new(label).color(sp.text).size(12.5))
        .fill(sp.selected)
        .stroke(Stroke::NONE)
        .corner_radius(CornerRadius::same(6))
        .min_size(Vec2::new(0.0, 28.0));
    ui.add(btn)
}

fn group(ui: &mut egui::Ui, sp: SettingsPalette, title: &str, body: impl FnOnce(&mut egui::Ui)) {
    ui.label(RichText::new(title).color(sp.muted).size(12.0));
    ui.add_space(6.0);
    egui::Frame::new()
        .fill(sp.card)
        .stroke(Stroke::NONE)
        .corner_radius(CornerRadius::same(8))
        .inner_margin(Margin::ZERO)
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.spacing_mut().item_spacing = Vec2::ZERO;
            body(ui);
        });
    ui.add_space(20.0);
}

fn row_divider(ui: &mut egui::Ui, sp: SettingsPalette) {
    let (r, _) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 1.0), egui::Sense::hover());
    ui.painter().rect_filled(r, CornerRadius::ZERO, sp.line);
}

fn card_row(
    ui: &mut egui::Ui,
    sp: SettingsPalette,
    name: &str,
    description: &str,
    show_divider: bool,
    control: impl FnOnce(&mut egui::Ui),
) {
    egui::Frame::new()
        .fill(Color32::TRANSPARENT)
        .inner_margin(Margin::symmetric(16, 12))
        .show(ui, |ui| {
            ui.set_min_height(36.0); // + 24px vertical margin >= 60px total row height
            ui.horizontal(|ui| {
                ui.vertical(|ui| {
                    ui.set_max_width((ui.available_width() - 220.0).max(160.0));
                    ui.label(RichText::new(name).color(sp.text).size(14.0));
                    if !description.is_empty() {
                        ui.add_space(2.0);
                        ui.label(RichText::new(description).color(sp.muted).size(12.0));
                    }
                });
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), control);
            });
        });
    if show_divider {
        row_divider(ui, sp);
    }
}

fn card_block_row(
    ui: &mut egui::Ui,
    sp: SettingsPalette,
    name: &str,
    description: &str,
    show_divider: bool,
    body: impl FnOnce(&mut egui::Ui),
) {
    egui::Frame::new()
        .fill(Color32::TRANSPARENT)
        .inner_margin(Margin::symmetric(16, 12))
        .show(ui, |ui| {
            ui.set_min_height(36.0);
            ui.vertical(|ui| {
                ui.label(RichText::new(name).color(sp.text).size(14.0));
                if !description.is_empty() {
                    ui.add_space(2.0);
                    ui.label(RichText::new(description).color(sp.muted).size(12.0));
                }
                ui.add_space(8.0);
                body(ui);
            });
        });
    if show_divider {
        row_divider(ui, sp);
    }
}

pub fn render_settings_ui(ctx: &egui::Context, state: &mut SettingsViewState) -> Vec<SettingsAction> {
    let mut actions = Vec::new();

    if !state.fonts_installed {
        install_windows_fonts(ctx);
        state.fonts_installed = true;
    }

    let sp = SettingsPalette::for_appearance(state.draft.appearance);

    // Sidebar (190px wide, padding 20 top/bottom, 10 sides)
    egui::SidePanel::left("settings_sidebar")
        .exact_width(190.0)
        .resizable(false)
        .show_separator_line(false)
        .frame(
            egui::Frame::new()
                .fill(sp.sidebar)
                .stroke(Stroke::NONE)
                .inner_margin(Margin {
                    left: 10,
                    right: 10,
                    top: 20,
                    bottom: 20,
                }),
        )
        .show(ctx, |ui| {
            apply_local_visuals(ui, sp);
            ui.horizontal(|ui| {
                ui.add_space(8.0);
                ui.label(RichText::new("Cenrust").color(sp.text).size(15.0).strong());
            });
            ui.add_space(16.0);

            for (tab, label) in [
                (SettingsTab::General, "General"),
                (SettingsTab::Shortcuts, "Shortcuts"),
                (SettingsTab::Search, "Search and index"),
                (SettingsTab::About, "About"),
            ] {
                let selected = state.tab == tab;
                let (rect, resp) = ui.allocate_exact_size(
                    Vec2::new(ui.available_width(), 34.0),
                    egui::Sense::click(),
                );
                if selected {
                    ui.painter()
                        .rect_filled(rect, CornerRadius::same(6), sp.selected);
                }
                ui.painter().text(
                    egui::Pos2::new(rect.left() + 10.0, rect.center().y),
                    Align2::LEFT_CENTER,
                    label,
                    FontId::proportional(14.0),
                    if selected { sp.text } else { sp.muted },
                );
                if resp.clicked() {
                    state.tab = tab;
                }
                ui.add_space(2.0);
            }
        });

    // Main content area (no separate footer panel or divider)
    egui::CentralPanel::default()
        .frame(
            egui::Frame::new()
                .fill(sp.bg)
                .stroke(Stroke::NONE)
                .inner_margin(Margin::ZERO),
        )
        .show(ctx, |ui| {
            apply_local_visuals(ui, sp);

            egui::ScrollArea::vertical()
                .auto_shrink([false, false])
                .show(ui, |ui| {
                    egui::Frame::new()
                        .fill(Color32::TRANSPARENT)
                        .inner_margin(Margin::symmetric(28, 24))
                        .show(ui, |ui| {
                            ui.set_width(ui.available_width());

                            match state.tab {
                                SettingsTab::General => {
                                    ui.label(
                                        RichText::new("General")
                                            .color(sp.text)
                                            .size(22.0)
                                            .strong(),
                                    );
                                    ui.add_space(18.0);

                                    group(ui, sp, "Appearance", |ui| {
                                        card_row(
                                            ui,
                                            sp,
                                            "Theme",
                                            "Light, Dark, or follow Windows",
                                            false,
                                            |ui| {
                                                egui::Frame::new()
                                                    .fill(sp.bg)
                                                    .stroke(Stroke::NONE)
                                                    .corner_radius(CornerRadius::same(6))
                                                    .inner_margin(Margin::same(3))
                                                    .show(ui, |ui| {
                                                        ui.horizontal(|ui| {
                                                            ui.spacing_mut().item_spacing.x = 2.0;
                                                            for (mode, label) in [
                                                                (Appearance::System, "System"),
                                                                (Appearance::Dark, "Dark"),
                                                                (Appearance::Light, "Light"),
                                                            ] {
                                                                let selected =
                                                                    state.draft.appearance == mode;
                                                                let btn = egui::Button::new(
                                                                    RichText::new(label)
                                                                        .color(sp.text)
                                                                        .size(12.5),
                                                                )
                                                                .fill(if selected {
                                                                    sp.selected
                                                                } else {
                                                                    Color32::TRANSPARENT
                                                                })
                                                                .stroke(Stroke::NONE)
                                                                .corner_radius(CornerRadius::same(5))
                                                                .min_size(Vec2::new(62.0, 26.0));
                                                                if ui.add(btn).clicked()
                                                                    && !selected
                                                                {
                                                                    state.draft.appearance = mode;
                                                                    actions.push(
                                                                        SettingsAction::Save(
                                                                            state.draft.clone(),
                                                                        ),
                                                                    );
                                                                }
                                                            }
                                                        });
                                                    });
                                            },
                                        );
                                    });

                                    group(ui, sp, "Behaviour", |ui| {
                                        card_row(
                                            ui,
                                            sp,
                                            "Launch at startup",
                                            "Start quietly in the system tray on sign-in",
                                            true,
                                            |ui| {
                                                if switch(
                                                    ui,
                                                    &mut state.draft.launch_at_startup,
                                                    sp.orange,
                                                    sp.switch_off,
                                                )
                                                .changed()
                                                {
                                                    actions.push(SettingsAction::Save(
                                                        state.draft.clone(),
                                                    ));
                                                }
                                            },
                                        );

                                        card_row(
                                            ui,
                                            sp,
                                            "Hide on blur",
                                            "Dismiss launcher when switching apps",
                                            true,
                                            |ui| {
                                                if switch(
                                                    ui,
                                                    &mut state.draft.hide_on_blur,
                                                    sp.orange,
                                                    sp.switch_off,
                                                )
                                                .changed()
                                                {
                                                    actions.push(SettingsAction::Save(
                                                        state.draft.clone(),
                                                    ));
                                                }
                                            },
                                        );

                                        card_row(
                                            ui,
                                            sp,
                                            "Maximum results",
                                            "Visible rows in search (3–15)",
                                            false,
                                            |ui| {
                                                ui.label(
                                                    RichText::new(
                                                        state.draft.max_results.to_string(),
                                                    )
                                                    .color(sp.text)
                                                    .monospace()
                                                    .size(13.0),
                                                );
                                                ui.add_space(8.0);
                                                ui.scope(|ui| {
                                                    ui.visuals_mut().selection.bg_fill = sp.orange;
                                                    ui.visuals_mut().widgets.inactive.bg_fill =
                                                        sp.switch_off;
                                                    ui.visuals_mut().widgets.hovered.bg_fill =
                                                        sp.orange;
                                                    ui.visuals_mut().widgets.active.bg_fill =
                                                        sp.orange;
                                                    let s_resp = ui.add(
                                                        egui::Slider::new(
                                                            &mut state.draft.max_results,
                                                            3..=15,
                                                        )
                                                        .trailing_fill(true)
                                                        .show_value(false),
                                                    );
                                                    if s_resp.drag_stopped()
                                                        || (s_resp.changed()
                                                            && !ctx.input(|i| i.pointer.any_down()))
                                                    {
                                                        actions.push(SettingsAction::Save(
                                                            state.draft.clone(),
                                                        ));
                                                    }
                                                });
                                            },
                                        );
                                    });

                                    group(ui, sp, "Files", |ui| {
                                        let show_path_row =
                                            state.draft.file_manager == FileManager::Rustyfiles;
                                        card_row(
                                            ui,
                                            sp,
                                            "Open folders with",
                                            "Used for folders, Ctrl+Enter, and Open File Location",
                                            show_path_row,
                                            |ui| {
                                                egui::Frame::new()
                                                    .fill(sp.bg)
                                                    .stroke(Stroke::NONE)
                                                    .corner_radius(CornerRadius::same(6))
                                                    .inner_margin(Margin::same(3))
                                                    .show(ui, |ui| {
                                                        ui.horizontal(|ui| {
                                                            ui.spacing_mut().item_spacing.x = 2.0;
                                                            for (fm, label) in [
                                                                (
                                                                    FileManager::Explorer,
                                                                    "File Explorer",
                                                                ),
                                                                (
                                                                    FileManager::Rustyfiles,
                                                                    "rustyfiles",
                                                                ),
                                                            ] {
                                                                let selected =
                                                                    state.draft.file_manager == fm;
                                                                let btn = egui::Button::new(
                                                                    RichText::new(label)
                                                                        .color(sp.text)
                                                                        .size(12.5),
                                                                )
                                                                .fill(if selected {
                                                                    sp.selected
                                                                } else {
                                                                    Color32::TRANSPARENT
                                                                })
                                                                .stroke(Stroke::NONE)
                                                                .corner_radius(CornerRadius::same(5))
                                                                .min_size(Vec2::new(82.0, 26.0));
                                                                if ui.add(btn).clicked()
                                                                    && !selected
                                                                {
                                                                    state.draft.file_manager = fm;
                                                                    actions.push(
                                                                        SettingsAction::Save(
                                                                            state.draft.clone(),
                                                                        ),
                                                                    );
                                                                }
                                                            }
                                                        });
                                                    });
                                            },
                                        );

                                        if show_path_row {
                                            let path_valid = !state
                                                .rustyfiles_path_input
                                                .trim()
                                                .is_empty()
                                                && std::path::Path::new(
                                                    state.rustyfiles_path_input.trim().trim_matches('"'),
                                                )
                                                .is_file();
                                            let desc = if path_valid {
                                                "Using custom rustyfiles.exe path"
                                            } else if state.rustyfiles_detected
                                                && state.rustyfiles_path_input.trim().is_empty()
                                            {
                                                "Auto-detected from indexed apps"
                                            } else {
                                                "Browse or paste path to rustyfiles.exe (falls back to Explorer if missing)"
                                            };
                                            card_block_row(
                                                ui,
                                                sp,
                                                "rustyfiles executable",
                                                desc,
                                                false,
                                                |ui| {
                                                    ui.horizontal(|ui| {
                                                        ui.scope(|ui| {
                                                            ui.visuals_mut().extreme_bg_color =
                                                                sp.bg;
                                                            let resp = ui.add(
                                                                egui::TextEdit::singleline(
                                                                    &mut state
                                                                        .rustyfiles_path_input,
                                                                )
                                                                .hint_text("Browse or paste path")
                                                                .font(FontId::monospace(12.0))
                                                                .desired_width(
                                                                    (ui.available_width() - 86.0)
                                                                        .max(120.0),
                                                                )
                                                                .margin(Margin::symmetric(8, 5)),
                                                            );
                                                            if resp.changed() {
                                                                let trimmed = state
                                                                    .rustyfiles_path_input
                                                                    .trim()
                                                                    .trim_matches('"');
                                                                state.draft.rustyfiles_path =
                                                                    if trimmed.is_empty() {
                                                                        None
                                                                    } else {
                                                                        Some(trimmed.to_string())
                                                                    };
                                                            }
                                                        });
                                                        ui.add_space(6.0);
                                                        if secondary_button(ui, sp, "Browse")
                                                            .clicked()
                                                        {
                                                            if let Some(picked) = browse_for_exe() {
                                                                state.rustyfiles_path_input =
                                                                    picked.clone();
                                                                state.draft.rustyfiles_path =
                                                                    Some(picked);
                                                                actions.push(SettingsAction::Save(
                                                                    state.draft.clone(),
                                                                ));
                                                            }
                                                        }
                                                    });
                                                },
                                            );
                                        }
                                    });

                                    group(ui, sp, "Permissions", |ui| {
                                        card_row(
                                            ui,
                                            sp,
                                            "Privilege level",
                                            if state.is_elevated {
                                                "Elevated Administrator"
                                            } else {
                                                "Standard user token"
                                            },
                                            false,
                                            |ui| {
                                                if state.is_elevated {
                                                    ui.label(
                                                        RichText::new("Admin")
                                                            .color(sp.ok)
                                                            .monospace()
                                                            .size(12.5),
                                                    );
                                                } else if secondary_button(
                                                    ui,
                                                    sp,
                                                    "Restart as administrator",
                                                )
                                                .clicked()
                                                {
                                                    actions.push(SettingsAction::RestartAsAdmin);
                                                }
                                            },
                                        );
                                    });
                                }

                                SettingsTab::Shortcuts => {
                                    ui.label(
                                        RichText::new("Shortcuts")
                                            .color(sp.text)
                                            .size(22.0)
                                            .strong(),
                                    );
                                    ui.add_space(18.0);

                                    group(ui, sp, "Global shortcuts", |ui| {
                                        card_row(
                                            ui,
                                            sp,
                                            "Toggle launcher",
                                            "Show or hide Cenrust from anywhere",
                                            true,
                                            |ui| {
                                                if secondary_button(ui, sp, "Reset").clicked() {
                                                    state.draft.toggle_hotkey =
                                                        "Alt+Space".to_string();
                                                }
                                                ui.add_space(6.0);
                                                ui.scope(|ui| {
                                                    ui.visuals_mut().extreme_bg_color = sp.bg;
                                                    ui.add(
                                                        egui::TextEdit::singleline(
                                                            &mut state.draft.toggle_hotkey,
                                                        )
                                                        .desired_width(136.0)
                                                        .font(FontId::monospace(12.5))
                                                        .margin(Margin::symmetric(8, 5)),
                                                    );
                                                });
                                            },
                                        );

                                        card_row(
                                            ui,
                                            sp,
                                            "Clipboard history",
                                            "Open recent copied snippets (also 'cb')",
                                            false,
                                            |ui| {
                                                if secondary_button(ui, sp, "Reset").clicked() {
                                                    state.draft.clipboard_hotkey =
                                                        "Alt+V".to_string();
                                                }
                                                ui.add_space(6.0);
                                                ui.scope(|ui| {
                                                    ui.visuals_mut().extreme_bg_color = sp.bg;
                                                    ui.add(
                                                        egui::TextEdit::singleline(
                                                            &mut state.draft.clipboard_hotkey,
                                                        )
                                                        .desired_width(136.0)
                                                        .font(FontId::monospace(12.5))
                                                        .margin(Margin::symmetric(8, 5)),
                                                    );
                                                });
                                            },
                                        );
                                    });

                                    ui.label(
                                        RichText::new(
                                            "If a shortcut is already taken by another app, Cenrust keeps your previous hotkey active.",
                                        )
                                        .color(sp.muted)
                                        .size(12.0),
                                    );
                                    ui.add_space(20.0);
                                }

                                SettingsTab::Search => {
                                    ui.label(
                                        RichText::new("Search and index")
                                            .color(sp.text)
                                            .size(22.0)
                                            .strong(),
                                    );
                                    ui.add_space(18.0);

                                    group(ui, sp, "File search", |ui| {
                                        card_block_row(
                                            ui,
                                            sp,
                                            "Extra folders",
                                            "Searched alongside Desktop, Documents, and Downloads",
                                            true,
                                            |ui| {
                                                ui.horizontal(|ui| {
                                                    ui.scope(|ui| {
                                                        ui.visuals_mut().extreme_bg_color = sp.bg;
                                                        ui.add(
                                                            egui::TextEdit::singleline(
                                                                &mut state.new_extra_dir,
                                                            )
                                                            .hint_text(r"C:\Projects")
                                                            .font(FontId::monospace(12.0))
                                                            .desired_width(
                                                                (ui.available_width() - 68.0)
                                                                    .max(120.0),
                                                            )
                                                            .margin(Margin::symmetric(8, 5)),
                                                        );
                                                    });
                                                    ui.add_space(6.0);
                                                    if secondary_button(ui, sp, "Add").clicked() {
                                                        let t =
                                                            state.new_extra_dir.trim().to_string();
                                                        if !t.is_empty()
                                                            && !state
                                                                .draft
                                                                .extra_search_dirs
                                                                .contains(&t)
                                                        {
                                                            state.draft.extra_search_dirs.push(t);
                                                        }
                                                        state.new_extra_dir.clear();
                                                    }
                                                });
                                                if !state.draft.extra_search_dirs.is_empty() {
                                                    ui.add_space(8.0);
                                                    let mut rm_extra = None;
                                                    for (i, dir) in state
                                                        .draft
                                                        .extra_search_dirs
                                                        .iter()
                                                        .enumerate()
                                                    {
                                                        ui.horizontal(|ui| {
                                                            ui.label(
                                                                RichText::new(dir)
                                                                    .color(sp.muted)
                                                                    .monospace()
                                                                    .size(12.0),
                                                            );
                                                            ui.with_layout(
                                                                egui::Layout::right_to_left(
                                                                    egui::Align::Center,
                                                                ),
                                                                |ui| {
                                                                    if secondary_button(
                                                                        ui, sp, "Remove",
                                                                    )
                                                                    .clicked()
                                                                    {
                                                                        rm_extra = Some(i);
                                                                    }
                                                                },
                                                            );
                                                        });
                                                        ui.add_space(4.0);
                                                    }
                                                    if let Some(i) = rm_extra {
                                                        state.draft.extra_search_dirs.remove(i);
                                                    }
                                                }
                                            },
                                        );

                                        card_block_row(
                                            ui,
                                            sp,
                                            "Excluded folder names",
                                            "Skipped during file search traversal",
                                            false,
                                            |ui| {
                                                ui.horizontal(|ui| {
                                                    ui.scope(|ui| {
                                                        ui.visuals_mut().extreme_bg_color = sp.bg;
                                                        ui.add(
                                                            egui::TextEdit::singleline(
                                                                &mut state.new_excluded_dir,
                                                            )
                                                            .hint_text("venv")
                                                            .font(FontId::monospace(12.0))
                                                            .desired_width(
                                                                (ui.available_width() - 68.0)
                                                                    .max(120.0),
                                                            )
                                                            .margin(Margin::symmetric(8, 5)),
                                                        );
                                                    });
                                                    ui.add_space(6.0);
                                                    if secondary_button(ui, sp, "Add").clicked() {
                                                        let t = state
                                                            .new_excluded_dir
                                                            .trim()
                                                            .to_string();
                                                        if !t.is_empty()
                                                            && !state
                                                                .draft
                                                                .excluded_dirs
                                                                .contains(&t)
                                                        {
                                                            state.draft.excluded_dirs.push(t);
                                                        }
                                                        state.new_excluded_dir.clear();
                                                    }
                                                });
                                                if !state.draft.excluded_dirs.is_empty() {
                                                    ui.add_space(8.0);
                                                    let mut rm_excl = None;
                                                    ui.horizontal_wrapped(|ui| {
                                                        ui.spacing_mut().item_spacing =
                                                            Vec2::new(6.0, 6.0);
                                                        for (i, dir) in state
                                                            .draft
                                                            .excluded_dirs
                                                            .iter()
                                                            .enumerate()
                                                        {
                                                            if secondary_button(
                                                                ui,
                                                                sp,
                                                                &format!("{dir} ×"),
                                                            )
                                                            .clicked()
                                                            {
                                                                rm_excl = Some(i);
                                                            }
                                                        }
                                                    });
                                                    if let Some(i) = rm_excl {
                                                        state.draft.excluded_dirs.remove(i);
                                                    }
                                                }
                                            },
                                        );
                                    });

                                    group(ui, sp, "Maintenance", |ui| {
                                        card_row(
                                            ui,
                                            sp,
                                            "Rebuild index",
                                            "Rescan Start Menu, App Paths, and UWP apps",
                                            true,
                                            |ui| {
                                                if secondary_button(ui, sp, "Rebuild").clicked() {
                                                    actions.push(SettingsAction::Reindex);
                                                }
                                            },
                                        );
                                        card_row(
                                            ui,
                                            sp,
                                            "Clear cached icons",
                                            "Remove cached PNGs and re-extract on next index",
                                            true,
                                            |ui| {
                                                if secondary_button(ui, sp, "Clear").clicked() {
                                                    actions.push(SettingsAction::ClearIcons);
                                                }
                                            },
                                        );
                                        card_row(
                                            ui,
                                            sp,
                                            "Clear usage history",
                                            "Reset launch-frequency ranking",
                                            true,
                                            |ui| {
                                                if secondary_button(ui, sp, "Clear").clicked() {
                                                    actions.push(SettingsAction::ClearUsage);
                                                }
                                            },
                                        );
                                        card_row(
                                            ui,
                                            sp,
                                            "Reset defaults",
                                            "Restore all settings to factory values",
                                            false,
                                            |ui| {
                                                let btn = egui::Button::new(
                                                    RichText::new("Reset")
                                                        .color(sp.danger)
                                                        .size(12.5),
                                                )
                                                .fill(sp.selected)
                                                .stroke(Stroke::NONE)
                                                .corner_radius(CornerRadius::same(6))
                                                .min_size(Vec2::new(0.0, 28.0));
                                                if ui.add(btn).clicked() {
                                                    actions.push(SettingsAction::Reset);
                                                }
                                            },
                                        );
                                    });
                                }

                                SettingsTab::About => {
                                    ui.label(
                                        RichText::new("About").color(sp.text).size(22.0).strong(),
                                    );
                                    ui.add_space(18.0);

                                    group(ui, sp, "Application", |ui| {
                                        card_row(
                                            ui,
                                            sp,
                                            "Cenrust",
                                            "Pure Rust launcher for Windows 11 (eframe / egui)",
                                            true,
                                            |ui| {
                                                ui.label(
                                                    RichText::new(format!(
                                                        "v{}",
                                                        env!("CARGO_PKG_VERSION")
                                                    ))
                                                    .color(sp.muted)
                                                    .monospace()
                                                    .size(12.5),
                                                );
                                            },
                                        );
                                        card_row(
                                            ui,
                                            sp,
                                            "Privilege level",
                                            if state.is_elevated {
                                                "Elevated Administrator"
                                            } else {
                                                "Standard"
                                            },
                                            false,
                                            |ui| {
                                                if state.is_elevated {
                                                    ui.label(
                                                        RichText::new("Admin")
                                                            .color(sp.ok)
                                                            .monospace()
                                                            .size(12.5),
                                                    );
                                                } else if secondary_button(
                                                    ui,
                                                    sp,
                                                    "Restart as administrator",
                                                )
                                                .clicked()
                                                {
                                                    actions.push(SettingsAction::RestartAsAdmin);
                                                }
                                            },
                                        );
                                    });

                                    group(ui, sp, "Data", |ui| {
                                        card_row(
                                            ui,
                                            sp,
                                            "Indexed applications",
                                            "Start Menu, App Paths, and UWP",
                                            true,
                                            |ui| {
                                                ui.label(
                                                    RichText::new(state.app_count.to_string())
                                                        .color(sp.text)
                                                        .monospace()
                                                        .size(12.5),
                                                );
                                            },
                                        );
                                        card_row(
                                            ui,
                                            sp,
                                            "Cached icons",
                                            "Arrow-free 48×48 PNGs on disk",
                                            true,
                                            |ui| {
                                                ui.label(
                                                    RichText::new(state.icon_count.to_string())
                                                        .color(sp.text)
                                                        .monospace()
                                                        .size(12.5),
                                                );
                                            },
                                        );
                                        card_row(
                                            ui,
                                            sp,
                                            "Configuration",
                                            &config_dir()
                                                .map(|d| d.to_string_lossy().to_string())
                                                .unwrap_or_else(|| r"%APPDATA%\cenrust".to_string()),
                                            true,
                                            |ui| {
                                                if secondary_button(ui, sp, "Open folder").clicked()
                                                {
                                                    actions.push(SettingsAction::OpenConfigFolder);
                                                }
                                            },
                                        );
                                        card_row(
                                            ui,
                                            sp,
                                            "Cache directory",
                                            &local_cache_dir()
                                                .map(|d| d.to_string_lossy().to_string())
                                                .unwrap_or_else(|| {
                                                    r"%LOCALAPPDATA%\Cenrust".to_string()
                                                }),
                                            false,
                                            |_| {},
                                        );
                                    });
                                }
                            }

                            // Footer inside the content area (no separate panel or divider)
                            ui.add_space(4.0);
                            ui.horizontal(|ui| {
                                if let Some((is_err, ref text)) = state.status_msg {
                                    let col = if is_err { sp.danger } else { sp.ok };
                                    ui.label(RichText::new(text).color(col).size(12.5));
                                } else {
                                    ui.label(
                                        RichText::new(
                                            "Toggles apply immediately · Save for text fields",
                                        )
                                        .color(sp.muted)
                                        .size(12.5),
                                    );
                                }
                                ui.with_layout(
                                    egui::Layout::right_to_left(egui::Align::Center),
                                    |ui| {
                                        let save_btn = egui::Button::new(
                                            RichText::new("Save").color(sp.on_orange).size(13.0),
                                        )
                                        .fill(sp.orange)
                                        .stroke(Stroke::NONE)
                                        .corner_radius(CornerRadius::same(6))
                                        .min_size(Vec2::new(80.0, 30.0));
                                        if ui.add(save_btn).clicked() {
                                            actions.push(SettingsAction::Save(state.draft.clone()));
                                        }
                                    },
                                );
                            });
                        });
                });
        });

    actions
}
