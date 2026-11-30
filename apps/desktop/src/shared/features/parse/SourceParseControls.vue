<script setup lang="ts">
import UiButton from '../../ui/Button.vue'
import ParseStopButton from '../../ui/ParseStopButton.vue'

const {
  hasMore,
  loading = false,
  parsingAll = false,
  stopping = false,
  sourceId,
} = defineProps<{
  hasMore: boolean
  loading?: boolean
  parsingAll?: boolean
  stopping?: boolean
  sourceId?: string
}>()
const emit = defineEmits<{ parseAll: []; stop: [] }>()
</script>

<template>
  <div v-if="parsingAll || loading || hasMore" class="source-parse-controls">
    <ParseStopButton v-if="parsingAll || loading" :source-id="sourceId" :stopping="stopping" @stop="emit('stop')" />
    <template v-else-if="hasMore">
      <UiButton variant="secondary" @click="emit('parseAll')">
        <UIcon name="i-tabler-player-play" class="size-4" aria-hidden="true" />
        继续解析
      </UiButton>
    </template>
  </div>
</template>

<style scoped>
.source-parse-controls {
  display: flex;
  flex: none;
  align-items: center;
}

.source-parse-controls > .ui-button {
  width: 6.25rem;
  min-height: 2rem;
  padding: var(--space-4) var(--space-8);
}
</style>
