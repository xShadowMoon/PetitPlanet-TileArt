mod capture;

use blueprint_core::homography::Homography;
use blueprint_core::verify::{
    sample_patch_rgba, verify_frame, LightingCalibration, VerifyResult, VerifyTracker,
};
use blueprint_core::{Blueprint, Point2D, ScreenQuad, ScreenRect};
use serde::{Deserialize, Serialize};
use std::sync::Mutex;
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
    pub calib_target: Option<CalibTarget>,
    /// Logical coordinates inside the fullscreen overlay window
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

fn default_quad_for_monitor(bp: &Blueprint, mon_w: f64, mon_h: f64) -> ScreenQuad {
    let bw = (bp.w.max(1)) as f64;
    let bh = (bp.h.max(1)) as f64;
    let max_w = (mon_w * 0.50).max(260.0);
    let max_h = (mon_h * 0.56).max(220.0);
    let scale = (max_w / bw).min(max_h / bh);
    let w = (bw * scale).max(160.0);
    let h = (bh * scale).max(120.0);
    let x0 = (mon_w - w) * 0.5;
    let y0 = (mon_h - h) * 0.52;
    [
        Point2D { x: x0, y: y0 },
        Point2D { x: x0 + w, y: y0 },
        Point2D { x: x0 + w, y: y0 + h },
        Point2D { x: x0, y: y0 + h },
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

fn apply_overlay_interactivity(app: &AppHandle, view: &OverlayViewState) {
    if let Some(ov) = app.get_webview_window("overlay") {
        // Click-through ONLY when locked AND not actively picking a calibration sample
        let click_through = view.locked && view.calib_target.is_none();
        let _ = ov.set_ignore_cursor_events(click_through);
        if view.visible {
            let _ = ov.show();
        } else {
            let _ = ov.hide();
        }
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
    let _ = app.emit_to("overlay", "bp-view", &payload);
    let _ = app.emit_to("dock", "bp-view", &payload);
}

fn emit_snapshot(app: &AppHandle, state: &AppState) {
    let snap = OverlaySnapshot {
        blueprint: state.blueprint.lock().unwrap().clone(),
        view: state.view.lock().unwrap().clone(),
        calib: calib_summary(&state.calib.lock().unwrap()),
    };
    let _ = app.emit_to("overlay", "bp-snapshot", &snap);
    let _ = app.emit_to("dock", "bp-snapshot", &snap);
}

fn monitor_logical_bounds(app: &AppHandle) -> (PhysicalPosition<i32>, PhysicalSize<u32>, f64) {
    if let Some(main_win) = app.get_webview_window("main") {
        if let Ok(Some(m)) = main_win.current_monitor() {
            return (*m.position(), *m.size(), m.scale_factor());
        }
    }
    if let Ok(Some(m)) = app.primary_monitor() {
        return (*m.position(), *m.size(), m.scale_factor());
    }
    (
        PhysicalPosition::new(0, 0),
        PhysicalSize::new(1920, 1080),
        1.0,
    )
}

fn ensure_overlay_windows(app: &AppHandle) -> Result<(f64, f64), String> {
    let (pos, size, scale) = monitor_logical_bounds(app);
    let log_w = (size.width as f64) / scale;
    let log_h = (size.height as f64) / scale;

    if let Some(ov) = app.get_webview_window("overlay") {
        let _ = ov.set_position(pos);
        let _ = ov.set_size(size);
        let _ = ov.show();
        apply_exclude_capture(&ov);
    } else {
        let ov = WebviewWindowBuilder::new(app, "overlay", WebviewUrl::App("overlay.html".into()))
            .title("星布谷地蓝图叠加层")
            .transparent(true)
            .decorations(false)
            .always_on_top(true)
            .skip_taskbar(true)
            .shadow(false)
            .resizable(false)
            .inner_size(log_w, log_h)
            .position((pos.x as f64) / scale, (pos.y as f64) / scale)
            .build()
            .map_err(|e| format!("创建蓝图悬浮窗失败：{e}"))?;
        let _ = ov.set_position(pos);
        let _ = ov.set_size(size);
        apply_exclude_capture(&ov);
    }

    let dock_w = 860.0_f64.min(log_w - 24.0);
    let dock_x = (pos.x as f64) / scale + (log_w - dock_w) * 0.5;
    let dock_y = (pos.y as f64) / scale + 10.0;

    if let Some(dock) = app.get_webview_window("dock") {
        let _ = dock.show();
        let _ = dock.set_focus();
        apply_exclude_capture(&dock);
    } else {
        let dock = WebviewWindowBuilder::new(app, "dock", WebviewUrl::App("dock.html".into()))
            .title("蓝图控制条")
            .transparent(true)
            .decorations(false)
            .always_on_top(true)
            .skip_taskbar(true)
            .shadow(false)
            .resizable(false)
            .inner_size(dock_w, 60.0)
            .position(dock_x, dock_y)
            .build()
            .map_err(|e| format!("创建控制条失败：{e}"))?;
        apply_exclude_capture(&dock);
    }

    Ok((log_w, log_h))
}

#[tauri::command]
fn open_overlay(
    app: AppHandle,
    state: State<AppState>,
    blueprint: Blueprint,
) -> Result<(), String> {
    let (log_w, log_h) = ensure_overlay_windows(&app)?;
    {
        let mut bp_guard = state.blueprint.lock().unwrap();
        let size_changed = bp_guard
            .as_ref()
            .map(|old| old.w != blueprint.w || old.h != blueprint.h)
            .unwrap_or(true);
        let mut view_guard = state.view.lock().unwrap();
        if size_changed || view_guard.quad.is_none() {
            view_guard.quad = Some(default_quad_for_monitor(&blueprint, log_w, log_h));
            view_guard.active_row = 0;
            view_guard.active_color = if blueprint.palette.is_empty() { -1 } else { 0 };
        }
        view_guard.visible = true;
        view_guard.locked = false; // Open in align mode so user immediately sees how to place it
        view_guard.calib_target = None;
        *bp_guard = Some(blueprint);
        state.tracker.lock().unwrap().reset();
        apply_overlay_interactivity(&app, &view_guard);
    }

    // Minimize main workbench so the game underneath is immediately visible
    if let Some(main_win) = app.get_webview_window("main") {
        let _ = main_win.minimize();
    }

    emit_snapshot(&app, &state);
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
    let (view_clone, calib_clone) = {
        let mut v = state.view.lock().unwrap();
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
        if let Some(q) = patch.quad {
            v.quad = Some(q);
            state.tracker.lock().unwrap().reset();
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
    let (_, size, scale) = monitor_logical_bounds(&app);
    let log_w = (size.width as f64) / scale;
    let log_h = (size.height as f64) / scale;
    let bp = state.blueprint.lock().unwrap().clone()?;
    let quad = default_quad_for_monitor(&bp, log_w, log_h);
    let (view_clone, calib_clone) = {
        let mut v = state.view.lock().unwrap();
        v.quad = Some(quad);
        state.tracker.lock().unwrap().reset();
        (v.clone(), state.calib.lock().unwrap().clone())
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
fn sample_calibration_point(
    app: AppHandle,
    state: State<AppState>,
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
    let rect = ScreenRect {
        x: (phys_x.round() as i32) - 6,
        y: (phys_y.round() as i32) - 6,
        width: 13,
        height: 13,
    };

    let rgba = capture::capture_region_rgba(rect)?;
    let (rgb_f, _spread) =
        sample_patch_rgba(&rgba, rect, phys_x, phys_y, 4).ok_or_else(|| "采色失败".to_string())?;
    let sampled = [
        rgb_f[0].round().clamp(0.0, 255.0) as u8,
        rgb_f[1].round().clamp(0.0, 255.0) as u8,
        rgb_f[2].round().clamp(0.0, 255.0) as u8,
    ];

    let (view_clone, calib_clone) = {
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
fn run_verify_once(app: AppHandle, state: State<AppState>) -> Result<VerifyResult, String> {
    let bp = state
        .blueprint
        .lock()
        .unwrap()
        .clone()
        .ok_or_else(|| "当前没有加载蓝图".to_string())?;
    let (quad_log, sensitivity) = {
        let v = state.view.lock().unwrap();
        let q = v.quad.ok_or_else(|| "蓝图位置尚未初始化".to_string())?;
        (q, v.sensitivity)
    };
    let calib = state.calib.lock().unwrap().clone();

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
    let mut res = verify_frame(&bp, &phys_quad, &rgba, rect, &calib, sensitivity)
        .ok_or_else(|| "蓝图四角无效，请重新调整四角位置".to_string())?;
    state.tracker.lock().unwrap().stabilize(&mut res, &bp);
    let _ = app.emit_to("overlay", "bp-verify", &res);
    let _ = app.emit_to("dock", "bp-verify", &res);
    Ok(res)
}

#[tauri::command]
fn resize_dock(app: AppHandle, width: f64, height: f64) {
    if let Some(dock) = app.get_webview_window("dock") {
        let w = width.clamp(320.0, 1080.0);
        let h = height.clamp(48.0, 320.0);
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
    let (pos, size, scale) = monitor_logical_bounds(&app);
    let log_w = (size.width as f64) / scale;
    if let Some(dock) = app.get_webview_window("dock") {
        let dock_w = dock
            .outer_size()
            .map(|s| (s.width as f64) / scale)
            .unwrap_or(760.0);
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
            // Register non-intrusive global hotkeys:
            // F8 = toggle click-through lock, F9 = toggle live floor verification, F10 = hide/show overlay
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
