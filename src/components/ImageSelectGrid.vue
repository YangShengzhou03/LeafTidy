<template>
  <div class="image-grid">
    <div
      v-for="item in items"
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
        <span class="image-name clickable" :title="item.path" @click.stop="emit('open', item.path)">
          {{ item.name }}
        </span>
        <span class="image-variance" v-if="item.variance != null && item.variance > 0">
          {{ t('lq.variance', { v: Math.round(item.variance) }) }}
        </span>
        <span class="image-reason">{{ item.reason ? `[${item.reason}]` : '' }}</span>
      </div>
    </div>
  </div>
</template>

<script setup lang="ts">
/// 通用图片选择网格：缩略图卡片 + 选中态 + 点击文件名打开。
/// 选择集合通过 v-model 双向绑定（string[] 路径）。
import { SuccessFilled } from '@element-plus/icons-vue'
import LazyThumb from '@/components/LazyThumb.vue'
import { t } from '@/i18n'

const props = defineProps<{
  items: Array<{ path: string; name: string; variance?: number; reason?: string }>
  modelValue: string[]
}>()

const emit = defineEmits<{
  (e: 'update:modelValue', value: string[]): void
  (e: 'open', path: string): void
}>()

function isSelected(path: string) {
  return props.modelValue.includes(path)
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
  border-radius: 8px;
  background: var(--panel-2);
  padding: 8px;
  cursor: pointer;
  transition: all 0.15s;
  border: 2px solid transparent;
}

.image-card:hover {
  border-color: rgba(var(--primary-rgb), 0.3);
}

.image-card.selected {
  border-color: var(--primary);
}

.image-preview {
  position: relative;
  width: 100%;
  aspect-ratio: 1;
  border-radius: 6px;
  overflow: hidden;
  background: var(--panel);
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
  background: var(--primary);
  display: flex;
  align-items: center;
  justify-content: center;
}

.check-icon {
  color: var(--white);
  font-size: 12px;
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
</style>
