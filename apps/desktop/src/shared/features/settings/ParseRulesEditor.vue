<script setup lang="ts">
import { computed } from 'vue';
import UiSelect from '../../ui/Select.vue';
import UiTextField from '../../ui/TextField.vue';
import SettingsCard from './SettingsCard.vue';
import { taskStartIntervalOptions } from './settingsCatalog';
import type { SettingsForm } from './useSettingsForm';

const { form, icon } = defineProps<{ form: SettingsForm; icon?: string }>();
const { settings, customIntervalSelected, taskStartInterval, taskStartIntervalError, updateTaskStartInterval } = form;
const disabled = computed(() => settings.loading || settings.saving);
const options = [1, 2, 5, 10, 20, 30, 120].map(seconds => ({
  label: `${seconds} 秒`,
  value: String(seconds),
}));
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
  <SettingsCard id="settings-parse" tabindex="-1" title="请求间隔" :icon="icon">
    <div class="interval-fields">
      <UiSelect
        :model-value="String(settings.draft.parse_rules.interval_seconds)"
        label="翻页间隔"
        helper="解析下一页前的等待时间"
        :options="options"
        :disabled
        @update:model-value="settings.draft.parse_rules.interval_seconds = Number($event)"
      >
        <template #value>{{ settings.draft.parse_rules.interval_seconds }} 秒</template>
      </UiSelect>
      <div class="grid min-w-0 content-start gap-2" data-setting="task-interval">
        <UiSelect v-model="taskIntervalPreset" label="任务间隔" helper="相邻下载任务的最短启动间隔" :options="taskStartIntervalOptions" :disabled />
        <UiTextField
          v-if="taskIntervalPreset === 'custom'"
          :model-value="taskStartInterval"
          label="自定义间隔（秒）"
          inputmode="numeric"
          :disabled
          :error="taskStartIntervalError ?? undefined"
          @update:model-value="updateTaskStartInterval"
        />
      </div>
    </div>
    <label class="settings-toggle-row">
      <span>自动解析<small>打开列表后，自动继续解析到最后一页。</small></span>
      <USwitch v-model="settings.draft.parse_rules.auto_parse" aria-label="自动解析" :disabled />
    </label>
  </SettingsCard>
</template>

<style scoped>
.interval-fields {
  display: grid;
  grid-template-columns: repeat(auto-fit, minmax(min(9rem, 100%), 1fr));
  align-items: start;
  gap: var(--space-12);
}
</style>
