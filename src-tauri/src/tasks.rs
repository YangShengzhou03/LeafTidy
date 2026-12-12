//! 批量任务的取消作用域与进度事件名。
//!
//! 前后端各持一份同名常量（前端见 `src/constants/tasks.ts`），
//! 避免散落的字符串字面量出现拼写不一致导致取消静默失效。

use crate::models::{ClassifyProgress, OrganizeProgress, TaskProgress};

/// 取消作用域：每个可独立取消的操作一个，互不影响。
pub mod scope {
    pub const ORGANIZE: &str = "organize";
    pub const RENAME: &str = "rename";
    pub const DUPLICATE: &str = "duplicate";
    pub const DUPLICATE_CLEAN: &str = "duplicate-clean";
    pub const MOVE: &str = "move";
    pub const CLEANUP: &str = "cleanup";
    pub const CLEANUP_DELETE: &str = "cleanup-delete";
    pub const CLASSIFY: &str = "classify";
    pub const FACES: &str = "faces";
    pub const FIX_DATE: &str = "fix-date";
    pub const EXIF_CLEAN: &str = "exif-clean";
    pub const WRITE_GPS: &str = "write-gps";
}

/// 进度事件名：一个操作一个频道，避免多页面共用频道串台。
pub mod event {
    pub const ORGANIZE_PROGRESS: &str = "organize-progress";
    pub const RENAME_PROGRESS: &str = "rename-progress";
    pub const DUPLICATE_PROGRESS: &str = "duplicate-progress";
    pub const DUPLICATE_CLEAN_PROGRESS: &str = "duplicate-clean-progress";
    pub const MOVE_PROGRESS: &str = "move-progress";
    pub const CLEANUP_SCAN_PROGRESS: &str = "lowquality-scan-progress";
    pub const CLEANUP_SCAN_RESULT: &str = "lowquality-scan-result";
    pub const CLEANUP_DELETE_PROGRESS: &str = "lowquality-delete-progress";
    pub const CLASSIFY_PROGRESS: &str = "classify-progress";
    pub const FACE_CLUSTER_PROGRESS: &str = "face-cluster-progress";
    pub const FIX_DATE_PROGRESS: &str = "fix-date-progress";
    pub const EXIF_CLEAN_PROGRESS: &str = "exif-clean-progress";
    pub const WRITE_GPS_PROGRESS: &str = "write-gps-progress";
    /// 托盘请求退出时仍有任务在运行，通知前端提示用户
    pub const TRAY_QUIT_BLOCKED: &str = "tray-quit-blocked";
}

/// 进度事件最小发送间隔：逐文件回调可能每秒数千次，节流到 100ms 一次。
const PROGRESS_EMIT_INTERVAL: std::time::Duration = std::time::Duration::from_millis(100);

/// 节流 `TaskProgress` 事件，避免逐文件 emit 造成事件风暴。
///
/// 完成事件（`current_item` 为空）始终发送，否则节流器可能吞掉最后的 100%。
pub fn throttled_emit(app: tauri::AppHandle, event: &'static str) -> impl Fn(&TaskProgress) + Sync {
    throttle(app, event, |p: &TaskProgress| p.current_item.is_none())
}

/// 节流 `ClassifyProgress` 事件（语义同 [`throttled_emit`]）。
pub fn throttled_classify_emit(
    app: tauri::AppHandle,
    event: &'static str,
) -> impl Fn(&ClassifyProgress) + Sync {
    throttle(app, event, |p: &ClassifyProgress| p.current_item.is_none())
}

/// 节流 `OrganizeProgress` 事件（语义同 [`throttled_emit`]）。
pub fn throttled_organize_emit(
    app: tauri::AppHandle,
    event: &'static str,
) -> impl Fn(&OrganizeProgress) + Sync {
    throttle(app, event, |p: &OrganizeProgress| p.current_file.is_none())
}

/// 返回 `Fn + Sync` 的节流回调：部分批量接口要求进度回调可共享（`Fn + Sync`），
/// 因此用 `Mutex` 保存上次发送时间，而不是直接捕获可变变量。
fn throttle<T: serde::Serialize + Clone + Send + 'static>(
    app: tauri::AppHandle,
    event: &'static str,
    should_flush: impl Fn(&T) -> bool + Send + Sync + 'static,
) -> impl Fn(&T) + Sync {
    let last = std::sync::Mutex::new(std::time::Instant::now());
    move |progress| {
        let now = std::time::Instant::now();
        let flush = {
            let mut guard = last.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
            let due = should_flush(progress) || now.duration_since(*guard) >= PROGRESS_EMIT_INTERVAL;
            if due {
                *guard = now;
            }
            due
        };
        if flush {
            use tauri::Emitter;
            let _ = app.emit(event, progress);
        }
    }
}
