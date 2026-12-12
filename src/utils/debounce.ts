/// 简易 debounce：连续调用只执行最后一次；返回函数带 cancel 用于卸载时清理定时器。
export interface DebouncedFunction<A extends unknown[]> {
  (...args: A): void
  cancel: () => void
}

export function debounce<A extends unknown[]>(fn: (...args: A) => void, ms: number): DebouncedFunction<A> {
  let timer: ReturnType<typeof setTimeout> | undefined
  const run = (...args: A) => {
    if (timer) clearTimeout(timer)
    timer = setTimeout(() => { fn(...args); timer = undefined }, ms)
  }
  run.cancel = () => {
    if (timer) clearTimeout(timer)
    timer = undefined
  }
  return run
}
