<template>
  <div class="page-container">
    <div class="page-header">
      <h2>{{ t('dup.title') }}</h2>
      <p class="desc">{{ t('dup.desc') }}</p>
    </div>
    <div class="page-content">
      <div class="config-panel">
        <div class="config-item">
          <label>{{ t('dup.detectMode') }}</label>
          <div class="option-grid">
            <div v-for="opt in detectOptions" :key="opt.value" class="option-chip"
              :class="{ active: detectMode === opt.value }" @click="detectMode = opt.value">
              <el-icon>
                <component :is="opt.icon" />
              </el-icon>
              <span class="option-name">{{ opt.label }}</span>
              <span class="option-desc">{{ opt.desc }}</span>
            </div>
          </div>
        </div>
        <div class="config-item">
          <label>{{ t('dup.handleMode') }}</label>
          <div class="option-grid">
            <div v-for="opt in handleOptions" :key="opt.value" class="option-chip"
              :class="{ active: handleMode === opt.value, danger: opt.danger }" @click="handleMode = opt.value">
              <el-icon>
                <component :is="opt.icon" />
              </el-icon>
              <span class="option-name">{{ opt.label }}</span>
            </div>
          </div>
          <div v-if="handleMode === 'move' && !outputDir" class="move-dir-warning">
            <el-icon>
              <Warning />
            </el-icon>
            <span>{{ t('dup.setOutDirFirst') }}</span>
          </div>
        </div>
      </div>

      <!-- 扫描进度 -->
      <ProgressPanel
        v-if="scanning"
        :title="t('dup.scanning')"
        :percentage="scanProgress.percentage"
        :stats="[
          { text: `${t('dup.total')} ${scanProgress.total}` },
          { text: `${t('dup.scanned')} ${scanProgress.processed}` },
        ]"
        :current-item="scanProgress.current_item"
        :current-label="t('dup.current')"
      />

      <!-- 清理进度 -->
      <ProgressPanel
        v-if="cleaning"
        :title="t('dup.cleaning')"
        :percentage="cleanProgress.percentage"
        :stats="[
          { text: `${t('dup.total')} ${cleanProgress.total}` },
          { text: `${t('dup.scanned')} ${cleanProgress.processed}` },
        ]"
        :current-item="cleanProgress.current_item"
        :current-label="t('dup.current')"
      />

      <div class="action-bar">
        <el-button v-if="cleaning" type="danger" @click="stopClean">
          {{ t('dup.stopClean') }}
        </el-button>
        <el-button v-if="!scanning && !cleaning" type="primary" :disabled="workDirs.length === 0 || isProcessing" @click="startScan">
          {{ scanResult ? t('dup.reScan') : t('dup.startScan') }}
        </el-button>
        <el-button v-if="scanning" type="danger" @click="stopScan">
          {{ t('dup.stopScan') }}
        </el-button>
        <el-button v-if="scanResult && scanResult.duplicate_groups.length > 0 && !scanning"
          @click="toggleSelectAllDuplicates">
          {{ selectedFiles.length > 0 ? t('dup.clearSelection') : t('dup.selectAll') }}
        </el-button>
        <el-button v-if="scanResult && scanResult.duplicate_groups.length > 0 && !scanning" type="danger"
          :disabled="selectedFiles.length === 0 || isProcessing" @click="confirmCleanSelected">
          {{ t('dup.cleanDup') }}
        </el-button>
        <span v-if="selectedFiles.length > 0" class="selected-info">{{ t('dup.selectedCount', { n: selectedFiles.length }) }}</span>
      </div>
      <div class="result-panel" v-if="scanResult">
        <div class="result-header">
          <span class="result-title">{{ t('dup.resultTitle') }}</span>
          <span class="result-stats">
            {{ t('dup.statScanned') }}<strong>{{ scanResult.total_files }}</strong>{{ t('dup.statFound') }}<strong>{{ scanResult.total_duplicates }}</strong>{{ t('dup.statWasted') }}<strong>{{ formatSize(scanResult.wasted_space) }}</strong>
          </span>
        </div>
        <div class="duplicate-groups" v-if="scanResult.duplicate_groups.length > 0">
          <div class="group-item" v-for="(group, index) in scanResult.duplicate_groups" :key="group.md5 || group.files[0]?.path || index">
            <div class="group-header">
              <div class="group-info">
                <span v-if="group.kind === 'similar'" class="group-md5">{{ t('dup.similarGroup') }}</span>
                <span v-else class="group-md5" :title="group.md5">MD5: {{ group.md5.slice(0, 16) }}</span>
                <span class="group-size">{{ formatSize(group.size) }}</span>
                <span class="group-count">{{ t('dup.fileCount', { n: group.files.length }) }}</span>
              </div>
              <div class="group-actions">
                <el-button type="primary" plain :disabled="isProcessing" @click="toggleSelectGroupDuplicates(group)">
                  {{ isGroupDupSelected(group) ? t('dup.clearSelection') : t('dup.selectDup') }}
                </el-button>
                <el-button plain :disabled="isProcessing" @click="toggleSelectGroupAll(group)">
                  {{ isGroupAllSelected(group) ? t('dup.clearGroupSel') : t('dup.selectAllGroup') }}
                </el-button>
                <el-button type="danger" :disabled="isProcessing" @click="confirmCleanGroup(group)">
                  {{ t('dup.cleanDup') }}
                </el-button>
              </div>
            </div>
            <div class="group-files">
              <div class="file-item" v-for="file in group.files" :key="file.path"
                :class="{ original: file.is_original }">
                <LazyThumb v-if="group.kind === 'similar'" :path="file.path" class="file-thumb">
                  <el-icon>
                    <Document />
                  </el-icon>
                </LazyThumb>
                <el-icon v-else-if="file.is_original" class="original-icon">
                  <Star />
                </el-icon>
                <el-icon v-else>
                  <Document />
                </el-icon>
                <div class="file-name-wrap">
                  <span class="file-name clickable" @click="openFile(file.path)" :title="file.path">{{ file.name }}</span>
                  <span class="file-tag original-tag" v-if="file.is_original && !selectedSet.has(file.path)">{{ group.kind === 'similar' ? t('dup.keepSharpest') : t('dup.keep') }}</span>
                </div>
                <span class="file-modified">{{ file.modified }}</span>
                <el-checkbox v-model="selectedFiles" :value="file.path" />
              </div>
            </div>
          </div>
        </div>
        <div class="empty-result" v-else>
          <el-icon class="empty-icon">
            <CircleCheck />
          </el-icon>
          <span>{{ t('dup.noDuplicates') }}</span>
        </div>
      </div>
    </div>
  </div>
</template>

<script setup lang="ts">
import { ref, computed, inject, type Ref } from 'vue'
import { ElMessageBox, ElNotification } from 'element-plus'
import { invoke } from '@tauri-apps/api/core'
import { Star, Document, CircleCheck, Warning, Search, ScaleToOriginal, Check, Picture, Delete, FolderOpened, Close } from '@element-plus/icons-vue'
import { t } from '@/i18n'
import LazyThumb from '@/components/LazyThumb.vue'
import ProgressPanel from '@/components/ProgressPanel.vue'
import { useFileOps } from '@/composables/useFileOps'
import { useLog, type FileResult } from '@/composables/useLog'
import { useBatchTask } from '@/composables/useBatchTask'
import { toMessage } from '@/utils/toMessage'
import { TASK_EVENT, TASK_SCOPE } from '@/constants/tasks'
import type { WorkDirectory, DuplicateScanResult, DuplicateGroup, BatchOperationResult, TaskProgress } from '@/types'

const workDirs = inject<Ref<WorkDirectory[]>>('workDirs')!
const outputDir = inject<Ref<string>>('outputDir')!
const isProcessing = inject<Ref<boolean>>('isProcessing')!

const { formatSize, openFile } = useFileOps()
const { logDuplicateCleanResults, logCancelledOperation, logOperationStart, logEvent, logDirectoryOperation } = useLog()

const detectMode = ref('both')
const handleMode = ref('trash')
const scanResult = ref<DuplicateScanResult | null>(null)
const selectedFiles = ref<string[]>([])
// 选中集合的 O(1) 视图，避免大列表下 includes 判断退化为 O(n²)
const selectedSet = computed(() => new Set(selectedFiles.value))

const { running: scanning, progress: scanProgress, run: runScan, cancel } = useBatchTask<TaskProgress>({
  scope: TASK_SCOPE.duplicate,
  event: TASK_EVENT.duplicateProgress,
  initialProgress: () => ({ total: 0, processed: 0, current_item: undefined, percentage: 0 }),
})

// 清理/移动与扫描分开作用域：点"终止清理"只取消删除任务，不会误伤扫描
const { running: cleaning, progress: cleanProgress, run: runClean, cancel: cancelClean } = useBatchTask<TaskProgress>({
  scope: [TASK_SCOPE.duplicateClean, TASK_SCOPE.move],
  event: [TASK_EVENT.duplicateCleanProgress, TASK_EVENT.moveProgress],
  initialProgress: () => ({ total: 0, processed: 0, current_item: undefined, percentage: 0 }),
})

const detectOptions = computed(() => [
  { value: 'md5', label: t('dup.optMd5'), desc: t('dup.optMd5Desc'), icon: Search },
  { value: 'size', label: t('dup.optSize'), desc: t('dup.optSizeDesc'), icon: ScaleToOriginal },
  { value: 'both', label: t('dup.optBoth'), desc: t('dup.optBothDesc'), icon: Check },
  { value: 'similar', label: t('dup.optSimilar'), desc: t('dup.optSimilarDesc'), icon: Picture },
])

const handleOptions = computed(() => [
  { value: 'trash', label: t('dup.optTrash'), icon: Delete },
  { value: 'move', label: t('dup.optMove'), icon: FolderOpened },
  { value: 'delete', label: t('dup.optDelete'), icon: Close, danger: true },
])

async function stopScan() {
  await cancel({
    title: t('dup.tip'),
    message: t('dup.stopping'),
    errorTitle: t('dup.error'),
    failed: (e) => t('dup.stopFailed', { e: toMessage(e) }),
  })
}

async function stopClean() {
  await cancelClean({
    title: t('dup.tip'),
    message: t('dup.cleanStopping'),
    errorTitle: t('dup.error'),
    failed: (e) => t('dup.stopFailed', { e: toMessage(e) }),
  })
}

/// 增量更新：从 scanResult 中移除已处理的文件，避免全量重扫。
function removeFromScanResult(paths: string[]) {
  if (!scanResult.value) return
  const removed = new Set(paths)
  const groups = scanResult.value.duplicate_groups
    .map(g => ({ ...g, files: g.files.filter(f => !removed.has(f.path)) }))
    .filter(g => g.files.length >= 2)
  const totalDuplicates = groups.reduce((n, g) => n + g.files.length - 1, 0)
  scanResult.value = {
    ...scanResult.value,
    duplicate_groups: groups,
    total_duplicates: totalDuplicates,
    // 相似照片组内大小可能不同，按每个副本的实际大小求和
    wasted_space: groups.reduce(
      (s, g) => s + g.files.filter(f => !f.is_original).reduce((a, f) => a + Number(f.size ?? 0), 0),
      0,
    ),
  }
  selectedFiles.value = selectedFiles.value.filter(p => !removed.has(p))
}

async function startScan() {
  if (workDirs.value.length === 0) {
    ElNotification({ type: 'warning', title: t('dup.warning'), message: t('dup.selectDirFirst') })
    return
  }

  scanResult.value = null
  selectedFiles.value = []

  const paths = workDirs.value.map(d => d.path)
  const detectModeLabel: Record<string, string> = {
    md5: 'MD5精确匹配',
    size: '文件大小',
    both: 'MD5+大小双重匹配',
    similar: '相似图片(dHash)',
  }
  const handleModeLabel: Record<string, string> = {
    trash: '移至回收站',
    move: '移动到目录',
    delete: '直接删除',
  }

  await runScan(async () => {
    await logDirectoryOperation('重复文件扫描', paths, { 检测模式: detectModeLabel[detectMode.value] || detectMode.value })
    await logOperationStart(t('dup.log.scan'), {
      [t('log.field.detectMode')]: detectModeLabel[detectMode.value] || detectMode.value,
      [t('log.field.handleMode')]: handleModeLabel[handleMode.value] || handleMode.value,
      [t('log.field.scanDir')]: paths.join(', '),
    })

    return await invoke<DuplicateScanResult>('find_duplicates_async', {
      paths,
      detectMode: detectMode.value,
    })
  }, {
    onSuccess: async (res) => {
      scanResult.value = res

      if (res.duplicate_groups.length === 0) {
        await logEvent(t('log.scanDupNone'))
        ElNotification({ type: 'success', title: t('dup.success'), message: t('dup.noDuplicates') })
      } else {
        await logEvent(t('log.scanDupFound', { n: res.duplicate_groups.length }))
        // 检测完成后默认勾选所有重复项（is_original 的原件保留）。
        // size 模式只按大小分组，并不代表内容相同，绝不能默认勾选删除。
        if (detectMode.value !== 'size') selectAllDuplicates()
        ElNotification({ type: 'success', title: t('dup.success'), message: t('dup.foundResult', { n: res.total_duplicates, size: formatSize(res.wasted_space) }) })
      }
    },
    onCancelled: async () => {
      await logCancelledOperation('duplicate_clean', paths.join(', '), `${t('dup.log.scan')} - ${t('common.cancel')}`)
      ElNotification({ type: 'info', title: t('dup.tip'), message: t('dup.scanCancelled') })
    },
    onError: (errMsg) => {
      ElNotification({ type: 'error', title: t('dup.error'), message: t('dup.detectFailed', { e: errMsg }) })
    },
  })
}

function togglePaths(paths: string[]) {
  const set = new Set(selectedFiles.value)
  const allSelected = paths.length > 0 && paths.every(p => set.has(p))
  if (allSelected) {
    paths.forEach(p => set.delete(p))
  } else {
    paths.forEach(p => set.add(p))
  }
  selectedFiles.value = [...set]
}

function isGroupDupSelected(group: DuplicateGroup) {
  const paths = group.files.filter(f => !f.is_original).map(f => f.path)
  return paths.length > 0 && paths.every(p => selectedSet.value.has(p))
}

function isGroupAllSelected(group: DuplicateGroup) {
  return group.files.every(f => selectedSet.value.has(f.path))
}

function toggleSelectGroupDuplicates(group: DuplicateGroup) {
  togglePaths(group.files.filter(f => !f.is_original).map(f => f.path))
}

function toggleSelectGroupAll(group: DuplicateGroup) {
  togglePaths(group.files.map(f => f.path))
}

// 每组至少保留一个文件（优先 is_original 原件），防止整组被清空造成不可恢复的数据丢失。
// 仅用于删除/回收站；移动不丢失数据，允许整组搬走。
function keepOnePerGroup(paths: string[]): string[] {
  if (!scanResult.value) return paths
  const toDelete = new Set(paths)
  for (const group of scanResult.value.duplicate_groups) {
    const selected = group.files.filter(f => toDelete.has(f.path))
    // 该组未整组选中，已有文件保留
    if (selected.length === 0 || selected.length < group.files.length) continue
    const keeper = group.files.find(f => f.is_original)?.path ?? group.files[0].path
    toDelete.delete(keeper)
  }
  return [...toDelete]
}

function selectAllDuplicates() {
  if (!scanResult.value) return
  const next = new Set(selectedFiles.value)
  for (const group of scanResult.value.duplicate_groups) {
    // 同大小 ≠ 重复，size 模式需用户逐组确认
    if (group.kind === 'size') continue
    for (const file of group.files) {
      if (!file.is_original) next.add(file.path)
    }
  }
  selectedFiles.value = [...next]
}

function toggleSelectAllDuplicates() {
  if (selectedFiles.value.length > 0) {
    selectedFiles.value = []
  } else {
    selectAllDuplicates()
  }
}

async function confirmCleanGroup(group: DuplicateGroup) {
  const selectedInGroup = group.files.filter(f => selectedSet.value.has(f.path))
  const includeOriginal = group.files.some(f => f.is_original && selectedSet.value.has(f.path))
  // 未勾选时默认清理副本，必须保留 is_original 的原始文件；
  // size 模式仅大小相同，不能代替用户做删除决定
  const defaultPaths = group.files.filter(f => !f.is_original).map(f => f.path)
  let paths = selectedInGroup.length > 0
    ? selectedInGroup.map(f => f.path)
    : (group.kind === 'size' ? [] : defaultPaths)

  if (paths.length === 0) {
    ElNotification({ type: 'warning', title: t('dup.warning'), message: t('dup.selectFileFirst') })
    return
  }
  if (handleMode.value !== 'move') paths = keepOnePerGroup(paths)
  if (paths.length === 0) {
    ElNotification({ type: 'warning', title: t('dup.warning'), message: t('dup.selectFileFirst') })
    return
  }

  const actionText = handleMode.value === 'trash' ? t('dup.optTrash') :
    handleMode.value === 'delete' ? t('dup.optDelete') : t('dup.actionMove')
  const pathSet = new Set(paths)
  let selectedSize = group.files
    .filter(f => pathSet.has(f.path))
    .reduce((s, f) => s + Number(f.size ?? 0), 0)
  // 旧版后端没有单文件大小时退回组大小估算
  if (selectedSize === 0) selectedSize = group.size * paths.length
  const totalSize = formatSize(selectedSize)

  try {
    const confirmText = includeOriginal
      ? t('dup.confirmGroupAll', { action: actionText, n: paths.length, size: totalSize })
      : t('dup.confirmGroup', { action: actionText, n: paths.length, size: totalSize })
    await ElMessageBox.confirm(
      confirmText,
      t('dup.confirmTitle'),
      {
        confirmButtonText: t('dup.ok'),
        cancelButtonText: t('dup.cancel'),
        type: 'warning',
      }
    )
    await cleanDuplicates(paths)
  } catch {
    // 用户取消确认框
  }
}

async function confirmCleanSelected() {
  if (selectedFiles.value.length === 0) return

  const actionText = handleMode.value === 'trash' ? t('dup.optTrash') :
    handleMode.value === 'delete' ? t('dup.optDelete') : t('dup.actionMove')
  const paths = handleMode.value === 'move' ? selectedFiles.value : keepOnePerGroup(selectedFiles.value)
  if (paths.length === 0) return

  try {
    await ElMessageBox.confirm(
      t('dup.confirmSelected', { action: actionText, n: paths.length }),
      t('dup.confirmTitle'),
      {
        confirmButtonText: t('dup.ok'),
        cancelButtonText: t('dup.cancel'),
        type: 'warning',
      }
    )
    await cleanDuplicates(paths)
    selectedFiles.value = []
  } catch {
    // 用户取消确认框
  }
}

async function cleanDuplicates(paths: string[]) {
  if (paths.length === 0) return

  const mode = handleMode.value
  const isMove = mode === 'move'
  if (isMove && !outputDir.value) {
    ElNotification({ type: 'warning', title: t('dup.warning'), message: t('dup.setOutDirFirst') })
    return
  }

  await runClean(async () => {
    return isMove
      ? await invoke<BatchOperationResult>('move_files_batch', { sources: paths, target: outputDir.value })
      : await invoke<BatchOperationResult>('clean_duplicates', { paths, useTrash: mode === 'trash' })
  }, {
    onSuccess: async (res) => {
      const results: FileResult[] = res.results.map(r => ({
        source_path: r.source_path || '',
        target_path: isMove && r.success ? outputDir.value : undefined,
        success: r.success,
        error: r.error,
      }))
      await logDuplicateCleanResults(results)

      if (res.success_count > 0) {
        ElNotification({
          type: 'success',
          title: t('dup.success'),
          message: t(isMove ? 'dup.movedCount' : 'dup.cleanedCount', { n: res.success_count }),
        })
        // 只从分组结果中移除真正成功的文件，失败的保留以便用户重试
        removeFromScanResult(results.filter(r => r.success).map(r => r.source_path))
      }
      if (res.fail_count > 0) {
        ElNotification({
          type: 'warning',
          title: t('dup.warning'),
          message: t(isMove ? 'dup.moveFailCount' : 'dup.cleanFailCount', { n: res.fail_count }),
        })
      }
    },
    onCancelled: async () => {
      await logCancelledOperation('duplicate_clean', paths.join(', '), `${t(isMove ? 'dup.log.move' : 'dup.log.clean')} - ${t('common.cancel')}`)
      ElNotification({ type: 'info', title: t('dup.tip'), message: t(isMove ? 'dup.moveCancelled' : 'dup.cleanCancelled') })
    },
    onError: (errMsg) => {
      ElNotification({ type: 'error', title: t('dup.error'), message: t(isMove ? 'dup.moveFailed' : 'dup.cleanFailed', { e: errMsg }) })
    },
  })
}
</script>

<style scoped>
/* Page-specific styles (shared styles in components.css) */

.option-grid {
  display: flex;
  gap: 12px;
  flex-wrap: wrap;
}

.option-chip {
  display: flex;
  align-items: center;
  gap: 8px;
  padding: 12px 16px;
  background: var(--panel-2);
  border-radius: 6px;
  border: 1px solid var(--border);
  cursor: pointer;
  transition: all 0.15s;
  user-select: none;
}

.option-chip:hover {
  background: var(--panel-2-hover);
}

.option-chip.active {
  background: rgba(var(--primary-rgb), 0.15);
  border-color: var(--primary);
}

.option-chip .el-icon {
  font-size: 16px;
  color: var(--text-secondary);
}

.option-chip.active .el-icon {
  color: var(--primary);
}

.option-name {
  font-size: 13px;
  color: var(--text-secondary);
}

.option-chip.active .option-name {
  color: var(--primary);
}

.option-desc {
  font-size: 11px;
  color: var(--text-muted);
}

/* 危险选项样式 */
.option-chip.danger:hover {
  background: rgba(var(--danger-rgb), 0.15);
  border-color: rgba(var(--danger-rgb), 0.3);
}

.option-chip.danger:hover .el-icon,
.option-chip.danger:hover .option-name {
  color: var(--danger);
}

.option-chip.danger.active {
  background: rgba(var(--danger-rgb), 0.15);
  border-color: var(--danger);
}

.option-chip.danger.active .el-icon,
.option-chip.danger.active .option-name {
  color: var(--danger);
}

.move-dir-warning {
  margin-top: 12px;
  display: flex;
  align-items: center;
  gap: 8px;
  padding: 10px 12px;
  background: rgba(var(--danger-rgb), 0.15);
  border-radius: 6px;
  color: var(--danger);
  font-size: 13px;
}

.move-dir-warning .el-icon {
  font-size: 16px;
}

/* 重复文件组 */
.duplicate-groups {
  display: flex;
  flex-direction: column;
  gap: 16px;
}

.group-item {
  background: var(--panel-2);
  border-radius: 8px;
  overflow: hidden;
}

.group-header {
  display: flex;
  justify-content: space-between;
  align-items: center;
  padding: 12px 16px;
  background: var(--panel-2-hover);
  border-bottom: 1px solid var(--border);
}

.group-info {
  display: flex;
  align-items: center;
  gap: 16px;
}

.group-md5 {
  font-family: 'Consolas', 'Monaco', monospace;
  font-size: 12px;
  color: var(--text-muted);
}

.group-size {
  font-size: 12px;
  color: var(--primary);
  font-weight: 500;
}

.group-count {
  font-size: 12px;
  color: var(--text-secondary);
}

.group-actions {
  display: flex;
  gap: 8px;
}

.group-files {
  padding: 8px 0;
}

.file-item {
  display: flex;
  align-items: center;
  gap: 8px;
  padding: 8px 16px;
  transition: background 0.15s;
}

.file-thumb {
  width: 40px;
  height: 40px;
  object-fit: cover;
  border-radius: 4px;
  border: 1px solid var(--border);
  flex-shrink: 0;
}

.file-item:hover {
  background: rgba(var(--primary-rgb), 0.05);
}

.file-item.original {
  background: rgba(var(--primary-rgb), 0.1);
}

.file-item .el-icon {
  font-size: 16px;
  color: var(--text-muted);
}

.file-item.original .el-icon {
  color: var(--primary);
}

.file-name-wrap {
  flex: 1;
  display: flex;
  align-items: center;
  gap: 8px;
  min-width: 0;
}

.file-name {
  font-size: 13px;
  color: var(--text-secondary);
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}

.file-name.clickable {
  cursor: pointer;
}

.file-name.clickable:hover {
  color: var(--primary);
}

.file-modified {
  font-size: 11px;
  color: var(--text-muted);
  min-width: 140px;
}

.file-tag {
  font-size: 11px;
  padding: 2px 8px;
  border-radius: 4px;
  background: var(--border);
  color: var(--text-muted);
}

.file-tag.original-tag {
  background: rgba(var(--primary-rgb), 0.2);
  color: var(--primary);
}

.original-icon {
  color: var(--primary);
}

.empty-icon {
  font-size: 48px;
  margin-bottom: 12px;
  color: var(--primary);
}

/* 选中数量提示 */
.selected-info {
  font-size: 13px;
  color: var(--text-muted);
}
</style>
