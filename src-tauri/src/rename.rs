//! 按模板规则批量重命名（复制到目标目录并生成新文件名，原文件保留）。

use std::fs;
use std::path::Path;

use crate::cancel;
use crate::fs_util::{format_file_size, get_size_category, get_time_string, sanitize_filename};
use crate::metadata;
use crate::models::{RenameResult, RenameRule, TaskProgress};
use crate::organize::{
    get_day_from_time, get_file_type_category, get_gps_location_from_exif, get_month_from_time,
    get_year_from_time,
};

/// 处理单个文件的重命名，返回 (成功?, 结果)。
fn rename_one_file(
    token: &crate::cancel::CancelToken,
    path_str: &str,
    target_path: &Path,
    rule: &RenameRule,
    index: u32,
) -> (bool, RenameResult) {
    let source_path = Path::new(path_str);
    let empty = |e: String| RenameResult {
        source_path: path_str.to_string(),
        new_name: String::new(),
        target_path: String::new(),
        success: false,
        error: Some(e),
    };

    if let Err(e) = cancel::consume(token) {
        return (false, empty(e));
    }
    if !source_path.exists() {
        log::warn!("源文件不存在，跳过: {path_str}");
        return (false, empty("源文件不存在".to_string()));
    }

    // 输出目录与源文件同目录时拒绝：复制到同目录会留下原文件+副本两份，
    // 违背"结果放新位置、原文件保留"的语义。
    let same_dir = source_path
        .parent()
        .and_then(|p| fs::canonicalize(p).ok())
        .zip(fs::canonicalize(target_path).ok())
        .is_some_and(|(a, b)| a == b);
    if same_dir {
        log::warn!("输出目录与源文件同目录，跳过: {path_str}");
        return (false, empty("输出目录不能与源文件所在目录相同".to_string()));
    }

    let metadata = match fs::metadata(source_path) {
        Ok(m) => m,
        Err(e) => {
            log::error!("获取元数据失败 {path_str}: {e}");
            return (false, empty(format!("获取元数据失败: {e}")));
        }
    };

    let original_name = source_path
        .file_stem()
        .map_or_else(|| "file".to_string(), |n| n.to_string_lossy().to_string());
    let extension = source_path
        .extension()
        .map(|e| format!(".{}", e.to_string_lossy()))
        .unwrap_or_default();

    let new_name_base = build_rename(&original_name, &metadata, rule, index, source_path);
    let new_name = format!("{new_name_base}{extension}");

    // 同名文件不能静默覆盖，自动追加 _1/_2 后缀
    let (final_name, final_target_path) =
        crate::fs_util::resolve_duplicate_filename(target_path, &new_name);
    let target_path_str = final_target_path.to_string_lossy().to_string();

    let op = crate::fs_util::copy_file(source_path, &final_target_path);

    match op {
        Ok(()) => {
            log::debug!("重命名: {original_name} -> {final_name}");
            (
                true,
                RenameResult {
                    source_path: path_str.to_string(),
                    new_name: final_name,
                    target_path: target_path_str,
                    success: true,
                    error: None,
                },
            )
        }
        Err(e) => {
            log::error!("复制失败 {path_str} -> {target_path_str}: {e}");
            (
                false,
                RenameResult {
                    source_path: path_str.to_string(),
                    new_name: final_name,
                    target_path: target_path_str,
                    success: false,
                    error: Some(format!("复制文件失败: {e}")),
                },
            )
        }
    }
}

pub fn batch_rename_with_progress<F>(
    token: &crate::cancel::CancelToken,
    paths: &[String],
    target_dir: &str,
    rule: &RenameRule,
    mut progress_callback: F,
) -> Result<Vec<RenameResult>, String>
where
    F: FnMut(&TaskProgress) + Send,
{
    let target_path = Path::new(target_dir);
    if !target_path.exists() {
        fs::create_dir_all(target_path)
            .map_err(|e| format!("创建目标目录失败: {e}"))?;
    }

    let total = paths.len() as u64;
    let mut results = Vec::new();
    let mut index = rule.start_index;
    let mut success_count = 0u64;
    let mut fail_count = 0u64;

    for (i, path_str) in paths.iter().enumerate() {
        let source_path = Path::new(path_str);
        let file_name = source_path
            .file_name()
            .map_or_else(String::new, |n| n.to_string_lossy().to_string());
        let progress = TaskProgress {
            total,
            processed: i as u64,
            current_item: Some(file_name.clone()),
            percentage: {
                // ponytail: 有意截断，值域由调用方保证；如需严格检查改用 try_from
                #[allow(clippy::cast_precision_loss)]
                {
                    if total > 0 { (i as f64 / total as f64) * 100.0 } else { 0.0 }
                }
            },
        };
        progress_callback(&progress);

        let (ok, result) = rename_one_file(token, path_str, target_path, rule, index);
        if ok {
            index += 1;
            success_count += 1;
        } else {
            fail_count += 1;
        }
        results.push(result);
    }

    progress_callback(&TaskProgress {
        total,
        processed: total,
        current_item: None,
        percentage: 100.0,
    });

    log::info!("批量重命名完成: 成功 {success_count}, 失败 {fail_count} -> {target_dir}");

    Ok(results)
}

fn build_rename(
    original_name: &str,
    metadata: &fs::Metadata,
    rule: &RenameRule,
    index: u32,
    file_path: &Path,
) -> String {
    let path_str = file_path.to_string_lossy().to_string();
    let is_media = metadata::is_image_file(&path_str) || metadata::is_video_file(&path_str);

    // EXIF 只解析一次，同时取 GPS 与相机信息
    let exif = if is_media {
        metadata::read_exif(&path_str).ok()
    } else {
        None
    };
    let gps_location = get_gps_location_from_exif(exif.as_ref());
    let (camera_make, camera_model) = (
        exif.as_ref().and_then(|e| e.camera_make.clone()),
        exif.as_ref().and_then(|e| e.camera_model.clone()),
    );

    let mut parts = Vec::new();

    for part in &rule.template_parts {
        let value = match part.part_type.as_str() {
            "tag" => get_tag_value(
                &part.value, metadata, rule, index, file_path,
                gps_location.as_ref(),
                camera_make.as_deref(),
                camera_model.as_deref(),
            ),
            "separator" | "literal" => part.value.clone(),
            _ => String::new(),
        };
        if !value.is_empty() {
            parts.push(value);
        }
    }

    let result = parts.join("");
    let sanitized = sanitize_filename(&result);

    if sanitized.is_empty() {
        sanitize_filename(original_name)
    } else {
        sanitized
    }
}

#[allow(clippy::too_many_arguments)]
fn get_tag_value(
    tag: &str,
    metadata: &fs::Metadata,
    rule: &RenameRule,
    index: u32,
    file_path: &Path,
    gps_location: Option<&crate::models::GpsLocation>,
    camera_make: Option<&str>,
    camera_model: Option<&str>,
) -> String {
    let path_str = file_path.to_string_lossy().to_string();
    let is_media_file = metadata::is_image_file(&path_str) || metadata::is_video_file(&path_str);

    match tag {
        "date" => get_date_from_time(metadata, &rule.time_source, file_path).unwrap_or_default(),
        "time" => get_time_of_day(metadata, &rule.time_source, file_path).unwrap_or_default(),
        "year" => get_year_from_time(metadata, &rule.time_source, file_path).unwrap_or_default(),
        "month" => get_month_from_time(metadata, &rule.time_source, file_path).unwrap_or_default(),
        "day" => get_day_from_time(metadata, &rule.time_source, file_path).unwrap_or_default(),
        "type" => get_file_type_category(file_path),
        "name" => file_path
            .file_stem()
            .map(|n| n.to_string_lossy().to_string())
            .unwrap_or_default(),
        "ext" => file_path
            .extension()
            .map(|e| e.to_string_lossy().to_string())
            .unwrap_or_default(),
        "index" => format!("{index:03}"),
        "province" => {
            if is_media_file {
                gps_location.and_then(|l| l.province.as_deref()).unwrap_or("未知省份").to_string()
            } else {
                String::new()
            }
        },
        "city" => {
            if is_media_file {
                gps_location.and_then(|l| l.city.as_deref()).unwrap_or("未知城市").to_string()
            } else {
                String::new()
            }
        },
        "district" => {
            if is_media_file {
                gps_location.and_then(|l| l.district.as_deref()).unwrap_or("未知区县").to_string()
            } else {
                String::new()
            }
        },
        "place" => {
            if is_media_file {
                gps_location.and_then(|l| l.place.as_deref()).unwrap_or("未知地点").to_string()
            } else {
                String::new()
            }
        },
        "make" => {
            if is_media_file {
                camera_make.unwrap_or("未知品牌").to_string()
            } else {
                String::new()
            }
        },
        "model" => {
            if is_media_file {
                camera_model.unwrap_or("未知型号").to_string()
            } else {
                String::new()
            }
        },
        "size" => get_size_category(metadata.len()),
        "exact_size" => format_file_size(metadata.len()),
        _ => String::new(),
    }
}

fn get_date_from_time(
    metadata: &fs::Metadata,
    time_source: &str,
    file_path: &Path,
) -> Result<String, String> {
    let time_str = get_time_string(metadata, time_source, file_path)?;
    // 用 str::get 避免非 ASCII 边界切片 panic；长度不足时回落为“未知日期”
    Ok(time_str
        .get(0..10)
        .map_or_else(|| "未知日期".to_string(), |s| s.replace('-', "")))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::models::TemplatePart;

    fn rule() -> RenameRule {
        RenameRule {
            template_parts: vec![TemplatePart {
                part_type: "name".to_string(),
                value: String::new(),
            }],
            time_source: "modified".to_string(),
            start_index: 0,
        }
    }

    /// 重命名只复制到目标目录，源文件必须原样保留；同目录则拒绝，避免留下副本。
    #[test]
    fn rename_copies_and_never_touches_source() {
        let token = crate::cancel::activate("test");
        let root = std::env::temp_dir().join(format!("leaf-tidy-rename-{}", uuid::Uuid::new_v4()));
        let src_dir = root.join("src");
        let out_dir = root.join("out");
        fs::create_dir_all(&src_dir).unwrap();
        fs::create_dir_all(&out_dir).unwrap();
        let src = src_dir.join("a.txt");
        fs::write(&src, b"hello").unwrap();

        // 同目录：拒绝，源文件保留，不产生副本
        let (ok, _) = rename_one_file(&token, src.to_str().unwrap(), &src_dir, &rule(), 0);
        assert!(!ok);
        assert!(src.exists(), "源文件必须保留");
        assert_eq!(fs::read_dir(&src_dir).unwrap().count(), 1, "同目录不得产生副本");

        // 不同目录：复制，源文件保留，目标出现新文件
        let (ok, result) = rename_one_file(&token, src.to_str().unwrap(), &out_dir, &rule(), 0);
        assert!(ok, "跨目录应成功");
        assert!(src.exists(), "源文件必须保留");
        assert_eq!(fs::read(Path::new(&result.target_path)).unwrap(), b"hello");

        crate::cancel::deactivate(&token);
        fs::remove_dir_all(&root).unwrap();
    }
}

fn get_time_of_day(
    metadata: &fs::Metadata,
    time_source: &str,
    file_path: &Path,
) -> Result<String, String> {
    let time_str = get_time_string(metadata, time_source, file_path)?;
    Ok(time_str
        .get(11..19)
        .map_or_else(|| "未知时间".to_string(), |s| s.replace(':', "")))
}
