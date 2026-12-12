import { invoke } from '@tauri-apps/api/core'

/**
 * 前端关键异常上报到操作日志：生产构建 drop_console 后仍可排查。
 * 上报本身失败时静默，避免递归。
 */
export async function reportFrontendError(kind: string, err: unknown): Promise<void> {
  const e = err as { stack?: string; message?: string } | null
  const detail = (e && (e.stack || e.message)) || String(err)
  try {
    await invoke('write_event', { action: `${kind}: ${detail}`.slice(0, 500), size: 0 })
  } catch {
    // 静默失败，日志不应影响主流程
  }
}
