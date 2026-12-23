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
    /// Row-slice mode for large blueprints that exceed one screen height (e.g. 22x29+)
    pub slice_enabled: bool,
    pub slice_start: usize,
    pub slice_size: usize,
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

fn calib_summary(c: &LightingCalibration) -> CalibSummary {
    CalibSummary {
        has_ground: c.ground_rgb.is_some(),
        tile_count: c.tile_overrides.len(),
        rgb_gain: c.rgb_gain,
    }
}

/// Active row range `[r0, r1)` represented by the current screen quad.
fn active_row_range(bp: &Blueprint, view: &OverlayViewState) -> (usize, usize) {
    if !view.slice_enabled || bp.h == 0 {
        return (0, bp.h);
    }
    let sz = view.slice_size.clamp(4, bp.h.max(4));
    let r0 = view.slice_start.min(bp.h.saturating_sub(1));
    let r1 = (r0 + sz).min(bp.h);
    (r0, r1.max(r0 + 1).min(bp.h))
}

/// Place default quad squarely inside the unobstructed Petit Planet build-mode area
/// (leaving room for the top dock bar and the ~22% bottom furniture bar).
fn default_quad_for_rows(
    bp_w: usize,
    row_count: usize,
    mon_w: f64,
    mon_h: f64,
) -> ScreenQuad {
    let bw = (bp_w.max(1)) as f64;
    let bh = (row_count.max(1)) as f64;
    let top_margin = (mon_h * 0.10).max(74.0);
    let bot_margin = (mon_h * 0.23).max(170.0);
    let avail_h = (mon_h - top_margin - bot_margin).max(180.0);
    let avail_w = (mon_w * 0.72).max(260.0);
    let scale = (avail_w / bw).min(avail_h / bh);
    let w = (bw * scale).max(160.0);
    let h = (bh * scale).max(100.0);
    let x0 = (mon_w - w) * 0.5;
    let y0 = top_margin + (avail_h - h) * 0.5;
    [
        Point2D { x: x0, y: y0 },
        Point2D { x: x0 + w, y: y0 },
        Point2D { x: x0 + w, y: y0 + h },
        Point2D { x: x0, y: y0 + h },
    ]
}

/// Preserve exact per-tile pixel size & perspective tilt when switching between slices
/// of different heights (e.g. a 12-row slice vs the final 7-row slice).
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

fn monitor_work_area(app: &AppHandle) -> (PhysicalPosition<i32>, PhysicalSize<u32>, f64) {
    let mon = app
        .get_webview_window("main")
        .and_then(|w| w.current_monitor().ok().flatten())
        .or_else(|| app.primary_monitor().ok().flatten());

    if let Some(m) = mon {
        let wa = m.work_area();
        let full = m.size();
        let safe_h = if wa.size.height >= full.height && full.height > 4 {
            full.height - 2
        } else {
            wa.size.height
        };
        return (
            wa.position,
            PhysicalSize::new(wa.size.width, safe_h),
            m.scale_factor(),
        );
    }

    (
        PhysicalPosition::new(0, 0),
        PhysicalSize::new(1920, 1040),
        1.0,
    )
}

fn ensure_overlay_windows(app: &AppHandle) -> Result<(f64, f64), String> {
    let (pos, size, scale) = monitor_work_area(app);
    let log_x = (pos.x as f64) / scale;
    let log_y = (pos.y as f64) / scale;
    let log_w = (size.width as f64) / scale;
    let log_h = (size.height as f64) / scale;

    let ov = if let Some(existing) = app.get_webview_window("overlay") {
        let _ = existing.set_position(pos);
        let _ = existing.set_size(size);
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
        let _ = created.set_position(pos);
        let _ = created.set_size(size);
        let app_clone = app.clone();
        created.on_window_event(move |ev| {
            if matches!(ev, tauri::WindowEvent::Focused(true)) {
                raise_dock_above_overlay(&app_clone);
            }
        });
        created
    };

    let dock_w = 880.0_f64.min((log_w - 24.0).max(400.0));
    let dock_x = log_x + (log_w - dock_w) * 0.5;
    let dock_y = log_y + 10.0;

    let dock = if let Some(existing) = app.get_webview_window("dock") {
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

    Ok((log_w, log_h))
}

/// MUST stay `async fn` so Windows WebView2 window creation never deadlocks the UI thread (wry#583).
#[tauri::command]
async fn open_overlay(app: AppHandle, blueprint: Blueprint) -> Result<(), String> {
    let (_pos, size, scale) = monitor_work_area(&app);
    let log_w = (size.width as f64) / scale;
    let log_h = (size.height as f64) / scale;

    {
        let state = app.state::<AppState>();
        let mut bp_guard = state.blueprint.lock().unwrap();
        let size_changed = bp_guard
            .as_ref()
            .map(|old| old.w != blueprint.w || old.h != blueprint.h)
            .unwrap_or(true);
        let mut view_guard = state.view.lock().unwrap();
        if size_changed || view_guard.quad.is_none() {
            // Auto-enable 12-row slice mode when blueprint is taller than one game screen (>14 rows)
            view_guard.slice_enabled = blueprint.h > 14;
            view_guard.slice_size = 12;
            view_guard.slice_start = 0;
            let (r0, r1) = active_row_range(&blueprint, &view_guard);
            view_guard.quad = Some(default_quad_for_rows(blueprint.w, r1 - r0, log_w, log_h));
            view_guard.active_row = r0;
            view_guard.active_color = if blueprint.palette.is_empty() { -1 } else { 0 };
        }
        view_guard.visible = true;
        view_guard.locked = false;
        view_guard.calib_target = None;
        *bp_guard = Some(blueprint);
        state.tracker.lock().unwrap().reset();
    }

    let _ = ensure_overlay_windows(&app)?;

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
    let (_, size, scale) = monitor_work_area(&app);
    let log_w = (size.width as f64) / scale;
    let log_h = (size.height as f64) / scale;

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
                    // Toggling full <-> slice: re-center cleanly inside safe game ground area
                    v.quad = Some(default_quad_for_rows(bp.w, nr1 - nr0, log_w, log_h));
                } else if let (Some(q), Some((or0, or1))) = (v.quad, old_range) {
                    // Stepping between slices: keep exact per-tile scale & perspective angle!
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
    let (_, size, scale) = monitor_work_area(&app);
    let log_w = (size.width as f64) / scale;
    let log_h = (size.height as f64) / scale;
    let bp = state.blueprint.lock().unwrap().clone()?;
    let (view_clone, calib_clone, quad) = {
        let mut v = state.view.lock().unwrap();
        let (r0, r1) = active_row_range(&bp, &v);
        let quad = default_quad_for_rows(bp.w, r1 - r0, log_w, log_h);
        v.quad = Some(quad);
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
    // Sample a wider 33x33 patch (radius 14) so patterned tiles like polka-dot or floral
    // tiles average the full tile texture instead of only the white center dot.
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
    let (pos, size, scale) = monitor_work_area(&app);
    let log_w = (size.width as f64) / scale;
    if let Some(dock) = app.get_webview_window("dock") {
        let dock_w = dock
            .outer_size()
            .map(|s| (s.width as f64) / scale)
            .unwrap_or(880.0);
        let x = (pos.x as f64) / scale + (log_w - dock_w) * 0.5;
        let y = (pos.y as f64) / scale + 10.0;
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
