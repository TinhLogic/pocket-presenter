pub mod auth;
pub mod network;
pub mod powerpoint_bridge;
pub mod pptx_parser;
pub mod server;
pub mod slide_render;
pub mod slide_svg;
pub mod types;

use auth::AuthConfig;
use server::{start_presenter_server, RunningPresenterServer, ServerOptions};
use std::path::PathBuf;
use std::sync::Arc;
use tauri::{
    menu::{MenuBuilder, MenuItem, MenuItemBuilder, PredefinedMenuItem},
    tray::TrayIconBuilder,
    AppHandle, Manager, RunEvent, Url, WindowEvent, Wry,
};
use tokio::sync::Mutex;

struct ManagedServerState {
    running: Mutex<Option<RunningPresenterServer>>,
    cache_dir: PathBuf,
    status_item: MenuItem<Wry>,
    toggle_item: MenuItem<Wry>,
    new_qr_item: MenuItem<Wry>,
}

async fn boot_embedded_server(
    app_handle: &AppHandle,
    cache_dir: PathBuf,
) -> Result<RunningPresenterServer, String> {
    let quit_handle = app_handle.clone();
    let on_quit: Arc<dyn Fn() + Send + Sync> = Arc::new(move || {
        quit_handle.exit(0);
    });

    let opts_primary = ServerOptions {
        port: 4321,
        auth_config: AuthConfig::default(),
        enable_powerpoint_polling: true,
        cache_dir: cache_dir.clone(),
        clock_fn: None,
        on_quit_requested: Some(on_quit.clone()),
    };

    match start_presenter_server(opts_primary).await {
        Ok(srv) => Ok(srv),
        Err(_) => {
            let opts_fallback = ServerOptions {
                port: 0,
                auth_config: AuthConfig::default(),
                enable_powerpoint_polling: true,
                cache_dir,
                clock_fn: None,
                on_quit_requested: Some(on_quit),
            };
            start_presenter_server(opts_fallback).await
        }
    }
}

fn show_host_window(app_handle: &AppHandle, port_opt: Option<u16>) {
    if let Some(window) = app_handle.get_webview_window("main") {
        if let Some(port) = port_opt {
            let target = format!("http://127.0.0.1:{}/host?desktop=1", port);
            if let Ok(parsed) = Url::parse(&target) {
                let current_matches = window
                    .url()
                    .map(|u| u.port() == Some(port) && u.path() == "/host")
                    .unwrap_or(false);
                if !current_matches {
                    let _ = window.navigate(parsed);
                }
            }
        }
        let _ = window.show();
        let _ = window.unminimize();
        let _ = window.set_focus();
    }
}

pub fn run() {
    let app = tauri::Builder::default()
        .setup(|app| {
            let app_handle = app.handle().clone();
            let cache_dir = app
                .path()
                .app_cache_dir()
                .unwrap_or_else(|_| std::env::temp_dir().join("pocket-presenter"));

            let server = tauri::async_runtime::block_on(boot_embedded_server(
                &app_handle,
                cache_dir.clone(),
            ))
            .map_err(|e| std::io::Error::other(format!("Failed to start server: {}", e)))?;
            let initial_port = server.port;

            let status_item = MenuItemBuilder::with_id(
                "status",
                format!("Đang chạy — cổng {}", initial_port),
            )
            .enabled(false)
            .build(app)?;
            let show_item =
                MenuItemBuilder::with_id("show_host", "Mở bảng điều phối").build(app)?;
            let toggle_item =
                MenuItemBuilder::with_id("toggle_server", "Tạm dừng Server").build(app)?;
            let new_qr_item =
                MenuItemBuilder::with_id("new_qr", "Tạo mã QR mới").build(app)?;
            let sep = PredefinedMenuItem::separator(app)?;
            let quit_item =
                MenuItemBuilder::with_id("quit", "Tắt hẳn & Thoát").build(app)?;

            let tray_menu = MenuBuilder::new(app)
                .items(&[
                    &status_item,
                    &sep,
                    &show_item,
                    &new_qr_item,
                    &toggle_item,
                    &PredefinedMenuItem::separator(app)?,
                    &quit_item,
                ])
                .build()?;

            let managed = Arc::new(ManagedServerState {
                running: Mutex::new(Some(server)),
                cache_dir,
                status_item,
                toggle_item,
                new_qr_item,
            });
            app.manage(managed.clone());

            let mut tray_builder = TrayIconBuilder::new()
                .menu(&tray_menu)
                .tooltip("Pocket Presenter")
                .show_menu_on_left_click(true);

            #[cfg(target_os = "macos")]
            {
                tray_builder = tray_builder
                    .icon_templated(tauri::include_image!("./icons/tray-template.png"));
            }
            #[cfg(not(target_os = "macos"))]
            {
                tray_builder = tray_builder
                    .icon(tauri::include_image!("./icons/tray-windows.png"));
            }

            let state_for_menu = managed.clone();
            let _tray = tray_builder
                .on_menu_event(move |handle, event| {
                    let id = event.id().as_ref().to_string();
                    let st = state_for_menu.clone();
                    let h = handle.clone();
                    tauri::async_runtime::spawn(async move {
                        match id.as_str() {
                            "show_host" => {
                                let port_opt = st.running.lock().await.as_ref().map(|s| s.port);
                                show_host_window(&h, port_opt);
                            }
                            "new_qr" => {
                                let guard = st.running.lock().await;
                                if let Some(ref srv) = *guard {
                                    let _ = srv.revoke_and_rotate().await;
                                    let port = srv.port;
                                    drop(guard);
                                    show_host_window(&h, Some(port));
                                }
                            }
                            "toggle_server" => {
                                let existing = st.running.lock().await.take();
                                if let Some(srv) = existing {
                                    srv.stop().await;
                                    let _ = st.status_item.set_text("Server đang tạm dừng");
                                    let _ = st.toggle_item.set_text("Bật lại Server");
                                    let _ = st.new_qr_item.set_enabled(false);
                                    if let Some(win) = h.get_webview_window("main") {
                                        let _ = win.hide();
                                    }
                                } else if let Ok(new_srv) =
                                    boot_embedded_server(&h, st.cache_dir.clone()).await
                                {
                                    let port = new_srv.port;
                                    *st.running.lock().await = Some(new_srv);
                                    let _ = st
                                        .status_item
                                        .set_text(format!("Đang chạy — cổng {}", port));
                                    let _ = st.toggle_item.set_text("Tạm dừng Server");
                                    let _ = st.new_qr_item.set_enabled(true);
                                    show_host_window(&h, Some(port));
                                }
                            }
                            "quit" => {
                                if let Some(srv) = st.running.lock().await.take() {
                                    srv.stop().await;
                                }
                                h.exit(0);
                            }
                            _ => {}
                        }
                    });
                })
                .build(app)?;

            show_host_window(&app_handle, Some(initial_port));
            Ok(())
        })
        .on_window_event(|window, event| {
            if let WindowEvent::CloseRequested { api, .. } = event {
                // Đóng cửa sổ chỉ ẩn xuống Menu Bar để không làm đứt kết nối điện thoại khi đang thuyết trình
                api.prevent_close();
                let _ = window.hide();
            }
        })
        .build(tauri::generate_context!())
        .expect("Không thể khởi tạo ứng dụng Pocket Presenter");

    app.run(|app_handle, event| match event {
        #[cfg(target_os = "macos")]
        RunEvent::Reopen {
            has_visible_windows,
            ..
        } => {
            if !has_visible_windows {
                let h = app_handle.clone();
                tauri::async_runtime::spawn(async move {
                    if let Some(st) = h.try_state::<Arc<ManagedServerState>>() {
                        let port_opt = st.running.lock().await.as_ref().map(|s| s.port);
                        show_host_window(&h, port_opt);
                    }
                });
            }
        }
        RunEvent::Exit => {
            if let Some(st) = app_handle.try_state::<Arc<ManagedServerState>>() {
                let st_clone = st.inner().clone();
                tauri::async_runtime::block_on(async move {
                    if let Some(srv) = st_clone.running.lock().await.take() {
                        srv.stop().await;
                    }
                });
            }
        }
        _ => {}
    });
}
