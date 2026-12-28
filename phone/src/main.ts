import { createApp } from 'vue'
import '@/ui/tokens.css'
import '@/ui/foundation.css'
import '@/ui/controls.css'
import '@/ui/overlays.css'
import '@/ui/settings.css'
import './style.css'
import App from './App.vue'
import { say } from './host'
import './store'

const wrong = (e: unknown): void => {
  const text = e instanceof Error ? `${e.message} ${e.stack ?? ''}` : String(e)
  say('ui.error', { text: text.slice(0, 600) })
}
addEventListener('error', (e) => wrong(e.error ?? e.message))
addEventListener('unhandledrejection', (e) => wrong(e.reason))
const app = createApp(App)
app.config.errorHandler = wrong
app.mount('#app')
say('ui.ready')
