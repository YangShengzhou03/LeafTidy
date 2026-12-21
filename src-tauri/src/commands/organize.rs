use crate::models::{OrganizeResult, OrganizeRule};
use crate::tasks::{event, scope};

use super::run_batch_task;

#[allow(clippy::needless_pass_by_value)]
#[tauri::command]
/// 按规则整理文件到目标目录。
///
/// # Errors
///
/// - 源目录或目标目录不是绝对路径时返回参数错误
/// - 复制失败或任务被取消时返回错误
pub async fn organize_files_async(
    app: tauri::AppHandle,
    source_dirs: Vec<String>,
    target_dir: String,
    rule: OrganizeRule,
) -> Result<Vec<OrganizeResult>, String> {
    log::info!("开始文件整理: {} 个源目录 -> {target_dir}, 规则: {rule:?}", source_dirs.len());
    // 信任边界校验：整理会把文件复制到目标目录，源目录与目标目录都必须是绝对路径
    crate::fs_util::ensure_absolute_dir(&target_dir)?;
    crate::fs_util::ensure_absolute_dirs(&source_dirs)?;
    let start = std::time::Instant::now();

    let result = run_batch_task(scope::ORGANIZE, move |token| {
        crate::organize::organize_files_with_progress(
            token,
            &source_dirs,
            &target_dir,
            &rule,
            crate::tasks::throttled_organize_emit(app.clone(), event::ORGANIZE_PROGRESS),
        )
    })
    .await;

    match &result {
        Ok(results) => {
            let success = results.iter().filter(|r| r.success).count();
            log::info!("文件整理完成: {}/{} 文件成功, 耗时 {:?}", success, results.len(), start.elapsed());
        }
        Err(e) => log::error!("文件整理失败: {e}"),
    }

    result
}
