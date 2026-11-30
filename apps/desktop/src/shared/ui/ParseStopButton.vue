<script setup lang="ts">
import { computed, onMounted, onUnmounted, ref, watch } from 'vue'
import UiButton from './Button.vue'
import { parseProgress } from '../api/tauri'
import { useParseStore } from '../stores/parse'

const props = withDefaults(defineProps<{ sourceId?: string; stopping?: boolean; action?: string }>(), { action: '停止解析' })
const emit = defineEmits<{ stop: [] }>()
const parse = useParseStore()
const now = ref(Date.now())
const waitingUntil = ref(0)
const seconds = computed(() => Math.max(0, Math.ceil((waitingUntil.value - now.value) / 1000)))
const updateClock = () => { now.value = Date.now() }
let clock: ReturnType<typeof setInterval> | undefined
onMounted(() => {
  clock = setInterval(updateClock, 250)
  document.addEventListener('visibilitychange', updateClock)
  window.addEventListener('focus', updateClock)
})
const queued = ref(false)
let generation = 0
let timer: ReturnType<typeof setTimeout> | undefined

watch(() => props.sourceId, (sourceId) => {
  const current = ++generation
  clearTimeout(timer)
  waitingUntil.value = 0
  queued.value = false
  if (!sourceId) return
  const poll = async () => {
    try {
      const requestedAt = Date.now()
      const operationId = parse.operationsBySource[sourceId]?.[0]
      const progress = operationId ? await parseProgress(operationId) : { active: false, waiting_seconds: 0, queued: false }
      if (current !== generation) return
      waitingUntil.value = progress.active ? requestedAt + progress.waiting_seconds * 1000 : 0
      updateClock()
      queued.value = progress.active && progress.queued
    } catch {
      // Keep the activity label when a status update is unavailable.
    }
    if (current === generation) timer = setTimeout(() => { void poll() }, 500)
  }
  void poll()
}, { immediate: true })

onUnmounted(() => {
  generation++
  clearTimeout(timer)
  clearInterval(clock)
  document.removeEventListener('visibilitychange', updateClock)
  window.removeEventListener('focus', updateClock)
})
</script>

<template>
  <UiButton
variant="secondary" size="compact" class="parse-stop" :class="{ resting: seconds > 0 && !stopping }"
    :disabled="stopping" :aria-label="action" :title="action" @click="emit('stop')">
    <UIcon name="i-tabler-player-stop" class="size-4 shrink-0" aria-hidden="true" />
    {{ stopping ? '正在停止' : seconds > 0 ? '休息中' : queued ? '排队中' : action }}
  </UiButton>
</template>

<style scoped>
.parse-stop {
  width: 6.25rem;
  flex: none;
}

.parse-stop.resting {
  color: var(--color-accent-strong);
  border-color: var(--color-accent-soft);
  background: linear-gradient(105deg, var(--color-accent-faint), var(--color-inset));
}
</style>
