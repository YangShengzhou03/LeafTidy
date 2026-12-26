<template>
  <div class="image-grid">
    <div
      v-for="item in visibleItems"
      :key="item.path"
      class="image-card"
      :class="{ selected: isSelected(item.path) }"
      role="button"
      tabindex="0"
      :aria-pressed="isSelected(item.path)"
      :aria-label="item.name"
      @click="toggle(item.path)"
      @keydown.enter.prevent="toggle(item.path)"
      @keydown.space.prevent="toggle(item.path)"
    >
      <div class="image-preview">
        <LazyThumb :path="item.path" class="preview-thumb">
          <div class="preview-placeholder">{{ item.name }}</div>
        </LazyThumb>
        <div class="select-overlay" v-if="isSelected(item.path)">
          <SuccessFilled class="check-icon" />
        </div>
      </div>
      <div class="image-info">
        <span class="image-name clickable" role="button" tabindex="0" :title="item.path"
          @click.stop="emit('open', item.path)" @keydown.enter.stop.prevent="emit('open', item.path)"
          @keydown.space.stop.prevent="emit('open', item.path)">
          {{ item.name }}
        </span>
        <span class="image-variance" v-if="item.variance != null && item.variance > 0">
          {{ t('lq.variance', { v: Math.round(item.variance) }) }}
        </span>
        <span class="image-reason">{{ item.reason ? `[${item.reason}]` : '' }}</span>
      </div>
    </div>
    <div v-if="hasMore" ref="sentinelRef" class="grid-sentinel"></div>
  </div>
</template>

<script setup lang="ts">
/// 通用图片选择网格：缩略图卡片 + 选中态 + 点击文件名打开。
/// 选择集合通过 v-model 双向绑定（string[] 路径）。
import { computed } from 'vue'
import { SuccessFilled } from '@element-plus/icons-vue'
import LazyThumb from '@/components/LazyThumb.vue'
import { useProgressiveList } from '@/composables/useProgressiveList'
import { t } from '@/i18n'

const props = defineProps<{
  items: Array<{ path: string; name: string; variance?: number; reason?: string }>
  modelValue: string[]
}>()

const emit = defineEmits<{
  (e: 'update:modelValue', value: string[]): void
  (e: 'open', path: string): void
}>()

// 选中集合的 O(1) 视图，避免大网格下 includes 判断退化为 O(n·m)
const selectedSet = computed(() => new Set(props.modelValue))

// 大网格按需挂载，滚动到底部自动追加
const { visible: visibleItems, hasMore, sentinelRef } = useProgressiveList(computed(() => props.items))

function isSelected(path: string) {
  return selectedSet.value.has(path)
}

function toggle(path: string) {
  const next = isSelected(path)
    ? props.modelValue.filter((p) => p !== path)
    : [...props.modelValue, path]
  emit('update:modelValue', next)
}
</script>

<style scoped>
.image-grid {
  display: grid;
  grid-template-columns: repeat(auto-fill, minmax(140px, 1fr));
  gap: 12px;
}

.image-card {
  position: relative;
  border-radius: var(--radius-md);
  background: var(--panel-2);
  padding: 8px;
  cursor: pointer;
  transition: border-color 0.15s, box-shadow 0.15s;
  border: 1px solid var(--border-hairline);
  box-shadow: var(--shadow-1);
}

.image-card:hover {
  border-color: rgba(var(--primary-rgb), 0.35);
  box-shadow: var(--shadow-2);
}

.image-card.selected {
  border-color: var(--primary);
  box-shadow: 0 0 0 1px var(--primary), 0 4px 12px rgba(var(--primary-rgb), 0.25);
}

.image-preview {
  position: relative;
  width: 100%;
  aspect-ratio: 1;
  border-radius: var(--radius-sm);
  overflow: hidden;
  background: var(--panel);
}

/* 正片叠底暗角：照片边缘压暗后融入深色卡片，过渡更自然 */
.image-preview::after {
  content: '';
  position: absolute;
  inset: 0;
  border-radius: inherit;
  pointer-events: none;
  background: radial-gradient(120% 120% at 50% 35%, transparent 55%, rgba(0, 0, 0, 0.38) 100%);
  mix-blend-mode: multiply;
}

.preview-thumb {
  width: 100%;
  height: 100%;
  object-fit: cover;
}

.preview-placeholder {
  width: 100%;
  height: 100%;
  display: flex;
  align-items: center;
  justify-content: center;
  font-size: 11px;
  color: var(--text-muted);
  text-align: center;
  padding: 4px;
}

.select-overlay {
  position: absolute;
  top: 4px;
  right: 4px;
  width: 20px;
  height: 20px;
  border-radius: 50%;
  background: var(--gradient-primary);
  box-shadow: 0 2px 6px rgba(var(--primary-rgb), 0.4);
  display: flex;
  align-items: center;
  justify-content: center;
}

.check-icon {
  color: var(--white);
  font-size: var(--icon-sm);
}

.image-info {
  display: flex;
  flex-direction: column;
  gap: 2px;
  margin-top: 6px;
}

.image-name {
  font-size: 12px;
  color: var(--text);
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}

.image-variance {
  font-size: 11px;
  color: var(--text-muted);
}

.image-reason {
  font-size: 11px;
  color: var(--primary);
}

.image-card:focus-visible,
.image-name:focus-visible {
  outline: 2px solid var(--primary);
  outline-offset: 2px;
}

.grid-sentinel {
  grid-column: 1 / -1;
  height: 1px;
}
</style>
