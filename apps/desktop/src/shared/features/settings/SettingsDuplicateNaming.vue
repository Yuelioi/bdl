<script setup lang="ts">
import UiSelect from '../../ui/Select.vue';
import UiIconButton from '../../ui/IconButton.vue';
import { duplicateNamingOptions } from './settingsCatalog';
import type { SettingsForm } from './useSettingsForm';

const { form } = defineProps<{ form: SettingsForm }>();
const { settings, settingsDuplicateNamingStrategy, settingsDuplicateDescription } = form;
</script>

<template>
  <div class="grid min-w-0 grid-cols-[minmax(0,1fr)_auto] items-end gap-2">
    <UiSelect
      v-model="settingsDuplicateNamingStrategy"
      label="重名处理"
      :options="duplicateNamingOptions"
      :disabled="settings.loading || settings.saving"
    />
    <UPopover>
      <UiIconButton icon="?" label="重名处理说明" />
      <template #content
        ><p class="max-w-72 m-0 p-3 text-xs text-(--color-muted)">{{ settingsDuplicateDescription }}</p></template
      >
    </UPopover>
  </div>
</template>
