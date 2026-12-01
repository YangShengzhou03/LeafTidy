mod cancel;
mod classify;
mod cleanup;
pub mod commands;
mod date_parse;
mod duplicates;
mod faces;
mod file_ops;
mod fs_util;
mod geocode;
mod image_util;
mod organize;
mod rename;
mod audit_log;
mod imagenet_labels;
mod metadata;
mod models;
mod tasks;

use commands::AppState;
use tauri::{
    menu::{MenuBuilder, MenuItem},
    tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent},
    Emitter, Manager,
};

fn show_main_window(app: &tauri::AppHandle) {
    if let Some(window) = app.get_webview_window("main") {
        let _ = window.show();
        let _ = window.unminimize();
        let _ = window.set_focus();
    }
}

fn toggle_window(app: &tauri::AppHandle) {
    if let Some(window) = app.get_webview_window("main") {
        if window.is_visible().unwrap_or(false) {
            let _ = window.hide();
        } else {
            show_main_window(app);
        }
    }
}

/// 同时写两个目标的 Writer，用于诊断日志终端 + 文件双输出。
struct TeeWriter<W1: std::io::Write, W2: std::io::Write>(W1, W2);

impl<W1: std::io::Write, W2: std::io::Write> std::io::Write for TeeWriter<W1, W2> {
    fn write(&mut self, buf: &[u8]) -> std::io::Result<usize> {
        let n = self.0.write(buf)?;
        self.1.write_all(buf)?;
        Ok(n)
    }

    fn flush(&mut self) -> std::io::Result<()> {
        self.0.flush()?;
        self.1.flush()
    }
}

/// 启动应用。
///
/// # Panics
///
/// Tauri 应用运行失败（如窗口环境初始化异常）时会 panic。
#[cfg_attr(mobile, tauri::mobile_entry_point)]
#[allow(clippy::too_many_lines)]
pub fn run() {
    let log_manager = audit_log::LogManager::new(None);
    let retention = u64::from(log_manager.get_retention_days());
    let _ = log_manager.clean_expired(retention);

    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_single_instance::init(|app, _args, _cwd| {
            // 二次启动时唤起已有窗口，保证程序单实例运行
            show_main_window(app);
        }))
        .setup(|app| {
            // 诊断日志同时写终端与文件（app_data_dir/logs/app.log），打包后也能排查
            if let Some(dir) = app.path().app_data_dir().ok().map(|d| d.join("logs")) {
                if std::fs::create_dir_all(&dir).is_ok() {
                    if let Ok(file) = std::fs::OpenOptions::new().create(true).append(true).open(dir.join("app.log")) {
                        let _ = env_logger::Builder::from_env(env_logger::Env::default().filter_or("LEAF_TIDY_LOG", "info"))
                            .format_timestamp_millis()
                            .target(env_logger::Target::Pipe(Box::new(TeeWriter(std::io::stderr(), file))))
                            .try_init();
                    }
                }
            }
            log::info!("轻羽归档启动");

            init_geocode_data(Some(app.handle()));

            // 更新已装好的首次启动：推送更新内容给前端并清理更新目录
            commands::updater::notify_update_installed(app.handle());
            // 后台检查更新：强制更新自动下载，可选更新仅提示（退出时/下次启动时安装）
            commands::updater::spawn_background_check(app.handle().clone());

            let show_item = MenuItem::with_id(app, "show", "显示/隐藏窗口", true, None::<&str>)?;
            let output_item = MenuItem::with_id(app, "output", "打开输出目录", true, None::<&str>)?;
            let settings_item = MenuItem::with_id(app, "settings", "设置", true, None::<&str>)?;
            let about_item = MenuItem::with_id(app, "about", "关于", true, None::<&str>)?;
            let quit_item = MenuItem::with_id(app, "quit", "退出程序", true, None::<&str>)?;
            let menu = MenuBuilder::new(app)
                .item(&show_item)
                .separator()
                .item(&output_item)
                .separator()
                .item(&settings_item)
                .item(&about_item)
                .separator()
                .item(&quit_item)
                .build()?;

            let mut tray = TrayIconBuilder::with_id("main-tray")
                .tooltip("轻羽归档")
                .menu(&menu)
                .show_menu_on_left_click(false)
                .on_menu_event(|app, event| match event.id.as_ref() {
                    "show" => toggle_window(app),
                    "output" => { let _ = app.emit("tray-open-output", ()); }
                    "settings" => { let _ = app.emit("tray-navigate", "settings"); }
                    "about" => { let _ = app.emit("tray-navigate", "about"); }
                    // 有任务在跑时不允许从托盘直接退出，避免写盘中途被打断
                    "quit" => {
                        if cancel::has_active() {
                            let _ = app.emit(tasks::event::TRAY_QUIT_BLOCKED, ());
                        } else {
                            // 已下载完新版本安装包则退出时启动安装
                            let _ = commands::updater::install_on_exit();
                            app.exit(0);
                        }
                    }
                    _ => {}
                })
                .on_tray_icon_event(|tray, event| {
                    // 左键单击托盘图标恢复窗口
                    if let TrayIconEvent::Click {
                        button: MouseButton::Left,
                        button_state: MouseButtonState::Up,
                        ..
                    } = event
                    {
                        show_main_window(tray.app_handle());
                    }
                });
            if let Some(icon) = app.default_window_icon() {
                tray = tray.icon(icon.clone());
            }
            tray.build(app)?;

            // 兜底：主窗口配置为 visible:false，正常由前端挂载后显示；
            // 若前端初始化异常则窗口永不显示。超时未显示由后端强制显示。
            let handle = app.handle().clone();
            std::thread::spawn(move || {
                std::thread::sleep(std::time::Duration::from_secs(3));
                if let Some(window) = handle.get_webview_window("main") {
                    if !window.is_visible().unwrap_or(true) {
                        let _ = window.show();
                        let _ = window.set_focus();
                    }
                }
            });
            Ok(())
        })
        // 关闭窗口（含 Alt+F4）时后端同样拦截任务进行中的退出，
        // 不能只依赖前端 isProcessing 状态，否则前端未同步时可能中断写盘。
        .on_window_event(|window, event| {
            if let tauri::WindowEvent::CloseRequested { api, .. } = event {
                if cancel::has_active() {
                    api.prevent_close();
                    let _ = window.emit(tasks::event::TRAY_QUIT_BLOCKED, ());
                } else {
                    // 关闭窗口即退出程序：与托盘退出保持一致，先安排待装更新
                    let _ = commands::updater::install_on_exit();
                }
            }
        })
        .manage(AppState {
            log_manager,
        })
        .invoke_handler(tauri::generate_handler![
            commands::files::scan_directory,
            commands::files::get_directory_stats,
            commands::files::open_in_explorer,
            commands::files::open_url,
            commands::files::move_files_batch,
            commands::files::get_thumbnails_batch,
            commands::files::get_face_thumbnail,
            commands::geocode::is_geocoder_ready,
            commands::geocode::query_location,
            commands::logs::write_event,
            commands::logs::query_logs_by_date,
            commands::logs::export_logs_to_file,
            commands::logs::query_daily_summary,
            commands::logs::delete_logs_by_date,
            commands::logs::get_app_settings,
            commands::logs::set_log_retention,
            commands::organize::organize_files_async,
            commands::rename::batch_rename_async,
            commands::duplicates::find_duplicates_async,
            commands::duplicates::clean_duplicates,
            commands::cleanup::scan_low_quality_images_async,
            commands::cleanup::delete_low_quality_images_async,
            commands::cancel::cancel_operation,
            commands::metadata_cmd::fix_date_taken_async,
            commands::metadata_cmd::strip_exif_async,
            commands::metadata_cmd::write_gps_async,
            commands::classify::list_builtin_models,
            commands::classify::classify_images_async,
            commands::classify::validate_model_path,
            commands::faces::face_cluster_async,
            commands::faces::rename_person,
            commands::faces::merge_persons,
            commands::faces::archive_by_person,
            commands::smb::smb_connect,
            commands::smb::smb_disconnect,
            commands::smb::smb_list_connected,
            commands::updater::take_update_notice,
            commands::updater::take_pending_update,
            commands::updater::download_update,
        ])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}

fn init_geocode_data(app: Option<&tauri::AppHandle>) {
    // 打包后优先用资源目录，开发期再退回源码目录
    let resource_dir = app.and_then(|handle| handle.path().resource_dir().ok());

    std::thread::spawn(move || {
        let mut possible_paths: Vec<std::path::PathBuf> = Vec::new();
        if let Some(dir) = resource_dir {
            possible_paths.push(dir.join("geodata/CN.txt"));
        }

        match std::env::current_exe().ok().and_then(|p| p.parent().map(std::path::Path::to_path_buf)) {
            Some(exe_dir) => {
                possible_paths.push(exe_dir.join("geodata/CN.txt"));
                if let Some(p) = exe_dir.parent() {
                    possible_paths.push(p.join("src-tauri/geodata/CN.txt"));
                    if let Some(pp) = p.parent() {
                        possible_paths.push(pp.join("src-tauri/geodata/CN.txt"));
                    }
                }
            }
            None => log::error!("无法获取可执行文件路径"),
        }
        possible_paths.push(std::path::PathBuf::from("geodata/CN.txt"));
        possible_paths.push(std::path::PathBuf::from("../geodata/CN.txt"));

        log::debug!("地理数据搜索路径: {possible_paths:?}");

        for path in &possible_paths {
            log::debug!("尝试加载地理数据: {}", path.display());
            if let Ok(content) = std::fs::read_to_string(path) {
                let lines = content.lines().count();
                log::debug!("找到文件，行数: {lines}");
                if lines > 100 && geocode::init_geocoder(&content).is_ok() {
                    log::info!("地理编码数据已从 {} 加载成功 ({} 条记录)", path.display(), lines);
                    return;
                }
            }
        }

        log::warn!("无法加载地理编码数据文件，尝试的路径: {possible_paths:?}");
    });
}
