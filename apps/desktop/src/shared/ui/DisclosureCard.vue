<script setup lang="ts">
import { ref } from 'vue';
defineOptions({ inheritAttrs: false });
defineProps<{ title: string; icon: string; flat?: boolean }>();
const expanded = ref(false);
const panel = ref<HTMLDetailsElement>();
function expand() {
  if (!panel.value) return;
  panel.value.open = true;
  panel.value.scrollIntoView({ block: 'start' });
}
defineExpose({ expand });
</script>

<template>
  <slot v-if="flat" />
  <details
    v-else
    ref="panel"
    class="disclosure-card workspace-surface"
    v-bind="$attrs"
    @toggle="expanded = !!panel?.open"
  >
    <summary role="button" :aria-expanded="expanded">
      <UIcon :name="icon" class="size-4 text-muted" aria-hidden="true" />
      <span>{{ title }}</span>
      <span v-if="$slots.meta" class="disclosure-meta"><slot name="meta" /></span>
      <UIcon name="i-tabler-chevron-right" class="disclosure-chevron ms-auto size-4" aria-hidden="true" />
    </summary>
    <div class="disclosure-body"><slot /></div>
  </details>
</template>

<style scoped>
.disclosure-card {
  min-width: 0;
}

.disclosure-meta {
  font-size: var(--font-12);
  font-weight: 400;
  color: var(--workspace-muted);
}

summary {
  display: flex;
  align-items: center;
  gap: var(--space-8);
  min-height: 3.5rem;
  padding: var(--space-12) 1.25rem;
  border-radius: inherit;
  cursor: pointer;
  font-size: var(--font-14);
  font-weight: 600;
}

summary:hover {
  background: var(--color-accent-faint);
}

summary .iconify:first-child {
  color: var(--color-accent-strong);
  font-size: 1.125rem;
}

summary::-webkit-details-marker {
  display: none;
}

details[open] > summary {
  border-bottom: 1px solid var(--workspace-edge);
  border-radius: var(--workspace-radius) var(--workspace-radius) 0 0;
}

details[open] > summary .disclosure-chevron {
  transform: rotate(90deg);
}

.disclosure-body {
  display: grid;
  grid-template-columns: minmax(0, 1fr);
  gap: var(--space-16);
  padding: var(--space-16);
}

@container detail-page (width < 34rem) {
  summary {
    min-height: 2.875rem;
    padding: var(--space-8) var(--space-12);
  }

  .disclosure-body {
    padding: var(--space-12);
  }
}
</style>
