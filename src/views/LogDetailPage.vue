<template>
  <div class="page-container">
    <div class="page-header">
      <span class="page-title">{{ currentLogDate }} ({{ entries.length }} {{ t('logs.detail.count') }})</span>
      <div class="header-actions">
        <el-button @click="saveLogs" :disabled="entries.length === 0" type="primary">{{ t('logs.action.save') }}</el-button>
      </div>
    </div>
    <pre v-if="entries.length > 0" class="log-content">{{ logText }}</pre>
    <div v-else class="empty">{{ t('logs.empty') }}</div>
  </div>
</template>

<script setup lang="ts">
import { ref, inject, computed, watch, type Ref } from 'vue'
import { ElNotification } from 'element-plus'
import { t } from '@/i18n'
import { useLog } from '@/composables/useLog'
import { useFileOps } from '@/composables/useFileOps'
import { toMessage } from '@/utils/toMessage'
import { invoke } from '@tauri-apps/api/core'
import { save } from '@tauri-apps/plugin-dialog'
import type { LogEntry } from '@/types'

const currentLogDate = inject<Ref<string>>('currentLogDate')!
const { formatSize } = useFileOps()
const entries = ref<LogEntry[]>([])

const logText = computed(() =>
  entries.value
    .map(e => {
      let line = `[${e.timestamp}]`
      if (e.size > 0) line += ` (${formatSize(e.size)})`
      return `${line} ${e.action}`
    })
    // 条目之间空一行，避免多条记录挤在一起难以阅读
    .join('\n\n')
)

// KeepAlive 下页面不会重新挂载，必须监听日期变化后重新取数
let fetchSeq = 0
watch(currentLogDate, async (date) => {
  const seq = ++fetchSeq
  if (!date) {
    entries.value = []
    return
  }
  const { queryLogsByDate } = useLog()
  try {
    const data = await queryLogsByDate(date)
    if (seq === fetchSeq) entries.value = data
  } catch {
    if (seq === fetchSeq) entries.value = []
    ElNotification({ type: 'error', title: t('logs.title'), message: t('app.operationFailed') })
  }
}, { immediate: true })

async function saveLogs() {
  const fileName = `leaf-tidy-log-${currentLogDate.value}.txt`
  // Tauri 环境走原生「另存为」对话框；浏览器预览降级为直接下载
  if (typeof window !== 'undefined' && '__TAURI_INTERNALS__' in window) {
    try {
      const target = await save({
        defaultPath: fileName,
        filters: [{ name: '文本文件', extensions: ['txt'] }],
      })
      if (!target) return
      await invoke('export_logs_to_file', { path: target, content: logText.value })
      ElNotification({ type: 'success', title: t('logs.title'), message: t('logs.saved'), duration: 1500 })
    } catch (e) {
      ElNotification({ type: 'error', title: t('logs.title'), message: toMessage(e) })
    }
    return
  }
  const blob = new Blob([logText.value], { type: 'text/plain;charset=utf-8' })
  const url = URL.createObjectURL(blob)
  const a = document.createElement('a')
  a.href = url
  a.download = fileName
  document.body.appendChild(a)
  a.click()
  document.body.removeChild(a)
  URL.revokeObjectURL(url)
}
</script>

<style scoped>
/* Page-specific styles (shared styles in components.css) */

.page-container {
  padding: 16px;
  display: flex;
  flex-direction: column;
}

.page-header {
  display: flex;
  align-items: center;
  justify-content: space-between;
  margin-bottom: 12px;
}

.page-title {
  font-size: 13px;
  color: var(--text-secondary);
}

.log-content {
  flex: 1;
  margin: 0;
  padding: 12px;
  background: var(--panel);
  border-radius: 6px;
  font-family: 'SF Mono', 'Consolas', 'Monaco', monospace;
  font-size: 12px;
  line-height: 1.6;
  color: var(--text);
  white-space: pre-wrap;
  word-break: break-all;
  user-select: text;
  overflow-y: auto;
}

.empty {
  flex: 1;
  display: flex;
  align-items: center;
  justify-content: center;
  color: var(--text-muted);
  font-size: 13px;
}
</style>
