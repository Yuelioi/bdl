<script setup lang="ts">
import { computed, onActivated, ref, watch, watchPostEffect } from 'vue';
import SettingsLeaveDialog from '../../shared/features/settings/SettingsLeaveDialog.vue';
import UiButton from '../../shared/ui/Button.vue';
import UiDialog from '../../shared/ui/Dialog.vue';
import UiInlineNotice from '../../shared/ui/InlineNotice.vue';
import SettingsDownloadSection from '../../shared/features/settings/SettingsDownloadSection.vue';
import SettingsMaintenanceSection from '../../shared/features/settings/SettingsMaintenanceSection.vue';
import SettingsMediaSection from '../../shared/features/settings/SettingsMediaSection.vue';
import PresetManager from '../../shared/features/settings/PresetManager.vue';
import SettingsFfmpeg from '../components/settings/SettingsFfmpeg.vue';
import SettingsDisclosure from '../components/settings/SettingsDisclosure.vue';
import SettingsTransferDetails from '../../shared/features/settings/SettingsTransferDetails.vue';
import SettingsSectionNav from '../components/settings/SettingsSectionNav.vue';
import SettingsGeneralSection from '../components/settings/SettingsGeneralSection.vue';
import SettingsMcpSection from '../components/settings/SettingsMcpSection.vue';
import { useUiStore } from '../../shared/stores/ui';
import { useSettingsPage } from '../../shared/features/settings/useSettingsPage';
const ui = useUiStore();
const {
  settingsLeaveOpen,
  saveAndLeave,
  discardAndLeave,
  settingsForm,
  settings,
  settingsGlobalSpeedLimitError,
  taskStartIntervalError,
  settingsFormChanged,
  settingsEmbeddingFormatError,
  resetSettingsDraft,
  saveSettings,
  restoreAllDefaults,
} = useSettingsPage();

const transferDetailsOpen = ref(false);
const hiddenFieldError = computed(() => {
  const outsideTransfer = ui.settingsSection !== 'transfer';
  if (outsideTransfer || !transferDetailsOpen.value) {
    if (taskStartIntervalError.value) return { label: '调整间隔', message: taskStartIntervalError.value, field: 'task-interval' };
    if (settings.proxySettingsError) return { label: '修改代理', message: settings.proxySettingsError, field: 'proxy-address' };
  }
  if (settingsGlobalSpeedLimitError.value && outsideTransfer) {
    return { label: '调整限速', message: settingsGlobalSpeedLimitError.value, field: 'speed-limit' };
  }
  return null;
});
const requestedField = ref<string>();
function showTransferError() {
  requestedField.value = hiddenFieldError.value?.field;
  ui.settingsSection = 'transfer';
}
function trackTransferDisclosure(event: Event) {
  transferDetailsOpen.value = (event.currentTarget as HTMLDetailsElement).open;
}
const content = ref<HTMLElement>();
const restoreOpen = ref(false);
const confirmRestore = () => {
  restoreOpen.value = false;
  restoreAllDefaults();
};
const hasDraftActions = computed(() => settingsFormChanged.value || ui.settingsSection !== 'presets');
watch(() => ui.settingsSection, () => {
  transferDetailsOpen.value = false;
}, { flush: 'post' });
const focusRequestedSetting = () => {
  if (ui.activeTab !== 'settings' || !content.value?.isConnected) return;
  if (requestedField.value && ui.settingsSection === 'transfer') {
    const input = content.value.querySelector<HTMLInputElement>(`[data-setting="${requestedField.value}"] input`);
    if (!input) return;
    const details = input.closest('details');
    if (details) details.open = true;
    input.focus();
    requestedField.value = undefined;
    return;
  }
  if (!ui.settingsFocus) return;
  const target = content.value.querySelector<HTMLElement>(`#settings-${ui.settingsFocus}`);
  if (!target?.isConnected) return;
  if (target instanceof HTMLDetailsElement) target.open = true;
  ui.settingsFocus = null;
  target.scrollIntoView({ block: 'start' });
  (target.querySelector('summary') ?? target).focus({ preventScroll: true });
};
watchPostEffect(focusRequestedSetting);
onActivated(focusRequestedSetting);
</script>
<template>
  <section class="desktop-settings" aria-label="设置">
    <SettingsLeaveDialog
      v-model="settingsLeaveOpen"
      :saving="settings.saving"
      :invalid="Boolean(settings.namingTemplateError || settings.proxySettingsError || settingsGlobalSpeedLimitError || taskStartIntervalError || settingsEmbeddingFormatError)"
      :error="
        settings.error || settings.proxySettingsError || settingsGlobalSpeedLimitError || taskStartIntervalError || settingsEmbeddingFormatError || settings.namingTemplateError
      "
      @save="saveAndLeave"
      @discard="discardAndLeave"
    />
    <div class="settings-workspace">
      <UiDialog v-model="restoreOpen" title="恢复默认设置" size="compact">
        <p>这会替换未保存的修改。保存后，自定义下载和命名预设也会被默认预设替换。更新来源和自动检测会立即恢复默认。</p>
        <template #footer>
          <UiButton variant="secondary" @click="restoreOpen = false">取消</UiButton>
          <UiButton @click="confirmRestore">恢复默认</UiButton>
        </template>
      </UiDialog>
      <header class="settings-heading">
        <span class="settings-heading-icon"><UIcon name="i-tabler-settings" class="size-5" aria-hidden="true" /></span>
        <h2>设置</h2>
      </header>
      <SettingsSectionNav v-slot="{ section }" v-model="ui.settingsSection">
        <div ref="content" class="settings-section-body">
          <SettingsGeneralSection v-if="section === 'general'" />
          <div v-else-if="section === 'download'" class="settings-block">
            <SettingsDownloadSection :form="settingsForm" group="saving" />
            <SettingsMediaSection :form="settingsForm" />
          </div>
          <div v-else-if="section === 'transfer'" class="settings-block">
            <SettingsDownloadSection :form="settingsForm" group="tasks" />
            <SettingsDisclosure id="settings-tasks" title="详细设置" icon="i-tabler-adjustments-horizontal" @toggle="trackTransferDisclosure">
              <SettingsTransferDetails :form="settingsForm" />
              <SettingsMaintenanceSection :form="settingsForm" group="network" />
            </SettingsDisclosure>
          </div>
          <PresetManager v-else-if="section === 'presets'" v-model:kind="ui.settingsPresetKind" />
          <div v-else-if="section === 'advanced'" class="settings-block">
            <SettingsDisclosure id="settings-ffmpeg" title="FFmpeg" icon="i-tabler-movie">
              <SettingsFfmpeg :form="settingsForm" />
            </SettingsDisclosure>
            <SettingsDisclosure title="存储与诊断" icon="i-tabler-database">
              <SettingsMaintenanceSection :form="settingsForm" group="storage" />
            </SettingsDisclosure>
            <SettingsDisclosure title="AI 接入" icon="i-tabler-plug-connected">
              <SettingsMcpSection />
            </SettingsDisclosure>
          </div>
        </div>
      </SettingsSectionNav>
      <div v-if="settings.notice || hiddenFieldError || settings.error" class="settings-feedback">
        <UiInlineNotice v-if="hiddenFieldError" tone="danger" :action-label="hiddenFieldError.label" @action="showTransferError">
          {{ hiddenFieldError.message }}
        </UiInlineNotice>
        <UiInlineNotice v-if="settings.error" tone="danger">{{ settings.error }}</UiInlineNotice>
        <UiInlineNotice v-else-if="settings.notice" :tone="settings.notice.tone">{{ settings.notice.message }}</UiInlineNotice>
      </div>
      <footer v-if="hasDraftActions" class="settings-footer">
        <UiButton variant="secondary" :disabled="settings.loading || settings.saving" @click="restoreOpen = true">
          <UIcon name="i-tabler-refresh" class="size-4" aria-hidden="true" />
          恢复默认
        </UiButton>
        <div class="settings-actions">
          <span v-if="settingsFormChanged" class="dirty-indicator" role="status">有未保存的修改</span>
          <UiButton
            v-if="settingsFormChanged"
            variant="secondary"
            :disabled="settings.loading || settings.saving"
            @click="resetSettingsDraft"
          >撤销</UiButton>
          <UiButton
            :variant="settingsFormChanged ? 'primary' : 'secondary'"
            :disabled="settings.loading || settings.saving || !settingsFormChanged || Boolean(settings.namingTemplateError || settings.proxySettingsError || settingsGlobalSpeedLimitError || taskStartIntervalError || settingsEmbeddingFormatError)"
            @click="saveSettings"
          >
            <UIcon
              :name="settings.saving ? 'i-tabler-loader-2' : 'i-tabler-device-floppy'"
              class="size-4"
              :class="{ 'animate-spin': settings.saving }"
              aria-hidden="true"
            />
            {{ settings.saving ? '保存中' : '保存' }}
          </UiButton>
        </div>
      </footer>
    </div>
  </section>
</template>

<style src="../../shared/features/settings/SettingsForm.css"></style>
<style src="./SettingsPage.css"></style>
