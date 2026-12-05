<script setup lang="ts">
import UiSelect from '../../ui/Select.vue';
import { duplicateNamingOptions } from './settingsCatalog';
import type { SettingsForm } from './useSettingsForm';

const { form } = defineProps<{ form: SettingsForm }>();
const { settings, settingsDuplicateNamingStrategy } = form;
</script>

<template>
  <UiSelect
    v-model="settingsDuplicateNamingStrategy"
    label="重名处理"
    :options="duplicateNamingOptions"
    :disabled="settings.loading || settings.saving"
  />
</template>
