<script setup lang="ts">
import UiButton from '../../shared/ui/Button.vue';

defineProps<{ label?: string; disabled?: boolean; settings?: boolean; settingsDisabled?: boolean }>();
const emit = defineEmits<{ settings: []; download: [] }>();
</script>

<template>
  <footer class="media-download-bar" aria-label="下载操作">
    <UiButton
      v-if="settings"
      class="settings"
      size="compact"
      variant="secondary"
      aria-label="调整下载设置"
      :disabled="settingsDisabled"
      @click="emit('settings')"
    >
      <UIcon name="i-tabler-settings" />下载设置
    </UiButton>
    <UiButton v-if="label" size="compact" :disabled="disabled" @click="emit('download')">
      <UIcon name="i-tabler-download" />{{ label }}
    </UiButton>
  </footer>
</template>

<style scoped>
.media-download-bar {
  display: flex;
  flex: none;
  align-items: center;
  justify-content: flex-end;
  gap: var(--space-8);
  padding: var(--space-4) var(--space-6);
  border-top: 1px solid var(--color-border);
}

.settings {
  margin-inline-end: auto;
}
</style>
