<script setup lang="ts">
import { computed } from 'vue';
import { isMobilePlatform } from '../platform/environment';

const model = defineModel<boolean>({ default: false });
const {
  title,
  description,
  fixedHeight = false,
  size = 'default',
  dismissible = true,
  centered = false,
  showClose = true,
  workspaceIcon,
} = defineProps<{
  title: string;
  description?: string;
  fixedHeight?: boolean;
  size?: 'compact' | 'default' | 'wide';
  dismissible?: boolean;
  centered?: boolean;
  showClose?: boolean;
  workspaceIcon?: string;
}>();

const desktopIcon = computed(() => !isMobilePlatform() && workspaceIcon);
const modalUi = computed(() => ({
  overlay: isMobilePlatform() && !centered
    ? 'bdl-dialog-overlay bdl-dialog-mobile-overlay bg-black/35 dark:bg-black/60'
    : 'bdl-dialog-overlay bg-black/35 dark:bg-black/60',
  content: [
    'bdl-dialog-content',
    isMobilePlatform() ? '' : 'workspace-canvas workspace-dialog',
    size === 'wide' ? 'max-w-[57.5rem]' : size === 'compact' ? 'max-w-[24rem]' : 'max-w-[35rem]',
    fixedHeight ? 'bdl-dialog-fixed' : '',
  ].join(' '),
  header: 'min-w-0 shrink-0 px-5 py-4 sm:px-5 sm:py-4',
  wrapper: desktopIcon.value ? 'dialog-with-icon min-w-0 flex-1 pr-8' : 'min-w-0 flex-1 pr-8',
  close: 'rounded-full',
  title: 'min-w-0 truncate text-(length:--font-16) font-semibold',
  description: 'truncate text-(length:--font-12)',
  body: fixedHeight
    ? 'min-h-0 flex-1 overflow-hidden px-5 pb-4 pt-0 sm:px-5 sm:pb-4 sm:pt-0'
    : 'min-h-0 overflow-y-auto px-5 py-4 sm:px-5 sm:py-4',
  footer: 'shrink-0 justify-end flex-wrap sm:flex-nowrap px-5 py-3 sm:px-5 sm:py-3',
}));
</script>

<template>
  <UModal
    v-model:open="model"
    :title
    :description
    :dismissible
    scrollable
    :ui="modalUi"
    close-icon="i-tabler-x"
    :close="showClose ? { color: 'neutral', variant: 'ghost', size: 'sm' } : false"
  >
    <template v-if="desktopIcon" #title>
      <span class="dialog-heading-icon" aria-hidden="true"><UIcon :name="desktopIcon" /></span>{{ title }}
    </template>
    <template #body>
      <div class="dialog-body" :class="{ 'dialog-body-fixed': fixedHeight }">
        <slot />
      </div>
    </template>
    <template v-if="$slots.footer" #footer>
      <slot name="footer" />
    </template>
  </UModal>
</template>

<style>
/* The scrollable modal nests content in its overlay, so grid centering needs no CSS translate. */
.bdl-dialog-overlay {
  --bdl-dialog-viewport-height: 100vh;
  --bdl-dialog-gap-top: max(1rem, var(--bdl-layout-safe-area-top));
  --bdl-dialog-gap-bottom: max(1rem, var(--bdl-layout-safe-area-bottom));
  --bdl-dialog-available-height: calc(
    var(--bdl-dialog-viewport-height) - var(--bdl-dialog-gap-top) - var(--bdl-dialog-gap-bottom)
  );

  padding: var(--bdl-dialog-gap-top) max(1rem, var(--bdl-layout-safe-area-right)) var(--bdl-dialog-gap-bottom)
    max(1rem, var(--bdl-layout-safe-area-left));
}

.bdl-dialog-content {
  width: 100%;
  max-height: var(--bdl-dialog-available-height);
  overflow: hidden;
}

.bdl-dialog-fixed {
  height: 40rem;
}

.bdl-dialog-content.workspace-dialog {
  border: 1px solid var(--workspace-edge);
  border-radius: var(--workspace-radius);
  box-shadow: 0 16px 56px light-dark(rgb(36 37 68 / 22%), rgb(0 0 0 / 44%));
}

.workspace-dialog > :is([data-slot='header'], [data-slot='footer']) {
  border-color: var(--workspace-edge);
  background: var(--workspace-panel);
}

.workspace-dialog > [data-slot='header'] .dialog-with-icon {
  position: relative;
  padding-inline-start: 2.875rem;
}

.workspace-dialog .dialog-heading-icon {
  position: absolute;
  display: grid;
  place-items: center;
  font-size: 1.125rem;
  inset-inline-start: 0;
  top: 50%;
  transform: translateY(-50%);
  width: 2.125rem;
  height: 2.125rem;
  padding: var(--space-8);
  border-radius: var(--radius-12);
  background: var(--color-accent-faint);
  color: var(--color-accent-strong);
}

@media (height <= 40rem) {
  .workspace-dialog > :is([data-slot='header'], [data-slot='body'], [data-slot='footer']) {
    padding-block: var(--space-10);
  }
}

.bdl-dialog-mobile-overlay {
  align-content: end;
  padding: max(2.75rem, var(--bdl-layout-safe-area-top)) 0 var(--bdl-layout-safe-area-bottom);
}

.bdl-dialog-mobile-overlay .bdl-dialog-fixed {
  height: min(44rem, var(--bdl-dialog-available-height));
}

.bdl-dialog-mobile-overlay .bdl-dialog-content {
  max-width: 100%;
  border-radius: var(--radius-12) var(--radius-12) 0 0;
}

@supports (height: 100dvh) {
  .bdl-dialog-overlay {
    --bdl-dialog-viewport-height: 100dvh;
  }
}
</style>

<style scoped>
.dialog-body {
  min-width: 0;
  min-height: 0;
  display: grid;
  gap: var(--space-16);
}

.dialog-body-fixed {
  height: 100%;
  display: flex;
  flex-direction: column;
  overflow: hidden;
}

.dialog-body-fixed > :deep(.ui-tabs) {
  flex-shrink: 0;
}
</style>
