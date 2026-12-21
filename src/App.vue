<template>
  <el-config-provider :locale="epLocale">
    <div class="app">
    <div class="main">
      <div class="sidebar-left" :style="{ width: layout.leftBarWidth + 'px' }">
        <div class="sidebar-header" @mousedown="startDragging">
          <div class="sidebar-title">
            <span class="title-leaf">Leaf</span><span class="title-tidy">Tidy</span>
          </div>
        </div>
        <LeftSidebar />
        <div class="resize-handle-left" @mousedown.stop="startResizeLeft"></div>
      </div>

      <div class="workspace">
        <div class="workspace-header" @mousedown="startDragging">
          <div class="toolbar-left">
            <el-button class="btn-nav" :disabled="!canGoBack" @mousedown.stop @click.stop="goBack" :title="t('app.back')">
              <el-icon>
                <ArrowLeft />
              </el-icon>
            </el-button>
            <el-button class="btn-nav" :disabled="!canGoForward" @mousedown.stop @click.stop="goForward" :title="t('app.forward')">
              <el-icon>
                <ArrowRight />
              </el-icon>
            </el-button>
          </div>
          <div class="toolbar-right">
            <div v-if="geoStatus === 'loading'" class="geo-status loading">
              <el-icon class="loading-icon"><svg viewBox="0 0 1024 1024" xmlns="http://www.w3.org/2000/svg">
                  <path fill="currentColor"
                    d="M512 896c212.864 0 384-171.136 384-384s-171.136-384-384-384-384 171.136-384 384 171.136 384 384 384z m0-704c177.664 0 320 142.336 320 320s-142.336 320-320 320-320-142.336-320-320 142.336-320 320-320z"
                    opacity=".3" />
                  <path fill="currentColor"
                    d="M512 640a128 128 0 1 0-128-128 128 128 0 0 0 128 128zm0-192a64 64 0 1 1-64 64 64 64 0 0 1 64-64z" />
                </svg></el-icon>
              <span>{{ t('app.geoLoading') }}</span>
            </div>
            <div v-else-if="geoStatus === 'ready'" class="geo-status ready">
              <el-icon>
                <SuccessFilled />
              </el-icon>
              <span>{{ t('app.geoReady') }}</span>
            </div>
            <div v-else-if="geoStatus === 'failed'" class="geo-status failed">
              <el-icon>
                <CircleCloseFilled />
              </el-icon>
              <span>{{ t('app.geoFailed') }}</span>
            </div>
          </div>
        </div>
        <div class="workspace-body">
          <KeepAlive :max="5">
            <Transition name="view" mode="out-in">
              <component :is="currentPage" />
            </Transition>
          </KeepAlive>
        </div>
      </div>

      <div class="sidebar-right" :style="{ width: layout.rightBarWidth + 'px' }">
        <div class="sidebar-header" @mousedown="startDragging">
          <div class="window-btns">
            <el-button class="btn-win" :title="t('app.window.minimize')" :aria-label="t('app.window.minimize')"
              @mousedown.stop @click.stop="minimizeWindow">
              <el-icon>
                <Minus />
              </el-icon>
            </el-button>
            <el-button class="btn-win" :title="isMaximized ? t('app.window.restore') : t('app.window.maximize')"
              :aria-label="isMaximized ? t('app.window.restore') : t('app.window.maximize')"
              @mousedown.stop @click.stop="maximizeWindow">
              <el-icon v-if="!isMaximized">
                <svg viewBox="0 0 1024 1024" xmlns="http://www.w3.org/2000/svg">
                  <path fill="currentColor" d="M160 160v704h704V160H160zm64 64h576v576H224V224z" />
                </svg>
              </el-icon>
              <el-icon v-else>
                <svg viewBox="0 0 1024 1024" xmlns="http://www.w3.org/2000/svg">
                  <path fill="currentColor" d="M320 320v544h544V320H320zm-64 64h512v512H256V384z" />
                  <path fill="currentColor" d="M128 128v512h64V192h448v-64H128z" />
                </svg>
              </el-icon>
            </el-button>
            <el-button class="btn-win close" :title="t('app.window.close')" :aria-label="t('app.window.close')"
              @mousedown.stop @click.stop="closeWindow">
              <el-icon>
                <Close />
              </el-icon>
            </el-button>
          </div>
        </div>
        <RightSidebar />
        <div class="resize-handle-right" @mousedown.stop="startResizeRight"></div>
      </div>
    </div>
  </div>

  <el-dialog
    v-model="updateDialogVisible"
    :title="t('app.updateFoundTitle')"
    width="480px"
    :close-on-click-modal="false"
  >
    <p class="update-dialog-msg">{{ t('app.updateFoundMessage', { version: updateVersion }) }}</p>
    <p v-if="updateNotes" class="update-dialog-notes">{{ updateNotes }}</p>
    <el-progress v-if="updateDownloading" :percentage="updatePercent" :stroke-width="12" />
    <template #footer>
      <el-button @click="dismissUpdate">{{ t('app.updateRemindLater') }}</el-button>
      <el-button type="primary" :disabled="updateDownloading" @click="startUpdateDownload">
        {{
          updateDownloading
            ? t('app.updateDownloading', { percent: updatePercent })
            : t('app.updateDownloadNow')
        }}
      </el-button>
    </template>
  </el-dialog>
  </el-config-provider>
</template>

<script setup lang="ts">
import { ref, provide, computed, onMounted, onUnmounted, watch, defineAsyncComponent, type Component } from 'vue'
import { Close, Minus, ArrowLeft, ArrowRight, SuccessFilled, CircleCloseFilled } from '@element-plus/icons-vue'
import { getCurrentWindow } from '@tauri-apps/api/window'
import { invoke } from '@tauri-apps/api/core'
import { listen, type UnlistenFn } from '@tauri-apps/api/event'
import { ElMessageBox, ElNotification } from 'element-plus'
import zhCn from 'element-plus/dist/locale/zh-cn.mjs'
import zhTw from 'element-plus/dist/locale/zh-tw.mjs'
import en from 'element-plus/dist/locale/en.mjs'
import LeftSidebar from './components/LeftSidebar.vue'
import RightSidebar from './components/RightSidebar.vue'
// 页面按需异步加载，避免首屏一次性打包全部 15 个页面
const HomePage = defineAsyncComponent(() => import('./views/HomePage.vue'))
const FileOrganizePage = defineAsyncComponent(() => import('./views/FileOrganizePage.vue'))
const BatchRenamePage = defineAsyncComponent(() => import('./views/BatchRenamePage.vue'))
const DuplicateCleanPage = defineAsyncComponent(() => import('./views/DuplicateCleanPage.vue'))
const CleanupPage = defineAsyncComponent(() => import('./views/CleanupPage.vue'))
const FixDatePage = defineAsyncComponent(() => import('./views/FixDatePage.vue'))
const ExifCleanPage = defineAsyncComponent(() => import('./views/ExifCleanPage.vue'))
const WriteGpsPage = defineAsyncComponent(() => import('./views/WriteGpsPage.vue'))
const AiClassifyPage = defineAsyncComponent(() => import('./views/AiClassifyPage.vue'))
const LogViewPage = defineAsyncComponent(() => import('./views/LogViewPage.vue'))
const LogDetailPage = defineAsyncComponent(() => import('./views/LogDetailPage.vue'))
const SettingsPage = defineAsyncComponent(() => import('./views/SettingsPage.vue'))
const PrivacyPolicyPage = defineAsyncComponent(() => import('./views/PrivacyPolicyPage.vue'))
const LicenseAgreementPage = defineAsyncComponent(() => import('./views/LicenseAgreementPage.vue'))
const AboutPage = defineAsyncComponent(() => import('./views/AboutPage.vue'))
import { useLayout, MIN_LEFT_WIDTH, MAX_LEFT_WIDTH, MIN_RIGHT_WIDTH, MAX_RIGHT_WIDTH } from '@/composables/useLayout'
import { useLog } from '@/composables/useLog'
import { loadSettings } from '@/utils/settings'
import { toMessage } from '@/utils/toMessage'
import { t, locale } from '@/i18n'
import { TASK_EVENT } from '@/constants/tasks'

// Element Plus 内部文案跟随当前语言实时切换
const epLocales = { 'zh-CN': zhCn, 'zh-TW': zhTw, 'en': en }
const epLocale = computed(() => epLocales[locale.value] ?? zhCn)
import type { FunctionPanel } from '@/types'

const { layout, activePanel, workDirs, outputDir, dirStats, currentLogDate, isProcessing } = useLayout()

provide('layout', layout)
provide('activePanel', activePanel)
provide('workDirs', workDirs)
provide('outputDir', outputDir)
provide('dirStats', dirStats)
provide('currentLogDate', currentLogDate)
provide('isProcessing', isProcessing)

const isMaximized = ref(false)
const resizing = ref<'left' | 'right' | null>(null)
const historyStack = ref<FunctionPanel[]>(['home'])
const historyIndex = ref(0)
// 历史上限：避免长时间使用后无界增长（仅存面板名字符串，取 50 足够回退）
const HISTORY_LIMIT = 50
const isNavigating = ref(false)
const geoStatus = ref<'loading' | 'ready' | 'failed'>('loading')
const { logEvent } = useLog()

const canGoBack = computed(() => historyIndex.value > 0)
const canGoForward = computed(() => historyIndex.value < historyStack.value.length - 1)

const pageMap: Record<FunctionPanel, Component> = {
  'home': HomePage,
  'file-organize': FileOrganizePage,
  'batch-rename': BatchRenamePage,
  'duplicate-clean': DuplicateCleanPage,
  'cleanup': CleanupPage,
  'fix-date': FixDatePage,
  'exif-clean': ExifCleanPage,
  'write-gps': WriteGpsPage,
  'ai-classify': AiClassifyPage,
  'log-view': LogViewPage,
  'log-detail': LogDetailPage,
  'settings': SettingsPage,
  'privacy-policy': PrivacyPolicyPage,
  'license-agreement': LicenseAgreementPage,
  'about': AboutPage,
}

const currentPage = computed(() => pageMap[activePanel.value] || HomePage)

const appWindow = getCurrentWindow()

// 关闭按钮行为由设置页下拉项决定：exit=退出程序，minimize=最小化窗口，tray=最小化到系统托盘
function loadCloseAction(): 'exit' | 'minimize' | 'tray' {
  return loadSettings().closeAction ?? 'exit'
}

async function startDragging() { await appWindow.startDragging() }
async function minimizeWindow() { await appWindow.minimize() }
async function maximizeWindow() {
  if (isMaximized.value) { await appWindow.unmaximize(); isMaximized.value = false }
  else { await appWindow.maximize(); isMaximized.value = true }
}
async function closeWindow() {
  if (isProcessing.value) {
    ElNotification({ type: 'warning', title: t('app.warning'), message: t('app.taskInProgress') })
    return
  }
  const action = loadCloseAction()
  if (action === 'minimize') {
    await appWindow.minimize()
  } else if (action === 'tray') {
    await appWindow.hide()
  } else {
    // 退出程序前弹窗确认，防止误触
    try {
      await ElMessageBox.confirm(
        t('app.confirmExitMsg'),
        t('app.confirmExit'),
        {
          confirmButtonText: t('app.ok'),
          cancelButtonText: t('app.cancel'),
          type: 'warning',
        }
      )
      // 走 close() 触发后端 CloseRequested：任务进行中会被拦截，退出时也能启动待装更新
      await appWindow.close()
    } catch (e) {
      if (e !== 'cancel' && e !== 'close') {
        ElNotification({ type: 'error', title: t('app.error'), message: t('app.closeFailed') })
      }
    }
  }
}

function goBack() {
  if (canGoBack.value) {
    isNavigating.value = true
    historyIndex.value--
    activePanel.value = historyStack.value[historyIndex.value]
  }
}

function goForward() {
  if (canGoForward.value) {
    isNavigating.value = true
    historyIndex.value++
    activePanel.value = historyStack.value[historyIndex.value]
  }
}

const NAV_KEYS: Record<string, string> = {
  'home': 'nav.home',
  'file-organize': 'nav.fileOrganize',
  'batch-rename': 'nav.batchRename',
  'duplicate-clean': 'nav.duplicateClean',
  'cleanup': 'nav.cleanup',
  'fix-date': 'nav.fixDate',
  'exif-clean': 'nav.exifClean',
  'write-gps': 'nav.writeGps',
  'ai-classify': 'nav.aiClassify',
  'log-view': 'nav.logView',
  'log-detail': 'nav.logDetail',
  'settings': 'nav.settings',
  'privacy-policy': 'nav.privacyPolicy',
  'license-agreement': 'nav.licenseAgreement',
  'about': 'nav.about',
}

watch(activePanel, (newPanel) => {
  if (isNavigating.value) {
    isNavigating.value = false
    return
  }
  // 记录页面导航
  if (newPanel !== 'home') {
    logEvent(t('app.navLog', { page: t(NAV_KEYS[newPanel] || newPanel) }))
  }
  historyStack.value = historyStack.value.slice(0, historyIndex.value + 1)
  historyStack.value.push(newPanel)
  if (historyStack.value.length > HISTORY_LIMIT) {
    historyStack.value.splice(0, historyStack.value.length - HISTORY_LIMIT)
  }
  historyIndex.value = historyStack.value.length - 1
})

function startResizeLeft() {
  resizing.value = 'left'
  document.addEventListener('mousemove', onResize)
  document.addEventListener('mouseup', stopResize)
}

function startResizeRight() {
  resizing.value = 'right'
  document.addEventListener('mousemove', onResize)
  document.addEventListener('mouseup', stopResize)
}

function onResize(e: MouseEvent) {
  if (resizing.value === 'left') {
    const newWidth = Math.max(MIN_LEFT_WIDTH, Math.min(MAX_LEFT_WIDTH, e.clientX))
    layout.value.leftBarWidth = newWidth
  } else if (resizing.value === 'right') {
    const newWidth = Math.max(MIN_RIGHT_WIDTH, Math.min(MAX_RIGHT_WIDTH, window.innerWidth - e.clientX))
    layout.value.rightBarWidth = newWidth
  }
}

function stopResize() {
  resizing.value = null
  document.removeEventListener('mousemove', onResize)
  document.removeEventListener('mouseup', stopResize)
}

async function checkGeocoderStatus() {
  try {
    const ready = await invoke<boolean>('is_geocoder_ready')
    if (ready) {
      geoStatus.value = 'ready'
    } else {
      geoStatus.value = 'loading'
    }
  } catch {
    geoStatus.value = 'failed'
  }
}

let geoCheckInterval: number | null = null
let resizeUnlisten: UnlistenFn | null = null
let trayNavigateUnlisten: UnlistenFn | null = null
let trayOpenOutputUnlisten: UnlistenFn | null = null
let trayQuitBlockedUnlisten: UnlistenFn | null = null
let updateUnlisteners: UnlistenFn[] = []

// 可选更新弹窗：点“立即下载”后才下载，进度条显示在弹窗内
const updateDialogVisible = ref(false)
const updateVersion = ref('')
const updateNotes = ref('')
const updateUrl = ref('')
const updatePercent = ref(0)
const updateDownloading = ref(false)

function showUpdateDialog(payload: { version: string; releaseNotes?: string; downloadUrl?: string }) {
  // 同一版本的“暂存 + 实时”两条路径只弹一次
  if (updateDialogVisible.value && updateVersion.value === payload.version) return
  updateVersion.value = payload.version
  updateNotes.value = payload.releaseNotes ?? ''
  updateUrl.value = payload.downloadUrl ?? ''
  updatePercent.value = 0
  updateDownloading.value = false
  updateDialogVisible.value = true
}

function dismissUpdate() {
  updateDialogVisible.value = false
}

async function startUpdateDownload() {
  if (!updateUrl.value || updateDownloading.value) return
  updateDownloading.value = true
  updatePercent.value = 0
  try {
    await invoke('download_update', {
      url: updateUrl.value,
      version: updateVersion.value,
      releaseNotes: updateNotes.value,
    })
  } catch {
    updateDownloading.value = false
    ElNotification({
      type: 'error',
      title: t('app.updateFoundTitle'),
      message: t('app.updateDownloadFailed'),
    })
  }
}

// 更新通知统一在此处理：可选更新弹窗、下载进度、下载完成与安装完成提示。
async function setupUpdateNotifications() {
  const on = async (fn: Promise<UnlistenFn>) => {
    try {
      updateUnlisteners.push(await fn)
    } catch (e) {
      console.error('[setupUpdateNotifications] 注册更新事件失败:', e)
    }
  }
  await on(
    listen<{ version: string; releaseNotes?: string; downloadUrl?: string }>(
      'update-available',
      (event) => showUpdateDialog(event.payload)
    )
  )
  await on(listen<{ percent: number }>('update-download-progress', (event) => {
    if (updateDownloading.value) updatePercent.value = event.payload.percent
  }))
  await on(listen<{ version: string }>('update-download-failed', (event) => {
    if (updateDownloading.value && updateVersion.value === event.payload.version) {
      updateDownloading.value = false
      ElNotification({
        type: 'error',
        title: t('app.updateFoundTitle'),
        message: t('app.updateDownloadFailed'),
      })
    }
  }))
  await on(listen<{ version: string }>('update-downloaded', (event) => {
    if (updateDownloading.value && updateVersion.value === event.payload.version) {
      updateDownloading.value = false
      updateDialogVisible.value = false
    }
    ElNotification({
      type: 'success',
      title: t('app.updateDownloadedTitle'),
      message: t('app.updateDownloadedMessage', { version: event.payload.version }),
      duration: 0,
    })
  }))
  await on(listen<{ version: string }>('update-installed', (event) => {
    ElNotification({
      type: 'success',
      title: t('app.updateInstalledTitle'),
      message: t('app.updateInstalledMessage', { version: event.payload.version }),
    })
  }))
}

onMounted(async () => {
  // 首屏已渲染，显示窗口（配置为 visible:false 以隐藏启动白屏期）
  appWindow.show().catch(() => {})
  isMaximized.value = await appWindow.isMaximized()
  resizeUnlisten = await appWindow.onResized(async () => { isMaximized.value = await appWindow.isMaximized() })

  await checkGeocoderStatus()
  if (geoStatus.value === 'loading') {
    geoCheckInterval = window.setInterval(async () => {
      await checkGeocoderStatus()
      if (geoStatus.value !== 'loading' && geoCheckInterval) {
        clearInterval(geoCheckInterval)
        geoCheckInterval = null
      }
    }, 1000)
  }

  // 托盘菜单事件：导航到设置/关于页面
  trayNavigateUnlisten = await listen<string>('tray-navigate', (event) => {
    const panel = event.payload as FunctionPanel
    if (panel === 'settings' || panel === 'about') {
      activePanel.value = panel
    }
  })

  // 托盘菜单事件：打开输出目录
  trayOpenOutputUnlisten = await listen('tray-open-output', () => {
    if (outputDir.value) {
      invoke('open_in_explorer', { path: outputDir.value }).catch((e) => {
        ElNotification({ type: 'error', title: t('app.error'), message: t('app.openFileFailed', { msg: toMessage(e) }) })
      })
    }
  })

  // 托盘"退出程序"在任务运行中被后端拦截，前端给出提示
  trayQuitBlockedUnlisten = await listen(TASK_EVENT.trayQuitBlocked, () => {
    ElNotification({ type: 'warning', title: t('app.warning'), message: t('app.trayQuitBlocked') })
  })

  await setupUpdateNotifications()
  // 可选更新通知可能早于监听器注册，启动后主动领取一次
  try {
    const pending = await invoke<{ version: string; releaseNotes?: string; downloadUrl?: string } | null>('take_pending_update')
    if (pending) showUpdateDialog(pending)
  } catch { /* 领取失败不影响启动 */ }
  // 后端在 setup 阶段发出的"更新已安装"可能早于监听器注册，启动后主动领取一次
  try {
    const notice = await invoke<{ version?: string } | null>('take_update_notice')
    if (notice?.version) {
      ElNotification({
        type: 'success',
        title: t('app.updateInstalledTitle'),
        message: t('app.updateInstalledMessage', { version: notice.version }),
      })
    }
  } catch { /* 领取失败不影响启动 */ }

  // 记录应用启动
  logEvent('应用启动')
})

onUnmounted(() => {
  document.removeEventListener('mousemove', onResize)
  document.removeEventListener('mouseup', stopResize)
  if (geoCheckInterval) {
    clearInterval(geoCheckInterval)
  }
  resizeUnlisten?.()
  trayNavigateUnlisten?.()
  trayOpenOutputUnlisten?.()
  trayQuitBlockedUnlisten?.()
  updateUnlisteners.forEach(fn => fn())
  updateUnlisteners = []
})
</script>

<style scoped>
.app {
  /* dvh：浏览器边栏/标题栏收缩时跟随真实可视高度，vh 做回退 */
  height: 100vh;
  height: 100dvh;
  background: var(--bg);
}

/* 视图切换：旧视图淡出、新视图上移淡入（reduced-motion 下由全局规则归零）。
   不用 filter: blur —— 逐帧模糊会强制整页重绘，是切换卡顿的主因 */
.view-enter-active,
.view-leave-active {
  transition: opacity 0.18s ease, transform 0.18s ease;
}

.view-enter-from {
  opacity: 0;
  transform: translateY(6px);
}

.view-leave-to {
  opacity: 0;
}

/* el-dialog 默认 teleport 到 body，scoped 样式需 :deep 穿透 */
:deep(.update-dialog-msg) {
  margin: 0 0 8px;
  font-size: 14px;
  color: var(--text);
}

:deep(.update-dialog-notes) {
  margin: 0 0 12px;
  font-size: 13px;
  color: var(--text-secondary);
  white-space: pre-wrap;
  max-height: 160px;
  overflow-y: auto;
}

.main {
  height: 100%;
  display: flex;
}

.sidebar-left {
  background: var(--panel);
  display: flex;
  flex-direction: column;
  position: relative;
}

.sidebar-left .sidebar-header {
  justify-content: center;
}

.sidebar-header {
  height: 40px;
  display: flex;
  align-items: center;
  padding: 0 4px;
  border-bottom: 1px solid var(--border-hairline);
}

.sidebar-title {
  display: flex;
  align-items: center;
  font-size: 24px;
  gap: 2px;
  font-weight: 620;
  padding-top: 12px;
  padding-bottom: 0px;
}

.title-leaf {
  color: var(--primary);
}

.title-tidy {
  color: var(--text);
}

.resize-handle-left {
  position: absolute;
  right: 0;
  top: 0;
  bottom: 0;
  width: 1px;
  cursor: ew-resize;
  background: transparent;
}

.resize-handle-left:hover {
  background: var(--primary);
}

.workspace {
  flex: 1;
  background: var(--bg);
  display: flex;
  flex-direction: column;
  min-width: 400px;
}

.workspace-header {
  height: 40px;
  display: flex;
  align-items: center;
  justify-content: space-between;
  padding: 0 16px;
  border-bottom: 1px solid var(--border-hairline);
}

.toolbar-left {
  display: flex;
  align-items: center;
  gap: 8px;
}

.toolbar-right {
  display: flex;
  align-items: center;
}

.geo-status {
  display: flex;
  align-items: center;
  gap: 6px;
  padding: 4px 10px;
  border-radius: var(--radius-xs);
  font-size: 12px;
  box-shadow: inset 0 0 0 1px var(--border-hairline);
}

.geo-status.loading {
  background: rgba(var(--primary-rgb), 0.1);
  color: var(--primary);
}

.geo-status.ready {
  background: rgba(var(--success-rgb), 0.1);
  color: var(--success);
}

.geo-status.failed {
  background: rgba(var(--danger-rgb), 0.1);
  color: var(--danger);
}

.geo-status .loading-icon {
  font-size: 12px;
  animation: spin 1s linear infinite;
}

@keyframes spin {
  from {
    transform: rotate(0deg);
  }

  to {
    transform: rotate(360deg);
  }
}

.btn-nav {
  width: 28px;
  height: 28px;
  min-width: 28px;
  padding: 0;
  border: none;
  background: transparent;
  color: var(--text-muted);
  border-radius: var(--radius-xs);
}

.btn-nav:hover:not(:disabled) {
  background: var(--panel-2);
  color: var(--text);
}

.btn-nav:disabled {
  color: var(--border-strong);
  opacity: 0.5;
}

.btn-nav .el-icon {
  font-size: var(--icon-sm);
}

.workspace-body {
  flex: 1;
  /* 滚动由各页面根容器负责；外层保持裁剪，避免过渡位移时冒出瞬时滚动条 */
  overflow: hidden;
}

.sidebar-right {
  background: var(--panel);
  display: flex;
  flex-direction: column;
  position: relative;
}

.sidebar-right .sidebar-header {
  justify-content: flex-end;
}

.window-btns {
  display: flex;
  gap: 0px;
}

.btn-win {
  width: 32px;
  height: 32px;
  min-width: 32px;
  padding: 0;
  border: none;
  background: transparent;
  color: var(--text-muted);
  border-radius: var(--radius-xs);
}

.btn-win:hover {
  background: var(--panel-2);
  color: var(--text);
}

.btn-win.close:hover {
  background: var(--danger);
  color: var(--white);
}

.btn-win .el-icon {
  font-size: var(--icon-sm);
}

.resize-handle-right {
  position: absolute;
  left: 0;
  top: 0;
  bottom: 0;
  width: 1px;
  cursor: ew-resize;
  background: transparent;
}

.resize-handle-right:hover {
  background: var(--primary);
}
</style>
