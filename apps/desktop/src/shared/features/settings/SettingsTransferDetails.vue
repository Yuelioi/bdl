<script setup lang="ts">
import UiSelect from '../../ui/Select.vue';
import { segmentCountOptions } from './settingsCatalog';
import type { SettingsForm } from './useSettingsForm';

const { form } = defineProps<{ form: SettingsForm }>();
const { settingsSegmentCount } = form;
</script>

<template>
  <UiSelect v-model="settingsSegmentCount" label="单任务分段数" :options="segmentCountOptions" />
</template>
