<template>
  <div class="home-page">
    <div class="home-content">
      <div class="directory-section">
        <div class="section-header">
          <span class="section-title">{{ t('home.workDirs.title') }}</span>
          <div class="header-actions">
            <el-button @click="openSmbDialog">
              {{ t('home.smb.connectBtn') }}
            </el-button>
            <el-button type="primary" @click="selectWorkDirs">{{ t('home.add') }}</el-button>
          </div>
        </div>
        <div class="directory-list">
          <div v-for="dir in workDirs" :key="dir.path" class="directory-item">
            <el-icon>
              <FolderOpened />
            </el-icon>
            <span class="dir-name">{{ dir.name }}</span>
            <span class="dir-path">{{ dir.path }}</span>
            <el-button text class="remove-btn" :title="t('home.removeItem')" :aria-label="t('home.removeItem')"
              @click="removeWorkDir(dir.path)">
              <el-icon>
                <Close />
              </el-icon>
            </el-button>
          </div>
          <div v-if="!workDirs.length" class="empty-area" role="button" tabindex="0"
            :title="t('home.workDirs.empty')" @click="selectWorkDirs"
            @keydown.enter.prevent="selectWorkDirs" @keydown.space.prevent="selectWorkDirs">
            <el-icon>
              <Plus />
            </el-icon>
            <span>{{ t('home.workDirs.empty') }}</span>
          </div>
        </div>
      </div>

      <div class="directory-section">
        <div class="section-header">
          <span class="section-title">{{ t('home.outputDir.title') }}</span>
          <el-button type="primary" @click="selectOutputDir">{{ t('home.add') }}</el-button>
        </div>
        <div class="directory-list">
          <div v-if="outputDir" class="directory-item">
            <el-icon>
              <FolderOpened />
            </el-icon>
            <span class="dir-name">{{ outputDirName }}</span>
            <span class="dir-path">{{ outputDir }}</span>
            <el-button text class="remove-btn" :title="t('home.removeItem')" :aria-label="t('home.removeItem')"
              @click="clearOutputDir">
              <el-icon>
                <Close />
              </el-icon>
            </el-button>
          </div>
          <div v-else class="empty-area" role="button" tabindex="0"
            :title="t('home.outputDir.empty')" @click="selectOutputDir"
            @keydown.enter.prevent="selectOutputDir" @keydown.space.prevent="selectOutputDir">
            <el-icon>
              <Plus />
            </el-icon>
            <span>{{ t('home.outputDir.empty') }}</span>
          </div>
        </div>
      </div>
    </div>

    <!-- SMB 连接对话框 -->
    <el-dialog
      v-model="smbDialogVisible"
      :title="t('home.smb.dialogTitle')"
      width="480px"
      :close-on-click-modal="!smbConnecting"
      :show-close="!smbConnecting"
      :append-to-body="true"
    >
      <el-form :model="smbForm" label-width="100px" @submit.prevent>
        <el-form-item :label="t('home.smb.server')" required>
          <el-input
            v-model="smbForm.server"
            :placeholder="t('home.smb.serverPlaceholder')"
            :disabled="smbConnecting"
          />
        </el-form-item>
        <el-form-item :label="t('home.smb.share')" required>
          <el-input
            v-model="smbForm.share"
            :placeholder="t('home.smb.sharePlaceholder')"
            :disabled="smbConnecting"
          />
        </el-form-item>
        <el-form-item :label="t('home.smb.username')">
          <el-input
            v-model="smbForm.username"
            :disabled="smbConnecting"
            autocomplete="off"
          />
        </el-form-item>
        <el-form-item :label="t('home.smb.password')">
          <el-input
            v-model="smbForm.password"
            type="password"
            :disabled="smbConnecting"
            show-password
            autocomplete="off"
          />
        </el-form-item>
        <el-form-item>
          <el-checkbox v-model="smbForm.persistent" :disabled="smbConnecting">
            {{ t('home.smb.persistent') }}
          </el-checkbox>
        </el-form-item>
      </el-form>
      <template #footer>
        <el-button @click="smbDialogVisible = false" :disabled="smbConnecting">
          {{ t('common.cancel') }}
        </el-button>
        <el-button type="primary" @click="connectSmb" :loading="smbConnecting">
          {{ smbConnecting ? t('home.smb.connecting') : t('home.smb.connectBtn') }}
        </el-button>
      </template>
    </el-dialog>
  </div>
</template>

<script setup lang="ts">
import { inject, watch, ref, computed, onUnmounted, type Ref } from 'vue'
import { open } from '@tauri-apps/plugin-dialog'
import { invoke } from '@tauri-apps/api/core'
import { FolderOpened, Plus, Close } from '@element-plus/icons-vue'
import { ElNotification, ElMessage } from 'element-plus'
import { useFileOps } from '@/composables/useFileOps'
import { useLog } from '@/composables/useLog'
import { debounce } from '@/utils/debounce'
import { toMessage } from '@/utils/toMessage'
import { t } from '@/i18n'
import type { WorkDirectory, DirectoryStats, SMBConnection, SMBConnectionResult } from '@/types'

const workDirs = inject<Ref<WorkDirectory[]>>('workDirs')!
const outputDir = inject<Ref<string>>('outputDir')!
const dirStats = inject<Ref<DirectoryStats | null>>('dirStats')!

const outputDirName = computed(() => outputDir.value.split(/[/\\]/).pop() || outputDir.value)

const { getDirectoryStats } = useFileOps()
const { logEvent } = useLog()

// ===== SMB 连接 =====
const smbDialogVisible = ref(false)
const smbConnecting = ref(false)
const smbForm = ref<SMBConnection>({
  server: '',
  share: '',
  username: '',
  password: '',
  persistent: true,
})

async function openSmbDialog() {
  smbForm.value = { server: '', share: '', username: '', password: '', persistent: true }
  smbDialogVisible.value = true
}

async function connectSmb() {
  if (!smbForm.value.server.trim()) {
    ElMessage.warning(t('home.smb.invalidServer'))
    return
  }
  if (!smbForm.value.share.trim()) {
    ElMessage.warning(t('home.smb.invalidShare'))
    return
  }

  smbConnecting.value = true
  try {
    const result = await invoke<SMBConnectionResult>('smb_connect', {
      server: smbForm.value.server.trim(),
      share: smbForm.value.share.trim(),
      username: smbForm.value.username?.trim() || undefined,
      password: smbForm.value.password || undefined,
      persistent: smbForm.value.persistent,
    })

    // 自动添加到工作目录
    if (!workDirs.value.some((d) => d.path === result.unc_path)) {
      const shareName = smbForm.value.share.trim()
      workDirs.value.push({ path: result.unc_path, name: shareName })
      logEvent(t('home.log.smbConnect', { path: result.unc_path }))
    }

    ElNotification({
      type: 'success',
      title: t('home.smb.connectSuccess', { path: result.unc_path }),
      duration: 3000,
    })
    smbDialogVisible.value = false
  } catch (e) {
    ElNotification({
      type: 'error',
      title: t('home.smb.connectFailed', { msg: toMessage(e) }),
      duration: 5000,
    })
  } finally {
    smbConnecting.value = false
  }
}

async function selectWorkDirs() {
  try {
    const selected = await open({
      directory: true,
      multiple: true,
      title: t('home.dialog.selectWorkDirs'),
    })
    if (selected) {
      const paths = Array.isArray(selected) ? selected : [selected]
      for (const path of paths) {
        const name = path.split(/[/\\]/).pop() || path
        if (!workDirs.value.some((d) => d.path === path)) {
          workDirs.value.push({ path, name })
          logEvent(t('home.log.addDir', { name }))
        }
      }
    }
  } catch {
    ElNotification({ type: 'error', message: t('home.error.selectDir') })
  }
}
async function removeWorkDir(path: string) {
  const index = workDirs.value.findIndex((d) => d.path === path)
  if (index < 0) return
  const name = workDirs.value[index].name
  workDirs.value.splice(index, 1)
  logEvent(t('home.log.removeDir', { name }))

  // SMB 工作目录移除后同步断开连接，避免共享长期挂载
  if (path.startsWith('\\\\') || path.startsWith('//')) {
    try {
      await invoke('smb_disconnect', { uncPath: path })
      logEvent(t('home.log.smbDisconnect', { path }))
    } catch {
      // 断开失败不影响移除工作目录
    }
  }
}

async function selectOutputDir() {
  try {
    const selected = await open({
      directory: true,
      multiple: false,
      title: t('home.dialog.selectOutputDir'),
    })
    if (selected) {
      outputDir.value = selected as string
    }
  } catch {
    ElNotification({ type: 'error', message: t('home.error.selectDir') })
  }
}

function clearOutputDir() {
  outputDir.value = ''
}

let statsSeq = 0
const updateStats = debounce(async (dirs: WorkDirectory[] | undefined) => {
  const seq = ++statsSeq
  if (dirs && dirs.length > 0) {
    try {
      const paths = dirs.map((d) => d.path)
      const stats = await getDirectoryStats(paths)
      if (seq === statsSeq) dirStats.value = stats
    } catch {
      if (seq === statsSeq) {
        ElNotification({ type: 'error', message: t('home.error.stats') })
        dirStats.value = null
      }
    }
  } else {
    dirStats.value = null
  }
}, 200)
watch(workDirs, updateStats, { deep: true, immediate: true })
onUnmounted(() => updateStats.cancel())
</script>

<style scoped>
.home-page {
  height: 100%;
  display: flex;
  flex-direction: column;
  padding: 24px;
  background: var(--bg);
  overflow-y: auto;
}

.directory-section {
  margin-bottom: 20px;
}

.section-header {
  display: flex;
  justify-content: space-between;
  align-items: center;
  margin-bottom: 12px;
}

.section-title {
  font-size: 13px;
  font-weight: 500;
  color: var(--text-secondary);
}

.directory-list {
  background: var(--panel);
  border: 1px solid var(--border-hairline);
  border-radius: var(--radius-lg);
  padding: 12px;
  min-height: 80px;
  display: flex;
  flex-direction: column;
  box-shadow: var(--shadow-1);
}

.directory-item {
  display: flex;
  align-items: center;
  gap: 12px;
  padding: 12px 16px;
  background: var(--panel-2);
  border: 1px solid var(--border-hairline);
  border-radius: var(--radius-sm);
  margin-bottom: 8px;
  transition: border-color 0.15s, background 0.15s;
}

.directory-item:last-child {
  margin-bottom: 0;
}

.directory-item:hover {
  border-color: rgba(var(--primary-rgb), 0.35);
  background: var(--panel-2-hover);
}

.directory-item .el-icon {
  color: var(--primary);
  font-size: var(--icon-md);
}

.dir-name {
  font-size: 13px;
  color: var(--text);
  font-weight: 500;
}

.dir-path {
  font-size: 12px;
  color: var(--text-muted);
  flex: 1;
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}

.remove-btn {
  color: var(--text-muted);
  padding: 8px;
  border-radius: var(--radius-xs);
}

.remove-btn:hover {
  color: var(--danger);
}

.empty-area {
  flex: 1;
  display: flex;
  flex-direction: column;
  align-items: center;
  justify-content: center;
  gap: 8px;
  border: 1px dashed var(--border-hairline-strong);
  border-radius: var(--radius-sm);
  color: var(--text-muted);
  cursor: pointer;
  transition: all 0.15s;
  padding: 20px;
}

.empty-area:hover {
  border-color: rgba(var(--primary-rgb), 0.5);
  background: var(--gradient-primary-soft);
  color: var(--primary-hover);
}

.empty-area:focus-visible {
  outline: 2px solid var(--primary);
  outline-offset: -2px;
}

.empty-area .el-icon {
  font-size: var(--icon-xl);
}

.empty-area span {
  font-size: 13px;
}
</style>
