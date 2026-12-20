use std::collections::HashMap;
use std::path::{Path, PathBuf};

use crate::fs_util::system_time_to_string;
use crate::models::{DirectoryStats, FileEntry};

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


