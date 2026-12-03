<script setup lang="ts">
import UiTabs from '../../../shared/ui/Tabs.vue';
import { desktopSettingsSections, type DesktopSettingsSection } from '../../../shared/features/settings/settingsSections';

const activeSection = defineModel<DesktopSettingsSection>({ required: true });
const tabs = Object.entries(desktopSettingsSections).map(([value, section]) => ({ value, ...section }));
</script>

<template>
  <UiTabs v-model="activeSection" :tabs="tabs" rounded class="settings-tabs">
    <template #content="{ value }"><slot :section="value" /></template>
  </UiTabs>
</template>

<style scoped>
.settings-tabs {
  flex: 1;
  min-height: 0;
}

.settings-tabs > :deep([data-slot='content']) {
  flex: 1;
  align-self: stretch;
  width: auto;
  min-height: 0;
  margin: 0 calc(-1 * var(--settings-gutter));
  padding-inline: var(--settings-gutter);
  overflow: auto;
}

.settings-tabs > :deep([data-slot='content']:focus-visible) {
  outline: 2px solid var(--color-focus-outline);
  outline-offset: -2px;
}
</style>
