pub mod auth;
pub mod i18n;
pub mod modules;
pub mod network;
pub mod powerpoint_bridge;
#[cfg(any(target_os = "windows", test))]
mod powershell_worker;
pub mod pptx_parser;
pub mod server;
pub mod settings;
pub mod slide_render;
pub mod slide_svg;
pub mod types;

use auth::AuthConfig;
use i18n::Lang;
use server::{start_box_server, RunningBoxServer, ServerOptions};
use std::path::PathBuf;
use std::sync::{
    atomic::{AtomicBool, Ordering},
    Arc,
};
use tauri::{
    menu::{MenuBuilder, MenuItem, MenuItemBuilder, PredefinedMenuItem},
    tray::TrayIconBuilder,
    AppHandle, Manager, RunEvent, Url, WindowEvent, Wry,
};
use tokio::sync::Mutex;

struct ManagedServerState {
    running: Mutex<Option<RunningBoxServer>>,
    cache_dir: PathBuf,
    window_visible: Arc<AtomicBool>,
    status_item: MenuItem<Wry>,
    show_item: MenuItem<Wry>,
    toggle_item: MenuItem<Wry>,
    new_qr_item: MenuItem<Wry>,
    quit_item: MenuItem<Wry>,
}

impl ManagedServerState {
    /// Ghi lại toàn bộ chữ trên menu. `port` là `None` khi server đang tạm dừng.
    fn relabel_menu(&self, lang: Lang, port: Option<u16>) {
        let (status, toggle) = match port {
            Some(p) => (lang.tray_running(p), lang.tray_pause_server()),
            None => (lang.tray_paused().to_string(), lang.tray_resume_server()),
        };
        let _ = self.status_item.set_text(status);
        let _ = self.toggle_item.set_text(toggle);
        let _ = self.show_item.set_text(lang.tray_open_panel());
        let _ = self.new_qr_item.set_text(lang.tray_new_qr());
        let _ = self.quit_item.set_text(lang.tray_quit());
    }
}

fn language_file(app_handle: &AppHandle) -> Option<PathBuf> {
    let dir = app_handle.path().app_config_dir().ok()?;
    Some(dir.join("language"))
}

/// Ngôn ngữ người dùng đã chọn, chưa chọn thì theo hệ điều hành.
fn load_language(app_handle: &AppHandle) -> Lang {
    language_file(app_handle)
        .and_then(|p| std::fs::read_to_string(p).ok())
        .and_then(|code| Lang::parse_exact(&code))
        .unwrap_or_else(|| {
            sys_locale::get_locale().map_or(Lang::En, |tag| Lang::from_tag(&tag))
        })
}

fn save_language(app_handle: &AppHandle, lang: Lang) {
    let Some(path) = language_file(app_handle) else {
        return;
    };
    if let Some(dir) = path.parent() {
        let _ = std::fs::create_dir_all(dir);
    }
    if let Err(e) = std::fs::write(&path, lang.as_str()) {
        eprintln!("Failed to save language: {e}");
    }
}

async fn boot_embedded_server(
    app_handle: &AppHandle,
    cache_dir: PathBuf,
    window_visible: Arc<AtomicBool>,
) -> Result<RunningBoxServer, String> {
    let quit_handle = app_handle.clone();
    let on_quit: Arc<dyn Fn() + Send + Sync> = Arc::new(move || {
        quit_handle.exit(0);
    });

    let language = load_language(app_handle);
    let lang_handle = app_handle.clone();
    let on_language_changed: Arc<dyn Fn(Lang) + Send + Sync> = Arc::new(move |lang| {
        save_language(&lang_handle, lang);
        let h = lang_handle.clone();
        tauri::async_runtime::spawn(async move {
            if let Some(st) = h.try_state::<Arc<ManagedServerState>>() {
                let port = st.running.lock().await.as_ref().map(|s| s.port);
                st.relabel_menu(lang, port);
            }
        });
    });

    let config_dir = app_handle.path().app_config_dir().ok();
    let opts_primary = ServerOptions {
        port: 4321,
        auth_config: AuthConfig::default(),
        enable_powerpoint_polling: true,
        enable_live_modules: true,
        cache_dir: cache_dir.clone(),
        config_dir: config_dir.clone(),
        clock_fn: None,
        on_quit_requested: Some(on_quit.clone()),
        language,
        on_language_changed: Some(on_language_changed.clone()),
        host_window_visible: window_visible.clone(),
    };

    match start_box_server(opts_primary).await {
        Ok(srv) => Ok(srv),
        Err(_) => {
            let opts_fallback = ServerOptions {
                port: 0,
                auth_config: AuthConfig::default(),
                enable_powerpoint_polling: true,
                enable_live_modules: true,
                cache_dir,
                config_dir,
                clock_fn: None,
                on_quit_requested: Some(on_quit),
                language,
                on_language_changed: Some(on_language_changed),
                host_window_visible: window_visible,
            };
            start_box_server(opts_fallback).await
        }
    }
}

fn set_window_visible(app_handle: &AppHandle, visible: bool) {
    if let Some(st) = app_handle.try_state::<Arc<ManagedServerState>>() {
        st.window_visible.store(visible, Ordering::Relaxed);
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
        set_window_visible(app_handle, true);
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
                .unwrap_or_else(|_| std::env::temp_dir().join("pocket-box"));

            let window_visible = Arc::new(AtomicBool::new(false));

            let server = tauri::async_runtime::block_on(boot_embedded_server(
                &app_handle,
                cache_dir.clone(),
                window_visible.clone(),
            ))
            .map_err(|e| std::io::Error::other(format!("Failed to start server: {}", e)))?;
            let initial_port = server.port;
            let lang = load_language(&app_handle);

            let status_item = MenuItemBuilder::with_id("status", lang.tray_running(initial_port))
                .enabled(false)
                .build(app)?;
            let show_item =
                MenuItemBuilder::with_id("show_host", lang.tray_open_panel()).build(app)?;
            let toggle_item =
                MenuItemBuilder::with_id("toggle_server", lang.tray_pause_server()).build(app)?;
            let new_qr_item =
                MenuItemBuilder::with_id("new_qr", lang.tray_new_qr()).build(app)?;
            let sep = PredefinedMenuItem::separator(app)?;
            let quit_item =
                MenuItemBuilder::with_id("quit", lang.tray_quit()).build(app)?;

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
                window_visible,
                status_item,
                show_item,
                toggle_item,
                new_qr_item,
                quit_item,
            });
            app.manage(managed.clone());

            let mut tray_builder = TrayIconBuilder::new()
                .menu(&tray_menu)
                .tooltip("Pocket Box")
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
                                    let _ = srv.rotate_pairing().await;
                                    let port = srv.port;
                                    drop(guard);
                                    show_host_window(&h, Some(port));
                                }
                            }
                            "toggle_server" => {
                                let existing = st.running.lock().await.take();
                                if let Some(srv) = existing {
                                    srv.stop().await;
                                    st.relabel_menu(load_language(&h), None);
                                    let _ = st.new_qr_item.set_enabled(false);
                                    if let Some(win) = h.get_webview_window("main") {
                                        let _ = win.hide();
                                        set_window_visible(&h, false);
                                    }
                                } else if let Ok(new_srv) =
                                    boot_embedded_server(
                                        &h,
                                        st.cache_dir.clone(),
                                        st.window_visible.clone(),
                                    )
                                    .await
                                {
                                    let port = new_srv.port;
                                    *st.running.lock().await = Some(new_srv);
                                    st.relabel_menu(load_language(&h), Some(port));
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
                set_window_visible(window.app_handle(), false);
            }
        })
        .build(tauri::generate_context!())
        .expect("Không thể khởi tạo ứng dụng Pocket Box");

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
