import { computed, onBeforeUnmount, ref, watch, type Ref } from 'vue'

const DEFAULT_BATCH = 60

/**
 * 大列表按需渲染：首屏只挂载一批条目，哨兵进入视口再追加一批。
 * 避免上千条时一次性创建全部 DOM 与缩略图观察器。
 */
export function useProgressiveList<T>(source: Ref<T[]>, batchSize = DEFAULT_BATCH) {
  const limit = ref(batchSize)
  const visible = computed(() => source.value.slice(0, limit.value))
  const hasMore = computed(() => limit.value < source.value.length)

  const sentinelRef = ref<HTMLElement | null>(null)
  let observer: IntersectionObserver | null = null

  const observe = () => {
    observer?.disconnect()
    observer = null
    const el = sentinelRef.value
    if (!el) return
    observer = new IntersectionObserver((entries) => {
      if (entries.some((entry) => entry.isIntersecting)) {
        limit.value = Math.min(limit.value + batchSize, source.value.length)
      }
    })
    observer.observe(el)
  }

  // limit 变化后重新观察，保证哨兵仍在视口内时继续补足，直到填满或加载完
  watch([source, sentinelRef, limit], () => {
    if (limit.value > source.value.length) limit.value = Math.max(batchSize, source.value.length)
    observe()
  })

  onBeforeUnmount(() => observer?.disconnect())

  return { visible, hasMore, sentinelRef }
}
