import { createApp } from 'vue'
import { provideGlobalConfig } from 'element-plus'
import zhCn from 'element-plus/dist/locale/zh-cn.mjs'
import zhTw from 'element-plus/dist/locale/zh-tw.mjs'
import en from 'element-plus/dist/locale/en.mjs'
import App from './App.vue'
import { loadSettings } from './utils/settings'
import { reportFrontendError } from './utils/frontendLog'
import 'element-plus/dist/index.css'
// EP 内置暗色变量主题：html.dark 上提供完整 --el-* 变量集，components.css 再映射品牌色
import 'element-plus/theme-chalk/dark/css-vars.css'
import './styles/components.css'

// 渲染前读取语言，避免首帧闪烁；默认简体中文
const saved = loadSettings()

const epLocales = { 'zh-CN': zhCn, 'zh-TW': zhTw, 'en': en }
const lang = saved.language in epLocales ? saved.language : 'zh-CN'
document.documentElement.lang = lang

const app = createApp(App)

// 全局错误处理 —— 防止未捕获异常导致白屏
app.config.errorHandler = (err, instance, info) => {
  console.error(`[Vue Error] ${info}:`, err)
  reportFrontendError(`前端错误(${info})`, err)
}

// 全局未处理 Promise 拒绝监听
window.addEventListener('unhandledrejection', (event) => {
  console.error('[Unhandled Promise Rejection]:', event.reason)
  reportFrontendError('未处理Promise拒绝', event.reason)
})

// 组件由 unplugin-vue-components 按需自动注册；这里只注入全局配置（语言），
// 保证 ElMessage/ElMessageBox 等命令式组件的文案跟随当前语言
provideGlobalConfig({ locale: epLocales[lang] }, app)
app.mount('#app')

// 兜底：窗口配置为 visible:false，正常由 App.vue onMounted 显示；
// 若前端初始化在挂载前异常，窗口将永不显示，8s 后强制显示
setTimeout(() => {
  import('@tauri-apps/api/window')
    .then(({ getCurrentWindow }) => getCurrentWindow().show())
    .catch(() => {})
}, 8000)
