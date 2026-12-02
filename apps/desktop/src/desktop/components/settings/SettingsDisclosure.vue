<script setup lang="ts">
defineProps<{ title: string; icon: string }>();
</script>

<template>
  <details class="settings-disclosure">
    <summary>
      <UIcon :name="icon" class="size-4 text-muted" aria-hidden="true" />
      {{ title }}
      <UIcon name="i-tabler-chevron-right" class="disclosure-chevron ms-auto size-4" aria-hidden="true" />
    </summary>
    <div class="disclosure-body"><slot /></div>
  </details>
</template>

<style scoped>
.settings-disclosure {
  border: 1px solid var(--detail-edge);
  background: var(--detail-surface);
  border-radius: var(--radius-8);
}

summary {
  display: flex;
  align-items: center;
  gap: var(--space-8);
  min-height: 2.75rem;
  padding: var(--space-8) var(--space-16);
  border-radius: inherit;
  background: var(--detail-tint);
  cursor: pointer;
  font-size: var(--font-14);
  font-weight: 500;
}

summary::-webkit-details-marker {
  display: none;
}

details[open] > summary {
  border-bottom: 1px solid var(--detail-edge);
  border-radius: var(--radius-8) var(--radius-8) 0 0;
}

details[open] > summary .disclosure-chevron {
  transform: rotate(90deg);
}

.disclosure-body {
  display: grid;
  gap: var(--space-16);
  padding: var(--space-16);
}

.disclosure-body :deep(.settings-card) {
  border: 0;
  padding: 0;
}

.disclosure-body :deep(.settings-card-heading) {
  margin: 0;
  padding: 0 0 var(--space-6);
  min-height: 0;
  border-radius: 0;
  background: transparent;
}
</style>
