<template>
  <span ref="el" class="lazy-thumb-anchor">
    <img v-if="src" class="lazy-thumb" :src="src" :class="$attrs.class" alt="" />
    <slot v-else />
  </span>
</template>

<script setup lang="ts">
import { ref, onMounted, onBeforeUnmount, watch } from 'vue'
import { invoke } from '@tauri-apps/api/core'
import type { FaceCrop } from '@/types'
import { loadThumbnail } from '@/utils/thumbBatcher'

defineOptions({ name: 'LazyThumb', inheritAttrs: false })

const props = defineProps<{ path: string; crop?: FaceCrop }>()

const src = ref<string>('')
const el = ref<HTMLElement | null>(null)
let observer: IntersectionObserver | null = null
// 列表复用同一组件实例时，先发出的请求可能后返回，用序号丢弃过期结果
let seq = 0

async function load() {
  const id = ++seq
  // 人脸裁剪缩略图走单独命令（带 crop 参数），普通缩略图走批量队列
  if (props.crop) {
    try {
      const thumb = await invoke<string>('get_face_thumbnail', { path: props.path, crop: props.crop })
      if (id === seq) src.value = thumb
    } catch {
      // 生成失败时保持占位（由插槽内容兜底）
    }
    return
  }
  try {
    const thumb = await loadThumbnail(props.path)
    if (id === seq) src.value = thumb
  } catch {
    // 生成失败时保持占位（由插槽内容兜底）
  }
}

// 组件实例被复用到另一张图时，旧缩略图会一直显示到新图加载完
watch(
  () => [props.path, props.crop] as const,
  () => {
    src.value = ''
    load()
  },
)

onMounted(() => {
  // display:contents 的元素本身没有盒子，IntersectionObserver 观察不到，
  // 因此观察它的父容器（每条记录自己的卡片/行），滚到可见时才读盘
  const target = el.value?.parentElement
  if (!target) {
    load()
    return
  }
  observer = new IntersectionObserver((entries) => {
    if (entries.some(e => e.isIntersecting)) {
      observer?.disconnect()
      observer = null
      load()
    }
  })
  observer.observe(target)
})

onBeforeUnmount(() => {
  observer?.disconnect()
  observer = null
})
</script>

<style scoped>
.lazy-thumb-anchor {
  display: contents;
}
</style>
