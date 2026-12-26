<template>
  <div class="page-container">
    <div class="page-header">
      <h2>{{ t('fixDate.title') }}</h2>
      <p class="desc">{{ t('fixDate.desc') }}</p>
    </div>
      <div class="config-panel">
        <div class="config-item">
          <label>{{ t('fixDate.sourceLabel') }}</label>
          <el-select v-model="dateSource" :placeholder="t('fixDate.sourcePlaceholder')" class="form-control">
            <el-option :label="t('fixDate.sourceFilename')" value="filename" />
            <el-option :label="t('fixDate.sourceSpecified')" value="specified" />
          </el-select>
          <span class="hint" v-if="dateSource === 'filename'">{{ t('fixDate.hintFilename') }}</span>
          <span class="hint" v-else>{{ t('fixDate.hintSpecified') }}</span>
        </div>
        <div class="config-item" v-if="dateSource === 'specified'">
          <label>{{ t('fixDate.timeLabel') }}</label>
          <el-date-picker v-model="specifiedTime" type="datetime" :placeholder="t('fixDate.timePlaceholder')"
            format="YYYY-MM-DD HH:mm:ss" value-format="YYYY:MM:DD HH:mm:ss" class="form-control" />
        </div>
      </div>

      <ProgressPanel
        v-if="processing"
        :title="t('fixDate.progressTitle')"
        :percentage="progress.percentage"
        :stats="[
          { text: t('photos.common.total', { n: progress.total }) },
          { text: t('photos.common.processed', { n: progress.processed }) },
        ]"
        :current-item="progress.current_item"
        :current-label="t('photos.common.current')"
      />

      <div class="action-bar">
        <span v-if="workDirs.length === 0 && !processing" class="action-hint">{{ t('photos.common.selectDirsHint') }}</span>
        <el-button v-if="!processing" type="primary" :disabled="workDirs.length === 0 || isProcessing" @click="startFix">
          {{ t('fixDate.start') }}
        </el-button>
        <el-button v-else type="danger" @click="stopFix">
          {{ t('fixDate.stop') }}
        </el-button>
      </div>

      <div class="result-panel" v-if="results.length > 0">
        <div class="result-header">
          <span class="result-title">{{ t('fixDate.resultTitle') }}</span>
          <span class="result-stats">
            {{ t('photos.common.resultStats', { s: successCount, f: failCount }) }}
          </span>
        </div>
        <div class="result-section" v-if="failResults.length > 0">
          <div class="section-label fail-label">
            <el-icon>
              <CircleCloseFilled />
            </el-icon>
            <span>{{ t('photos.common.failedCount', { n: failCount }) }}</span>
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
            <span>{{ t('photos.common.successCount', { n: successCount }) }}</span>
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
                getFileName(result.target_path) }}</span>
            </div>
          </div>
        </div>
      </div>
  </div>
</template>

<script setup lang="ts">
import { ref, inject, type Ref } from 'vue'
import { ElNotification, ElMessageBox } from 'element-plus'
import { invoke } from '@tauri-apps/api/core'
import { SuccessFilled, CircleCloseFilled } from '@element-plus/icons-vue'
import { t } from '@/i18n'
import { useFileOps } from '@/composables/useFileOps'
import { useOperationResults } from '@/composables/useOperationResults'
import { useLog } from '@/composables/useLog'
import { useBatchTask } from '@/composables/useBatchTask'
import { toMessage } from '@/utils/toMessage'
import ProgressPanel from '@/components/ProgressPanel.vue'
import { TASK_EVENT, TASK_SCOPE } from '@/constants/tasks'
import type { WorkDirectory, ImageProcessResult, TaskProgress } from '@/types'

const workDirs = inject<Ref<WorkDirectory[]>>('workDirs')!
const outputDir = inject<Ref<string>>('outputDir')!
const isProcessing = inject<Ref<boolean>>('isProcessing')!

const { getFileName, openFile, collectJpgPaths } = useFileOps()
const { logImageProcessResults, logCancelledOperation, logOperationStart, logDirectoryOperation } = useLog()

const dateSource = ref('filename')
const specifiedTime = ref('')
const results = ref<ImageProcessResult[]>([])
const { running: processing, progress, run, cancel } = useBatchTask<TaskProgress>({
  scope: TASK_SCOPE.fixDate,
  event: TASK_EVENT.fixDateProgress,
  initialProgress: () => ({ total: 0, processed: 0, current_item: undefined, percentage: 0 }),
})

const { successCount, failCount, successResults, failResults } = useOperationResults(results)

async function stopFix() {
  await cancel({
    title: t('photos.common.tip'),
    message: t('fixDate.stopInProgress'),
    errorTitle: t('photos.common.error'),
    failed: (e) => t('photos.common.stopFailed', { e: toMessage(e) }),
  })
}

async function startFix() {
  if (workDirs.value.length === 0) {
    ElNotification({ type: 'warning', title: t('photos.common.warning'), message: t('photos.common.selectDirs') })
    return
  }
  if (!outputDir.value) {
    ElNotification({ type: 'warning', title: t('photos.common.warning'), message: t('photos.common.selectOutput') })
    return
  }
  if (dateSource.value === 'specified' && !specifiedTime.value) {
    ElNotification({ type: 'warning', title: t('photos.common.warning'), message: t('fixDate.selectTime') })
    return
  }

  try {
    await ElMessageBox.confirm(t('fixDate.confirm.message'), t('fixDate.confirm.title'), {
      type: 'warning',
      confirmButtonText: t('common.confirm'),
      cancelButtonText: t('common.cancel'),
    })
  } catch {
    return
  }

  results.value = []
  const paths: string[] = []

  await run(async () => {
    const sourceDirs = workDirs.value.map(d => d.path)
    await logDirectoryOperation('修复拍摄时间', sourceDirs)
    for (const dir of workDirs.value) {
      const files = await invoke<{ path: string }[]>('scan_directory', { path: dir.path })
      paths.push(...collectJpgPaths(files))
    }

    if (paths.length === 0) return null

    await logOperationStart(t('fixDate.log.fix'), {
      [t('log.field.timeSource')]: dateSource.value === 'specified' ? `指定时间 ${specifiedTime.value}` : t('fixDate.sourceFilename'),
      [t('log.field.outputDir')]: outputDir.value,
      [t('log.field.fileCount')]: paths.length,
    })

    return await invoke<ImageProcessResult[]>('fix_date_taken_async', {
      paths,
      targetDir: outputDir.value,
      dateSource: dateSource.value,
      specifiedTime: dateSource.value === 'specified' ? specifiedTime.value : null
    })
  }, {
    onSuccess: async (res) => {
      if (!res) {
        ElNotification({ type: 'info', title: t('photos.common.tip'), message: t('photos.common.noJpg') })
        return
      }
      results.value = res
      await logImageProcessResults('fix_date', res, {
        params: {
          [t('log.field.timeSource')]: dateSource.value === 'specified' ? `指定时间 ${specifiedTime.value}` : t('fixDate.sourceFilename'),
          [t('log.field.outputDir')]: outputDir.value,
        },
        targetDir: outputDir.value,
      })
      const success = res.filter(r => r.success).length
      const fail = res.filter(r => !r.success).length
      if (fail === 0) {
        ElNotification({ type: 'success', title: t('photos.common.success'), message: t('fixDate.doneAll', { n: success }) })
      } else {
        ElNotification({ type: 'warning', title: t('photos.common.warning'), message: t('fixDate.donePartial', { s: success, f: fail }) })
      }
    },
    onCancelled: async () => {
      await logCancelledOperation('fix_date', paths.join(', '), t('log.sourceFileCount', { n: paths.length }))
      ElNotification({ type: 'info', title: t('photos.common.tip'), message: t('fixDate.cancelled') })
    },
    onError: (errMsg) => {
      ElNotification({ type: 'error', title: t('photos.common.error'), message: t('fixDate.failed', { e: errMsg }) })
    },
  })
}
</script>

<style scoped>
/* Page-specific overrides (shared styles in components.css) */
.result-name {
  max-width: 260px;
}
.clickable:focus-visible {
  outline: 2px solid var(--primary);
  outline-offset: 2px;
}
</style>
