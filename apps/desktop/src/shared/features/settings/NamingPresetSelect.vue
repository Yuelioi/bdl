<script setup lang="ts">
import { nextTick, ref } from 'vue';
import type { NamingPreset } from '../../api/dto';
import { useSettingsStore } from '../../stores/settings';
import NamingTemplatePicker from '../../ui/NamingTemplatePicker.vue';
import PresetSelectActions from './PresetSelectActions.vue';
import NamingPresetDialog from './NamingPresetDialog.vue';

const version = defineModel<1 | 2>('version', { default: 2 });
const model = defineModel<string>({ required: true });
const { extension = 'mp4', disabled = false } = defineProps<{ extension?: string; disabled?: boolean }>();
const settings = useSettingsStore();
const picker = ref<InstanceType<typeof NamingTemplatePicker> | null>(null);
const open = ref(false);
const emit = defineEmits<{ manage: [] }>();
const usePreset = async (preset: NamingPreset) => {
  await nextTick();
  picker.value?.selectPreset(preset.id);
};
</script>

<template>
  <NamingTemplatePicker
    ref="picker"
    v-model="model"
    v-model:version="version"
    :presets="settings.saved.naming_presets"
    :extension="extension"
    :disabled="disabled"
  >
    <template #actions>
      <PresetSelectActions
        manage-label="管理命名预设"
        :disabled="disabled"
        :create-disabled="settings.saved.naming_presets.length >= 32"
        @create="open = true"
        @manage="emit('manage')"
      />
    </template>
  </NamingTemplatePicker>
  <NamingPresetDialog v-model="open" :template="model" :apply-on-save="false" :extension="extension" @saved="usePreset" />
</template>
