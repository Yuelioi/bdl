<script setup lang="ts">
import { computed, ref } from 'vue';
import UiSelect from '../../ui/Select.vue';
import UiTextField from '../../ui/TextField.vue';
import { segmentCountOptions, taskStartIntervalOptions } from './settingsCatalog';
import type { SettingsForm } from './useSettingsForm';

const { form } = defineProps<{ form: SettingsForm }>();
const { settingsSegmentCount, taskStartInterval, taskStartIntervalError, updateTaskStartInterval } = form;
const customIntervalSelected = ref(false);
const taskIntervalPreset = computed({
  get: () => {
    const value = taskStartInterval.value.trim();
    return !customIntervalSelected.value && taskStartIntervalOptions.some(option => option.value === value)
      ? value
      : 'custom';
  },
  set: (value: string) => {
    customIntervalSelected.value = value === 'custom';
    if (value !== 'custom') updateTaskStartInterval(value);
  },
});
</script>

<template>
  <div class="settings-inline-grid settings-download-options">
    <UiSelect v-model="settingsSegmentCount" label="单任务分段数" :options="segmentCountOptions" />
    <div class="grid min-w-0 content-start gap-2" data-setting="task-interval">
      <UiSelect v-model="taskIntervalPreset" label="任务间隔" :options="taskStartIntervalOptions" />
      <UiTextField
        v-if="taskIntervalPreset === 'custom'"
        :model-value="taskStartInterval"
        label="自定义间隔（秒）"
        inputmode="numeric"
        :error="taskStartIntervalError ?? undefined"
        @update:model-value="updateTaskStartInterval"
      />
    </div>
  </div>
</template>
