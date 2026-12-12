use std::collections::HashMap;

use crate::file_ops;
use crate::image_util;
use crate::models::{BatchOperationResult, DirectoryStats, FaceCrop, FileEntry};

/// 批量生成缩略图：一次 IPC + 一次 `spawn_blocking` 处理多个路径，避免每张图单独穿越 IPC 边界。
/// 返回成功生成的 path → data URL 映射（失败的路径直接跳过）。
///
/// # Errors
///
/// - 阻塞任务执行异常（如 panic）
#[allow(clippy::needless_pass_by_value)]
#[tauri::command]
pub async fn get_thumbnails_batch(paths: Vec<String>) -> Result<HashMap<String, String>, String> {
    tauri::async_runtime::spawn_blocking(move || {
        use rayon::prelude::*;
        // 多图解码彼此独立，并行处理避免批量缩略图串行等待
        paths
            .par_iter()
            .filter_map(|path| {
                let img = image_util::load_image_limited(path, 320).ok()?;
                let thumb = image_util::make_thumb_jpeg(img, 96)?;
                Some((path.clone(), thumb))
            })
            .collect()
    })
    .await
    .map_err(|e| format!("任务执行异常: {e}"))
}

/// 按需生成人脸裁剪缩略图。crop 为相对整图的比例，先按比例裁出人脸再缩到 96px。
///
/// # Errors
///
/// - 图片解码失败或裁剪区域非法
/// - 缩略图编码失败
#[allow(clippy::needless_pass_by_value, clippy::cast_possible_truncation, clippy::cast_sign_loss, clippy::cast_precision_loss)]
#[tauri::command]
pub async fn get_face_thumbnail(path: String, crop: FaceCrop) -> Result<String, String> {
    tauri::async_runtime::spawn_blocking(move || {
        // 检测时最多解码到 320px，这里用同一量级，保证比例换算一致且内存可控
        let img = image_util::load_image_limited(&path, 320)?;
        let (img_w, img_h) = (img.width() as f32, img.height() as f32);
        let x = (crop.x.clamp(0.0, 1.0) * img_w).round().max(0.0);
        let y = (crop.y.clamp(0.0, 1.0) * img_h).round().max(0.0);
        let w = (crop.w.clamp(0.0, 1.0) * img_w).round().min(img_w - x).max(1.0);
        let h = (crop.h.clamp(0.0, 1.0) * img_h).round().min(img_h - y).max(1.0);
        let face = img.crop_imm(x as u32, y as u32, w as u32, h as u32);
        image_util::make_thumb_jpeg(face, 96).ok_or_else(|| "人脸缩略图生成失败".to_string())
    })
    .await
    .map_err(|e| format!("任务执行异常: {e}"))?
}

#[allow(clippy::needless_pass_by_value)]
#[tauri::command]
/// 扫描目录并返回文件条目。
///
/// # Errors
///
/// - 目录不存在或不可读
/// - 阻塞任务执行异常
pub async fn scan_directory(path: String) -> Result<Vec<FileEntry>, String> {
    log::info!("扫描目录: {path}");
    let start = std::time::Instant::now();
    let path_buf = std::path::PathBuf::from(path);
    let result = tauri::async_runtime::spawn_blocking(move || file_ops::scan_directory(&path_buf))
        .await
        .map_err(|e| format!("任务执行异常: {e}"))?;
    match &result {
        Ok(entries) => log::info!("扫描完成: {} 个文件, 耗时 {:?}", entries.len(), start.elapsed()),
        Err(e) => log::error!("扫描失败: {e}"),
    }
    result
}

#[allow(clippy::needless_pass_by_value)]
#[tauri::command]
/// 统计多个目录的文件数/目录数/总大小。
///
/// # Errors
///
/// - 任一目录不可读
/// - 阻塞任务执行异常
pub async fn get_directory_stats(paths: Vec<String>) -> Result<DirectoryStats, String> {
    log::info!("获取目录统计: {} 个路径", paths.len());
    let result = tauri::async_runtime::spawn_blocking(move || file_ops::get_directory_stats(paths))
        .await
        .map_err(|e| format!("任务执行异常: {e}"))?;
    if let Ok(ref stats) = result {
        log::info!("目录统计: {} 文件, {} 目录, {} 字节", stats.total_files, stats.total_dirs, stats.total_size);
    }
    result
}

#[allow(clippy::needless_pass_by_value)]
#[tauri::command]
/// 批量移动文件。
///
/// # Errors
///
/// - 目标或源路径不是绝对路径、源包含目录
/// - 移动失败或任务被取消
pub async fn move_files_batch(
    app: tauri::AppHandle,
    sources: Vec<String>,
    target: String,
) -> Result<BatchOperationResult, String> {
    use crate::tasks::{event, scope};

    log::info!("批量移动: {} 个文件 -> {target}", sources.len());

    // 信任边界校验：移动会删除源文件，只接受绝对路径文件；目标目录必须是绝对路径
    crate::fs_util::ensure_absolute_dir(&target)?;
    crate::fs_util::ensure_absolute_non_dirs(&sources)?;

    // 移动会删除源文件，属于不可逆操作：走任务骨架以获得取消与退出保护
    let task_app = app.clone();
    let result = crate::commands::run_batch_task(scope::MOVE, move |token| {
        crate::file_ops::move_files_batch(
            token,
            &sources,
            &target,
            crate::tasks::throttled_emit(task_app, event::MOVE_PROGRESS),
        )
    })
    .await;

    match &result {
        Ok(r) => log::info!("批量移动完成: {}/{} 个文件", r.success_count, r.total),
        Err(e) => log::error!("移动失败: {e}"),
    }

    result
}

#[allow(clippy::needless_pass_by_value)]
#[tauri::command]
/// 在系统文件管理器中定位文件。
///
/// # Errors
///
/// - 路径不是绝对路径或文件不存在
/// - 启动文件管理器失败
pub fn open_in_explorer(path: String) -> Result<(), String> {
    log::debug!("打开资源管理器: {path}");

    let path_obj = std::path::Path::new(&path);
    if !path_obj.is_absolute() {
        return Err(format!("非法路径（必须是绝对路径）: {path}"));
    }
    if !path_obj.exists() {
        return Err(format!("文件不存在: {path}"));
    }

    #[cfg(target_os = "windows")]
    {
        std::process::Command::new("explorer")
            .args(["/select,", &path])
            .spawn()
            .map_err(|e| format!("打开资源管理器失败: {e}"))?;
    }

    #[cfg(target_os = "macos")]
    {
        std::process::Command::new("open")
            .args(["-R", &path])
            .spawn()
            .map_err(|e| format!("打开Finder失败: {e}"))?;
    }

    #[cfg(target_os = "linux")]
    {
        let parent = path_obj.parent().unwrap_or(path_obj);
        std::process::Command::new("xdg-open")
            .arg(parent)
            .spawn()
            .map_err(|e| format!("打开文件管理器失败: {e}"))?;
    }

    Ok(())
}

/// 用系统默认浏览器打开链接。仅接受 http/https，避免命令行注入。
///
/// # Errors
///
/// - 链接不是 http/https
/// - 启动浏览器失败
#[allow(clippy::needless_pass_by_value)]
#[tauri::command]
pub fn open_url(url: String) -> Result<(), String> {
    if !url.starts_with("https://") && !url.starts_with("http://") {
        return Err(format!("不支持的链接: {url}"));
    }
    log::debug!("打开链接: {url}");

    #[cfg(target_os = "windows")]
    {
        std::process::Command::new("explorer")
            .arg(&url)
            .spawn()
            .map_err(|e| format!("打开浏览器失败: {e}"))?;
    }

    #[cfg(target_os = "macos")]
    {
        std::process::Command::new("open")
            .arg(&url)
            .spawn()
            .map_err(|e| format!("打开浏览器失败: {e}"))?;
    }

    #[cfg(target_os = "linux")]
    {
        std::process::Command::new("xdg-open")
            .arg(&url)
            .spawn()
            .map_err(|e| format!("打开浏览器失败: {e}"))?;
    }

    Ok(())
}
