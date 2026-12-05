<script setup lang="ts">
import { ref } from 'vue';
import SettingsCard from '../../../shared/features/settings/SettingsCard.vue';
import { themeOptions, useThemeStore } from '../../../shared/stores/theme';
import { useSettingsStore } from '../../../shared/stores/settings';
import type { SettingsSnapshot } from '../../../shared/api/dto';

import ParseRulesEditor from '../../../shared/features/settings/ParseRulesEditor.vue';
import ClipboardPreference from '../../../shared/ui/ClipboardPreference.vue';

defineProps<{ desktop: boolean }>();
const theme = useThemeStore();
const settings = useSettingsStore();
const savingTray = ref(false);

async function saveTray(patch: Partial<Pick<SettingsSnapshot, 'tray_enabled' | 'close_to_tray'>>) {
  savingTray.value = true;
  try {
    await settings.saveAppPreferences(patch);
  } finally {
    savingTray.value = false;
  }
}
</script>

<template>
  <div class="general-settings">
    <SettingsCard title="外观" icon="i-tabler-palette">
      <URadioGroup
        :model-value="theme.preference" :items="[...themeOptions]" variant="card" orientation="horizontal"
        aria-label="外观" class="theme-choices"
        :ui="{ fieldset: 'grid grid-cols-3 gap-2', item: 'min-w-0 overflow-hidden p-0 has-focus-visible:outline-2 has-focus-visible:outline-primary', container: 'sr-only', wrapper: 'ms-0 w-full', label: 'block' }"
        @update:model-value="theme.setPreference"
      >
        <template #label="{ item }">
          <span class="theme-preview" aria-hidden="true">
            <span
              v-for="mode in item.value === 'system' ? ['light', 'dark'] : [item.value]"
              :key="mode" class="preview-surface" :class="`preview-${mode}`"
            >
              <span class="preview-window"><i></i><i></i><i></i></span>
            </span>
          </span>
          <span class="theme-caption">
            <UIcon :name="item.icon" class="size-4" aria-hidden="true" />
            {{ item.label }}
            <UIcon v-if="theme.preference === item.value" name="i-tabler-circle-check-filled" class="ms-auto size-4 text-primary" aria-hidden="true" />
          </span>
        </template>
      </URadioGroup>
    </SettingsCard>
    <SettingsCard v-if="desktop" title="系统托盘" icon="i-tabler-app-window">
      <div class="settings-toggle-list">
        <div class="settings-toggle-row">
          <label for="general-tray">启用系统托盘</label>
          <USwitch
            id="general-tray" :model-value="settings.saved.tray_enabled"
            :disabled="!settings.loaded || savingTray"
            @update:model-value="(value: boolean) => saveTray(value ? { tray_enabled: true } : { tray_enabled: false, close_to_tray: false })" />
        </div>
        <div class="settings-toggle-row">
          <span>
            <label for="general-close-to-tray">关闭窗口时收起到托盘</label>
            <small id="tray-close-description">下载会在后台继续。要退出 BDL，请使用托盘菜单。</small>
          </span>
          <USwitch
            id="general-close-to-tray" aria-describedby="tray-close-description"
            :model-value="settings.saved.close_to_tray" :disabled="!settings.saved.tray_enabled || savingTray"
            @update:model-value="(value: boolean) => saveTray({ close_to_tray: value })" />
        </div>
      </div>
    </SettingsCard>
    <ParseRulesEditor
      id="settings-parse" tabindex="-1" v-model="settings.draft.parse_rules"
      :disabled="settings.loading || settings.saving" icon="i-tabler-link"
    />
    <SettingsCard title="剪贴板" icon="i-tabler-clipboard">
      <ClipboardPreference show-save-status />
    </SettingsCard>
  </div>
</template>

<style scoped>
.general-settings {
  display: grid;
  align-items: start;
  gap: var(--space-16);
}

@container (min-width: 46rem) {
  .general-settings {
    grid-template-columns: minmax(0, 1.2fr) minmax(0, 1fr);
  }

  .general-settings > :nth-child(-n + 2) {
    align-self: stretch;
  }
}

.general-settings :deep(.settings-inline-grid) {
  grid-template-columns: minmax(0, 1fr);
}

.theme-choices {
  width: 100%;
  max-width: 32rem;
}

.theme-preview {
  display: grid;
  height: 3.5rem;
  overflow: hidden;
  border-bottom: 1px solid var(--color-border);
}

.preview-surface {
  display: grid;
  grid-area: 1 / 1;
  place-items: end center;
  background: linear-gradient(125deg, light-dark(#fff1f6, #30242d), light-dark(#e9efff, #252d40));
}

.preview-surface + .preview-surface {
  clip-path: inset(0 0 0 50%);
}

.preview-light {
  color-scheme: light;
}

.preview-dark {
  color-scheme: dark;
}

.preview-window {
  display: grid;
  width: 72%;
  height: 2.6rem;
  grid-template-columns: 1fr 2fr;
  grid-template-rows: 0.55rem 1fr;
  gap: 1px;
  overflow: hidden;
  border: 1px solid light-dark(#cbd0db, #4c4e5c);
  border-bottom: 0;
  border-radius: 0.5rem 0.5rem 0 0;
  background: light-dark(#dadde5, #42444f);
}

.preview-window i:first-child {
  grid-column: span 2;
  background: light-dark(#f9fafc, #32343e);
}

.preview-window i:nth-child(2) {
  background: linear-gradient(var(--color-accent), var(--color-accent)) center 18% / 70% 15% no-repeat,
    light-dark(white, #23242c);
}

.preview-window i:last-child {
  background: linear-gradient(light-dark(white, #353846), light-dark(white, #353846)) center 18% / 82% 24% no-repeat,
    linear-gradient(light-dark(white, #353846), light-dark(white, #353846)) center bottom / 82% 48% no-repeat,
    linear-gradient(125deg, light-dark(#ffe8f0, #382932), light-dark(#e3eaff, #242d41));
}

.theme-caption {
  min-height: 2.25rem;
  display: flex;
  align-items: center;
  gap: var(--space-4);
  padding-inline: var(--space-8);
  font-size: var(--font-13);
  font-weight: 500;
}
</style>
