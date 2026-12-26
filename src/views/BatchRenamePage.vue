<template>
  <div class="page-container">
    <div class="page-header">
      <h2>{{ t('rename.title') }}</h2>
      <p class="desc">{{ t('rename.desc') }}</p>
    </div>
      <div class="config-panel">
        <div class="config-row">
          <div class="config-item">
            <label>{{ t('rename.timeSourceLabel') }}</label>
            <el-select v-model="timeSource" :placeholder="t('rename.timeSourcePlaceholder')" class="form-control">
              <el-option :label="t('rename.timeSourceModified')" value="modified" />
              <el-option :label="t('rename.timeSourceCreated')" value="created" />
              <el-option :label="t('rename.timeSourceTaken')" value="taken" />
            </el-select>
            <span class="hint">{{ t('rename.timeSourceHint') }}</span>
          </div>
          <div class="config-item">
            <label>{{ t('rename.startIndexLabel') }}</label>
            <el-input-number v-model="startIndex" :min="1" :max="9999" controls-position="right" class="form-control" />
          </div>
        </div>
        <div class="config-item">
          <label>{{ t('rename.tagsLabel') }}</label>
          <div class="tag-selector">
            <div class="tag-grid">
              <div v-for="tag in availableTags" :key="tag.value" class="tag-chip" role="button" tabindex="0"
                @click="addTag(tag.value)" @keydown.enter.prevent="addTag(tag.value)"
                @keydown.space.prevent="addTag(tag.value)">
                <el-icon>
                  <component :is="tag.icon" />
                </el-icon>
                <span>{{ t(tag.label) }}</span>
              </div>
              <div class="tag-chip" role="button" tabindex="0" @click="addCustom"
                @keydown.enter.prevent="addCustom" @keydown.space.prevent="addCustom">
                <el-icon>
                  <EditPen />
                </el-icon>
                <span>{{ t('rename.custom') }}</span>
              </div>
            </div>
            <div class="separator-grid">
              <div v-for="sep in separators" :key="sep.value" class="sep-chip" role="button" tabindex="0"
                @click="addSeparator(sep.value)" @keydown.enter.prevent="addSeparator(sep.value)"
                @keydown.space.prevent="addSeparator(sep.value)">
                <span>{{ t(sep.label) }}</span>
              </div>
            </div>
          </div>
        </div>
        <div class="config-item" v-if="templateParts.length > 0">
          <label>{{ t('rename.currentTemplateLabel') }}</label>
          <div class="template-builder">
            <div class="template-segments">
              <el-tag v-for="(part, index) in templateParts" :key="index" type="primary" effect="dark" closable
                @close="removePart(index)">
                {{ part.type === 'literal' ? part.value : t(part.label) }}
              </el-tag>
            </div>
            <div class="template-preview">
              <el-icon>
                <Document />
              </el-icon>
              <span class="preview-text">{{ previewName }}<span class="ext-hint">{{ t('rename.keepExtHint') }}</span></span>
            </div>
          </div>
        </div>
      </div>

      <!-- 进度显示区域 -->
      <ProgressPanel
        v-if="renaming"
        :title="t('rename.progressTitle')"
        :percentage="progress.percentage"
        :stats="[
          { text: t('rename.progressTotal', { n: progress.total }) },
          { text: t('rename.progressProcessed', { n: progress.processed }) },
        ]"
        :current-item="progress.current_item"
        :current-label="t('rename.progressCurrentLabel')"
      />

      <div class="action-bar">
        <el-button v-if="!renaming" type="primary" :disabled="!hasPart || workDirs.length === 0 || isProcessing"
          @click="startRename">
          {{ t('rename.startButton') }}
        </el-button>
        <el-button v-else type="danger" @click="stopRename">
          {{ t('rename.stopButton') }}
        </el-button>
      </div>
      <div class="result-panel" v-if="results.length > 0">
        <div class="result-header">
          <span class="result-title">{{ t('rename.resultTitle') }}</span>
          <span class="result-stats">
            {{ t('rename.resultStats', { success: successCount, fail: failCount }) }}
          </span>
        </div>
        <div class="result-section" v-if="failResults.length > 0">
          <div class="section-label fail-label">
            <el-icon>
              <CircleCloseFilled />
            </el-icon>
            <span>{{ t('rename.failCountLabel', { n: failCount }) }}</span>
          </div>
          <div class="result-list">
            <div v-for="result in failResults" :key="result.source_path" class="result-item error">
              <el-icon>
                <CircleCloseFilled />
              </el-icon>
              <span class="result-name" :title="result.source_path">{{ getFileName(result.source_path) }}</span>
              <span class="result-error-inline">{{ result.error }}</span>
            </div>
          </div>
        </div>
        <div class="result-section" v-if="successResults.length > 0">
          <div class="section-label success-label">
            <el-icon>
              <SuccessFilled />
            </el-icon>
            <span>{{ t('rename.successCountLabel', { n: successCount }) }}</span>
          </div>
          <div class="result-list">
            <div v-for="result in successResults" :key="result.source_path" class="result-item success">
              <el-icon>
                <SuccessFilled />
              </el-icon>
              <span class="result-name clickable" role="button" tabindex="0" @click="openFile(result.source_path)"
                @keydown.enter.prevent="openFile(result.source_path)"
                @keydown.space.prevent="openFile(result.source_path)" :title="result.source_path">{{
                getFileName(result.source_path) }}</span>
              <span class="result-arrow">→</span>
              <span class="result-target clickable" role="button" tabindex="0" @click="openFile(result.target_path)"
                @keydown.enter.prevent="openFile(result.target_path)"
                @keydown.space.prevent="openFile(result.target_path)" :title="result.target_path">{{
                result.new_name }}</span>
            </div>
          </div>
        </div>
      </div>
  </div>
</template>

<script setup lang="ts">
import { ref, computed, inject, watch, type Ref, onMounted, onUnmounted } from 'vue'
import { ElNotification, ElMessageBox } from 'element-plus'
import { invoke } from '@tauri-apps/api/core'
import { Document, SuccessFilled, CircleCloseFilled, Calendar, Clock, Files, Sort, MapLocation, Camera, VideoCamera, Coin, Location, EditPen } from '@element-plus/icons-vue'
import { validateNameSegment } from '@/utils/filename'
import { useFileOps } from '@/composables/useFileOps'
import { useOperationResults } from '@/composables/useOperationResults'
import { t } from '@/i18n'
import { useLog, type RenameLogOptions } from '@/composables/useLog'
import { useBatchTask } from '@/composables/useBatchTask'
import { toMessage } from '@/utils/toMessage'
import ProgressPanel from '@/components/ProgressPanel.vue'
import { TASK_EVENT, TASK_SCOPE } from '@/constants/tasks'
import type { WorkDirectory, RenameResult, RenameRule, TaskProgress } from '@/types'

interface TemplatePart {
  type: 'tag' | 'separator' | 'literal'
  value: string
  label: string
}

const workDirs = inject<Ref<WorkDirectory[]>>('workDirs')!
const outputDir = inject<Ref<string>>('outputDir')!
const isProcessing = inject<Ref<boolean>>('isProcessing')!

const { getFileName, openFile } = useFileOps()
const { logRenameResults, logCancelledOperation, logDirectoryOperation } = useLog()

const templateParts = ref<TemplatePart[]>([])
const startIndex = ref(1)
const timeSource = ref('modified')
const results = ref<RenameResult[]>([])
const { running: renaming, progress, run, cancel } = useBatchTask<TaskProgress>({
  scope: TASK_SCOPE.rename,
  event: TASK_EVENT.renameProgress,
  initialProgress: () => ({ total: 0, processed: 0, current_item: undefined, percentage: 0 }),
})

const STORAGE_KEY = 'leaf-tidy-rename-state'

function loadState() {
  try {
    const saved = localStorage.getItem(STORAGE_KEY)
    if (saved) {
      const state = JSON.parse(saved)
      if (state.templateParts) templateParts.value = state.templateParts
      if (state.startIndex) startIndex.value = state.startIndex
      if (state.timeSource) timeSource.value = state.timeSource
    }
  } catch {
    // 状态加载失败时使用默认值
  }
}

function saveState() {
  try {
    localStorage.setItem(STORAGE_KEY, JSON.stringify({
      templateParts: templateParts.value,
      startIndex: startIndex.value,
      timeSource: timeSource.value,
    }))
  } catch {
    // 保存失败时忽略
  }
}

onMounted(() => {
  loadState()
})

// KeepAlive 下 onUnmounted 不会触发，改为变化即保存
watch([templateParts, startIndex, timeSource], () => saveState(), { deep: true })

onUnmounted(() => {
  saveState()
})

const availableTags = [
  { value: 'date', label: 'rename.tag.date', icon: Calendar },
  { value: 'time', label: 'rename.tag.time', icon: Clock },
  { value: 'year', label: 'rename.tag.year', icon: Calendar },
  { value: 'month', label: 'rename.tag.month', icon: Clock },
  { value: 'day', label: 'rename.tag.day', icon: Calendar },
  { value: 'type', label: 'rename.tag.type', icon: Document },
  { value: 'name', label: 'rename.tag.name', icon: Document },
  { value: 'ext', label: 'rename.tag.ext', icon: Files },
  { value: 'index', label: 'rename.tag.index', icon: Sort },
  { value: 'province', label: 'rename.tag.province', icon: MapLocation },
  { value: 'city', label: 'rename.tag.city', icon: Location },
  { value: 'district', label: 'rename.tag.district', icon: Location },
  { value: 'place', label: 'rename.tag.place', icon: Location },
  { value: 'make', label: 'rename.tag.make', icon: Camera },
  { value: 'model', label: 'rename.tag.model', icon: VideoCamera },
  { value: 'exact_size', label: 'rename.tag.exact_size', icon: Coin },
]

const separators = [
  { value: '_', label: '_' },
  { value: '-', label: '-' },
  { value: ' ', label: 'rename.tag.space' },
  { value: '.', label: '.' },
]

function addTag(value: string) {
  const tag = availableTags.find(t => t.value === value)
  if (tag) {
    templateParts.value.push({
      type: 'tag',
      value: tag.value,
      label: tag.label,
    })
  }
}

function addSeparator(value: string) {
  const sep = separators.find(s => s.value === value)
  if (sep) {
    templateParts.value.push({
      type: 'separator',
      value: sep.value,
      label: sep.label,
    })
  }
}

async function addCustom() {
  try {
    const { value } = await ElMessageBox.prompt(t('rename.customPlaceholder'), t('rename.customTitle'), {
      confirmButtonText: t('common.confirm'),
      cancelButtonText: t('common.cancel'),
      inputValidator: (v: string) => {
        const err = validateNameSegment(v)
        return !err || t(`common.nameError.${err}`)
      },
    })
    const text = value.trim()
    if (text) templateParts.value.push({ type: 'literal', value: text, label: text })
  } catch {
    // 用户取消输入
  }
}

function removePart(index: number) {
  templateParts.value.splice(index, 1)
}

const previewName = computed(() => {
  const examples: Record<string, string> = {
    date: '20240115',
    time: '143000',
    year: '2024',
    month: '01',
    day: '15',
    type: t('rename.example.type'),
    name: 'photo',
    ext: 'jpg',
    index: String(startIndex.value).padStart(3, '0'),
    province: t('rename.example.province'),
    city: t('rename.example.city'),
    district: t('rename.example.district'),
    place: t('rename.example.place'),
    make: 'Canon',
    model: 'EOSR5',
    exact_size: '2.5MB',
  }
  let result = templateParts.value.map(part => {
    if (part.type === 'separator' || part.type === 'literal') {
      return part.value
    }
    return examples[part.value] || part.value
  }).join('')
  return result || t('rename.previewEmpty')
})

// 纯分隔符模板会生成 "___" 之类的无效文件名，至少要有一个标签或自定义文本
const hasPart = computed(() => templateParts.value.some(p => p.type !== 'separator'))

const { successCount, failCount, successResults, failResults } = useOperationResults(results)

async function stopRename() {
  await cancel({
    title: t('rename.notif.infoTitle'),
    message: t('rename.stopInProgress'),
    errorTitle: t('rename.notif.errorTitle'),
    failed: (e) => t('rename.stopFailed', { msg: toMessage(e) }),
  })
}

async function startRename() {
  if (!hasPart.value) {
    ElNotification({ type: 'warning', title: t('rename.notif.warningTitle'), message: t('rename.warnNoTag') })
    return
  }
  if (workDirs.value.length === 0) {
    ElNotification({ type: 'warning', title: t('rename.notif.warningTitle'), message: t('rename.warnNoWorkDir') })
    return
  }
  if (!outputDir.value) {
    ElNotification({ type: 'warning', title: t('rename.notif.warningTitle'), message: t('rename.warnNoOutputDir') })
    return
  }

  try {
    await ElMessageBox.confirm(t('rename.confirm.message'), t('rename.confirm.title'), {
      type: 'warning',
      confirmButtonText: t('common.confirm'),
      cancelButtonText: t('common.cancel'),
    })
  } catch {
    return
  }

  results.value = []
  const paths: string[] = []
  let logOptions: RenameLogOptions | null = null

  await run(async () => {
    const sourceDirs = workDirs.value.map(d => d.path)
    await logDirectoryOperation('批量重命名', sourceDirs)
    for (const dir of workDirs.value) {
      const files = await invoke<{ path: string; is_dir: boolean }[]>('scan_directory', { path: dir.path })
      paths.push(...files.filter(f => !f.is_dir).map(f => f.path))
    }

    const rule: RenameRule = {
      template_parts: templateParts.value.map(p => ({
        part_type: p.type,
        value: p.value,
      })),
      time_source: timeSource.value,
      start_index: startIndex.value,
    }
    logOptions = {
      timeSource: timeSource.value,
      template: templateParts.value.map(p => p.label).join(''),
      startIndex: startIndex.value,
      sourcePaths: paths,
      targetDir: outputDir.value,
    }
    return invoke<RenameResult[]>('batch_rename_async', {
      paths,
      targetDir: outputDir.value,
      rule
    })
  }, {
    onSuccess: async (res) => {
      results.value = res
      if (logOptions) await logRenameResults(res, logOptions)
      if (res.length > 0) {
        const success = res.filter(r => r.success).length
        const fail = res.filter(r => !r.success).length
        if (fail === 0) {
          ElNotification({ type: 'success', title: t('rename.notif.successTitle'), message: t('rename.allSuccess', { n: success }) })
        } else {
          ElNotification({ type: 'warning', title: t('rename.notif.warningTitle'), message: t('rename.partialSuccess', { success, fail }) })
        }
      } else {
        ElNotification({ type: 'info', title: t('rename.notif.infoTitle'), message: t('rename.noFiles') })
      }
    },
    onCancelled: async () => {
      await logCancelledOperation('rename', paths.join(', '), t('log.sourceFileCount', { n: paths.length }))
      ElNotification({ type: 'info', title: t('rename.notif.infoTitle'), message: t('rename.cancelled') })
    },
    onError: (errMsg) => {
      ElNotification({ type: 'error', title: t('rename.notif.errorTitle'), message: t('rename.failed', { msg: errMsg }) })
    },
  })
}
</script>

<style scoped>
/* Page-specific overrides (shared styles in components.css) */
.tag-grid {
  margin-bottom: 12px;
}

.preview-text {
  color: var(--primary);
}

.ext-hint {
  color: var(--text-muted);
  font-size: 13px;
}

.result-name {
  max-width: 200px;
}

.tag-chip:focus-visible,
.sep-chip:focus-visible,
.clickable:focus-visible {
  outline: 2px solid var(--primary);
  outline-offset: 2px;
}
</style>
