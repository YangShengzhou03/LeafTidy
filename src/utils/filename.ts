// Windows 文件名/文件夹名命名规范校验：返回错误码供 i18n 映射，null 表示合法。
// 规则与后端 fs_util::sanitize_filename 对齐，在输入时提前拦截，避免落盘时被静默改写。
const RESERVED = new Set([
  'CON', 'PRN', 'AUX', 'NUL',
  'COM1', 'COM2', 'COM3', 'COM4', 'COM5', 'COM6', 'COM7', 'COM8', 'COM9',
  'LPT1', 'LPT2', 'LPT3', 'LPT4', 'LPT5', 'LPT6', 'LPT7', 'LPT8', 'LPT9',
])

// 与后端 MAX_NAME_UNITS 保持一致：Windows 单名上限按 UTF-16 单元计
const MAX_UNITS = 200

export type NameErrorCode = 'empty' | 'illegal' | 'ending' | 'reserved' | 'toolong'

export function validateNameSegment(raw: string): NameErrorCode | null {
  const name = raw.trim()
  if (!name) return 'empty'
  if (name === '.' || name === '..') return 'illegal'
  if (/[<>:"/\\|?*\x00-\x1f]/.test(name)) return 'illegal'
  if (/[ .]$/.test(name)) return 'ending'
  // 保留名按首个点之前的主名判断：CON.txt 非法，file.CON 合法
  if (RESERVED.has(name.split('.')[0].toUpperCase())) return 'reserved'
  if (name.length > MAX_UNITS) return 'toolong'
  return null
}
