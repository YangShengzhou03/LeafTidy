//! 按规则（类型/时间/GPS/相机等标签）整理文件。

use std::fs;
use std::path::{Path, PathBuf};

use crate::cancel;
use crate::fs_util::{
    get_size_category, get_time_string, resolve_duplicate_filename, sanitize_filename,
    system_time_to_string,
};
use crate::metadata;
use crate::models::{ExifInfo, GpsLocation, OrganizeMetadata, OrganizeProgress, OrganizeResult, OrganizeRule, TemplatePart};
use rayon::prelude::*;

/// 元数据预取的分块大小：每块并行计算 `read_exif` + 反地理编码，
/// 与主线程的复制串行 IO 重叠，同时限制内存占用。
const METADATA_CHUNK_SIZE: usize = 64;

/// `collect_file_metadata` 返回值，包含解析好的元数据和原始 EXIF/GPS，
/// 供 `build_target_path` 复用，避免重复读取文件。
struct FileMetadata {
    metadata: fs::Metadata,
    exif_info: Option<ExifInfo>,
    gps_location: Option<GpsLocation>,
    organize: Option<OrganizeMetadata>,
}

// ponytail: 单流程进度回调逻辑，拆分会破坏可读性
#[allow(clippy::too_many_lines)]
pub fn organize_files_with_progress<F>(
    token: &crate::cancel::CancelToken,
    source_dirs: &[String],
    target_dir: &str,
    rule: &OrganizeRule,
    mut progress_callback: F,
) -> Result<Vec<OrganizeResult>, String>
where
    F: FnMut(&OrganizeProgress) + Send,
{
    log::info!("开始文件整理: {} 个源目录 -> {}, 规则层级: {:?}", source_dirs.len(), target_dir, rule.parts);
    let target_path = Path::new(target_dir);
    if !target_path.exists() {
        fs::create_dir_all(target_path).map_err(|e| format!("创建目标目录失败: {e}"))?;
    }
    // 目标目录若位于源目录内，遍历时必须跳过，否则下次整理会把产物再整理一遍。
    // canonicalize 会加上 Windows 的 \\?\ 前缀，直接和 walkdir 原始路径比较恒为 false，
    // 因此这里先判断目标是否真的在源目录内，只有需要跳过时才把条目路径 canonicalize 后比较。
    let target_canon = fs::canonicalize(target_path).unwrap_or_else(|_| target_path.to_path_buf());

    // 单次目录遍历，收集所有文件路径，避免重复 walkdir
    let mut file_entries: Vec<PathBuf> = Vec::new();
    for source_dir in source_dirs {
        let source_path = Path::new(source_dir);
        if !source_path.exists() || !source_path.is_dir() {
            log::warn!("源目录不存在或不是目录: {source_dir}");
            continue;
        }
        let source_canon = fs::canonicalize(source_path).unwrap_or_else(|_| source_path.to_path_buf());
        if source_canon == target_canon {
            return Err(format!("目标目录不能与源目录相同: {source_dir}"));
        }
        let target_inside_source = target_canon.starts_with(&source_canon);
        log::info!("读取源目录: {source_dir}");
        let mut dir_file_count = 0u64;
        for e in walkdir::WalkDir::new(source_path)
            .follow_links(false)
            .into_iter()
            .filter_entry(|e| {
                if e.file_name().to_string_lossy().starts_with('.') {
                    return false;
                }
                !target_inside_source
                    || !fs::canonicalize(e.path()).is_ok_and(|p| p.starts_with(&target_canon))
            })
            .flatten()
        {
            if e.file_type().is_file() {
                file_entries.push(e.path().to_path_buf());
                dir_file_count += 1;
            }
        }
        log::info!("源目录 {source_dir}: 读取 {dir_file_count} 个文件");
    }

    let total_files = file_entries.len() as u64;
    log::info!("文件整理共读取 {total_files} 个文件");
    let mut results = Vec::new();
    let mut processed = 0u64;
    let mut success_count = 0u64;
    let mut fail_count = 0u64;

    // 元数据（read_exif + 反地理编码）由预取线程并行计算，与主线程的复制重叠；
    // 复制保持串行，避免同名冲突与顺序语义被并发打乱。
    let entries = std::sync::Arc::new(file_entries);
    let need_gps = rule_needs_gps(rule);
    // GPS 坐标来自 EXIF，需要地名标签时必须先把 EXIF 读出来
    let need_exif = rule_needs_exif(rule) || need_gps;
    let (tx, rx) = std::sync::mpsc::channel::<Vec<Result<FileMetadata, String>>>();
    {
        let entries = std::sync::Arc::clone(&entries);
        std::thread::spawn(move || {
            for chunk in entries.chunks(METADATA_CHUNK_SIZE) {
                let metas: Vec<Result<FileMetadata, String>> = chunk
                    .par_iter()
                    .map(|p| collect_file_metadata(p, need_exif, need_gps))
                    .collect();
                if tx.send(metas).is_err() {
                    break;
                }
            }
        });
    }
    let mut meta_iter = rx.iter().flat_map(Vec::into_iter);

    for file_path in entries.iter() {
        let file_path_str = file_path.to_string_lossy().to_string();
        let file_name = file_path
            .file_name()
            .map_or_else(|| file_path_str.clone(), |n| n.to_string_lossy().to_string());

        let progress = OrganizeProgress {
            total: total_files,
            processed,
            success_count,
            fail_count,
            current_file: Some(file_name.clone()),
            percentage: {
                // ponytail: 有意截断，值域由调用方保证；如需严格检查改用 try_from
                #[allow(clippy::cast_precision_loss)]
                {
                    if total_files > 0 {
                        (processed as f64 / total_files as f64) * 100.0
                    } else {
                        0.0
                    }
                }
            },
        };
        progress_callback(&progress);

        cancel::consume(token)?;

        let start_time = std::time::Instant::now();
        let meta = match meta_iter.next() {
            Some(Ok(meta)) => meta,
            Some(Err(e)) => {
                log::error!("获取文件元数据失败 {file_path_str}: {e}");
                let elapsed_ms = elapsed_millis(start_time);
                results.push(OrganizeResult {
                    source_path: file_path_str.clone(),
                    target_path: String::new(),
                    success: false,
                    error: Some("获取文件元数据失败".to_string()),
                    metadata: None,
                    process_time_ms: Some(elapsed_ms),
                });
                processed += 1;
                fail_count += 1;
                continue;
            }
            // 预取线程异常退出（未发送全部块），直接终止避免把剩余文件误报为单个失败
            None => return Err("元数据预取线程异常退出".to_string()),
        };

        let target_subpath = match build_target_path(file_path, target_path, rule, &meta) {
            Ok(p) => p,
            Err(e) => {
                log::error!("构建目标路径失败 {file_path_str}: {e}");
                let elapsed_ms = elapsed_millis(start_time);
                results.push(OrganizeResult {
                    source_path: file_path_str,
                    target_path: String::new(),
                    success: false,
                    error: Some(e),
                    metadata: meta.organize,
                    process_time_ms: Some(elapsed_ms),
                });
                processed += 1;
                fail_count += 1;
                continue;
            }
        };

        if let Some(parent) = target_subpath.parent() {
            if let Err(e) = fs::create_dir_all(parent) {
                log::error!("创建目标子目录失败 {}: {e}", parent.display());
                let elapsed_ms = elapsed_millis(start_time);
                results.push(OrganizeResult {
                    source_path: file_path_str,
                    target_path: target_subpath.to_string_lossy().to_string(),
                    success: false,
                    error: Some(format!("创建目录失败: {e}")),
                    metadata: meta.organize,
                    process_time_ms: Some(elapsed_ms),
                });
                processed += 1;
                fail_count += 1;
                continue;
            }
        }

        let target_path_str = target_subpath.to_string_lossy().to_string();
        let op_result = crate::fs_util::copy_file(file_path, &target_subpath)
            .map_err(|e| format!("复制文件失败: {e}"));

        let elapsed_ms = elapsed_millis(start_time);

        match op_result {
            Ok(()) => {
                log::debug!("复制: {file_path_str} -> {target_path_str}");
                results.push(OrganizeResult {
                    source_path: file_path_str,
                    target_path: target_path_str,
                    success: true,
                    error: None,
                    metadata: meta.organize,
                    process_time_ms: Some(elapsed_ms),
                });
                success_count += 1;
            }
            Err(e) => {
                log::error!("复制失败 {file_path_str} -> {target_path_str}: {e}");
                results.push(OrganizeResult {
                    source_path: file_path_str,
                    target_path: target_path_str,
                    success: false,
                    error: Some(e),
                    metadata: meta.organize,
                    process_time_ms: Some(elapsed_ms),
                });
                fail_count += 1;
            }
        }

        processed += 1;
        }

    log::info!("文件整理完成: 成功 {success_count}, 失败 {fail_count}, 总文件 {total_files}");


    let final_progress = OrganizeProgress {
        total: total_files,
        processed,
        success_count,
        fail_count,
        current_file: None,
        percentage: 100.0,
    };
    progress_callback(&final_progress);

    Ok(results)
}

// ponytail: 有意截断，值域由调用方保证；如需严格检查改用 try_from
#[allow(clippy::cast_possible_truncation)]
fn elapsed_millis(start: std::time::Instant) -> u64 {
    start.elapsed().as_millis() as u64
}

fn is_time_part(part: &TemplatePart) -> bool {
    part.part_type != "literal" && matches!(part.value.as_str(), "year" | "month" | "day" | "date")
}

/// 只有规则真的需要拍摄时间/相机信息时才读 EXIF。
fn rule_needs_exif(rule: &OrganizeRule) -> bool {
    (rule.time_source == "taken" && rule.parts.iter().any(is_time_part))
        || rule
            .parts
            .iter()
            .any(|p| p.part_type != "literal" && matches!(p.value.as_str(), "make" | "model"))
}

/// 只有规则包含地理标签时才解析 GPS。
fn rule_needs_gps(rule: &OrganizeRule) -> bool {
    rule.parts.iter().any(|p| {
        p.part_type != "literal"
            && matches!(p.value.as_str(), "province" | "city" | "district" | "place")
    })
}

fn collect_file_metadata(
    file_path: &Path,
    need_exif: bool,
    need_gps: bool,
) -> Result<FileMetadata, String> {
    let Ok(metadata) = fs::metadata(file_path) else {
        return Err("获取文件元数据失败".to_string());
    };
    let path_str = file_path.to_string_lossy().to_string();
    let is_media_file = metadata::is_image_file(&path_str) || metadata::is_video_file(&path_str);

    let modified = metadata.modified().ok().map(system_time_to_string);
    let created = metadata.created().ok().map(system_time_to_string);

    // 读 EXIF 要解析整个文件头，按规则按需读取，避免"按类型整理"也逐张解析
    let exif_info = if is_media_file && need_exif {
        metadata::read_exif(&path_str).ok()
    } else {
        None
    };

    let taken = exif_info.as_ref().and_then(|e| e.date_taken.clone());

    let gps_location = if is_media_file && need_gps {
        get_gps_location_from_exif(exif_info.as_ref())
    } else {
        None
    };

    let format = file_path.extension().map(|e| e.to_string_lossy().to_lowercase());

    let organize = Some(OrganizeMetadata {
        modified,
        created,
        taken,
        gps_latitude: gps_location.as_ref().map(|l| l.latitude),
        gps_longitude: gps_location.as_ref().map(|l| l.longitude),
        gps_province: gps_location.as_ref().and_then(|l| l.province.clone()),
        gps_city: gps_location.as_ref().and_then(|l| l.city.clone()),
        gps_district: gps_location.as_ref().and_then(|l| l.district.clone()),
        gps_place: gps_location.as_ref().and_then(|l| l.place.clone()),
        camera_make: exif_info.as_ref().and_then(|e| e.camera_make.clone()),
        camera_model: exif_info.as_ref().and_then(|e| e.camera_model.clone()),
        size: Some(metadata.len()),
        format,
    });

    Ok(FileMetadata {
        metadata,
        exif_info,
        gps_location,
        organize,
    })
}

// ponytail: 按标签逐项映射目录层级，拆分会破坏标签语义的连贯性
#[allow(clippy::too_many_lines)]
fn build_target_path(
    source_path: &Path,
    target_base: &Path,
    rule: &OrganizeRule,
    meta: &FileMetadata,
) -> Result<PathBuf, String> {
    let metadata = &meta.metadata;
    let file_name = source_path
        .file_name()
        .ok_or("无法获取文件名")?
        .to_string_lossy()
        .to_string();

    let path_str = source_path.to_string_lossy().to_string();
    let is_media_file = metadata::is_image_file(&path_str) || metadata::is_video_file(&path_str);

    let gps_location = &meta.gps_location;
    let exif_info = &meta.exif_info;

    // 时间字符串只解析一次：拍摄时间优先复用已缓存的 EXIF，避免每个时间标签重复读盘。
    // 规则不含时间标签时不解析，避免"按类型整理"也逐张读盘。
    let time_str = if !rule.parts.iter().any(is_time_part) {
        None
    } else if rule.time_source == "taken" {
        exif_info
            .as_ref()
            .and_then(|exif| exif.date_taken.clone())
            .or_else(|| get_time_string(metadata, "taken", source_path).ok())
    } else {
        get_time_string(metadata, &rule.time_source, source_path).ok()
    };

    let mut path_parts = Vec::new();

    for part in &rule.parts {
        // 自定义固定文本：原样作为一级目录，空值跳过
        if part.part_type == "literal" {
            if !part.value.is_empty() {
                path_parts.push(part.value.clone());
            }
            continue;
        }
        let value = match part.value.as_str() {
            "type" => get_file_type_category(source_path),
            "year" => {
                extract_time_part(time_str.as_deref().unwrap_or("unknown"), "year")
                    .unwrap_or_else(|| "未知年份".to_string())
            }
            "month" => {
                extract_time_part(time_str.as_deref().unwrap_or("unknown"), "month")
                    .unwrap_or_else(|| "未知月份".to_string())
            }
            "day" => {
                extract_time_part(time_str.as_deref().unwrap_or("unknown"), "day")
                    .unwrap_or_else(|| "未知日期".to_string())
            }
            "date" => {
                extract_time_part(time_str.as_deref().unwrap_or("unknown"), "date")
                    .unwrap_or_else(|| "未知日期".to_string())
            }
            // GPS 标签在无数据或未知时返回空字符串，由上层 filter_empty 剔除，避免 "未知省份/未知城市" 污染路径
            "province" => {
                if !is_media_file {
                    continue;
                }
                gps_location
                    .as_ref()
                    .and_then(|loc| loc.province.clone())
                    .unwrap_or_default()
            }
            "city" => {
                if !is_media_file {
                    continue;
                }
                gps_location
                    .as_ref()
                    .and_then(|loc| loc.city.clone())
                    .unwrap_or_default()
            }
            "district" => {
                if !is_media_file {
                    continue;
                }
                gps_location
                    .as_ref()
                    .and_then(|loc| loc.district.clone())
                    .unwrap_or_default()
            }
            "place" => {
                if !is_media_file {
                    continue;
                }
                gps_location
                    .as_ref()
                    .and_then(|loc| loc.place.clone())
                    .unwrap_or_default()
            }
            "make" => {
                if !is_media_file {
                    continue;
                }
                exif_info.as_ref().map_or_else(|| "未知品牌".to_string(), |exif| {
                    let make = exif.camera_make.clone().unwrap_or_default();
                    if make.is_empty() {
                        "未知品牌".to_string()
                    } else {
                        make
                    }
                })
            }
            "model" => {
                if !is_media_file {
                    continue;
                }
                exif_info.as_ref().map_or_else(|| "未知型号".to_string(), |exif| {
                    let model = exif.camera_model.clone().unwrap_or_default();
                    if model.is_empty() {
                        "未知型号".to_string()
                    } else {
                        model
                    }
                })
            }
            "ext" => get_extension(source_path),
            "size" => get_size_category(metadata.len()),
            _ => "未知分类".to_string(),
        };
        if !value.is_empty() {
            path_parts.push(value);
        }
    }

    let mut target_dir = target_base.to_path_buf();
    for part in path_parts {
        target_dir.push(sanitize_filename(&part));
    }

    // 同名文件不能静默覆盖，自动追加 _1/_2 后缀
    let (_, target_path) = resolve_duplicate_filename(&target_dir, &file_name);

    Ok(target_path)
}

pub fn get_file_type_category(path: &Path) -> String {
    let ext = path
        .extension()
        .map_or_else(|| "unknown".to_string(), |e| e.to_string_lossy().to_lowercase());

    match ext.as_str() {
        _ if metadata::RAW_EXTS.contains(&ext.as_str()) => "图片",
        "jpg" | "jpeg" | "jfif" | "png" | "gif" | "bmp" | "webp" | "tiff" | "tif" | "heic"
        | "heif" | "avif" | "svg" | "ico" | "tga" | "ppm" | "pnm" => "图片",
        "mp4" | "m4v" | "avi" | "mov" | "mkv" | "wmv" | "flv" | "webm" | "mts" | "m2ts" | "ts"
        | "mpg" | "mpeg" | "3gp" | "ogv" | "vob" | "rm" | "rmvb" | "f4v" | "asf" => "视频",
        "mp3" | "wav" | "flac" | "aac" | "ogg" | "oga" | "opus" | "wma" | "m4a" | "ape" | "aiff"
        | "mid" | "dsf" => "音频",
        "doc" | "docx" | "xls" | "xlsx" | "ppt" | "pptx" | "pdf" | "txt" | "md" | "csv" | "json"
        | "xml" | "rtf" | "epub" | "html" | "htm" | "yaml" | "yml" => "文档",
        "zip" | "rar" | "7z" | "tar" | "gz" | "bz2" | "xz" | "zst" | "cab" | "iso" => "压缩包",
        _ => "其他",
    }.to_string()
}

/// 从已解析的时间字符串中提取分量；调用方负责只解析一次，避免重复读盘。
/// 用 `str::get` 按字节区间取值，避免非 ASCII 字符落在边界上时切片 panic。
fn extract_time_part(time_str: &str, part: &str) -> Option<String> {
    if time_str == "unknown" {
        return None;
    }
    match part {
        "year" => time_str.get(0..4),
        "month" => time_str.get(5..7),
        "day" => time_str.get(8..10),
        "date" => time_str.get(0..10),
        _ => None,
    }
    .map(str::to_string)
}

pub fn get_year_from_time(
    metadata: &fs::Metadata,
    time_source: &str,
    file_path: &Path,
) -> Result<String, String> {
    let time_str = get_time_string(metadata, time_source, file_path)?;
    Ok(extract_time_part(&time_str, "year").unwrap_or_else(|| "未知年份".to_string()))
}

pub fn get_month_from_time(
    metadata: &fs::Metadata,
    time_source: &str,
    file_path: &Path,
) -> Result<String, String> {
    let time_str = get_time_string(metadata, time_source, file_path)?;
    Ok(extract_time_part(&time_str, "month").unwrap_or_else(|| "未知月份".to_string()))
}

pub fn get_day_from_time(
    metadata: &fs::Metadata,
    time_source: &str,
    file_path: &Path,
) -> Result<String, String> {
    let time_str = get_time_string(metadata, time_source, file_path)?;
    Ok(extract_time_part(&time_str, "day").unwrap_or_else(|| "未知日期".to_string()))
}

pub fn get_gps_location_from_exif(exif: Option<&ExifInfo>) -> Option<GpsLocation> {
    let exif = exif?;
    let (lat, lng) = exif.gps_latitude.zip(exif.gps_longitude)?;
    crate::geocode::reverse_geocode(lat, lng).ok()
}

fn get_extension(path: &Path) -> String {
    path.extension()
        .map_or_else(|| "无扩展名".to_string(), |e| e.to_string_lossy().to_lowercase())
}

#[cfg(test)]
mod tests {
    /// 时间字符串切分：年份/月份/日/完整日期，格式不符时返回 None（由调用方兜底为“未知”）
    #[test]
    fn extract_time_part_splits() {
        let full = "2026-12-06 13:03:01";
        assert_eq!(super::extract_time_part(full, "year"), Some("2026".to_string()));
        assert_eq!(super::extract_time_part(full, "month"), Some("12".to_string()));
        assert_eq!(super::extract_time_part(full, "day"), Some("06".to_string()));
        assert_eq!(super::extract_time_part(full, "date"), Some("2026-12-06".to_string()));
        assert_eq!(super::extract_time_part("unknown", "year"), None);
        assert_eq!(super::extract_time_part("2026-12", "day"), None);
    }
}
