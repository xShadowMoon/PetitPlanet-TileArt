mod capture;

use blueprint_core::homography::Homography;
use blueprint_core::verify::{
    sample_patch_rgba, verify_frame_slice, LightingCalibration, VerifyResult, VerifyTracker,
};
use blueprint_core::{Blueprint, Point2D, ScreenQuad, ScreenRect};
use serde::{Deserialize, Serialize};
use std::sync::Mutex;
use tauri::window::Color;
use tauri::{
    AppHandle, Emitter, LogicalPosition, LogicalSize, Manager, PhysicalPosition, PhysicalSize,
    State, WebviewUrl, WebviewWindow, WebviewWindowBuilder,
};
use tauri_plugin_global_shortcut::{Code, GlobalShortcutExt, Shortcut, ShortcutState};

/// Measured from real 《星布谷地》 build-mode max zoom-out top-down view:
/// 1 tile ≈ 5.76% of the game window client height (64.8px / 1125px).
const GAME_MAX_ZOOM_TILE_RATIO: f64 = 0.0576;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum CalibTarget {
    Ground,
    Tile { idx: usize },
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct OverlayViewState {
    pub locked: bool,
    pub visible: bool,
    pub opacity: f32,
    /// "all" | "color" | "row"
    pub filter_mode: String,
    pub active_row: usize,
    pub active_color: i32,
    pub show_codes: bool,
    pub verify_enabled: bool,
    pub sensitivity: f32,
    /// Row-slice mode for blueprints taller than one game screen
    pub slice_enabled: bool,
    pub slice_start: usize,
    pub slice_size: usize,
    /// Human-readable status of auto-detected game window / screen resolution
    pub fit_info: String,
    pub calib_target: Option<CalibTarget>,
    /// Logical coordinates inside the overlay window covering [0..bp.w) x active_row_range
    pub quad: Option<ScreenQuad>,
}

impl Default for OverlayViewState {
    fn default() -> Self {
        Self {
            locked: false,
            visible: true,
            opacity: 0.56,
            filter_mode: "all".into(),
            active_row: 0,
            active_color: -1,
            show_codes: true,
            verify_enabled: false,
            sensitivity: 1.0,
            slice_enabled: false,
            slice_start: 0,
            slice_size: 12,
            fit_info: String::new(),
            calib_target: None,
            quad: None,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CalibSummary {
    pub has_ground: bool,
    pub tile_count: usize,
    pub rgb_gain: [f32; 3],
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct OverlaySnapshot {
    pub blueprint: Option<Blueprint>,
    pub view: OverlayViewState,
    pub calib: CalibSummary,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ViewPatch {
    pub locked: Option<bool>,
    pub visible: Option<bool>,
    pub opacity: Option<f32>,
    pub filter_mode: Option<String>,
    pub active_row: Option<usize>,
    pub active_color: Option<i32>,
    pub show_codes: Option<bool>,
    pub verify_enabled: Option<bool>,
    pub sensitivity: Option<f32>,
    pub slice_enabled: Option<bool>,
    pub slice_start: Option<usize>,
    pub slice_size: Option<usize>,
    pub quad: Option<ScreenQuad>,
    pub clear_calib_target: Option<bool>,
}

struct AppState {
    blueprint: Mutex<Option<Blueprint>>,
    view: Mutex<OverlayViewState>,
    calib: Mutex<LightingCalibration>,
    tracker: Mutex<VerifyTracker>,
}

impl Default for AppState {
    fn default() -> Self {
        Self {
            blueprint: Mutex::new(None),
            view: Mutex::new(OverlayViewState::default()),
            calib: Mutex::new(LightingCalibration::new()),
            tracker: Mutex::new(VerifyTracker::default()),
        }
    }
}

struct TargetDisplay {
    ov_pos: PhysicalPosition<i32>,
    ov_size: PhysicalSize<u32>,
    scale: f64,
    /// Physical desktop rect of the detected game window (or fallback monitor work_area)
    game_rect: ScreenRect,
    is_game_window: bool,
}

fn calib_summary(c: &LightingCalibration) -> CalibSummary {
    CalibSummary {
        has_ground: c.ground_rgb.is_some(),
        tile_count: c.tile_overrides.len(),
        rgb_gain: c.rgb_gain,
    }
}

fn active_row_range(bp: &Blueprint, view: &OverlayViewState) -> (usize, usize) {
    if !view.slice_enabled || bp.h == 0 {
        return (0, bp.h);
    }
    let sz = view.slice_size.clamp(4, bp.h.max(4));
    let r0 = view.slice_start.min(bp.h.saturating_sub(1));
    let r1 = (r0 + sz).min(bp.h);
    (r0, r1.max(r0 + 1).min(bp.h))
}

/// Detect the 《星布谷地》 game window if open (supports windowed, borderless, multi-monitor,
/// and any Windows DPI scale), otherwise fall back to the active monitor's work area.
fn resolve_target_display(app: &AppHandle) -> TargetDisplay {
    let detected_game = capture::find_game_window_rect();

    // Pick the monitor containing the game window's center if found
    let chosen_mon = if let Some(ref gw) = detected_game {
        let cx = gw.rect.x + (gw.rect.width as i32) / 2;
        let cy = gw.rect.y + (gw.rect.height as i32) / 2;
        app.available_monitors()
            .ok()
            .and_then(|list| {
                list.into_iter().find(|m| {
                    let p = m.position();
                    let s = m.size();
                    cx >= p.x && cx < p.x + (s.width as i32) && cy >= p.y && cy < p.y + (s.height as i32)
                })
            })
            .or_else(|| app.primary_monitor().ok().flatten())
    } else {
        app.get_webview_window("main")
            .and_then(|w| w.current_monitor().ok().flatten())
            .or_else(|| app.primary_monitor().ok().flatten())
    };

    let (ov_pos, ov_size, scale) = if let Some(m) = chosen_mon {
        let wa = m.work_area();
        let full = m.size();
        // Strictly smaller than full monitor height to prevent Windows DWM fullscreen opaque bug
        let safe_h = if wa.size.height >= full.height && full.height > 4 {
            full.height - 2
        } else {
            wa.size.height
        };
        (
            wa.position,
            PhysicalSize::new(wa.size.width, safe_h),
            m.scale_factor(),
        )
    } else {
        (
            PhysicalPosition::new(0, 0),
            PhysicalSize::new(1920, 1040),
            1.0,
        )
    };

    if let Some(gw) = detected_game {
        TargetDisplay {
            ov_pos,
            ov_size,
            scale,
            game_rect: gw.rect,
            is_game_window: true,
        }
    } else {
        TargetDisplay {
            ov_pos,
            ov_size,
            scale,
            game_rect: ScreenRect {
                x: ov_pos.x,
                y: ov_pos.y,
                width: ov_size.width,
                height: ov_size.height,
            },
            is_game_window: false,
        }
    }
}

/// Auto-calculate the best blueprint quad, tile pixel size, and optimal slice row count
/// for the detected game window (or monitor) resolution & DPI.
fn auto_fit_blueprint(
    bp: &Blueprint,
    disp: &TargetDisplay,
    keep_slice_toggle: Option<bool>,
    custom_slice_size: Option<usize>,
) -> (ScreenQuad, bool, usize, String) {
    let gx = ((disp.game_rect.x - disp.ov_pos.x) as f64) / disp.scale;
    let gy = ((disp.game_rect.y - disp.ov_pos.y) as f64) / disp.scale;
    let gw = (disp.game_rect.width as f64) / disp.scale;
    let gh = (disp.game_rect.height as f64) / disp.scale;

    // Reserve top HUD / dock clearance and ~23.5% bottom furniture bar clearance
    let top_margin = (gh * 0.095).max(58.0);
    let bot_margin = (gh * 0.235).max(120.0);
    let avail_h = (gh - top_margin - bot_margin).max(140.0);
    let avail_w = (gw * 0.88).max(200.0);

    let bw = (bp.w.max(1)) as f64;
    // Ideal 1-tile logical size at max zoom-out in Petit Planet build mode
    let ideal_tile = gh * GAME_MAX_ZOOM_TILE_RATIO;
    let tile_px = ideal_tile.min(avail_w / bw).max(8.0);

    let max_rows_in_view = (avail_h / tile_px).floor().clamp(6.0, 15.0) as usize;
    let slice_size = custom_slice_size
        .map(|s| s.clamp(4, bp.h.max(4)))
        .unwrap_or(max_rows_in_view);
    let slice_enabled = keep_slice_toggle.unwrap_or(bp.h > max_rows_in_view);

    let visible_rows = if slice_enabled {
        slice_size.min(bp.h.max(1))
    } else {
        bp.h.max(1)
    };

    // If user explicitly turned off slice mode on a tall blueprint, still keep it inside screen vertically
    let final_tile = if !slice_enabled {
        tile_px.min(avail_h / (visible_rows as f64)).max(6.0)
    } else {
        tile_px.min(avail_h / (visible_rows as f64)).max(8.0)
    };

    let w = (bw * final_tile).max(120.0);
    let h = ((visible_rows as f64) * final_tile).max(80.0);
    let x0 = gx + (gw - w) * 0.5;
    let y0 = gy + top_margin + (avail_h - h) * 0.5;

    let quad = [
        Point2D { x: x0, y: y0 },
        Point2D { x: x0 + w, y: y0 },
        Point2D { x: x0 + w, y: y0 + h },
        Point2D { x: x0, y: y0 + h },
    ];

    let phys_tile = (final_tile * disp.scale).round() as u32;
    let info = if disp.is_game_window {
        format!(
            "已匹配游戏窗口 {}×{}（单格≈{}px）",
            disp.game_rect.width, disp.game_rect.height, phys_tile
        )
    } else {
        format!(
            "按屏幕 {}×{} 自动适配（单格≈{}px）",
            disp.game_rect.width, disp.game_rect.height, phys_tile
        )
    };

    (quad, slice_enabled, slice_size, info)
}

fn rescale_quad_height(q: ScreenQuad, old_rows: usize, new_rows: usize) -> ScreenQuad {
    if old_rows == 0 || new_rows == 0 || old_rows == new_rows {
        return q;
    }
    let ratio = (new_rows as f64) / (old_rows as f64);
    [
        q[0],
        q[1],
        Point2D {
            x: q[1].x + (q[2].x - q[1].x) * ratio,
            y: q[1].y + (q[2].y - q[1].y) * ratio,
        },
        Point2D {
            x: q[0].x + (q[3].x - q[0].x) * ratio,
            y: q[0].y + (q[3].y - q[0].y) * ratio,
        },
    ]
}

fn apply_exclude_capture(win: &WebviewWindow) {
    #[cfg(windows)]
    {
        if let Ok(hwnd) = win.hwnd() {
            capture::set_exclude_from_capture(hwnd.0);
        }
    }
    #[cfg(not(windows))]
    {
        let _ = win;
    }
}

fn raise_dock_above_overlay(app: &AppHandle) {
    #[cfg(windows)]
    {
        if let Some(dock) = app.get_webview_window("dock") {
            let dock_h = dock.hwnd().map(|h| h.0).unwrap_or(core::ptr::null_mut());
            let ov_h = app
                .get_webview_window("overlay")
                .and_then(|w| w.hwnd().ok())
                .map(|h| h.0)
                .unwrap_or(core::ptr::null_mut());
            capture::bind_dock_above_overlay(dock_h, ov_h);
        }
    }
    #[cfg(not(windows))]
    {
        let _ = app;
    }
}

fn apply_overlay_interactivity(app: &AppHandle, view: &OverlayViewState) {
    if let Some(ov) = app.get_webview_window("overlay") {
        let click_through = view.locked && view.calib_target.is_none();
        let _ = ov.set_ignore_cursor_events(click_through);
        let currently_vis = ov.is_visible().unwrap_or(false);
        if view.visible && !currently_vis {
            let _ = ov.show();
        } else if !view.visible && currently_vis {
            let _ = ov.hide();
        }
        if view.verify_enabled || view.calib_target.is_some() {
            apply_exclude_capture(&ov);
        }
    }
    if let Some(dock) = app.get_webview_window("dock") {
        let _ = dock.set_always_on_top(true);
        if view.verify_enabled || view.calib_target.is_some() {
            apply_exclude_capture(&dock);
        }
        raise_dock_above_overlay(app);
    }
}

fn emit_view(app: &AppHandle, view: &OverlayViewState, calib: &LightingCalibration) {
    #[derive(Serialize, Clone)]
    struct ViewEvent {
        view: OverlayViewState,
        calib: CalibSummary,
    }
    let payload = ViewEvent {
        view: view.clone(),
        calib: calib_summary(calib),
    };
    let _ = app.emit("bp-view", &payload);
}

fn emit_snapshot(app: &AppHandle, state: &AppState) {
    let snap = OverlaySnapshot {
        blueprint: state.blueprint.lock().unwrap().clone(),
        view: state.view.lock().unwrap().clone(),
        calib: calib_summary(&state.calib.lock().unwrap()),
    };
    let _ = app.emit("bp-snapshot", &snap);
}

fn ensure_overlay_windows(app: &AppHandle, disp: &TargetDisplay) -> Result<(), String> {
    let log_x = (disp.ov_pos.x as f64) / disp.scale;
    let log_y = (disp.ov_pos.y as f64) / disp.scale;
    let log_w = (disp.ov_size.width as f64) / disp.scale;
    let log_h = (disp.ov_size.height as f64) / disp.scale;

    let ov = if let Some(existing) = app.get_webview_window("overlay") {
        let _ = existing.set_position(disp.ov_pos);
        let _ = existing.set_size(disp.ov_size);
        existing
    } else {
        let created =
            WebviewWindowBuilder::new(app, "overlay", WebviewUrl::App("overlay.html".into()))
                .title("星布谷地蓝图叠加层")
                .visible(false)
                .transparent(true)
                .background_color(Color(0, 0, 0, 0))
                .decorations(false)
                .shadow(false)
                .always_on_top(true)
                .skip_taskbar(true)
                .resizable(false)
                .inner_size(log_w, log_h)
                .position(log_x, log_y)
                .build()
                .map_err(|e| format!("创建蓝图悬浮窗失败：{e}"))?;
        let _ = created.set_position(disp.ov_pos);
        let _ = created.set_size(disp.ov_size);
        let app_clone = app.clone();
        created.on_window_event(move |ev| {
            if matches!(ev, tauri::WindowEvent::Focused(true)) {
                raise_dock_above_overlay(&app_clone);
            }
        });
        created
    };

    // Center dock neatly near the top of the detected game window (or monitor)
    let game_log_x = (disp.game_rect.x as f64) / disp.scale;
    let game_log_y = (disp.game_rect.y as f64) / disp.scale;
    let game_log_w = (disp.game_rect.width as f64) / disp.scale;
    let dock_w = 880.0_f64.min((game_log_w - 20.0).max(400.0));
    let dock_x = (game_log_x + (game_log_w - dock_w) * 0.5).max(log_x + 8.0);
    let dock_y = (game_log_y + 8.0).max(log_y + 6.0);

    let dock = if let Some(existing) = app.get_webview_window("dock") {
        let _ = existing.set_position(LogicalPosition::new(dock_x, dock_y));
        existing
    } else {
        WebviewWindowBuilder::new(app, "dock", WebviewUrl::App("dock.html".into()))
            .title("蓝图控制条")
            .visible(false)
            .transparent(true)
            .background_color(Color(0, 0, 0, 0))
            .decorations(false)
            .shadow(false)
            .always_on_top(true)
            .skip_taskbar(true)
            .resizable(false)
            .inner_size(dock_w, 60.0)
            .position(dock_x, dock_y)
            .build()
            .map_err(|e| format!("创建控制条失败：{e}"))?
    };

    let _ = ov.show();
    let _ = dock.show();
    let _ = dock.set_always_on_top(true);
    raise_dock_above_overlay(app);
    let _ = dock.set_focus();

    Ok(())
}

/// MUST stay `async fn` so Windows WebView2 window creation never deadlocks the UI thread (wry#583).
#[tauri::command]
async fn open_overlay(app: AppHandle, blueprint: Blueprint) -> Result<(), String> {
    let disp = resolve_target_display(&app);

    {
        let state = app.state::<AppState>();
        let mut bp_guard = state.blueprint.lock().unwrap();
        let size_changed = bp_guard
            .as_ref()
            .map(|old| old.w != blueprint.w || old.h != blueprint.h)
            .unwrap_or(true);
        let mut view_guard = state.view.lock().unwrap();
        if size_changed || view_guard.quad.is_none() {
            let (quad, slice_en, slice_sz, info) = auto_fit_blueprint(&blueprint, &disp, None, None);
            view_guard.slice_enabled = slice_en;
            view_guard.slice_size = slice_sz;
            view_guard.slice_start = 0;
            view_guard.quad = Some(quad);
            view_guard.fit_info = info;
            view_guard.active_row = 0;
            view_guard.active_color = if blueprint.palette.is_empty() { -1 } else { 0 };
        }
        view_guard.visible = true;
        view_guard.locked = false;
        view_guard.calib_target = None;
        *bp_guard = Some(blueprint);
        state.tracker.lock().unwrap().reset();
    }

    ensure_overlay_windows(&app, &disp)?;

    {
        let state = app.state::<AppState>();
        let view_guard = state.view.lock().unwrap();
        apply_overlay_interactivity(&app, &view_guard);
    }

    if let Some(main_win) = app.get_webview_window("main") {
        let _ = main_win.minimize();
    }

    emit_snapshot(&app, &app.state::<AppState>());
    Ok(())
}

/// One-click re-detect of 《星布谷地》 game window / screen resolution & automatic rescaling.
#[tauri::command]
fn auto_fit_game_window(app: AppHandle, state: State<AppState>) -> Option<OverlayViewState> {
    let disp = resolve_target_display(&app);
    let bp = state.blueprint.lock().unwrap().clone()?;

    // Re-align overlay & dock to the detected game window's monitor & position
    if let Some(ov) = app.get_webview_window("overlay") {
        let _ = ov.set_position(disp.ov_pos);
        let _ = ov.set_size(disp.ov_size);
    }
    if let Some(dock) = app.get_webview_window("dock") {
        let log_x = (disp.ov_pos.x as f64) / disp.scale;
        let log_y = (disp.ov_pos.y as f64) / disp.scale;
        let game_log_x = (disp.game_rect.x as f64) / disp.scale;
        let game_log_y = (disp.game_rect.y as f64) / disp.scale;
        let game_log_w = (disp.game_rect.width as f64) / disp.scale;
        let dock_w = dock
            .outer_size()
            .map(|s| (s.width as f64) / disp.scale)
            .unwrap_or(880.0);
        let dock_x = (game_log_x + (game_log_w - dock_w) * 0.5).max(log_x + 8.0);
        let dock_y = (game_log_y + 8.0).max(log_y + 6.0);
        let _ = dock.set_position(LogicalPosition::new(dock_x, dock_y));
        raise_dock_above_overlay(&app);
    }

    let (view_clone, calib_clone) = {
        let mut v = state.view.lock().unwrap();
        let (quad, slice_en, slice_sz, info) = auto_fit_blueprint(&bp, &disp, None, None);
        v.slice_enabled = slice_en;
        v.slice_size = slice_sz;
        v.slice_start = 0;
        v.active_row = 0;
        v.quad = Some(quad);
        v.fit_info = info;
        state.tracker.lock().unwrap().reset();
        (v.clone(), state.calib.lock().unwrap().clone())
    };

    emit_view(&app, &view_clone, &calib_clone);
    Some(view_clone)
}

#[tauri::command]
fn scale_overlay(app: AppHandle, state: State<AppState>, factor: f64) -> Option<OverlayViewState> {
    let f = factor.clamp(0.75, 1.35);
    let (view_clone, calib_clone) = {
        let mut v = state.view.lock().unwrap();
        let q = v.quad.as_mut()?;
        let cx = (q[0].x + q[1].x + q[2].x + q[3].x) * 0.25;
        let cy = (q[0].y + q[1].y + q[2].y + q[3].y) * 0.25;
        for p in q.iter_mut() {
            p.x = cx + (p.x - cx) * f;
            p.y = cy + (p.y - cy) * f;
        }
        state.tracker.lock().unwrap().reset();
        (v.clone(), state.calib.lock().unwrap().clone())
    };
    emit_view(&app, &view_clone, &calib_clone);
    Some(view_clone)
}

#[tauri::command]
fn sync_overlay_blueprint(
    app: AppHandle,
    state: State<AppState>,
    blueprint: Blueprint,
) -> Result<(), String> {
    {
        let mut bp_guard = state.blueprint.lock().unwrap();
        let mut view_guard = state.view.lock().unwrap();
        if view_guard.slice_start >= blueprint.h && blueprint.h > 0 {
            view_guard.slice_start = 0;
        }
        if view_guard.active_row >= blueprint.h && blueprint.h > 0 {
            view_guard.active_row = blueprint.h - 1;
        }
        if view_guard.active_color >= blueprint.palette.len() as i32 {
            view_guard.active_color = if blueprint.palette.is_empty() { -1 } else { 0 };
        }
        *bp_guard = Some(blueprint);
        state.tracker.lock().unwrap().reset();
    }
    emit_snapshot(&app, &state);
    Ok(())
}

#[tauri::command]
fn get_overlay_snapshot(state: State<AppState>) -> OverlaySnapshot {
    OverlaySnapshot {
        blueprint: state.blueprint.lock().unwrap().clone(),
        view: state.view.lock().unwrap().clone(),
        calib: calib_summary(&state.calib.lock().unwrap()),
    }
}

#[tauri::command]
fn update_overlay_view(
    app: AppHandle,
    state: State<AppState>,
    patch: ViewPatch,
) -> OverlayViewState {
    let disp = resolve_target_display(&app);

    let (view_clone, calib_clone) = {
        let bp_opt = state.blueprint.lock().unwrap().clone();
        let mut v = state.view.lock().unwrap();
        let old_range = bp_opt.as_ref().map(|bp| active_row_range(bp, &v));
        let old_slice_enabled = v.slice_enabled;

        if let Some(x) = patch.locked {
            v.locked = x;
        }
        if let Some(x) = patch.visible {
            v.visible = x;
        }
        if let Some(x) = patch.opacity {
            v.opacity = x.clamp(0.10, 0.95);
        }
        if let Some(x) = patch.filter_mode {
            v.filter_mode = x;
        }
        if let Some(x) = patch.active_row {
            v.active_row = x;
        }
        if let Some(x) = patch.active_color {
            v.active_color = x;
        }
        if let Some(x) = patch.show_codes {
            v.show_codes = x;
        }
        if let Some(x) = patch.verify_enabled {
            v.verify_enabled = x;
            if !x {
                state.tracker.lock().unwrap().reset();
            }
        }
        if let Some(x) = patch.sensitivity {
            v.sensitivity = x.clamp(0.5, 1.5);
        }
        let mut slice_changed = false;
        if let Some(x) = patch.slice_enabled {
            if v.slice_enabled != x {
                v.slice_enabled = x;
                slice_changed = true;
            }
        }
        if let Some(x) = patch.slice_size {
            let clamped = x.clamp(4, 40);
            if v.slice_size != clamped {
                v.slice_size = clamped;
                slice_changed = true;
            }
        }
        if let Some(x) = patch.slice_start {
            if v.slice_start != x {
                v.slice_start = x;
                slice_changed = true;
            }
        }
        if let Some(q) = patch.quad {
            v.quad = Some(q);
            state.tracker.lock().unwrap().reset();
        } else if slice_changed {
            if let Some(ref bp) = bp_opt {
                let (nr0, nr1) = active_row_range(bp, &v);
                if v.active_row < nr0 || v.active_row >= nr1 {
                    v.active_row = nr0;
                }
                if v.slice_enabled != old_slice_enabled {
                    let (quad, _, _, info) =
                        auto_fit_blueprint(bp, &disp, Some(v.slice_enabled), Some(v.slice_size));
                    v.quad = Some(quad);
                    v.fit_info = info;
                } else if let (Some(q), Some((or0, or1))) = (v.quad, old_range) {
                    v.quad = Some(rescale_quad_height(q, or1 - or0, nr1 - nr0));
                }
                state.tracker.lock().unwrap().reset();
            }
        }
        if patch.clear_calib_target.unwrap_or(false) {
            v.calib_target = None;
        }
        apply_overlay_interactivity(&app, &v);
        (v.clone(), state.calib.lock().unwrap().clone())
    };
    emit_view(&app, &view_clone, &calib_clone);
    view_clone
}

#[tauri::command]
fn reset_overlay_quad(app: AppHandle, state: State<AppState>) -> Option<ScreenQuad> {
    let disp = resolve_target_display(&app);
    let bp = state.blueprint.lock().unwrap().clone()?;
    let (view_clone, calib_clone, quad) = {
        let mut v = state.view.lock().unwrap();
        let (quad, _, _, info) =
            auto_fit_blueprint(&bp, &disp, Some(v.slice_enabled), Some(v.slice_size));
        v.quad = Some(quad);
        v.fit_info = info;
        state.tracker.lock().unwrap().reset();
        (v.clone(), state.calib.lock().unwrap().clone(), quad)
    };
    emit_view(&app, &view_clone, &calib_clone);
    Some(quad)
}

#[tauri::command]
fn nudge_overlay(app: AppHandle, state: State<AppState>, dx: f64, dy: f64) {
    let (view_clone, calib_clone) = {
        let mut v = state.view.lock().unwrap();
        if let Some(ref mut q) = v.quad {
            for p in q.iter_mut() {
                p.x += dx;
                p.y += dy;
            }
            state.tracker.lock().unwrap().reset();
        }
        (v.clone(), state.calib.lock().unwrap().clone())
    };
    emit_view(&app, &view_clone, &calib_clone);
}

#[tauri::command]
fn start_calibration(app: AppHandle, state: State<AppState>, target: CalibTarget) {
    let (view_clone, calib_clone) = {
        let mut v = state.view.lock().unwrap();
        v.calib_target = Some(target);
        v.visible = true;
        apply_overlay_interactivity(&app, &v);
        (v.clone(), state.calib.lock().unwrap().clone())
    };
    emit_view(&app, &view_clone, &calib_clone);
}

#[tauri::command]
fn cancel_calibration(app: AppHandle, state: State<AppState>) {
    let (view_clone, calib_clone) = {
        let mut v = state.view.lock().unwrap();
        v.calib_target = None;
        apply_overlay_interactivity(&app, &v);
        (v.clone(), state.calib.lock().unwrap().clone())
    };
    emit_view(&app, &view_clone, &calib_clone);
}

#[tauri::command]
async fn sample_calibration_point(
    app: AppHandle,
    logical_x: f64,
    logical_y: f64,
) -> Result<[u8; 3], String> {
    let ov = app
        .get_webview_window("overlay")
        .ok_or_else(|| "蓝图窗口未打开".to_string())?;
    let origin = ov.outer_position().map_err(|e| e.to_string())?;
    let scale = ov.scale_factor().map_err(|e| e.to_string())?;

    let phys_x = (origin.x as f64) + logical_x * scale;
    let phys_y = (origin.y as f64) + logical_y * scale;
    let rad = (14.0 * scale).round().clamp(10.0, 24.0) as i32;
    let rect = ScreenRect {
        x: (phys_x.round() as i32) - rad - 2,
        y: (phys_y.round() as i32) - rad - 2,
        width: (rad * 2 + 5) as u32,
        height: (rad * 2 + 5) as u32,
    };

    let rgba = capture::capture_region_rgba(rect)?;
    let (rgb_f, _spread) = sample_patch_rgba(&rgba, rect, phys_x, phys_y, rad)
        .ok_or_else(|| "采色失败".to_string())?;
    let sampled = [
        rgb_f[0].round().clamp(0.0, 255.0) as u8,
        rgb_f[1].round().clamp(0.0, 255.0) as u8,
        rgb_f[2].round().clamp(0.0, 255.0) as u8,
    ];

    let (view_clone, calib_clone) = {
        let state = app.state::<AppState>();
        let bp_opt = state.blueprint.lock().unwrap().clone();
        let mut v = state.view.lock().unwrap();
        let mut c = state.calib.lock().unwrap();
        if let Some(target) = v.calib_target.take() {
            match target {
                CalibTarget::Ground => c.set_ground(sampled),
                CalibTarget::Tile { idx } => {
                    if let Some(ref bp) = bp_opt {
                        c.set_tile_sample(idx, sampled, bp);
                    }
                }
            }
        }
        state.tracker.lock().unwrap().reset();
        apply_overlay_interactivity(&app, &v);
        (v.clone(), c.clone())
    };

    emit_view(&app, &view_clone, &calib_clone);
    Ok(sampled)
}

#[tauri::command]
fn reset_calibration(app: AppHandle, state: State<AppState>) {
    let (view_clone, calib_clone) = {
        let mut c = state.calib.lock().unwrap();
        *c = LightingCalibration::new();
        state.tracker.lock().unwrap().reset();
        let mut v = state.view.lock().unwrap();
        v.calib_target = None;
        apply_overlay_interactivity(&app, &v);
        (v.clone(), c.clone())
    };
    emit_view(&app, &view_clone, &calib_clone);
}

#[tauri::command]
async fn run_verify_once(app: AppHandle) -> Result<VerifyResult, String> {
    let (bp, quad_log, sensitivity, calib, r0, r1) = {
        let state = app.state::<AppState>();
        let bp = state
            .blueprint
            .lock()
            .unwrap()
            .clone()
            .ok_or_else(|| "当前没有加载蓝图".to_string())?;
        let v = state.view.lock().unwrap();
        let q = v.quad.ok_or_else(|| "蓝图位置尚未初始化".to_string())?;
        let c = state.calib.lock().unwrap().clone();
        let (r0, r1) = active_row_range(&bp, &v);
        (bp, q, v.sensitivity, c, r0, r1)
    };

    let ov = app
        .get_webview_window("overlay")
        .ok_or_else(|| "蓝图窗口未打开".to_string())?;
    let origin = ov.outer_position().map_err(|e| e.to_string())?;
    let scale = ov.scale_factor().map_err(|e| e.to_string())?;

    let phys_quad: ScreenQuad = [
        Point2D {
            x: (origin.x as f64) + quad_log[0].x * scale,
            y: (origin.y as f64) + quad_log[0].y * scale,
        },
        Point2D {
            x: (origin.x as f64) + quad_log[1].x * scale,
            y: (origin.y as f64) + quad_log[1].y * scale,
        },
        Point2D {
            x: (origin.x as f64) + quad_log[2].x * scale,
            y: (origin.y as f64) + quad_log[2].y * scale,
        },
        Point2D {
            x: (origin.x as f64) + quad_log[3].x * scale,
            y: (origin.y as f64) + quad_log[3].y * scale,
        },
    ];

    let rect = Homography::quad_bounds(&phys_quad, 8);
    let rgba = capture::capture_region_rgba(rect)?;
    let mut res = verify_frame_slice(&bp, &phys_quad, r0, r1, &rgba, rect, &calib, sensitivity)
        .ok_or_else(|| "蓝图四角无效，请重新调整四角位置".to_string())?;
    {
        let state = app.state::<AppState>();
        state.tracker.lock().unwrap().stabilize_slice(&mut res, &bp, r0, r1);
    }
    let _ = app.emit("bp-verify", &res);
    Ok(res)
}

#[tauri::command]
fn resize_dock(app: AppHandle, width: f64, height: f64) {
    if let Some(dock) = app.get_webview_window("dock") {
        let w = width.clamp(320.0, 1120.0);
        let h = height.clamp(48.0, 360.0);
        let _ = dock.set_size(LogicalSize::new(w, h));
    }
}

#[tauri::command]
fn show_main(app: AppHandle) {
    if let Some(main_win) = app.get_webview_window("main") {
        let _ = main_win.unminimize();
        let _ = main_win.show();
        let _ = main_win.set_focus();
    }
}

#[tauri::command]
fn close_overlay(app: AppHandle, state: State<AppState>) {
    {
        let mut v = state.view.lock().unwrap();
        v.verify_enabled = false;
        v.calib_target = None;
        state.tracker.lock().unwrap().reset();
    }
    if let Some(ov) = app.get_webview_window("overlay") {
        let _ = ov.hide();
    }
    if let Some(dock) = app.get_webview_window("dock") {
        let _ = dock.hide();
    }
    show_main(app);
}

#[tauri::command]
fn reset_dock_position(app: AppHandle) {
    let disp = resolve_target_display(&app);
    let log_x = (disp.ov_pos.x as f64) / disp.scale;
    let log_y = (disp.ov_pos.y as f64) / disp.scale;
    let game_log_x = (disp.game_rect.x as f64) / disp.scale;
    let game_log_y = (disp.game_rect.y as f64) / disp.scale;
    let game_log_w = (disp.game_rect.width as f64) / disp.scale;
    if let Some(dock) = app.get_webview_window("dock") {
        let dock_w = dock
            .outer_size()
            .map(|s| (s.width as f64) / disp.scale)
            .unwrap_or(880.0);
        let x = (game_log_x + (game_log_w - dock_w) * 0.5).max(log_x + 8.0);
        let y = (game_log_y + 8.0).max(log_y + 6.0);
        let _ = dock.set_position(LogicalPosition::new(x, y));
    }
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .manage(AppState::default())
        .setup(|app| {
            let handle = app.handle().clone();
            app.handle().plugin(
                tauri_plugin_global_shortcut::Builder::new()
                    .with_handler(move |app_h, shortcut, event| {
                        if event.state() != ShortcutState::Pressed {
                            return;
                        }
                        let state = app_h.state::<AppState>();
                        let (view_clone, calib_clone) = {
                            let mut v = state.view.lock().unwrap();
                            if shortcut.key == Code::F8 {
                                v.locked = !v.locked;
                                if v.locked {
                                    v.calib_target = None;
                                }
                            } else if shortcut.key == Code::F9 {
                                v.verify_enabled = !v.verify_enabled;
                                if !v.verify_enabled {
                                    state.tracker.lock().unwrap().reset();
                                }
                            } else if shortcut.key == Code::F10 {
                                v.visible = !v.visible;
                            } else {
                                return;
                            }
                            apply_overlay_interactivity(app_h, &v);
                            (v.clone(), state.calib.lock().unwrap().clone())
                        };
                        emit_view(app_h, &view_clone, &calib_clone);
                    })
                    .build(),
            )?;

            let _ = handle.global_shortcut().register(Shortcut::new(None, Code::F8));
            let _ = handle.global_shortcut().register(Shortcut::new(None, Code::F9));
            let _ = handle.global_shortcut().register(Shortcut::new(None, Code::F10));
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            open_overlay,
            auto_fit_game_window,
            scale_overlay,
            sync_overlay_blueprint,
            get_overlay_snapshot,
            update_overlay_view,
            reset_overlay_quad,
            nudge_overlay,
            start_calibration,
            cancel_calibration,
            sample_calibration_point,
            reset_calibration,
            run_verify_once,
            resize_dock,
            reset_dock_position,
            show_main,
            close_overlay,
        ])
        .run(tauri::generate_context!())
        .expect("启动星布谷地地砖画助手失败");
}
