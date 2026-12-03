<script setup lang="ts">
defineProps<{ checked: boolean | 'indeterminate'; corner?: boolean }>();
</script>

<template>
  <span class="selection-mark" :class="{ checked, corner }" aria-hidden="true">
    <UIcon v-if="checked" :name="checked === 'indeterminate' ? 'i-tabler-minus' : 'i-tabler-check'" />
  </span>
</template>

<style scoped>
.selection-mark {
  display: grid;
  place-items: center;
  flex: none;
  width: 1.25rem;
  height: 1.25rem;
  border: 1px solid var(--color-border-strong);
  border-radius: 50%;
  background: var(--color-surface);
  font-size: 1rem;
  pointer-events: none;
}

.checked {
  border-color: var(--brand-pink);
  color: white;
  background: var(--brand-pink);
  box-shadow: 0 2px 6px color-mix(in srgb, var(--color-accent) 35%, transparent);
}

.corner {
  position: absolute;
  right: 0.625rem;
  top: 0.625rem;
}
</style>
