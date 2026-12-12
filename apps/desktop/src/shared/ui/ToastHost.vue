<script setup lang="ts">
import { useUiStore } from '../stores/ui'
import type { NoticeTone } from '../stores/feedback'

defineProps<{ titlebar?: boolean }>()
const ui = useUiStore()
const icons: Record<NoticeTone, string> = {
  success: 'i-tabler-check',
  info: 'i-tabler-info-circle',
  warning: 'i-tabler-alert-triangle',
  danger: 'i-tabler-alert-circle',
}
</script>

<template>
  <div class="toast-anchor" :class="{ 'in-titlebar': titlebar }">
    <TransitionGroup name="toast" tag="div" class="toast-host">
      <div
        v-for="toast in ui.toasts"
        :key="toast.key"
        class="toast feedback-tone"
        :class="`tone-${toast.tone}`"
        @dblclick.stop
      >
        <span class="toast-icon" aria-hidden="true"><UIcon :name="icons[toast.tone]" /></span>
        <span class="toast-message" :role="toast.tone === 'danger' ? 'alert' : 'status'" aria-atomic="true">{{ toast.message }}</span>
        <button
          v-if="toast.action"
          type="button"
          class="toast-action"
          @click="ui.setTab(toast.action.tab); ui.removeToast(toast.id)"
        >{{ toast.action.label }}</button>
        <button type="button" class="toast-close" aria-label="关闭通知" @click="ui.removeToast(toast.id)">
          <UIcon name="i-tabler-x" aria-hidden="true" />
        </button>
      </div>
    </TransitionGroup>
  </div>
</template>

<style scoped>
.toast-anchor {
  pointer-events: none;
  z-index: var(--z-toast);
}

.toast-anchor.in-titlebar {
  position: relative;
  flex: 1;
  min-width: 0;
  align-self: stretch;
  container: toast-space / inline-size;
}

.toast-host {
  position: fixed;
  top: var(--bdl-layout-safe-area-top);
  left: var(--bdl-layout-safe-area-left);
  right: var(--bdl-layout-safe-area-right);
  z-index: var(--z-toast);
  display: flex;
  flex-direction: column;
  align-items: center;
  gap: var(--space-8);
  max-height: calc(var(--bdl-viewport-height) * 0.5);
  overflow: auto;
  padding: var(--space-8) var(--space-12) var(--space-16);
}

.in-titlebar .toast-host {
  position: absolute;
  inset: 0 0 auto;
}

@container toast-space (width >= 40rem) {
  .in-titlebar .toast-host {
    position: fixed;
  }
}

@container toast-space (width < 9rem) {
  .in-titlebar .toast-host {
    position: fixed;
    inset: auto 0 4.5rem;
  }
}

.toast {
  pointer-events: auto;
  display: flex;
  align-items: center;
  gap: var(--space-8);
  width: fit-content;
  max-width: min(100%, 28rem);
  padding: 0.25rem 0.3125rem 0.25rem 0.375rem;
  border: 1px solid var(--workspace-edge);
  border-radius: var(--workspace-radius);
  background: linear-gradient(110deg, var(--detail-surface) 45%, var(--toast-tint, #f6f8ff));
  color: var(--color-text-strong);
  box-shadow: 0 3px 12px var(--workspace-shadow), 0 1px 3px var(--workspace-shadow);
  font-size: var(--font-13);
  font-weight: 500;
  line-height: 1.45;
}

:root[data-theme='dark'] .toast {
  --toast-tint: #292f40;
}

.toast-message {
  min-width: 0;
  overflow-wrap: anywhere;
  user-select: text;
}

.toast-icon,
.toast-close {
  flex: none;
  display: grid;
  place-items: center;
  width: 1.625rem;
  height: 1.625rem;
  border-radius: 50%;
}

.toast-icon {
  background: var(--feedback-background);
  color: var(--feedback-accent);
  font-size: 1.0625rem;
}

.toast-close {
  color: var(--workspace-muted);
  font-size: 0.875rem;
}

.toast-close:hover {
  background: var(--color-accent-faint);
  color: var(--color-accent-strong);
}

.toast-action {
  flex: none;
  padding: var(--space-4) var(--space-8);
  border-radius: 999px;
  background: var(--color-accent-faint);
  color: var(--color-accent-strong);
}

.toast button:focus-visible {
  outline: 2px solid var(--color-focus-outline);
  outline-offset: 1px;
}

.toast-anchor:not(.in-titlebar) button {
  min-width: 2.5rem;
  min-height: 2.5rem;
}

@media (prefers-reduced-motion: no-preference) {
  .toast-enter-active,
  .toast-leave-active {
    transition: opacity 140ms ease, transform 140ms ease;
  }

  .toast-enter-from,
  .toast-leave-to {
    opacity: 0;
    transform: translateY(-0.1875rem);
  }
}
</style>
