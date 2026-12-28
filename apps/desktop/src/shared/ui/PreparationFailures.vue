<script setup lang="ts">
import { computed, ref } from 'vue'
import { videoUnavailable } from '../utils/preparationErrors'
import ErrorDetails from './ErrorDetails.vue'
import UiButton from './Button.vue'
import UiSelect from './Select.vue'

const { failures, canRetry } = defineProps<{
  failures: { partId: string; title: string; message: string; detail?: string; code?: string }[]
  canRetry: boolean
}>()
const emit = defineEmits<{ openSettings: []; retry: [partId: string] }>()
const selected = ref('')
const current = computed(() => failures.find(failure => failure.partId === selected.value) ?? failures[0])
const options = computed(() => failures.map((failure, i) => ({ value: failure.partId, label: `${i + 1}. ${failure.title}` })))
</script>

<template>
  <div v-if="current" class="grid min-w-0 gap-2 text-(length:--font-13)">
    <UiSelect
      v-if="failures.length > 1" label="查看失败项" :options :model-value="current.partId"
      @update:model-value="selected = $event"
    />
    <strong v-else class="line-clamp-2 font-medium wrap-anywhere" :title="current.title">{{ current.title }}</strong>
    <div class="flex flex-wrap items-center gap-2">
      <p class="m-0 min-w-0 flex-1 basis-56 wrap-anywhere" :class="current.code === videoUnavailable ? 'text-(--color-text)' : 'text-(--color-danger)'">
        {{ current.message }}
      </p>
      <UiButton v-if="failures.length > 1 && canRetry" size="compact" variant="secondary" @click="emit('retry', current.partId)">重试此项</UiButton>
    </div>
    <ErrorDetails v-if="current.detail" :key="current.partId" :detail="current.detail" @open-settings="emit('openSettings')" />
  </div>
</template>
