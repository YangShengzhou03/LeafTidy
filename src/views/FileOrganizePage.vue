<template>
  <div class="page-container">
    <div class="page-header">
      <h2>{{ t('organize.title') }}</h2>
      <p class="desc">{{ t('organize.desc') }}</p>
    </div>
      <div class="config-panel">
        <div class="config-item">
          <label>{{ t('organize.timeSourceLabel') }}</label>
          <el-select v-model="timeSource" :placeholder="t('organize.timeSourcePlaceholder')" class="form-control">
            <el-option :label="t('organize.timeSource.modified')" value="modified" />
            <el-option :label="t('organize.timeSource.created')" value="created" />
            <el-option :label="t('organize.timeSource.taken')" value="taken" />
          </el-select>
          <span class="hint">{{ t('organize.timeSourceHint') }}</span>
        </div>
        <div class="config-item">
          <label>{{ t('organize.tagsLabel') }}</label>
          <div class="tag-selector">
            <div class="tag-grid">
              <div v-for="tag in availableTags" :key="tag.value" class="tag-chip" role="button" tabindex="0"
                @click="addTag(tag.value)" @keydown.enter.prevent="addTag(tag.value)"
                @keydown.space.prevent="addTag(tag.value)">
                <el-icon>
                  <component :is="tag.icon" />
                </el-icon>
                <span>{{ tag.label }}</span>
              </div>
              <div class="tag-chip" role="button" tabindex="0" @click="addCustom"
                @keydown.enter.prevent="addCustom" @keydown.space.prevent="addCustom">
                <el-icon>
                  <EditPen />
                </el-icon>
                <span>{{ t('organize.custom') }}</span>
              </div>
            </div>
          </div>
        </div>
        <div class="config-item" v-if="selectedParts.length > 0">
          <label>{{ t('organize.folderLevelsLabel') }}</label>
          <div class="path-builder">
            <div class="path-segments">
              <el-tag v-for="(part, index) in selectedParts" :key="index" type="primary" effect="dark" closable
                @close="removePart(index)">
                {{ getPartLabel(part) }}
              </el-tag>
            </div>
            <div class="path-preview">
              <el-icon>
                <FolderOpened />
              </el-icon>
              <span class="preview-text">{{ previewPath }}</span>
            </div>
          </div>
        </div>
      </div>

      <!-- 进度显示区域 -->
      <ProgressPanel
        v-if="organizing"
        :title="t('organize.progress.title')"
        :percentage="progress.percentage"
        :stats="[
          { text: t('organize.progress.total', { n: progress.total }) },
          { text: t('organize.progress.processed', { n: progress.processed }) },
          { text: t('organize.progress.success', { n: progress.success_count }), type: 'success' },
          { text: t('organize.progress.fail', { n: progress.fail_count }), type: 'danger' },
        ]"
        :current-item="progress.current_file"
        :current-label="t('organize.progress.current')"
      />

      <div class="action-bar">
        <el-button v-if="!organizing" type="primary" @click="startOrganize" :disabled="!canOrganize || isProcessing">
          {{ t('organize.action.start') }}
        </el-button>
        <el-button v-else type="danger" @click="stopOrganize">
          {{ t('organize.action.stop') }}
        </el-button>
      </div>
      <div class="result-panel" v-if="results.length > 0">
        <div class="result-header">
          <span class="result-title">{{ t('organize.result.title') }}</span>
          <span class="result-stats">
            {{ t('organize.result.stats', { success: successCount, fail: failCount }) }}
          </span>
        </div>
        <!-- 失败结果 -->
        <div class="result-section" v-if="failResults.length > 0">
          <div class="section-label fail-label">
            <el-icon>
              <CircleCloseFilled />
            </el-icon>
            <span>{{ t('organize.result.failCount', { n: failCount }) }}</span>
          </div>
          <div class="result-list">
            <div v-for="result in failResults" :key="result.source_path" class="result-item error">
              <el-icon>
                <CircleCloseFilled />
              </el-icon>
              <span class="result-name clickable" role="button" tabindex="0" @click="openFile(result.source_path)"
                @keydown.enter.prevent="openFile(result.source_path)"
                @keydown.space.prevent="openFile(result.source_path)" :title="result.source_path">{{
                getFileName(result.source_path) }}</span>
              <span class="result-error-inline">{{ result.error }}</span>
            </div>
          </div>
        </div>
        <!-- 成功结果 -->
        <div class="result-section" v-if="successResults.length > 0">
          <div class="section-label success-label">
            <el-icon>
              <SuccessFilled />
            </el-icon>
            <span>{{ t('organize.result.successCount', { n: successCount }) }}</span>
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
                getRelativePath(result.target_path, outputDir) }}</span>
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
import { FolderOpened, SuccessFilled, CircleCloseFilled, Calendar, Clock, MapLocation, Camera, VideoCamera, Files, Coin, Location, Document, EditPen } from '@element-plus/icons-vue'
import { validateNameSegment } from '@/utils/filename'
import { useFileOps } from '@/composables/useFileOps'
import { useOperationResults } from '@/composables/useOperationResults'
import ProgressPanel from '@/components/ProgressPanel.vue'
import { useLog, type OrganizeLogOptions } from '@/composables/useLog'
import { useBatchTask } from '@/composables/useBatchTask'
import { toMessage } from '@/utils/toMessage'
import { TASK_EVENT, TASK_SCOPE } from '@/constants/tasks'
import { t } from '@/i18n'
import type { WorkDirectory, OrganizeResult, OrganizeProgress } from '@/types'

const workDirs = inject<Ref<WorkDirectory[]>>('workDirs')!
const outputDir = inject<Ref<string>>('outputDir')!
const isProcessing = inject<Ref<boolean>>('isProcessing')!

const { getFileName, openFile, getRelativePath } = useFileOps()
const { logOrganizeResults, logCancelledOperation, logDirectoryOperation } = useLog()

interface OrganizePart {
  type: 'tag' | 'literal'
  value: string
}

const selectedParts = ref<OrganizePart[]>([])
const timeSource = ref<string>('modified')
const results = ref<OrganizeResult[]>([])
const { running: organizing, progress, run, cancel } = useBatchTask<OrganizeProgress>({
  scope: TASK_SCOPE.organize,
  event: TASK_EVENT.organizeProgress,
  initialProgress: () => ({
    total: 0,
    processed: 0,
    success_count: 0,
    fail_count: 0,
    current_file: undefined,
    percentage: 0
  }),
})

const STORAGE_KEY = 'leaf-tidy-organize-state'

function loadState() {
  try {
    const saved = localStorage.getItem(STORAGE_KEY)
    if (saved) {
      const state = JSON.parse(saved)
      // 旧版本存的是字符串数组，迁移为带类型的 parts
      if (state.parts) selectedParts.value = state.parts
      else if (state.selectedTags) selectedParts.value = state.selectedTags.map((v: string) => ({ type: 'tag' as const, value: v }))
      if (state.timeSource) timeSource.value = state.timeSource
    }
  } catch {
    // 状态加载失败时使用默认值
  }
}

function saveState() {
  try {
    localStorage.setItem(STORAGE_KEY, JSON.stringify({
      parts: selectedParts.value,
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
watch([selectedParts, timeSource], () => saveState(), { deep: true })

onUnmounted(() => {
  saveState()
})

const availableTags = computed(() => [
  { value: 'type', label: t('organize.tag.type'), icon: Document },
  { value: 'year', label: t('organize.tag.year'), icon: Calendar },
  { value: 'month', label: t('organize.tag.month'), icon: Clock },
  { value: 'day', label: t('organize.tag.day'), icon: Calendar },
  { value: 'date', label: t('organize.tag.date'), icon: Calendar },
  { value: 'province', label: t('organize.tag.province'), icon: MapLocation },
  { value: 'city', label: t('organize.tag.city'), icon: Location },
  { value: 'district', label: t('organize.tag.district'), icon: Location },
  { value: 'place', label: t('organize.tag.place'), icon: Location },
  { value: 'make', label: t('organize.tag.make'), icon: Camera },
  { value: 'model', label: t('organize.tag.model'), icon: VideoCamera },
  { value: 'ext', label: t('organize.tag.ext'), icon: Files },
  { value: 'size', label: t('organize.tag.size'), icon: Coin },
])

function getPartLabel(part: OrganizePart): string {
  if (part.type === 'literal') return part.value
  const tag = availableTags.value.find(item => item.value === part.value)
  return tag ? tag.label : part.value
}

function addTag(value: string) {
  if (!selectedParts.value.some(p => p.type === 'tag' && p.value === value)) {
    selectedParts.value.push({ type: 'tag', value })
  }
}

async function addCustom() {
  try {
    const { value } = await ElMessageBox.prompt(t('organize.customPlaceholder'), t('organize.customTitle'), {
      confirmButtonText: t('common.confirm'),
      cancelButtonText: t('common.cancel'),
      inputValidator: (v: string) => {
        const err = validateNameSegment(v)
        return !err || t(`common.nameError.${err}`)
      },
    })
    const text = value.trim()
    if (text) selectedParts.value.push({ type: 'literal', value: text })
  } catch {
    // 用户取消输入
  }
}

function removePart(index: number) {
  selectedParts.value.splice(index, 1)
}

const previewPath = computed(() => {
  const examples: Record<string, string> = {
    type: t('organize.example.type'),
    year: '2024',
    month: '01',
    day: '15',
    date: '2024-01-15',
    province: t('organize.example.province'),
    city: t('organize.example.city'),
    district: t('organize.example.district'),
    place: t('organize.example.place'),
    make: 'Canon',
    model: 'EOS_R5',
    ext: 'jpg',
    size: '1-10MB',
  }
  return selectedParts.value.map(part => {
    if (part.type === 'literal') return part.value
    return examples[part.value] || part.value
  }).join('/')
})

const canOrganize = computed(() => {
  return selectedParts.value.length > 0 && workDirs.value.length > 0 && outputDir.value
})

const { successCount, failCount, successResults, failResults } = useOperationResults(results)

async function stopOrganize() {
  await cancel({
    title: t('organize.tipTitle'),
    message: t('organize.notify.stopping'),
    errorTitle: t('organize.errorTitle'),
    failed: (e) => t('organize.notify.stopFailed', { msg: toMessage(e) }),
  })
}

async function startOrganize() {
  if (!canOrganize.value) {
    ElNotification({ type: 'warning', title: t('organize.warnTitle'), message: t('organize.notify.missingConfig') })
    return
  }

  try {
    await ElMessageBox.confirm(t('organize.confirm.message'), t('organize.confirm.title'), {
      type: 'warning',
      confirmButtonText: t('common.confirm'),
      cancelButtonText: t('common.cancel'),
    })
  } catch {
    return
  }

  results.value = []
  const sourceDirs = workDirs.value.map(d => d.path)
  const logOptions: OrganizeLogOptions = {
    timeSource: timeSource.value,
    tags: selectedParts.value.map(p => p.value),
    sourceDirs,
    targetDir: outputDir.value,
  }

  await run(async () => {
    await logDirectoryOperation('文件整理', sourceDirs, { 目标目录: outputDir.value })
    return invoke<OrganizeResult[]>('organize_files_async', {
      sourceDirs,
      targetDir: outputDir.value,
      rule: {
        parts: selectedParts.value.map(p => ({ part_type: p.type, value: p.value })),
        time_source: timeSource.value,
      },
    })
  }, {
    onSuccess: async (res) => {
      results.value = res
      await logOrganizeResults(res, logOptions)
      if (res.length > 0) {
        const success = res.filter(r => r.success).length
        const fail = res.filter(r => !r.success).length
        if (fail === 0) {
          ElNotification({ type: 'success', title: t('organize.successTitle'), message: t('organize.notify.doneAll', { n: success }) })
        } else {
          ElNotification({ type: 'warning', title: t('organize.warnTitle'), message: t('organize.notify.donePartial', { success, fail }) })
        }
      } else {
        ElNotification({ type: 'info', title: t('organize.tipTitle'), message: t('organize.notify.noFiles') })
      }
    },
    onCancelled: async () => {
      const sourceDirsStr = sourceDirs.join(', ')
      await logCancelledOperation('organize', sourceDirsStr, `源目录: ${sourceDirsStr}`)
      ElNotification({ type: 'info', title: t('organize.tipTitle'), message: t('organize.notify.cancelled') })
    },
    onError: (errMsg) => {
      ElNotification({ type: 'error', title: t('organize.errorTitle'), message: t('organize.notify.failed', { msg: errMsg }) })
    },
  })
}
</script>

<style scoped>
/* Page-specific overrides (shared styles in components.css) */
.result-name {
  max-width: 200px;
}

.tag-chip:focus-visible,
.clickable:focus-visible {
  outline: 2px solid var(--primary);
  outline-offset: 2px;
}
</style>