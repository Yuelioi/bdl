<script setup lang="ts">
import { inject, ref } from 'vue';
import { mobileRailLayoutKey } from '../app/layout';
import TabletActionDialog from './TabletActionDialog.vue';

const open = defineModel<boolean>({ default: false });
defineProps<{ title: string; description?: string }>();
let startY: number | null = null;
function startDrag(event: PointerEvent) {
  startY = event.clientY;
  (event.currentTarget as HTMLElement).setPointerCapture(event.pointerId);
}
function endDrag(event: PointerEvent) {
  if (startY !== null && event.clientY - startY > 42) open.value = false;
  startY = null;
}
const railLayout = inject(mobileRailLayoutKey, ref(false));
</script>
<template>
  <TabletActionDialog v-if="railLayout" v-model="open" :title="title" :description="description">
    <slot />
  </TabletActionDialog>
  <UModal
    v-else
    v-model:open="open"
    :title="title"
    :description="description"
    fullscreen
    :ui="{ overlay: 'bg-black/40 dark:bg-black/60', content: 'bdl-mobile-sheet', header: 'min-w-0 px-4 pb-2 pt-0', body: 'min-h-0 overflow-y-auto p-3 pt-0 sm:p-3 sm:pt-0' }"
  >
    <template #title><span class="sheet-grab" aria-hidden="true" @pointerdown="startDrag" @pointerup="endDrag" @pointercancel="startY = null"><i /></span>{{ title }}</template>
    <template #body
      ><div class="mobile-sheet-body"><slot /></div
    ></template>
  </UModal>
</template>
<style>
.bdl-mobile-sheet {
  position: fixed;
  inset: auto 0 0;
  height: auto;
  padding-top: 1.35rem;
  background: var(--color-inset);
  width: 100%;
  max-width: 100%;
  max-height: 85vh;
  border-radius: 0.75rem 0.75rem 0 0;
  padding-bottom: var(--bdl-layout-safe-area-bottom);
}

@supports (height: 100dvh) {
  .bdl-mobile-sheet {
    max-height: 85dvh;
  }
}

.sheet-grab {
  display: grid;
  position: absolute;
  inset: 0 0 auto;
  height: 1.35rem;
  place-items: center;
  touch-action: none;
}

.sheet-grab i {
  width: 2rem;
  height: 0.22rem;
  border-radius: 1rem;
  background: var(--color-border-strong);
}

.mobile-sheet-body {
  display: grid;
  gap: 1rem;
}

.bdl-mobile-sheet .mobile-sheet-body > .ui-button {
  min-height: 2.25rem;
}

.bdl-mobile-sheet[data-state='open'] {
  animation: mobile-sheet-in 180ms ease-out;
}

@keyframes mobile-sheet-in {
  from {
    opacity: 0;
    transform: translateY(1.5rem);
  }

  to {
    opacity: 1;
    transform: translateY(0);
  }
}

@media (prefers-reduced-motion: reduce) {
  .bdl-mobile-sheet {
    animation: none;
  }
}
</style>
