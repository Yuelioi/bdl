<script setup lang="ts">
import UiButton from './Button.vue';
import SelectionMark from './SelectionMark.vue';

const model = defineModel<boolean | 'indeterminate'>({ default: false });
const {
  label,
  disabled = false,
  compact = false,
  selectAll = false,
  mark = false,
  onCover = false,
} = defineProps<{
  label: string;
  disabled?: boolean;
  compact?: boolean;
  selectAll?: boolean;
  mark?: boolean;
  onCover?: boolean;
}>();
</script>

<template>
  <UiButton
    v-if="selectAll"
    class="selection-toggle"
    variant="secondary"
    role="checkbox"
    :aria-checked="model === 'indeterminate' ? 'mixed' : model"
    :disabled
    @click="model = model !== true"
  >
    <SelectionMark :checked="model" />
    {{ label }}
  </UiButton>
  <button
    v-else-if="mark"
    type="button"
    class="mark-toggle"
    role="checkbox"
    :aria-label="label"
    :aria-checked="model === 'indeterminate' ? 'mixed' : model"
    :disabled
    @click="model = model !== true"
  >
    <SelectionMark :checked="model" />
  </button>
  <UCheckbox
    v-else
    v-model="model"
    class="ui-checkbox"
    :class="{ compact, 'on-cover': onCover }"
    color="primary"
    size="sm"
    icon="i-tabler-check"
    :label
    :aria-label="label"
    :disabled
    :ui="{
      root: compact ? 'items-center gap-0' : 'items-center gap-2',
      container: 'h-4',
      base: 'ui-checkbox-box size-4 rounded-md',
      wrapper: 'ms-0',
      label: compact ? 'sr-only' : 'ui-checkbox-label leading-5 font-semibold text-(--color-text)',
      icon: 'size-3',
    }"
  />
</template>

<style scoped>
.ui-checkbox {
  min-height: 1.75rem;
  align-items: center;
}

.ui-checkbox.compact {
  min-height: 1.125rem;
}

.mark-toggle {
  display: grid;
  place-items: center;
  align-self: stretch;
  min-width: 2.5rem;
  min-height: 3rem;
  flex: none;
}

.ui-checkbox :deep(.ui-checkbox-label) {
  font-size: var(--ui-checkbox-label-size, 0.8125rem);
}

.ui-checkbox :deep(.ui-checkbox-box) {
  border: 0.0625rem solid var(--color-border-strong, var(--color-border));
  background: var(--color-surface);
  box-shadow: none;
}

.ui-checkbox :deep(.ui-checkbox-box[data-state='checked']),
.ui-checkbox :deep(.ui-checkbox-box[data-state='indeterminate']) {
  border-color: var(--color-accent);
  background: var(--color-accent);
  color: var(--color-on-accent);
  box-shadow: none;
}

.selection-toggle.ui-button {
  min-width: 0;
  gap: var(--space-8);
  padding: 0.25rem 0.75rem 0.25rem 0.375rem;
}

.selection-toggle:not([aria-checked='false']) {
  border-color: var(--color-accent);
  background: var(--color-accent-faint);
}

/* Anchor the control to the photograph; keep its touch area separate from navigation. */
.ui-checkbox.on-cover {
  position: absolute;
  z-index: 2;
  inset: var(--check-inset, 0.5rem) auto auto var(--check-inset, 0.5rem);
}

.on-cover :deep(.ui-checkbox-box) {
  box-shadow: 0 1px 3px rgb(0 0 0 / 35%);
}

.on-cover :deep(.ui-checkbox-box)::after {
  content: '';
  position: absolute;
  inset: -0.45rem;
}
</style>
