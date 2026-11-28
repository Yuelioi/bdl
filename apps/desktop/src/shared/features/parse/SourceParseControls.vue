<script setup lang="ts">
import UiButton from '../../ui/Button.vue'
import ParseActivityStatus from '../../ui/ParseActivityStatus.vue'

const {
  hasMore,
  loading = false,
  parsingAll = false,
  stopping = false,
  sourceId,
  initial = false,
} = defineProps<{
  hasMore: boolean
  loading?: boolean
  parsingAll?: boolean
  stopping?: boolean
  sourceId?: string
  initial?: boolean
}>()
const emit = defineEmits<{ parseAll: []; stop: [] }>()
</script>

<template>
  <div v-if="parsingAll || loading || initial || hasMore" class="source-parse-controls">
    <template v-if="parsingAll || loading">
      <span v-if="!stopping" class="paced-parse-status" role="status">
        <ParseActivityStatus v-if="sourceId" :source-id="sourceId" />
        <span v-else>正在解析…</span>
      </span>
      <UiButton variant="secondary" :disabled="stopping" @click="emit('stop')">
        <UIcon name="i-tabler-player-stop" class="size-4" aria-hidden="true" />
        {{ stopping ? '正在停止…' : '停止解析' }}
      </UiButton>
    </template>
    <template v-else-if="initial || hasMore">
      <UiButton :variant="initial ? 'primary' : 'secondary'" @click="emit('parseAll')">
        <UIcon name="i-tabler-player-play" class="size-4" aria-hidden="true" />
        {{ initial ? '解析' : '继续解析' }}
      </UiButton>
    </template>
  </div>
</template>

<style scoped>
.paced-parse-status {
  min-height: 28px;
  display: inline-flex;
  align-items: center;
  color: var(--color-muted);
  font-size: var(--font-12);
  white-space: nowrap;
}

.source-parse-controls {
  min-width: 0;
  min-height: 28px;
  display: flex;
  flex-wrap: wrap;
  align-items: center;
  justify-content: flex-end;
  gap: var(--space-8);
}

@media (width <= 700px) {
  .source-parse-controls > .ui-button {
    position: relative;
    min-height: 2rem;
    min-width: 0;
    padding: var(--space-4) var(--space-8);
  }

  .source-parse-controls > .ui-button::after {
    position: absolute;
    inset: -0.5rem 0;
    content: '';
  }

  .source-parse-controls {
    padding-block: var(--space-8);
    justify-content: flex-end;
    gap: var(--space-6);
  }
}
</style>
