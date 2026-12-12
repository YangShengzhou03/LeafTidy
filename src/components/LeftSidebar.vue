<template>
  <div class="left-sidebar">
    <div class="menu-list">
      <template v-for="item in menuItems" :key="item.panel ?? item.group">
        <div v-if="item.group" class="menu-group-title">{{ t(item.group) }}</div>
        <div v-else class="menu-item" :class="{ active: activePanel === item.panel }" role="button" tabindex="0"
          @click="selectFunction(item.panel!)" @keydown.enter.prevent="selectFunction(item.panel!)"
          @keydown.space.prevent="selectFunction(item.panel!)">
          <el-icon>
            <component :is="item.icon" />
          </el-icon>
          <span>{{ t(item.label!) }}</span>
        </div>
      </template>
    </div>

    <div class="menu-footer">
      <div class="menu-item" :class="{ active: activePanel === 'settings' }" role="button" tabindex="0"
        @click="selectFunction('settings')" @keydown.enter.prevent="selectFunction('settings')"
        @keydown.space.prevent="selectFunction('settings')">
        <el-icon>
          <Setting />
        </el-icon>
        <span>{{ t('sidebar.left.settings') }}</span>
      </div>
    </div>
  </div>
</template>

<script setup lang="ts">
import { inject, type Component, type Ref } from 'vue'
import { t } from '@/i18n'
import type { FunctionPanel } from '@/types'
import { HomeFilled, FolderOpened, EditPen, DeleteFilled, Delete, Calendar, Hide, Location, MagicStick, Document, Setting } from '@element-plus/icons-vue'

const activePanel = inject<Ref<FunctionPanel>>('activePanel')!

interface MenuItem {
  panel?: FunctionPanel
  label?: string
  icon?: Component
  group?: string
}

const menuItems: MenuItem[] = [
  { panel: 'home', label: 'sidebar.left.home', icon: HomeFilled },
  { group: 'sidebar.left.groupCommon' },
  { panel: 'file-organize', label: 'sidebar.left.fileOrganize', icon: FolderOpened },
  { panel: 'batch-rename', label: 'sidebar.left.batchRename', icon: EditPen },
  { panel: 'duplicate-clean', label: 'sidebar.left.duplicateClean', icon: DeleteFilled },
  { panel: 'cleanup', label: 'sidebar.left.associatedCleanup', icon: Delete },
  { group: 'sidebar.left.groupPhoto' },
  { panel: 'fix-date', label: 'sidebar.left.fixDate', icon: Calendar },
  { panel: 'exif-clean', label: 'sidebar.left.exifClean', icon: Hide },
  { panel: 'write-gps', label: 'sidebar.left.writeGps', icon: Location },
  { panel: 'ai-classify', label: 'sidebar.left.aiClassify', icon: MagicStick },
  { panel: 'log-view', label: 'sidebar.left.logView', icon: Document },
]

function selectFunction(id: FunctionPanel) {
  activePanel.value = id
}
</script>

<style scoped>
.left-sidebar {
  height: 100%;
  display: flex;
  flex-direction: column;
  overflow-y: auto;
}

.menu-list {
  flex: 1;
  padding: 12px;
  display: flex;
  flex-direction: column;
  gap: 2px;
}

.menu-item {
  display: flex;
  align-items: center;
  gap: 8px;
  padding: 4px 12px;
  cursor: pointer;
  color: var(--text-secondary);
  font-size: 13px;
  transition: background 0.15s, color 0.15s, box-shadow 0.15s;
  border-radius: var(--radius-sm);
}

.menu-item:hover {
  background: var(--panel-2);
  color: var(--text);
  box-shadow: inset 0 0 0 1px var(--border-hairline);
}

.menu-item:focus-visible {
  outline: 2px solid var(--primary);
  outline-offset: -2px;
}

/* 激活项：品牌渐变软底 + 主色文字 + 内描边，选中态一眼可辨 */
.menu-item.active {
  background: var(--gradient-primary-soft);
  color: var(--primary-hover);
  box-shadow: inset 0 0 0 1px rgba(var(--primary-rgb), 0.28);
}

.menu-item .el-icon {
  font-size: var(--icon-md);
}

.menu-group-title {
  padding: 16px 12px 8px;
  font-size: 11px;
  color: var(--text-muted);
  text-transform: uppercase;
  letter-spacing: 0.5px;
}

.menu-footer {
  padding: 12px;
  border-top: 1px solid var(--border-hairline);
}
</style>
