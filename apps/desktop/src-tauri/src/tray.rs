use bdl_core::public_error::ErrorCode;
use bdl_tauri::commands::{CommandError, CommandResult};
use bdl_tauri::state::{AppState, SettingsSnapshot};
use tauri::menu::{MenuBuilder, MenuEvent};
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::{AppHandle, Manager, State, Window, WindowEvent};

const TRAY_ID: &str = "bdl-main";
const SHOW: &str = "bdl-tray-show";
const QUIT: &str = "bdl-tray-quit";

pub fn create(app: &AppHandle) -> tauri::Result<()> {
    let icon = app
        .default_window_icon()
        .cloned()
        .ok_or_else(|| std::io::Error::other("缺少 BDL 应用图标"))?;
    let menu = MenuBuilder::new(app)
        .text(SHOW, "显示主窗口")
        .separator()
        .text(QUIT, "退出 BDL")
        .build()?;
    TrayIconBuilder::with_id(TRAY_ID)
        .icon(icon)
        .tooltip("BDL")
        .menu(&menu)
        .show_menu_on_left_click(false)
        .build(app)?;
    Ok(())
}

#[tauri::command]
pub fn settings_update(
    app: AppHandle,
    state: State<'_, AppState>,
    settings: serde_json::Map<String, serde_json::Value>,
) -> CommandResult<SettingsSnapshot> {
    let enabled = settings
        .get("tray_enabled")
        .and_then(|value| value.as_bool());
    let creating = enabled == Some(true) && app.tray_by_id(TRAY_ID).is_none();
    if creating {
        create(&app).map_err(|error| CommandError::coded(ErrorCode::PlatformFailed, error))?;
    }
    let result = bdl_tauri::commands::settings_update(state, settings);
    if (creating && result.is_err()) || (enabled == Some(false) && result.is_ok()) {
        app.remove_tray_by_id(TRAY_ID);
    }
    result
}

pub fn window_event(window: &Window, event: &WindowEvent) {
    if let WindowEvent::CloseRequested { api, .. } = event
        && window.label() == "main"
        && window.app_handle().tray_by_id(TRAY_ID).is_some()
        && window
            .try_state::<AppState>()
            .and_then(|state| state.settings().ok())
            .is_some_and(|settings| settings.tray_enabled && settings.close_to_tray)
        && window.hide().is_ok()
    {
        api.prevent_close();
    }
}

fn show_main(app: &AppHandle) {
    if let Some(window) = app.get_webview_window("main") {
        let _ = window.show();
        let _ = window.unminimize();
        let _ = window.set_focus();
    }
}

pub fn menu_event(app: &AppHandle, event: MenuEvent) {
    match event.id().as_ref() {
        SHOW => show_main(app),
        QUIT => app.exit(0),
        _ => {}
    }
}

pub fn tray_event(app: &AppHandle, event: TrayIconEvent) {
    if let TrayIconEvent::Click {
        id,
        button: MouseButton::Left,
        button_state: MouseButtonState::Up,
        ..
    } = event
        && id.as_ref() == TRAY_ID
    {
        show_main(app);
    }
}
