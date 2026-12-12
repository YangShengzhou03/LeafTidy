use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};

use crate::fs_util::{resolve_duplicate_filename, system_time_to_string};
use crate::models::{BatchOperationResult, DirectoryStats, FileEntry, OperationResult};

#[allow(clippy::unnecessary_wraps)]
pub fn scan_directory(path: &PathBuf) -> Result<Vec<FileEntry>, String> {
    log::info!("读取目录: {}", path.display());
    let start = std::time::Instant::now();
    let mut entries = Vec::new();
    let mut errors = 0u64;

    for entry in walkdir::WalkDir::new(path)
        .follow_links(false)
        .into_iter()
        .filter_entry(|e| {
            !e.file_name()
                .to_string_lossy()
                .starts_with('.')
        })
    {
        let entry = match entry {
            Ok(e) => e,
            Err(e) => {
                log::debug!("扫描条目失败: {e}");
                errors += 1;
                continue;
            }
        };

        if !entry.file_type().is_file() {
            continue;
        }

        // walkdir 在遍历时已缓存每个条目的元数据（Windows 上来自 readdir），直接复用省一次 stat
        let metadata = match entry.metadata() {
            Ok(m) => m,
            Err(e) => {
                log::debug!("获取元数据失败 {}: {e}", entry.path().display());
                errors += 1;
                continue;
            }
        };
        let name = entry.file_name().to_string_lossy().to_string();
        let path_str = entry.path().to_string_lossy().to_string();

        let format = entry
            .path()
            .extension()
            .map_or_else(|| "unknown".to_string(), |ext| ext.to_string_lossy().to_lowercase());

        let modified = metadata
            .modified()
            .ok()
            .map_or_else(|| "unknown".to_string(), system_time_to_string);
        let created = metadata
            .created()
            .ok()
            .map_or_else(|| "unknown".to_string(), system_time_to_string);

        entries.push(FileEntry {
            name,
            path: path_str,
            is_dir: false,
            size: metadata.len(),
            format,
            modified,
            created,
        });
    }

    if errors > 0 {
        log::warn!("读取 {} 完成: {} 文件, {} 个错误, 耗时 {:?}", path.display(), entries.len(), errors, start.elapsed());
    } else {
        log::info!("读取 {} 完成: {} 文件, 耗时 {:?}", path.display(), entries.len(), start.elapsed());
    }

    Ok(entries)
}

pub fn get_directory_stats(paths: Vec<String>) -> Result<DirectoryStats, String> {
    log::info!("统计目录: {} 个路径", paths.len());
    let start = std::time::Instant::now();
    let mut total_files = 0u64;
    let mut total_dirs = 0u64;
    let mut total_size = 0u64;
    let mut file_types: HashMap<String, u64> = HashMap::new();
    let mut oldest_file: Option<String> = None;
    let mut newest_file: Option<String> = None;
    let mut oldest_time: Option<std::time::SystemTime> = None;
    let mut newest_time: Option<std::time::SystemTime> = None;

    for path_str in paths {
        let path = Path::new(&path_str);
        if !path.exists() {
            continue;
        }

        for entry in walkdir::WalkDir::new(path)
            .follow_links(false)
            .into_iter()
            .filter_entry(|e| !e.file_name().to_string_lossy().starts_with('.'))
        {
            let entry = match entry {
                Ok(e) => e,
                Err(e) => {
                    log::warn!("扫描目录条目失败: {e}");
                    continue;
                }
            };

            if entry.file_type().is_file() {
                total_files += 1;

                let metadata = entry
                    .metadata()
                    .map_err(|e| format!("获取元数据失败: {e}"))?;
                total_size += metadata.len();

                let format = entry
                    .path()
                    .extension()
                    .map_or_else(|| "unknown".to_string(), |e| e.to_string_lossy().to_lowercase());
                *file_types.entry(format).or_insert(0) += 1;

                if let Ok(modified) = metadata.modified() {
                    let file_name = entry.file_name().to_string_lossy().to_string();
                    if oldest_time.is_none() || modified < *oldest_time.as_ref().unwrap() {
                        oldest_time = Some(modified);
                        oldest_file = Some(file_name.clone());
                    }
                    if newest_time.is_none() || modified > *newest_time.as_ref().unwrap() {
                        newest_time = Some(modified);
                        newest_file = Some(file_name);
                    }
                }
            } else if entry.file_type().is_dir() {
                total_dirs += 1;
            }
        }
    }

    log::info!("统计完成: {} 文件, {} 目录, {} 字节, 耗时 {:?}", total_files, total_dirs, total_size, start.elapsed());

    Ok(DirectoryStats {
        total_files,
        total_dirs,
        total_size,
        file_types,
        oldest_file,
        newest_file,
    })
}

/// 处理单个文件的移动/复制，返回 (成功?, 字节数, 错误信息)。
/// 目标目录与源文件同目录时跳过，避免既没换目录又平白改名。
fn transfer_one_file(
    token: &crate::cancel::CancelToken,
    source_str: &str,
    target_path: &Path,
    target_canon: Option<&std::path::PathBuf>,
    move_source: bool,
    verb: &str,
) -> (bool, u64, Option<String>) {
    if let Err(e) = crate::cancel::consume(token) {
        log::warn!("{verb}中止 {source_str}: {e}");
        return (false, 0, Some(e));
    }

    let source_path = Path::new(source_str);
    if !source_path.is_file() {
        log::warn!("源文件不存在，跳过: {source_str}");
        return (false, 0, Some("文件不存在".to_string()));
    }

    let same_dir = target_canon.is_some_and(|t| {
        source_path
            .parent()
            .and_then(|p| fs::canonicalize(p).ok())
            .is_some_and(|p| &p == t)
    });
    if move_source && same_dir {
        log::warn!("目标目录与源文件所在目录相同，跳过: {source_str}");
        return (false, 0, Some("目标目录与源文件所在目录相同，已跳过".to_string()));
    }

    let file_name = source_path
        .file_name()
        .map_or_else(|| "unknown".to_string(), |n| n.to_string_lossy().to_string());
    let (_, final_dest) = resolve_duplicate_filename(target_path, &file_name);
    let dest_str = final_dest.to_string_lossy().to_string();
    let size = fs::metadata(source_path).map_or(0, |m| m.len());

    let op: Result<u64, String> = if move_source {
        crate::fs_util::move_file(source_path, &final_dest)
            .map(|()| size)
            .map_err(|e| e.to_string())
    } else {
        fs::copy(source_path, &final_dest)
            .map_err(|e| e.to_string())
    };

    match op {
        Ok(size) => {
            log::info!("{verb}: {source_str} -> {dest_str}");
            (true, size, None)
        }
        Err(e) => {
            log::error!("{verb}失败 {source_str} -> {}: {e}", target_path.display());
            (false, 0, Some(e))
        }
    }
}

fn transfer_files_batch<F>(
    token: &crate::cancel::CancelToken,
    sources: &[String],
    target: &str,
    move_source: bool,
    mut progress_callback: F,
) -> Result<BatchOperationResult, String>
where
    F: FnMut(&crate::models::TaskProgress) + Send,
{
    let target_path = Path::new(target);
    if !target_path.exists() {
        fs::create_dir_all(target_path).map_err(|e| format!("创建目标目录失败: {e}"))?;
    }

    // 目标就是源文件所在目录时，resolve_duplicate_filename 会把文件改名成 `_1` 后“移动”，
    // 对用户来说既没换目录又平白改了名字。移动场景直接按失败项跳过。
    let target_canon = fs::canonicalize(target_path).ok();
    let verb = if move_source { "移动" } else { "复制" };
    let total = u64::try_from(sources.len()).unwrap_or(u64::MAX);
    let mut results = Vec::new();
    let mut success_count = 0;
    let mut fail_count = 0;
    let mut total_size: u64 = 0;

    for (i, source_str) in sources.iter().enumerate() {
        progress_callback(&crate::models::TaskProgress {
            total,
            processed: u64::try_from(i).unwrap_or(u64::MAX),
            current_item: Some(source_str.clone()),
            percentage: if total > 0 {
                #[allow(clippy::cast_precision_loss)]
                {
                    (i as f64 / total as f64) * 100.0
                }
            } else {
                0.0
            },
        });

        let (ok, size, err) = transfer_one_file(
            token, source_str, target_path, target_canon.as_ref(), move_source, verb,
        );
        // 取消是全局终止信号，必须上抛，不能当成单个文件的失败继续跑后续文件
        if err
            .as_deref()
            .is_some_and(|e| e.starts_with(crate::cancel::CANCELLED_PREFIX))
        {
            return Err(crate::cancel::cancelled_error());
        }
        if ok {
            results.push(OperationResult {
                success: true,
                message: Some(format!("已{verb}: {source_str} -> {target}")),
                error: None,
                source_path: Some(source_str.clone()),
            });
            success_count += 1;
            total_size += size;
        } else {
            results.push(OperationResult {
                success: false,
                message: None,
                error: err,
                source_path: Some(source_str.clone()),
            });
            fail_count += 1;
        }
    }

    log::info!("批量{verb}完成: 成功 {success_count}, 失败 {fail_count} -> {target}");

    progress_callback(&crate::models::TaskProgress {
        total,
        processed: total,
        current_item: None,
        percentage: 100.0,
    });

    Ok(BatchOperationResult {
        total: results.len(),
        success_count,
        fail_count,
        total_size,
        results,
    })
}

pub fn move_files_batch<F>(
    token: &crate::cancel::CancelToken,
    sources: &[String],
    target: &str,
    progress_callback: F,
) -> Result<BatchOperationResult, String>
where
    F: FnMut(&crate::models::TaskProgress) + Send,
{
    transfer_files_batch(token, sources, target, true, progress_callback)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 移动到文件自己所在的目录不应改名为 `_1`，也不应删除源文件
    #[test]
    fn move_to_same_dir_is_rejected() {
        let token = crate::cancel::activate("test");
        let dir = std::env::temp_dir().join("leaf-tidy-move-same-dir-test");
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        let src = dir.join("a.txt");
        fs::write(&src, b"x").unwrap();

        let result =
            transfer_files_batch(&token, &[src.to_string_lossy().to_string()], dir.to_str().unwrap(), true, |_| {})
                .unwrap();
        assert!(!result.results[0].success);
        assert!(src.exists(), "源文件必须保留");
        assert!(!dir.join("a_1.txt").exists(), "不得改名为 _1");

        crate::cancel::deactivate(&token);
        let _ = fs::remove_dir_all(&dir);
    }
}
