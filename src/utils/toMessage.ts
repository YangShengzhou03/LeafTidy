/// 把未知异常转成用户可读的纯文本消息。
/// Tauri invoke 失败通常 reject 字符串，JS 侧抛错是 Error，统一在此收敛，
/// 避免各处重复 `e instanceof Error ? e.message : String(e)`。
export function toMessage(e: unknown): string {
  if (e instanceof Error) return e.message
  if (typeof e === 'string') return e
  if (e && typeof e === 'object' && typeof (e as { message?: unknown }).message === 'string') {
    return (e as { message: string }).message
  }
  return String(e)
}
