<template>
  <div class="page-container">
    <div class="page-header">
      <h2>{{ t('lq.title') }}</h2>
      <p class="desc">{{ t('lq.desc') }}</p>
    </div>
    <div class="page-content">
      <div class="config-panel">
        <!-- 检测类型复选框组 -->
        <div class="config-item detection-types">
          <label>{{ t('lq.detectTypes') }}</label>
          <el-checkbox-group v-model="detectTypes" :disabled="scanning || deleting">
            <el-checkbox value="blur">
              <span class="checkbox-label">{{ t('lq.typeBlur') }}</span>
              <span class="checkbox-desc">{{ t('lq.typeBlurDesc') }}</span>
            </el-checkbox>
            <el-checkbox value="small">
              <span class="checkbox-label">{{ t('lq.typeSmall') }}</span>
              <span class="checkbox-desc">{{ t('lq.typeSmallDesc') }}</span>
            </el-checkbox>
            <el-checkbox value="screenshot">
              <span class="checkbox-label">{{ t('lq.typeScreenshot') }}</span>
              <span class="checkbox-desc">{{ t('lq.typeScreenshotDesc') }}</span>
            </el-checkbox>
          </el-checkbox-group>
        </div>

        <!-- 阈值设置行 -->
        <div class="config-row">
          <!-- 模糊阈值（仅勾选模糊时显示） -->
          <div class="config-item field-row" v-if="detectTypes.includes('blur')">
            <span class="field-label">{{ t('lq.blurThreshold') }}</span>
            <el-select v-model="blurThreshold" :disabled="scanning || deleting" class="form-control">
              <el-option
                v-for="opt in BLUR_THRESHOLD_OPTIONS"
                :key="opt.value"
                :value="opt.value"
                :label="`${t(opt.labelKey)}`"
              />
            </el-select>
          </div>

          <!-- 最小尺寸（仅勾选小尺寸时显示） -->
          <div class="config-item field-row" v-if="detectTypes.includes('small')">
            <span class="field-label">{{ t('lq.minDimension') }}</span>
            <el-select v-model="minDimension" :disabled="scanning || deleting" class="form-control">
              <el-option
                v-for="opt in MIN_DIMENSION_OPTIONS"
                :key="opt.value"
                :value="opt.value"
                :label="opt.label"
              />
            </el-select>
          </div>
        </div>
      </div>

      <!-- 扫描进度 -->
      <ProgressPanel
        v-if="scanning"
        :title="t('lq.scanning')"
        :percentage="scanProgress.percentage"
        :stats="[
          { text: `${t('lq.total')} ${scanProgress.total}` },
          { text: `${t('lq.scanned')} ${scanProgress.processed}` },
        ]"
        :current-item="scanProgress.current_item"
        :current-label="t('lq.current')"
      />

      <!-- 删除进度 -->
      <ProgressPanel
        v-if="deleting"
        :title="t('lq.deleting')"
        :percentage="deleteProgress.percentage"
        :stats="[
          { text: `${t('lq.total')} ${deleteProgress.total}` },
          { text: `${t('lq.deleted')} ${deleteProgress.processed}` },
        ]"
      />

      <div class="action-bar">
        <el-button v-if="!scanning && !deleting" type="primary"
          :disabled="workDirs.length === 0 || isProcessing || detectTypes.length === 0" @click="startScan">
          {{ scanned ? t('lq.reScan') : t('lq.startScan') }}
        </el-button>
        <el-button v-if="scanning || deleting" type="danger" @click="stopOperation">
          {{ scanning ? t('lq.stopScan') : t('lq.stopDelete') }}
        </el-button>
      </div>

      <!-- 扫描中：实时展示已发现的低质图片 -->
      <div class="result-panel live-results" v-if="scanning && liveResults.length > 0">
        <div class="result-header">
          <span class="result-title">{{ t('lq.resultTitle') }}</span>
          <span class="result-stats scanning-stats">
            {{ t('lq.liveFound', { n: liveResults.length }) }}
          </span>
        </div>
        <ImageSelectGrid v-model="selectedImages" :items="liveResults" @open="openFile" />
      </div>

      <div class="result-panel" v-if="!scanning && scanResult && scanResult.images.length > 0">
        <div class="result-header">
          <span class="result-title">{{ t('lq.resultTitle') }}</span>
          <span class="result-stats">
            {{ t('lq.resultStats', { n: scanResult.images.length, total: scanResult.total_scanned }) }}
          </span>
        </div>

        <div class="selection-bar">
          <el-button link type="primary" @click="toggleSelectAll">
            {{ allSelected ? t('lq.clearSelection') : t('lq.selectAll') }}
          </el-button>
        </div>

        <ImageSelectGrid v-model="selectedImages" :items="scanResult.images" @open="openFile" />

        <div class="batch-action" v-if="selectedImages.length > 0">
          <el-button type="danger" :disabled="deleting" @click="deleteSelected">
            {{ t('lq.deleteSelected', { n: selectedImages.length }) }}
          </el-button>
        </div>
      </div>

      <div class="result-panel" v-if="!scanning && scanResult && scanResult.images.length === 0 && scanned">
        <div class="empty-result">{{ t('lq.nothingFound') }}</div>
      </div>
    </div>
  </div>
</template>

<script setup lang="ts">
import { ref, computed, inject, type Ref } from 'vue'
import { ElNotification, ElMessageBox } from 'element-plus'
import { invoke } from '@tauri-apps/api/core'
import { t } from '@/i18n'
import ImageSelectGrid from '@/components/ImageSelectGrid.vue'
import ProgressPanel from '@/components/ProgressPanel.vue'
import { useFileOps } from '@/composables/useFileOps'
import { useLog, type FileResult } from '@/composables/useLog'
import { useBatchTask } from '@/composables/useBatchTask'
import { useProgressListener } from '@/composables/useProgressListener'
import { toMessage } from '@/utils/toMessage'
import { TASK_EVENT, TASK_SCOPE } from '@/constants/tasks'
import type { WorkDirectory, LowQualityImage, LowQualityScanResult, BatchOperationResult, TaskProgress } from '@/types'

const workDirs = inject<Ref<WorkDirectory[]>>('workDirs')!
const isProcessing = inject<Ref<boolean>>('isProcessing')!

const { openFile } = useFileOps()
const { logLowQualityResults, logCancelledOperation, logOperationStart, logEvent, logDirectoryOperation } = useLog()

const detectTypes = ref<string[]>(['blur'])
const blurThreshold = ref<number>(150)
const minDimension = ref<number>(400)

// 模糊阈值预设（方差阈值：低于此值判定为模糊）
const BLUR_THRESHOLD_OPTIONS = [
  { value: 80, labelKey: 'lq.thresholdGentle' },
  { value: 150, labelKey: 'lq.thresholdStandard' },
  { value: 300, labelKey: 'lq.thresholdStrict' },
]

// 最小尺寸预设（宽或高低于此值判定为尺寸过低）
const MIN_DIMENSION_OPTIONS = [
  { value: 200, label: '200px' },
  { value: 400, label: '400px' },
  { value: 800, label: '800px' },
  { value: 1080, label: '1080px' },
]
const scanResult = ref<LowQualityScanResult | null>(null)
const liveResults = ref<LowQualityImage[]>([])
const selectedImages = ref<string[]>([])
const scanned = ref(false)

const { running: scanning, progress: scanProgress, run: runScan, cancel } = useBatchTask<TaskProgress>({
  scope: TASK_SCOPE.cleanup,
  event: TASK_EVENT.cleanupScanProgress,
  initialProgress: () => ({ total: 0, processed: 0, current_item: undefined, percentage: 0 }),
})

const { running: deleting, progress: deleteProgress, run: runDelete, cancel: cancelDelete } = useBatchTask<TaskProgress>({
  scope: TASK_SCOPE.cleanupDelete,
  event: TASK_EVENT.cleanupDeleteProgress,
  initialProgress: () => ({ total: selectedImages.value.length, processed: 0, current_item: undefined, percentage: 0 }),
})

useProgressListener<LowQualityImage>(TASK_EVENT.cleanupScanResult, (img) => {
  liveResults.value.push(img)
  // 实时预览只保留最近若干条，避免大图库下 DOM 与观察器无界增长
  if (liveResults.value.length > 200) {
    liveResults.value.splice(0, liveResults.value.length - 200)
  }
})

const allSelected = computed(() => {
  return scanResult.value
    ? selectedImages.value.length === scanResult.value.images.length
    : false
})

function toggleSelectAll() {
  if (allSelected.value) {
    selectedImages.value = []
  } else {
    selectedImages.value = scanResult.value?.images.map(img => img.path) ?? []
  }
}

async function stopOperation() {
  // 删除与扫描是两个独立任务作用域，需按当前状态取消对应那个，否则删除停不下来
  const stop = deleting.value ? cancelDelete : cancel
  await stop({
    title: t('lq.tip'),
    message: t('lq.stopping'),
    errorTitle: t('lq.error'),
    failed: (e) => t('lq.stopFailed', { e: toMessage(e) }),
  })
}

async function startScan() {
  if (workDirs.value.length === 0) {
    ElNotification({ type: 'warning', title: t('lq.warning'), message: t('lq.selectDirFirst') })
    return
  }
  if (detectTypes.value.length === 0) {
    ElNotification({ type: 'warning', title: t('lq.warning'), message: t('lq.selectTypeFirst') })
    return
  }

  scanResult.value = null
  liveResults.value = []
  selectedImages.value = []
  scanned.value = false

  const paths = workDirs.value.map(d => d.path)

  const typeLabels: Record<string, string> = {
    blur: t('lq.typeBlur'),
    small: t('lq.typeSmall'),
    screenshot: t('lq.typeScreenshot'),
  }
  const typeNames = detectTypes.value.map(v => typeLabels[v] || v).join(', ')

  await runScan(async () => {
    await logDirectoryOperation('扫描低质图片', paths, { 检测类型: typeNames })
    await logOperationStart(t('lq.log.scan'), {
      [t('log.field.detectType')]: typeNames,
      [t('log.field.blurThreshold')]: blurThreshold.value,
      [t('log.field.minSize')]: minDimension.value,
      [t('log.field.scanDir')]: paths.join(', '),
    })

    return await invoke<LowQualityScanResult>('scan_low_quality_images_async', {
      paths,
      detectTypes: detectTypes.value,
      varianceThreshold: blurThreshold.value,
      minDimension: minDimension.value,
    })
  }, {
    onSuccess: async (res) => {
      scanResult.value = res
      scanned.value = true

      if (res.images.length === 0) {
        await logEvent(t('log.scanCompleteNone', { n: res.total_scanned }))
        ElNotification({ type: 'success', title: t('lq.success'), message: t('lq.nothingFound') })
      } else {
        await logEvent(t('log.scanCompleteFound', { n: res.images.length }))
        ElNotification({ type: 'success', title: t('lq.success'), message: t('lq.foundCount', { n: res.images.length }) })
      }
    },
    onCancelled: async () => {
      await logCancelledOperation('lowquality', paths.join(', '), `${t('lq.log.scan')} - ${t('common.cancel')}`)
      ElNotification({ type: 'info', title: t('lq.tip'), message: t('lq.scanCancelled') })
    },
    onError: (errMsg) => {
      ElNotification({ type: 'error', title: t('lq.error'), message: t('lq.scanFailed', { e: errMsg }) })
    },
  })
}

async function deleteSelected() {
  if (selectedImages.value.length === 0) return

  // 确认对话框
  try {
    await ElMessageBox.confirm(
      t('lq.confirmDeleteSelected', { n: selectedImages.value.length }),
      t('lq.tip'),
      {
        confirmButtonText: t('common.confirm'),
        cancelButtonText: t('common.cancel'),
        type: 'warning',
      },
    )
  } catch {
    return
  }

  const files = [...selectedImages.value]

  await runDelete(async () => {
    return await invoke<BatchOperationResult>('delete_low_quality_images_async', { files })
  }, {
    onSuccess: async (res) => {
      const results: FileResult[] = res.results.map(r => ({
        source_path: r.source_path || '',
        success: r.success,
        error: r.error,
      }))
      await logLowQualityResults(results)

      if (res.fail_count === 0) {
        ElNotification({ type: 'success', title: t('lq.success'), message: t('lq.deletedCount', { n: res.success_count }) })
      } else {
        ElNotification({ type: 'warning', title: t('lq.warning'), message: t('lq.deleteFailCount', { n: res.fail_count }) })
      }

      // 只从结果中移除真正删除成功的图片，避免删除后自动全量重扫
      const removed = new Set(results.filter(r => r.success).map(r => r.source_path))
      if (scanResult.value) {
        scanResult.value = {
          ...scanResult.value,
          images: scanResult.value.images.filter(img => !removed.has(img.path)),
        }
      }
      selectedImages.value = selectedImages.value.filter(p => !removed.has(p))
    },
    onCancelled: async () => {
      await logCancelledOperation('lowquality', files.join(', '), `${t('lq.log.delete')} - ${t('common.cancel')}`)
      ElNotification({ type: 'info', title: t('lq.tip'), message: t('lq.deleteCancelled') })
    },
    onError: (errMsg) => {
      ElNotification({ type: 'error', title: t('lq.error'), message: t('lq.deleteFailed', { e: errMsg }) })
    },
  })
}
</script>

<style scoped>
/* Page-specific overrides (shared styles in components.css) */
.config-item label {
  margin-bottom: 8px;
  display: block;
}

.detection-types {
  margin-bottom: 4px;
}

.checkbox-label {
  font-size: 13px;
  font-weight: 500;
  color: var(--text);
  margin-right: 4px;
}

.checkbox-desc {
  font-size: 11px;
  color: var(--text-muted);
}

.selection-bar {
  display: flex;
  justify-content: flex-end;
  margin-bottom: 12px;
}

.batch-action {
  display: flex;
  justify-content: flex-end;
  margin-top: 16px;
  padding-top: 16px;
  border-top: 1px solid var(--panel-2);
}
</style>
