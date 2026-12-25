<script setup lang="ts">
import SettingsCard from './SettingsCard.vue';
import ErrorDetails from '../../ui/ErrorDetails.vue';
import { recentFailureReport } from '../../utils/recentFailures';
import UiButton from '../../ui/Button.vue';
import UiSelect from '../../ui/Select.vue';
import UiTextField from '../../ui/TextField.vue';
import { logLevelOptions, proxyModeOptions } from './settingsCatalog';
import type { SettingsForm } from './useSettingsForm';
import StorageCleanup from './StorageCleanup.vue';
import LogMaintenance from './LogMaintenance.vue';
import UiInlineNotice from '../../ui/InlineNotice.vue';
import { useDiagnosticExport } from '../diagnostics/useDiagnosticExport';
import RuntimeDiagnostics from '../diagnostics/RuntimeDiagnostics.vue';

const { form, desktopPaths = true, group } = defineProps<{
  form: SettingsForm;
  desktopPaths?: boolean;
  group: 'network' | 'storage';
}>();
const { settings, settingsProxyMode, settingsProxyDescription, settingsProxyUrl, settingsLogLevel, settingsDataDir } = form;
const {
  busy: diagnosticsBusy, folderReady, notice: diagnosticNotice, noticeTone: diagnosticNoticeTone,
  run: exportDiagnostics,
} = useDiagnosticExport(() => undefined);
</script>

<template>
  <section class="settings-block" :class="{ 'desktop-maintenance': desktopPaths }">
    <SettingsCard v-if="group === 'network'" title="连接方式">
      <UiSelect v-model="settingsProxyMode" label="代理模式" :options="proxyModeOptions" :helper="settingsProxyDescription" />
      <UiTextField v-if="settingsProxyMode === 'custom'" v-model="settingsProxyUrl" data-setting="proxy-address" label="代理地址" placeholder="例如 http://127.0.0.1:7890" :error="settings.proxySettingsError ?? undefined" />
      <p class="settings-note">保存后用于新发起的解析、下载{{ desktopPaths ? '和桌面应用更新' : '' }}。</p>
    </SettingsCard>
    <RuntimeDiagnostics v-if="group === 'storage'" />
    <SettingsCard v-if="desktopPaths && group === 'storage'" title="应用数据">
      <div class="directory-row">
        <UiTextField v-model="settingsDataDir" label="数据目录" placeholder="留空时使用当前工作目录下的 .bdl" />
        <UiButton variant="secondary" :disabled="settings.loading || settings.saving" @click="settings.chooseDataDir"
          >选择</UiButton
        >
      </div>
      <div v-if="desktopPaths && settings.draft.data_dir" class="settings-actions">
        <UiButton variant="secondary" :disabled="settings.loading || settings.saving" @click="settings.clearDataDir"
          >使用默认数据目录</UiButton
        >
      </div>
      <p v-if="desktopPaths" class="settings-note">数据目录影响任务库、账户摘要和维护文件，修改后下次启动生效。</p>
    </SettingsCard>
    <template v-if="group === 'storage'">
      <StorageCleanup :disabled="settings.loading || settings.saving" />
      <SettingsCard title="日志管理">
        <UiSelect v-model="settingsLogLevel" label="任务日志级别" :options="logLevelOptions" />
        <LogMaintenance />
      </SettingsCard>
      <SettingsCard title="诊断报告">
        <details v-if="recentFailureReport" class="min-w-0">
          <summary class="cursor-pointer">最近的操作错误</summary>
          <div class="grid min-w-0 gap-3 py-3">
            <p class="settings-note">显示最近 20 条操作错误。清理日志时会一并删除这些记录。</p>
            <ErrorDetails :detail="recentFailureReport" :show-advice="false" />
          </div>
        </details>
        <div class="maintenance-actions">
          <UiButton class="maintenance-action" variant="secondary" :disabled="settings.loading || settings.saving || diagnosticsBusy" @click="exportDiagnostics">
            <UIcon :name="folderReady ? 'i-tabler-folder' : 'i-tabler-file-export'" class="size-4" aria-hidden="true" />
            {{ folderReady ? '打开诊断文件夹' : diagnosticsBusy ? '导出中' : '导出全部诊断' }}
          </UiButton>
        </div>
        <UiInlineNotice v-if="diagnosticNotice" :tone="diagnosticNoticeTone">{{ diagnosticNotice }}</UiInlineNotice>
      </SettingsCard>
    </template>
  </section>
</template>

<style scoped>
.maintenance-actions {
  display: grid;
  grid-template-columns: repeat(auto-fit, minmax(9.25rem, 1fr));
  gap: var(--space-8);
}

.maintenance-action {
  width: 100%;
}

.desktop-maintenance .maintenance-actions {
  display: flex;
  flex-wrap: wrap;
}

.desktop-maintenance .maintenance-action {
  width: auto;
}
</style>
