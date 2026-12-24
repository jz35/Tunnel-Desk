use std::{
    path::PathBuf,
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
};

use tauri::{
    Emitter, Manager, RunEvent, WebviewWindow, WindowEvent,
    menu::{Menu, MenuItem, PredefinedMenuItem},
    tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent},
};
use tokio::sync::{Mutex, broadcast::error::RecvError};
use tokio_util::sync::CancellationToken;

use crate::{
    app_state::{AppPaths, AppState, StartupReport},
    commands,
    error::{AppError, AppResult, ErrorCode},
    server_service::ServerService,
};

const TRAY_ID: &str = "main-tray";
const TRAY_SHOW_ID: &str = "tray-show";
const TRAY_QUIT_ID: &str = "tray-quit";

pub(crate) struct TrayHandles {
    show_item: MenuItem<tauri::Wry>,
    quit_item: MenuItem<tauri::Wry>,
}

impl TrayHandles {
    pub(crate) fn set_locale(&self, locale: &str) {
        let (show_label, quit_label) = if locale.to_ascii_lowercase().starts_with("zh") {
            ("打开 TunnelDesk", "退出")
        } else {
            ("Open TunnelDesk", "Quit")
        };
        let _ = self.show_item.set_text(show_label);
        let _ = self.quit_item.set_text(quit_label);
    }
}

pub(crate) struct DesktopState {
    data_path: Option<PathBuf>,
    app: Mutex<Option<AppState>>,
    pub catalog: Mutex<u64>,
    tray_available: bool,
    stopping: AtomicBool,
    exit_in_progress: AtomicBool,
    exit_ready: AtomicBool,
    pub stop: CancellationToken,
}

impl DesktopState {
    pub async fn access(
        &self,
        window: &WebviewWindow,
    ) -> AppResult<(Arc<ServerService>, StartupReport)> {
        if window.label() != "main" {
            return Err(AppError::new(
                ErrorCode::PlatformUnsupported,
                "This window cannot access TunnelDesk",
            ));
        }
        let mut app = self.app.lock().await;
        if self.stopping.load(Ordering::Acquire) {
            return Err(AppError::closing());
        }
        if app.is_none() {
            let path = self.data_path.as_ref().ok_or_else(|| {
                AppError::new(
                    ErrorCode::Storage,
                    "The application data directory is unavailable",
                )
            })?;
            let state = AppState::initialize(AppPaths::from_directory(path)?).await?;
            bridge(window.clone(), state.service(), self.stop.clone());
            *app = Some(state);
        }
        let state = app.as_ref().expect("initialized");
        Ok((state.service().clone(), state.startup_report().clone()))
    }
}

fn bridge(window: WebviewWindow, service: &ServerService, stop: CancellationToken) {
    let mut connections = service.subscribe_connections();
    let mut diagnostics = service.subscribe_diagnostics();
    let mut tool_installs = service.subscribe_tool_installs();
    let mut traffic = service.subscribe_traffic();
    let mut catalog = service.subscribe_catalog();
    tauri::async_runtime::spawn(async move {
        loop {
            tokio::select! {
                _ = stop.cancelled() => break,
                event = connections.recv() => match event {
                    Ok(snapshot) => { let _ = window.emit_to("main", "connection_changed", snapshot); }
                    Err(RecvError::Lagged(_)) => { let _ = window.emit_to("main", "sync_required", ()); }
                    Err(RecvError::Closed) => break,
                },
                event = diagnostics.recv() => match event {
                    Ok(snapshot) => { let _ = window.emit_to("main", "diagnostic_updated", snapshot); }
                    Err(RecvError::Lagged(_)) => { let _ = window.emit_to("main", "sync_required", ()); }
                    Err(RecvError::Closed) => break,
                },
                event = tool_installs.recv() => match event {
                    Ok(snapshot) => { let _ = window.emit_to("main", "tool_install_updated", snapshot); }
                    Err(RecvError::Lagged(_)) => {}
                    Err(RecvError::Closed) => break,
                },
                event = traffic.recv() => match event {
                    Ok(snapshot) => { let _ = window.emit_to("main", "traffic_updated", snapshot); }
                    Err(RecvError::Lagged(_)) => {}
                    Err(RecvError::Closed) => break,
                },
                event = catalog.recv() => match event {
                    Ok(()) | Err(RecvError::Lagged(_)) => { let _ = window.emit_to("main", "sync_required", ()); }
                    Err(RecvError::Closed) => break,
                }
            }
        }
    });
}

fn show_main_window(handle: &tauri::AppHandle) {
    if let Some(window) = handle.get_webview_window("main") {
        let _ = window.unminimize();
        let _ = window.show();
        let _ = window.set_focus();
    }
}

fn setup_tray(app: &tauri::App) -> tauri::Result<TrayHandles> {
    let show_item = MenuItem::with_id(app, TRAY_SHOW_ID, "打开 TunnelDesk", true, None::<&str>)?;
    let separator = PredefinedMenuItem::separator(app)?;
    let quit_item = MenuItem::with_id(app, TRAY_QUIT_ID, "退出", true, None::<&str>)?;
    let menu = Menu::with_items(app, &[&show_item, &separator, &quit_item])?;

    let mut builder = TrayIconBuilder::with_id(TRAY_ID)
        .menu(&menu)
        .tooltip("TunnelDesk")
        .show_menu_on_left_click(false)
        .on_menu_event(|app, event| match event.id().as_ref() {
            TRAY_SHOW_ID => show_main_window(app),
            TRAY_QUIT_ID => request_exit(app),
            _ => {}
        })
        .on_tray_icon_event(|tray, event| {
            if let TrayIconEvent::Click {
                button: MouseButton::Left,
                button_state: MouseButtonState::Up,
                ..
            } = event
            {
                show_main_window(tray.app_handle());
            }
        });
    if let Some(icon) = app.default_window_icon().cloned() {
        builder = builder.icon(icon);
    }
    builder.build(app)?;
    Ok(TrayHandles {
        show_item,
        quit_item,
    })
}

fn request_exit(handle: &tauri::AppHandle) {
    let state = handle.state::<DesktopState>();
    if state.exit_in_progress.swap(true, Ordering::AcqRel) {
        return;
    }
    state.stopping.store(true, Ordering::Release);
    let handle = handle.clone();
    tauri::async_runtime::spawn(async move {
        let state = handle.state::<DesktopState>();
        let _ = handle.emit_to("main", "shutdown_started", ());
        state.stop.cancel();
        let mut app = state.app.lock().await;
        if let Some(active) = app.as_ref()
            && let Err(error) = active.service().shutdown().await
        {
            let _ = handle.emit_to("main", "shutdown_failed", &error.to_public());
            show_main_window(&handle);
            state.exit_in_progress.store(false, Ordering::Release);
            return;
        }
        app.take();
        let _ = handle.remove_tray_by_id(TRAY_ID);
        state.exit_ready.store(true, Ordering::Release);
        handle.exit(0);
    });
}

pub fn run() {
    let app = tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_clipboard_manager::init())
        .setup(|app| {
            let path = if cfg!(debug_assertions) {
                std::env::var_os("TUNNELDESK_DEV_DATA_DIR").map(PathBuf::from)
            } else {
                None
            };
            let tray_available = match setup_tray(app) {
                Ok(handles) => {
                    app.manage(handles);
                    true
                }
                Err(_) => false,
            };
            app.manage(DesktopState {
                data_path: path.or_else(|| app.path().app_local_data_dir().ok()),
                app: Mutex::new(None),
                catalog: Mutex::new(0),
                tray_available,
                stopping: AtomicBool::new(false),
                exit_in_progress: AtomicBool::new(false),
                exit_ready: AtomicBool::new(false),
                stop: CancellationToken::new(),
            });
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            commands::bootstrap,
            commands::list_servers,
            commands::save_server,
            commands::delete_server,
            commands::forget_credentials,
            commands::connect_server,
            commands::disconnect_server,
            commands::disconnect_all,
            commands::get_connection_snapshot,
            commands::confirm_host_key,
            commands::test_local_proxy,
            commands::detect_local_proxies,
            commands::scan_ssh_config,
            commands::diagnose_server,
            commands::get_diagnostic_snapshot,
            commands::cancel_diagnostic,
            commands::inspect_remote_env,
            commands::enable_permit_user_environment,
            commands::setup_ssh_key,
            commands::inspect_remote_tools,
            commands::start_tool_install,
            commands::get_tool_install_snapshot,
            commands::cancel_tool_install,
            commands::get_proxy_commands,
            commands::get_settings,
            commands::save_settings,
            commands::set_locale
        ])
        .on_window_event(|window, event| {
            if window.label() == "main"
                && let WindowEvent::CloseRequested { api, .. } = event
            {
                let state = window.state::<DesktopState>();
                if !state.exit_ready.load(Ordering::Acquire) {
                    api.prevent_close();
                    if state.tray_available {
                        let _ = window.hide();
                    } else {
                        request_exit(window.app_handle());
                    }
                }
            }
        })
        .build(tauri::generate_context!())
        .expect("TunnelDesk starting desktop runtime");
    app.run(|handle, event| {
        #[cfg(target_os = "macos")]
        if let RunEvent::Reopen {
            has_visible_windows: false,
            ..
        } = event
        {
            show_main_window(handle);
        }
        if let RunEvent::ExitRequested { api, .. } = event
            && !handle
                .state::<DesktopState>()
                .exit_ready
                .load(Ordering::Acquire)
        {
            api.prevent_exit();
            request_exit(handle);
        }
    });
}
