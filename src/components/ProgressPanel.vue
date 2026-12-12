<template>
  <div class="progress-panel">
    <div class="progress-header">
      <span class="progress-title">{{ title }}</span>
      <span class="progress-percent">{{ percentage.toFixed(1) }}%</span>
    </div>
    <el-progress :percentage="percentage" :stroke-width="12" :show-text="false" class="progress-bar" />
    <div class="progress-stats">
      <span
        v-for="(stat, i) in stats"
        :key="i"
        :class="stat.type ? `stat-${stat.type}` : undefined"
      >{{ stat.text }}</span>
    </div>
    <div class="progress-current" v-if="currentItem">
      <span class="current-label">{{ currentLabel }}</span>
      <span class="current-file">{{ currentItem }}</span>
    </div>
  </div>
</template>

<script setup lang="ts">
/**
 * 通用任务进度面板：标题 + 百分比 + 进度条 + 统计项 + 当前文件。
 * 各业务页把各自的进度对象映射成 stats 传入，避免重复结构。
 */
defineProps<{
  title: string
  percentage: number
  stats: Array<{ text: string; type?: 'default' | 'success' | 'danger' | 'primary' }>
  currentItem?: string
  currentLabel?: string
}>()
</script>

<style scoped>
.progress-panel {
  background: var(--panel);
  border: 1px solid var(--border-hairline);
  border-radius: var(--radius-lg);
  padding: 20px;
  margin-bottom: 20px;
  box-shadow: var(--shadow-1);
}

.progress-header {
  display: flex;
  justify-content: space-between;
  align-items: center;
  margin-bottom: 12px;
}

.progress-title {
  font-size: 14px;
  font-weight: 500;
  color: var(--text);
}

.progress-percent {
  font-size: 16px;
  font-weight: 600;
  color: var(--primary);
}

.progress-bar {
  margin-bottom: 12px;
}

.progress-stats {
  display: flex;
  gap: 16px;
  font-size: 12px;
  color: var(--text-muted);
}

.stat-success {
  color: var(--success);
}

.stat-danger {
  color: var(--danger);
}

.stat-primary {
  color: var(--primary);
  font-weight: 500;
}

.progress-current {
  display: flex;
  align-items: center;
  gap: 8px;
  margin-top: 12px;
  padding: 8px 12px;
  background: var(--panel-2);
  border: 1px solid var(--border-hairline);
  border-radius: var(--radius-xs);
}

.current-label {
  font-size: 12px;
  color: var(--text-muted);
  flex-shrink: 0;
}

.current-file {
  font-size: 12px;
  color: var(--text);
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}
</style>
