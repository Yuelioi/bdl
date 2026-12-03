<script setup lang="ts">
import { computed, ref } from 'vue';
import SettingsTransferDetails from './SettingsTransferDetails.vue';
import SettingsCard from './SettingsCard.vue';
import SettingsOutputDefaults from './SettingsOutputDefaults.vue';
import SettingsDuplicateNaming from './SettingsDuplicateNaming.vue';
import ParseRulesEditor from './ParseRulesEditor.vue';
import UiButton from '../../ui/Button.vue';
import UiSelect from '../../ui/Select.vue';
import UiTextField from '../../ui/TextField.vue';
import { concurrentTaskOptions, globalSpeedLimitOptions, retryCountOptions } from './settingsCatalog';
import type { SettingsForm } from './useSettingsForm';

const { form, desktopPaths = true, group } = defineProps<{
  form: SettingsForm;
  desktopPaths?: boolean;
  group: 'saving' | 'tasks' | 'links';
}>();
const {
  settings,
  settingsDownloadDir,
  settingsConcurrentTasks,
  settingsRetryCount,
  settingsGlobalSpeedLimitMb,
  settingsGlobalSpeedLimitError,
  updateGlobalSpeedLimit,
  settingsAutoRefreshExpiredUrls,
  settingsStartupAutoRecovery,
} = form;
const customSpeedSelected = ref(false);
const speedLimitPreset = computed({
  get: () => {
    if (customSpeedSelected.value) return 'custom';
    const value = settingsGlobalSpeedLimitMb.value.trim();
    if (!value) return 'unlimited';
    return globalSpeedLimitOptions.some((option) => option.value === value && option.value !== 'unlimited')
      ? value
      : 'custom';
  },
  set: (value: string) => {
    customSpeedSelected.value = value === 'custom';
    if (value !== 'custom') updateGlobalSpeedLimit(value === 'unlimited' ? '' : value);
  },
});
</script>

<template>
  <section class="settings-block">
    <SettingsCard v-if="group === 'saving'" title="保存位置" :framed="desktopPaths" :icon="desktopPaths ? 'i-tabler-folder' : undefined">
      <div v-if="!desktopPaths" class="mobile-directory-row">
        <span>{{ settings.draft.document_tree_output?.display_name ?? '尚未选择目录' }}</span>
        <UiButton
          variant="secondary"
          :disabled="settings.loading || settings.saving"
          @click="settings.chooseDocumentTreeOutput"
        >
          <UIcon name="i-tabler-folder-open" class="size-4" aria-hidden="true" />
          {{ settings.draft.document_tree_output ? '更换目录' : '选择目录' }}
        </UiButton>
      </div>
      <div v-if="desktopPaths" class="directory-row">
        <UiTextField v-model="settingsDownloadDir" label="保存目录" placeholder="未设置时使用 downloads" />
        <UiButton
          variant="secondary"
          :disabled="settings.loading || settings.saving"
          @click="settings.chooseDownloadDir"
        >
          选择
        </UiButton>
      </div>
      <SettingsDuplicateNaming v-if="desktopPaths" :form="form" />
    </SettingsCard>
    <SettingsOutputDefaults v-if="group === 'saving' && !desktopPaths" :form="form" />
    <SettingsCard v-if="group === 'tasks'" title="速度与并发" :icon="desktopPaths ? 'i-tabler-gauge' : undefined">
      <div class="settings-inline-grid settings-download-options">
        <UiSelect v-model="settingsConcurrentTasks" label="同时下载任务数" :options="concurrentTaskOptions" tall-menu>
          <template #value>{{ settingsConcurrentTasks }}</template>
        </UiSelect>
        <div class="settings-speed-limit grid min-w-0 content-start gap-2" data-setting="speed-limit">
          <UiSelect v-model="speedLimitPreset" label="下载总限速" :options="globalSpeedLimitOptions" tall-menu />
          <UiTextField
            v-if="speedLimitPreset === 'custom'"
            :model-value="settingsGlobalSpeedLimitMb"
            label="全局下载限速（MB/s）"
            placeholder="不限速"
            :error="settingsGlobalSpeedLimitError ?? undefined"
            @update:model-value="updateGlobalSpeedLimit"
          />
        </div>
      </div>
      <SettingsTransferDetails v-if="!desktopPaths" :form="form" />
    </SettingsCard>
    <SettingsCard v-if="group === 'tasks'" title="重试与续传" :icon="desktopPaths ? 'i-tabler-refresh' : undefined">
      <div class="settings-inline-grid settings-download-options">
        <UiSelect v-model="settingsRetryCount" label="失败自动重试次数" :options="retryCountOptions" />
      </div>
      <div class="settings-toggle-list">
        <label class="settings-toggle-row"
          ><span>链接过期时自动刷新</span
          ><USwitch
            v-model="settingsAutoRefreshExpiredUrls"
            aria-label="链接过期时自动刷新"
            :disabled="settings.loading || settings.saving"
        /></label>
        <label class="settings-toggle-row"
          ><span>启动时继续未完成任务</span
          ><USwitch
            v-model="settingsStartupAutoRecovery"
            aria-label="启动时自动继续未完成任务"
            :disabled="settings.loading || settings.saving"
        /></label>
      </div>
    </SettingsCard>
    <ParseRulesEditor v-if="group === 'links'" v-model="settings.draft.parse_rules" :disabled="settings.loading || settings.saving" />
  </section>
</template>

<style scoped>
.mobile-directory-row {
  display: flex;
  align-items: center;
  justify-content: space-between;
  flex-wrap: wrap;
  gap: var(--space-8);
  overflow-wrap: anywhere;
}

</style>
