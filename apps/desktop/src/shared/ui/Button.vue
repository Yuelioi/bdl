<script setup lang="ts">
import { computed } from 'vue';

const {
  variant = 'primary',
  size = 'default',
  type = 'button',
  disabled = false,
} = defineProps<{
  variant?: 'primary' | 'secondary' | 'ghost' | 'danger';
  size?: 'default' | 'compact';
  type?: 'button' | 'submit' | 'reset';
  disabled?: boolean;
}>();

const color = computed(() => (variant === 'danger' ? 'error' : variant === 'primary' ? 'primary' : 'neutral'));
const uiVariant = computed(() => {
  if (variant === 'primary' || variant === 'danger') {
    return 'solid';
  }

  return variant === 'secondary' ? 'soft' : 'ghost';
});
const toneClass = computed(() => `variant-${variant}`);
const sizeClass = computed(() => `size-${size}`);
</script>

<template>
  <UButton :class="['ui-button', toneClass, sizeClass]" :color :variant="uiVariant" size="sm" :type :disabled>
    <slot />
  </UButton>
</template>

<style scoped>
.ui-button {
  border-radius: var(--radius-action);
  padding-inline: 0.875rem;
  min-width: 4.75rem;
  min-height: var(--height-button);
  justify-content: center;
  gap: var(--space-6);
  font-size: var(--font-13);
  font-weight: 500;
  white-space: nowrap;
}

.ui-button.variant-primary {
  background: var(--color-primary-button);
  color: #fff;
  font-weight: 600;
}

.ui-button.variant-primary:hover:not(:disabled) {
  background: var(--color-primary-button-hover);
}

:root[data-theme='dark'] .ui-button.variant-primary {
  color: var(--color-on-accent);
}

:root[data-theme='dark'] .ui-button.variant-primary:not(:disabled) {
  background-image: linear-gradient(120deg, rgb(255 255 255 / 18%), transparent 80%);
  box-shadow: inset 0 1px rgb(255 255 255 / 26%), 0 3px 14px rgb(251 114 153 / 18%);
}

.ui-button.variant-secondary {
  border: 0.0625rem solid var(--workspace-edge);
  color: var(--color-text);
  background: var(--ui-bg);
}

.ui-button.variant-ghost {
  color: var(--color-muted);
}

.ui-button.variant-secondary:hover:not(:disabled),
.ui-button.variant-ghost:hover:not(:disabled) {
  background: var(--color-accent-faint);
  color: var(--color-accent-strong);
}

.ui-button.variant-secondary:hover:not(:disabled) {
  border-color: var(--color-accent);
}

.ui-button.variant-danger {
  background: var(--color-danger);
  color: var(--color-on-danger);
}

.ui-button.variant-danger:hover:not(:disabled) {
  background: color-mix(in srgb, var(--color-danger) 90%, var(--color-text-strong));
}

.ui-button.size-compact {
  min-width: 0;
  min-height: 1.75rem;
  height: 1.75rem;
  padding-inline: var(--space-12);
  font-size: var(--font-12);
}
</style>
