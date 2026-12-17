//! MODULE: src/ui/shell.rs
//! OWNS: `eframe::App` shell (`ControlCenterShell`), `run_app`, tray pump, shortcuts & v1.9.0 layout.
//! DEPENDS_ON: app, platform::resolve_config_dir, ui::{kit, tray, views}, workers::WakeFn
//! INVARIANTS: Zero unconditional `request_repaint()` calls (0.0% idle CPU); workers drive repaints via `WakeFn`.
//! TESTS: tests/arch_guards.rs

use crate::AppPatch;
use crate::app::{AppAction, AppPage, AppState, dispatch_action, tick_workers};
use crate::platform::resolve_config_dir;
use crate::ui::kit::{
    Palette, apply_palette_to_ctx, elevated_card, install_bundled_fonts, load_window_icon,
};
use crate::ui::tray::{TrayController, TrayEvent};
use crate::ui::views::{
    draw_appearance, draw_bottom_error_log, draw_floating_consoles, draw_header, draw_inspector,
    draw_nav_drawer, draw_right_drawer, draw_routing_deck, draw_setup_engines, draw_setup_lan,
    draw_setup_paths, draw_sidebar, draw_status_bar,
};
use crate::workers::WakeFn;
use eframe::egui::{
    self, Align, CornerRadius, CursorIcon, Frame, Layout, Margin, Rect, Sense, Shadow, Stroke,
    Vec2, ViewportCommand,
};
use std::sync::Arc;

pub struct ControlCenterShell {
    state: AppState,
    applied_palette: Option<Palette>,
    tray: Option<TrayController>,
}

impl ControlCenterShell {
    pub fn new(state: AppState) -> Self {
        let tray = state
            .cfg
            .ui
            .minimize_to_tray
            .then(|| TrayController::start(&state.effective_title(), state.wake.clone()));
        Self { state, applied_palette: None, tray }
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

    fn sync_tray(&mut self, ctx: &egui::Context, actions: &mut Vec<AppAction>) {
        if self.state.cfg.ui.minimize_to_tray {
            if self.tray.is_none() {
                self.tray = Some(TrayController::start(&self.state.effective_title(), self.state.wake.clone()));
            }
        } else if self.tray.is_some() {
            self.tray = None;
        }

        if let Some(tray) = &self.tray {
            #[cfg(feature = "plus")]
            {
                let locked = self.state.should_lock_secondary_rpc()
                    || self.state.remote_status.as_ref().is_some_and(|r| r.rpc_locked);
                tray.set_secondary_state(self.state.remote_online, &self.state.cfg.secondary.label, locked);
            }
            for ev in tray.drain_events() {
                match ev {
                    TrayEvent::ShowWindow => {
                        ctx.send_viewport_cmd(ViewportCommand::Visible(true));
                        ctx.send_viewport_cmd(ViewportCommand::Minimized(false));
                        ctx.send_viewport_cmd(ViewportCommand::Focus);
                    }
                    TrayEvent::OpenFrontend => actions.push(AppAction::OpenFrontendBrowser),
                    TrayEvent::SoftUnload => actions.push(AppAction::SoftUnloadSwap),
                    TrayEvent::StopAll => actions.push(AppAction::StopAll),
                    TrayEvent::Quit => {
                        self.state.allow_close = true;
                        ctx.send_viewport_cmd(ViewportCommand::Close);
                    }
                    #[cfg(feature = "plus")]
                    TrayEvent::LanStandby => actions.push(AppAction::LanSetStandby),
                    #[cfg(feature = "plus")]
                    TrayEvent::LanPeer => actions.push(AppAction::LanSetPeer(None)),
                    #[cfg(feature = "plus")]
                    TrayEvent::LanRpc => actions.push(AppAction::LanSetRpc(self.state.cfg.secondary.active_rpc_backend)),
                }
            }
        }

        if ctx.input(|i| i.viewport().close_requested())
            && self.state.cfg.ui.minimize_to_tray
            && !self.state.allow_close
            && self.tray.as_ref().is_some_and(TrayController::is_active)
        {
            ctx.send_viewport_cmd(ViewportCommand::CancelClose);
            ctx.send_viewport_cmd(ViewportCommand::Visible(false));
        }
    }

    fn handle_shortcuts(&self, ctx: &egui::Context, actions: &mut Vec<AppAction>) {
        ctx.input(|i| {
            if i.modifiers.command && i.key_pressed(egui::Key::S) { actions.push(AppAction::SaveConfig); }
            if i.modifiers.command && i.key_pressed(egui::Key::E) { actions.push(AppAction::ToggleEditMode); }
            if i.key_pressed(egui::Key::Escape) && self.state.nav_open { actions.push(AppAction::CloseNav); }
        });
    }
}

impl eframe::App for ControlCenterShell {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        tick_workers(&mut self.state);
        let pal = self.sync_palette(&ctx);
        let mut actions = Vec::<AppAction>::new();

        self.sync_tray(&ctx, &mut actions);
        self.handle_shortcuts(&ctx, &mut actions);

        if self.state.drawer_open {
            egui::Panel::right("acc_right_drawer")
                .resizable(true)
                .default_size(400.0)
                .min_size(300.0)
                .frame(Frame::new().fill(pal.bg_card).stroke(Stroke::new(1.0, pal.border)).inner_margin(Margin::same(12)))
                .show(ui, |ui| draw_right_drawer(ui, &self.state, &pal, &mut actions));
        }

        if self.state.nav_open {
            let border = if self.state.edit_mode { pal.edit_hl } else { pal.border };
            egui::Panel::left("acc_nav_drawer")
                .resizable(false)
                .exact_size(226.0)
                .frame(
                    Frame::new()
                        .fill(pal.bg_card)
                        .stroke(Stroke::new(1.0, border))
                        .shadow(if pal.is_oled { Shadow::NONE } else { Shadow { offset: [4, 0], blur: 14, spread: 0, color: pal.shadow_color } })
                        .inner_margin(Margin::symmetric(10, 10)),
                )
                .show(ui, |ui| draw_nav_drawer(ui, &self.state, &pal, &mut actions));
        }

        egui::CentralPanel::default()
            .frame(Frame::new().fill(pal.bg_canvas).inner_margin(Margin::symmetric(8, 6)))
            .show(ui, |ui| {
                draw_header(ui, &self.state, &pal, &mut actions);
                ui.add_space(3.0);
                draw_status_bar(ui, &self.state, &pal, &mut actions);
                ui.add_space(4.0);

                let win_h = ui.ctx().content_rect().height().max(620.0);
                let log_reserve = if self.state.show_error_log { (win_h * 0.20).clamp(145.0, 260.0) } else { 0.0 };
                match self.state.page {
                    AppPage::Dashboard => draw_dashboard_v19(ui, &mut self.state, &pal, log_reserve, &mut actions),
                    AppPage::SetupPaths => draw_setup_paths(ui, &mut self.state, &pal, &mut actions),
                    AppPage::SetupEngines => draw_setup_engines(ui, &mut self.state, &pal, &mut actions),
                    AppPage::SetupLan => draw_setup_lan(ui, &mut self.state, &pal, &mut actions),
                    AppPage::Appearance => draw_appearance(ui, &mut self.state, &pal, &mut actions),
                }
                if self.state.show_error_log {
                    ui.add_space(6.0);
                    draw_bottom_error_log(ui, &self.state, &pal, log_reserve, &mut actions);
                }
            });

        draw_floating_consoles(&ctx, &mut self.state, &pal, &mut actions);

        for act in actions {
            dispatch_action(&mut self.state, act);
        }
    }
}

fn draw_dashboard_v19(ui: &mut egui::Ui, state: &mut AppState, pal: &Palette, log_reserve: f32, actions: &mut Vec<AppAction>) {
    let full_w = (ui.available_width() - 2.0).max(520.0);
    let body_h = (ui.available_height() - log_reserve - if log_reserve > 0.0 { 8.0 } else { 0.0 }).max(260.0);
    let min_deck_h = if state.edit_mode { 160.0_f32 } else { 125.0_f32 };
    let max_deck_h = (body_h - 190.0).max(min_deck_h);
    let ratio = if state.edit_mode { state.deck_ratio_edit } else { state.deck_ratio_daily };
    let deck_h = (body_h * ratio).floor().clamp(min_deck_h, max_deck_h);

    let (_, deck_rect) = ui.allocate_space(Vec2::new(full_w, deck_h));
    ui.scope_builder(egui::UiBuilder::new().max_rect(deck_rect).layout(Layout::top_down(Align::Min)), |ui| {
        elevated_card(ui, pal, None, |ui| {
            ui.set_min_width((full_w - 22.0).max(240.0));
            ui.set_min_height((deck_h - 18.0).max(88.0));
            draw_routing_deck(ui, state, pal, actions);
        });
    });

    let (split_rect, split_resp) = ui.allocate_exact_size(Vec2::new(full_w, 8.0), Sense::click_and_drag());
    if split_resp.hovered() || split_resp.dragged() { ui.ctx().set_cursor_icon(CursorIcon::ResizeVertical); }
    if split_resp.dragged() && body_h > 1.0 {
        actions.push(AppAction::SetDeckRatio((ratio + split_resp.drag_delta().y / body_h).clamp(0.18, 0.58)));
    }
    if split_resp.double_clicked() { actions.push(AppAction::ResetDeckRatio); }
    if ui.is_rect_visible(split_rect) {
        let active = split_resp.hovered() || split_resp.dragged();
        let col = if active { if state.edit_mode { pal.edit_hl } else { pal.accent } } else { pal.border };
        ui.painter().rect_filled(Rect::from_center_size(split_rect.center(), Vec2::new(if active { 76.0 } else { 44.0 }, 2.5)), CornerRadius::same(2), col);
    }

    let split_h = (ui.available_height() - log_reserve - if log_reserve > 0.0 { 8.0 } else { 0.0 }).max(180.0);
    let gap = 10.0;
    let left_w = ((full_w - gap) * 0.30).floor().clamp(240.0, (full_w - gap - 340.0).max(240.0));
    let right_w = (full_w - gap - left_w).max(340.0);
    let (_, row_rect) = ui.allocate_space(Vec2::new(full_w, split_h));
    let left_rect = Rect::from_min_size(row_rect.min, Vec2::new(left_w, split_h));
    let right_rect = Rect::from_min_size(egui::pos2(row_rect.min.x + left_w + gap, row_rect.min.y), Vec2::new(right_w, split_h));

    ui.scope_builder(egui::UiBuilder::new().max_rect(left_rect).layout(Layout::top_down(Align::Min)), |ui| {
        elevated_card(ui, pal, None, |ui| {
            ui.set_min_width((left_w - 22.0).max(160.0));
            ui.set_min_height((split_h - 18.0).max(140.0));
            draw_sidebar(ui, state, pal, actions);
        });
    });
    ui.scope_builder(egui::UiBuilder::new().max_rect(right_rect).layout(Layout::top_down(Align::Min)), |ui| {
        elevated_card(ui, pal, None, |ui| {
            ui.set_min_width((right_w - 22.0).max(240.0));
            ui.set_min_height((split_h - 18.0).max(140.0));
            draw_inspector(ui, state, pal, actions);
        });
    });
}

pub fn run_app(patch: AppPatch) -> eframe::Result<()> {
    let config_dir = resolve_config_dir();
    let title = patch.app_title.clone().unwrap_or_else(|| "AI Control Center".to_string());
    let mut viewport = egui::ViewportBuilder::default()
        .with_inner_size([1380.0, 860.0])
        .with_min_inner_size([1020.0, 620.0]);
    if let Some(icon) = load_window_icon("", &config_dir, patch.embedded_icon_bytes) {
        viewport = viewport.with_icon(Arc::new(icon));
    }
    eframe::run_native(
        &title,
        eframe::NativeOptions { viewport, ..Default::default() },
        Box::new(move |cc| {
            install_bundled_fonts(&cc.egui_ctx);
            let ctx_clone = cc.egui_ctx.clone();
            let wake: WakeFn = Arc::new(move || ctx_clone.request_repaint());
            let state = AppState::init(patch, config_dir, Some(wake));
            Ok(Box::new(ControlCenterShell::new(state)))
        }),
    )
}