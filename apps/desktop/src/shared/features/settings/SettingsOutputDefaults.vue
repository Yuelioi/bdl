<script setup lang="ts">
import { computed } from 'vue';
import { useUiStore } from '../../stores/ui';
import UiButton from '../../ui/Button.vue';
import SettingsDuplicateNaming from './SettingsDuplicateNaming.vue';
import UiSelect from '../../ui/Select.vue';
import NamingTemplatePicker from '../../ui/NamingTemplatePicker.vue';
import SettingsCard from './SettingsCard.vue';
import type { SettingsForm } from './useSettingsForm';
const { form } = defineProps<{ form: SettingsForm }>();
const { settings, settingsNamingTemplate } = form;
const ui = useUiStore();
const defaultPreset = computed({
  get: () => settings.draft.selected_download_preset || 'none',
  set: (id: string) => { settings.draft.selected_download_preset = id === 'none' ? '' : id; },
});
const disabled = computed(() => settings.loading || settings.saving);
</script>

<template>
  <SettingsCard title="默认选项">
    <div class="output-default-row">
      <UiSelect
        v-model="defaultPreset"
        label="下载预设"
        :options="[{ label: '不使用预设', value: 'none' }, ...settings.draft.download_presets.map((preset) => ({ label: preset.name, value: preset.id }))]"
        :disabled="disabled"
      />
      <UiButton
        variant="secondary"
        aria-label="管理下载预设"
        :disabled="disabled"
        @click="ui.openPresetSettings('download')"
        >管理</UiButton
      >
    </div>
    <NamingTemplatePicker
      v-model="settingsNamingTemplate"
      v-model:version="settings.draft.naming_template_version"
      :presets="settings.saved.naming_presets"
      :extension="settings.draft.output_extension"
      :disabled="disabled"
    >
      <template #actions>
        <UiButton
          variant="secondary"
          aria-label="管理命名预设"
          :disabled="disabled"
          @click="ui.openPresetSettings('naming')"
          >管理</UiButton
        >
      </template>
    </NamingTemplatePicker>
    <SettingsDuplicateNaming :form="form" />
  </SettingsCard>
</template>

<style scoped>
.output-default-row {
  min-width: 0;
  display: grid;
  grid-template-columns: minmax(0, 1fr) auto;
  align-items: end;
  gap: var(--space-8);
}
</style>
