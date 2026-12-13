//! MODULE: src/ui/shell.rs
//! OWNS: `eframe::App` shell (`ControlCenterShell`), `run_app`, keyboard shortcuts & Deck/Inspector splitter.
//! DEPENDS_ON: app, platform::resolve_config_dir, ui::{kit, views}, workers::WakeFn
//! INVARIANTS: Zero unconditional `request_repaint()` calls (0.0% idle CPU); workers drive repaints via `WakeFn`.
//! TESTS: tests/arch_guards.rs

use crate::AppPatch;
use crate::app::{AppAction, AppPage, AppState, dispatch_action, tick_workers};
use crate::platform::resolve_config_dir;
use crate::ui::kit::{
    Palette, apply_palette_to_ctx, install_bundled_fonts, load_window_icon,
};
use crate::ui::views::{
    draw_appearance, draw_floating_consoles, draw_header, draw_inspector, draw_nav_drawer,
    draw_right_drawer, draw_routing_deck, draw_setup_engines, draw_setup_lan, draw_setup_paths,
    draw_sidebar, draw_status_bar,
};
use crate::workers::WakeFn;
use eframe::egui::{self, CursorIcon, Frame, Margin, Sense, Stroke, Vec2};
use std::sync::Arc;

/// Thin `eframe::App` shell delegating all state to `AppState` and rendering to pure `ui::views`.
pub struct ControlCenterShell {
    state: AppState,
    applied_palette: Option<Palette>,
}

impl ControlCenterShell {
    pub fn new(state: AppState) -> Self {
        Self {
            state,
            applied_palette: None,
        }
    }

    fn sync_palette(&mut self, ctx: &egui::Context) -> Palette {
        let mode = self.state.cfg.ui.effective_theme();
        let accent = self.state.cfg.ui.accent_for(mode);
        let pal = Palette::for_style(mode, accent, self.state.cfg.ui.ui_style, self.state.edit_mode);
        if self.applied_palette != Some(pal) {
            apply_palette_to_ctx(ctx, &pal);
            self.applied_palette = Some(pal);
        }
        pal
    }

    fn handle_shortcuts(&self, ctx: &egui::Context, actions: &mut Vec<AppAction>) {
        ctx.input(|i| {
            if i.modifiers.command && i.key_pressed(egui::Key::S) {
                actions.push(AppAction::SaveConfig);
            }
            if i.modifiers.command && i.key_pressed(egui::Key::E) {
                actions.push(AppAction::ToggleEditMode);
            }
            if i.key_pressed(egui::Key::Escape) && self.state.nav_open {
                actions.push(AppAction::CloseNav);
            }
        });
    }
}

impl eframe::App for ControlCenterShell {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        tick_workers(&mut self.state);
        let pal = self.sync_palette(&ctx);
        let mut actions = Vec::<AppAction>::new();

        self.handle_shortcuts(&ctx, &mut actions);

        // Top Two-Strip Header
        egui::Panel::top("acc_top_header")
            .frame(
                Frame::new()
                    .fill(pal.bg_panel)
                    .stroke(Stroke::new(1.0, pal.border))
                    .inner_margin(Margin::symmetric(10, 7)),
            )
            .show(ui, |ui| {
                draw_header(ui, &self.state, &pal, &mut actions);
            });

        // Bottom Status Strip
        egui::Panel::bottom("acc_bottom_status")
            .frame(
                Frame::new()
                    .fill(pal.bg_panel)
                    .stroke(Stroke::new(1.0, pal.border))
                    .inner_margin(Margin::symmetric(10, 5)),
            )
            .show(ui, |ui| {
                draw_status_bar(ui, &self.state, &pal, &mut actions);
            });

        // Collapsible Left Hamburger Drawer
        if self.state.nav_open {
            egui::Panel::left("acc_nav_drawer")
                .exact_size(215.0)
                .frame(
                    Frame::new()
                        .fill(pal.bg_panel)
                        .stroke(Stroke::new(1.0, pal.border))
                        .inner_margin(Margin::symmetric(10, 10)),
                )
                .show(ui, |ui| {
                    draw_nav_drawer(ui, &self.state, &pal, &mut actions);
                });
        }

        // Dashboard Left Model Library Sidebar
        if self.state.page == AppPage::Dashboard {
            egui::Panel::left("acc_model_sidebar")
                .default_size(250.0)
                .size_range(200.0..=360.0)
                .frame(
                    Frame::new()
                        .fill(pal.bg_panel)
                        .stroke(Stroke::new(1.0, pal.border))
                        .inner_margin(Margin::symmetric(8, 8)),
                )
                .show(ui, |ui| {
                    draw_sidebar(ui, &mut self.state, &pal, &mut actions);
                });
        }

        // Collapsible Right Code / YAML & Help Drawer
        if self.state.drawer_open && self.state.page == AppPage::Dashboard {
            egui::Panel::right("acc_right_drawer")
                .default_size(370.0)
                .size_range(280.0..=620.0)
                .frame(
                    Frame::new()
                        .fill(pal.bg_panel)
                        .stroke(Stroke::new(1.0, pal.border))
                        .inner_margin(Margin::symmetric(10, 8)),
                )
                .show(ui, |ui| {
                    draw_right_drawer(ui, &self.state, &pal, &mut actions);
                });
        }

        // Main Workspace Canvas
        egui::CentralPanel::default()
            .frame(
                Frame::new()
                    .fill(pal.bg_canvas)
                    .inner_margin(Margin::symmetric(10, 8)),
            )
            .show(ui, |ui| match self.state.page {
                AppPage::Dashboard => draw_dashboard_center(ui, &mut self.state, &pal, &mut actions),
                AppPage::SetupPaths => draw_setup_paths(ui, &mut self.state, &pal, &mut actions),
                AppPage::SetupEngines => draw_setup_engines(ui, &mut self.state, &pal, &mut actions),
                AppPage::SetupLan => draw_setup_lan(ui, &mut self.state, &pal, &mut actions),
                AppPage::Appearance => draw_appearance(ui, &mut self.state, &pal, &mut actions),
            });

        // Floating Console & Error Windows
        draw_floating_consoles(&ctx, &mut self.state, &pal, &mut actions);

        for act in actions {
            dispatch_action(&mut self.state, act);
        }
    }
}

fn draw_dashboard_center(
    ui: &mut egui::Ui,
    state: &mut AppState,
    pal: &Palette,
    actions: &mut Vec<AppAction>,
) {
    let total_h = ui.available_height().max(320.0);
    let ratio = if state.edit_mode {
        state.deck_ratio_edit
    } else {
        state.deck_ratio_daily
    };
    let deck_max_h = (total_h * ratio).clamp(115.0, total_h * 0.60);

    egui::ScrollArea::vertical()
        .id_salt("dashboard_deck_scroll")
        .max_height(deck_max_h)
        .auto_shrink([false, true])
        .show(ui, |ui| {
            draw_routing_deck(ui, state, pal, actions);
        });

    // Subtle draggable splitter between Routing Deck and Profile Inspector
    let (split_rect, split_resp) =
        ui.allocate_exact_size(Vec2::new(ui.available_width(), 9.0), Sense::click_and_drag());
    let line_col = if split_resp.hovered() || split_resp.dragged() {
        pal.accent
    } else {
        pal.border
    };
    ui.painter().line_segment(
        [
            egui::pos2(split_rect.left() + 12.0, split_rect.center().y),
            egui::pos2(split_rect.right() - 12.0, split_rect.center().y),
        ],
        Stroke::new(if split_resp.hovered() { 2.0 } else { 1.0 }, line_col),
    );
    if split_resp.hovered() || split_resp.dragged() {
        ui.ctx().set_cursor_icon(CursorIcon::ResizeVertical);
    }
    if split_resp.double_clicked() {
        actions.push(AppAction::ResetDeckRatio);
    } else if split_resp.dragged() {
        let next = ratio + split_resp.drag_delta().y / total_h;
        actions.push(AppAction::SetDeckRatio(next));
    }

    draw_inspector(ui, state, pal, actions);
}

/// Launches the native `eframe` desktop application window.
pub fn run_app(patch: AppPatch) -> eframe::Result<()> {
    let config_dir = resolve_config_dir();
    let title = patch
        .app_title
        .clone()
        .unwrap_or_else(|| "AI Control Center".to_string());

    let mut viewport = egui::ViewportBuilder::default()
        .with_inner_size([1380.0, 860.0])
        .with_min_inner_size([960.0, 620.0]);
    if let Some(icon) = load_window_icon("", &config_dir, patch.embedded_icon_bytes) {
        viewport = viewport.with_icon(Arc::new(icon));
    }

    let options = eframe::NativeOptions {
        viewport,
        ..Default::default()
    };

    eframe::run_native(
        &title,
        options,
        Box::new(move |cc| {
            install_bundled_fonts(&cc.egui_ctx);
            let ctx_clone = cc.egui_ctx.clone();
            let wake: WakeFn = Arc::new(move || ctx_clone.request_repaint());
            let state = AppState::init(patch, config_dir, Some(wake));
            Ok(Box::new(ControlCenterShell::new(state)))
        }),
    )
}