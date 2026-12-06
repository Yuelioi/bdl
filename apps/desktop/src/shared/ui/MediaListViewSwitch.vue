<script setup lang="ts">
import { useUiStore, type MediaListScope } from '../stores/ui';

const props = defineProps<{ scope: MediaListScope }>();
const ui = useUiStore();
const options = [
  { value: 'cards', icon: 'i-tabler-layout-grid', label: '卡片视图' },
  { value: 'list', icon: 'i-tabler-list', label: '紧凑列表' },
] as const;
</script>

<template>
  <div class="media-view-switch" role="group" aria-label="列表视图">
    <button
      v-for="option in options"
      :key="option.value"
      type="button"
      :aria-label="option.label"
      :aria-pressed="ui.mediaListViews[props.scope] === option.value"
      :title="option.label"
      @click="ui.setMediaListView(props.scope, option.value)"
    >
      <UIcon :name="option.icon" aria-hidden="true" />
    </button>
  </div>
</template>

<style scoped>
.media-view-switch {
  display: inline-flex;
  flex: none;
  gap: 0.125rem;
  padding: 0.125rem;
  border: 1px solid var(--workspace-edge);
  border-radius: var(--radius-action);
  color: var(--workspace-muted);
  background: var(--color-inset);
}

.media-view-switch button {
  display: grid;
  width: 1.625rem;
  height: 1.5rem;
  place-items: center;
  border-radius: inherit;
  cursor: pointer;
}

.media-view-switch button:is(:hover, :focus-visible) {
  color: var(--color-accent-strong);
}

.media-view-switch button[aria-pressed='true'] {
  color: var(--color-accent-strong);
  background: var(--color-accent-faint);
}

.media-view-switch .iconify {
  width: 0.9375rem;
  height: 0.9375rem;
}
</style>
