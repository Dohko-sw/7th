import { createApp } from 'vue'
import './style.css'
import App from './App.vue'
import { say, watchAreas } from './host'
import './store'

const wrong = (e: unknown): void => {
  const text = e instanceof Error ? `${e.message} ${e.stack ?? ''}` : String(e)
  say('ui.error', { text: text.slice(0, 600) })
}
addEventListener('error', (e) => wrong(e.error ?? e.message))
addEventListener('unhandledrejection', (e) => wrong(e.reason))
// Drawn for 1080 lines, and as large to the eye on any screen.
const fit = (): void => {
  document.documentElement.style.fontSize = `${16 * Math.min(innerHeight / 1080, innerWidth / 1720)}px`
}
addEventListener('resize', fit)
fit()
const app = createApp(App)
app.config.errorHandler = wrong
app.mount('#app')
watchAreas()
say('ui.ready', {})
