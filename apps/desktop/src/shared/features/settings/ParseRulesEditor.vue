<script setup lang="ts">
import type { ParseRules } from '../../api/dto';
import UiSelect from '../../ui/Select.vue';
import SettingsCard from './SettingsCard.vue';

const model = defineModel<ParseRules>({ required: true });
const options = [1, 2, 5, 10, 20, 30, 120].map(seconds => ({
  label: `${seconds} 秒`,
  value: String(seconds),
}));
</script>

<template>
  <SettingsCard title="解析节奏">
    <div class="settings-inline-grid">
      <UiSelect
        :model-value="String(model.interval_seconds)"
        label="翻页间隔"
        helper="解析多页列表时，每翻一页都会按这个间隔等待。翻页太快可能触发 B 站风控，遇到“请求过于频繁”时，可稍后调长间隔再试。"
        :options="options"
        @update:model-value="model = { interval_seconds: Number($event) }"
      >
        <template #value>{{ model.interval_seconds }} 秒</template>
      </UiSelect>
    </div>
  </SettingsCard>
</template>
