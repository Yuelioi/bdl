<script setup lang="ts">
import { computed, inject, onActivated, ref, watch, watchPostEffect } from 'vue';
import SettingsLeaveDialog from '../../shared/features/settings/SettingsLeaveDialog.vue';
import UiButton from '../../shared/ui/Button.vue';
import UiDialog from '../../shared/ui/Dialog.vue';
import UiInlineNotice from '../../shared/ui/InlineNotice.vue';
import SettingsDownloadSection from '../../shared/features/settings/SettingsDownloadSection.vue';
import SettingsMaintenanceSection from '../../shared/features/settings/SettingsMaintenanceSection.vue';
import SettingsMediaSection from '../../shared/features/settings/SettingsMediaSection.vue';
import PresetManager from '../../shared/features/settings/PresetManager.vue';
import SettingsFfmpeg from '../../desktop/components/settings/SettingsFfmpeg.vue';
import DisclosureCard from '../../shared/ui/DisclosureCard.vue';
import ParseRulesEditor from '../../shared/features/settings/ParseRulesEditor.vue';
import SettingsTransferDetails from '../../shared/features/settings/SettingsTransferDetails.vue';
import SettingsSectionNav from '../../desktop/components/settings/SettingsSectionNav.vue';
import SettingsGeneralSection from '../../desktop/components/settings/SettingsGeneralSection.vue';
import SettingsMcpSection from '../../desktop/components/settings/SettingsMcpSection.vue';
import { useUiStore } from '../../shared/stores/ui';
import { useSettingsPage } from '../../shared/features/settings/useSettingsPage';
import { phoneHeaderKey } from '../../shared/ui/phoneLayout';
import PhoneHeader from '../../shared/ui/PhoneHeader.vue';
import SettingsCard from '../../shared/features/settings/SettingsCard.vue';
import ClipboardPreference from '../../shared/ui/ClipboardPreference.vue';
import SettingsUpdateSection from '../../shared/features/settings/SettingsUpdateSection.vue';
import { settingsSections } from '../../shared/features/settings/settingsCatalog';
import type { DesktopSettingsSection, SettingsDetailPage } from '../../shared/features/settings/settingsSections';
import { useMobileBack } from '../../mobile/app/useMobileBack';

const emit = defineEmits<{ back: [] }>();
const ui = useUiStore();
const phone = inject(phoneHeaderKey, ref(false));
const {
  settingsLeaveOpen,
  requestSettingsLeave,
  supportsDesktopPaths,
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

// A single panel keeps the preset editor and its draft mounted through rotation.
const sectionFor: Record<SettingsDetailPage, DesktopSettingsSection> = {
  saving: 'download', media: 'download', tasks: 'download', network: 'download',
  presets: 'presets', links: 'general', storage: 'advanced', update: 'advanced',
};
const firstPage: Record<DesktopSettingsSection, SettingsDetailPage> = {
  general: 'links', download: 'saving', presets: 'presets', advanced: 'storage',
};
const page = computed(() => ui.mobileSettingsPath.at(-1) ?? firstPage[ui.settingsSection]);
watch(() => ui.mobileSettingsPath.at(-1), (target) => {
  if (!supportsDesktopPaths && target) ui.settingsSection = sectionFor[target];
}, { immediate: true });
const sectionModel = computed({
  get: () => ui.settingsSection,
  set: (section: DesktopSettingsSection) => {
    ui.settingsSection = section;
    if (!supportsDesktopPaths) {
      ui.mobileSettingsPath = [firstPage[section]];
      ui.mobilePersonalPage = 'settings';
    }
  },
});
watch(phone, (portrait) => {
  // Rotating the personal home through the rail layout isn't a navigation.
  if (portrait && ui.mobilePersonalPage === 'home' && (settingsFormChanged.value || settings.saving)) {
    ui.mobilePersonalPage = 'settings';
    ui.mobileSettingsPath = [firstPage[ui.settingsSection]];
  }
}, { flush: 'sync' });
watch(page, () => {
  if (phone.value) content.value?.parentElement?.scrollTo({ top: 0 });
}, { flush: 'post' });
const menuItems = computed(() => {
  const items = [];
  if (settingsFormChanged.value) items.push({
    label: '撤销未保存的修改',
    icon: 'i-tabler-arrow-back-up',
    disabled: settings.loading || settings.saving,
    onSelect: resetSettingsDraft,
  });
  if (page.value === 'storage') items.push({
    label: '恢复全部默认设置',
    icon: 'i-tabler-refresh',
    disabled: settings.loading || settings.saving,
    onSelect: restoreAllDefaults,
  });
  return items;
});
const pageTitle = computed(() => settingsSections.find((section) => section.mobilePage === page.value)?.label ?? '设置');
const backLabel = computed(() => {
  if (ui.mobileSettingsPath.length > 1) return '返回上一级设置';
  if (ui.mobileSettingsReturnTab === 'parse') return '返回解析';
  if (ui.mobileSettingsReturnTab === 'library') return '返回收藏';
  return '返回我的';
});
const goBack = () => requestSettingsLeave(() => {
  if (ui.mobileSettingsPath.length > 1) ui.mobileSettingsPath.pop();
  else emit('back');
});
useMobileBack('settings', () => {
  if (!phone.value && !ui.mobileSettingsReturnTab) return false;
  goBack();
  return true;
});

const transferDetailsOpen = ref(false);
const hiddenFieldError = computed(() => {
  if (taskStartIntervalError.value && ui.settingsSection !== 'general') {
    return { label: '调整间隔', message: taskStartIntervalError.value, field: 'task-interval', target: 'links' } as const;
  }
  const proxyVisible = phone.value ? page.value === 'network' : ui.settingsSection === 'download' && transferDetailsOpen.value;
  if (settings.proxySettingsError && !proxyVisible) {
    return { label: '修改代理', message: settings.proxySettingsError, field: 'proxy-address', target: 'network' } as const;
  }
  const speedVisible = phone.value ? page.value === 'tasks' : ui.settingsSection === 'download';
  if (settingsGlobalSpeedLimitError.value && !speedVisible) {
    return { label: '调整限速', message: settingsGlobalSpeedLimitError.value, field: 'speed-limit', target: 'tasks' } as const;
  }
  return null;
});
const requestedField = ref<string>();
function showFieldError() {
  const error = hiddenFieldError.value;
  if (!error) return;
  requestedField.value = error.field;
  sectionModel.value = sectionFor[error.target];
  if (phone.value) ui.mobileSettingsPath = [error.target];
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
  if (requestedField.value) {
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
  <section class="desktop-settings" :class="{ 'phone-settings': phone }" aria-label="设置">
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
      <UiDialog v-model="restoreOpen" title="恢复默认设置" workspace-icon="i-tabler-restore" size="compact">
        <p>这会替换未保存的修改。保存后，自定义下载和命名预设也会被默认预设替换。更新来源和自动检测会立即恢复默认。</p>
        <template #footer>
          <UiButton variant="secondary" @click="restoreOpen = false">取消</UiButton>
          <UiButton @click="confirmRestore">恢复默认</UiButton>
        </template>
      </UiDialog>
      <PhoneHeader v-if="phone" tab="settings" v-slot="{ visible }">
        <div v-show="visible" class="panel-heading settings-heading">
          <div class="settings-heading-copy">
            <button type="button" class="settings-back" :aria-label="backLabel" :title="backLabel" @click="goBack">
              <UIcon name="i-tabler-arrow-left" aria-hidden="true" />
            </button>
            <h2>{{ pageTitle }}</h2>
          </div>
          <div v-if="menuItems.length" class="settings-actions">
            <UDropdownMenu :items="menuItems">
              <button type="button" class="settings-more" aria-label="更多设置操作">
                <UIcon name="i-tabler-dots" aria-hidden="true" />
              </button>
            </UDropdownMenu>
            <UiButton
              v-if="settingsFormChanged"
              class="settings-save"
              :disabled="
                settings.loading ||
                settings.saving ||
                Boolean(settings.namingTemplateError) ||
                Boolean(settings.proxySettingsError) ||
                Boolean(settingsGlobalSpeedLimitError) ||
                Boolean(taskStartIntervalError) ||
                Boolean(settingsEmbeddingFormatError)
              "
              @click="saveSettings"
            >
              <UIcon
                v-if="settings.saving"
                name="i-tabler-loader-2"
                class="size-4 animate-spin"
                aria-hidden="true"
              />
              {{ settings.saving ? '保存中' : '保存' }}
            </UiButton>
          </div>
        </div>
      </PhoneHeader>

      <h2 class="sr-only">设置</h2>
      <SettingsSectionNav v-slot="{ section }" v-model="sectionModel">
        <div ref="content" class="settings-section-body">
          <PresetManager v-if="section === 'presets'" v-model:kind="ui.settingsPresetKind" rounded />
          <template v-else-if="phone">
            <SettingsDownloadSection
              v-if="page === 'saving' || page === 'tasks'"
              :form="settingsForm" :desktop-paths="false" phone :group="page"
            />
            <SettingsMediaSection v-else-if="page === 'media'" :form="settingsForm" />
            <SettingsUpdateSection v-else-if="page === 'update'" />
            <div v-else-if="page === 'links'" class="settings-block">
              <ParseRulesEditor :form="settingsForm" />
              <SettingsCard title="剪贴板"><ClipboardPreference /></SettingsCard>
            </div>
            <SettingsMaintenanceSection v-else-if="page === 'network' || page === 'storage'" :form="settingsForm" :desktop-paths="false" :group="page" />
          </template>
          <SettingsGeneralSection v-else-if="section === 'general'" :form="settingsForm" :desktop="supportsDesktopPaths" />
          <div v-else-if="section === 'download'" class="download-settings">
            <div class="settings-block">
              <SettingsDownloadSection :form="settingsForm" :desktop-paths="supportsDesktopPaths" group="saving" />
              <SettingsMediaSection :form="settingsForm" />
            </div>
            <div class="settings-block">
              <SettingsDownloadSection :form="settingsForm" :desktop-paths="supportsDesktopPaths" group="tasks" />
              <DisclosureCard title="分段与代理" icon="i-tabler-adjustments-horizontal" @toggle="trackTransferDisclosure">
                <SettingsTransferDetails :form="settingsForm" />
                <SettingsMaintenanceSection :form="settingsForm" :desktop-paths="supportsDesktopPaths" group="network" />
              </DisclosureCard>
            </div>
          </div>
          <div v-else-if="section === 'advanced'" class="settings-block">
            <DisclosureCard v-if="supportsDesktopPaths" id="settings-ffmpeg" title="FFmpeg" icon="i-tabler-movie">
              <SettingsFfmpeg :form="settingsForm" />
            </DisclosureCard>
            <DisclosureCard title="存储与诊断" icon="i-tabler-database">
              <SettingsMaintenanceSection :form="settingsForm" :desktop-paths="supportsDesktopPaths" group="storage" />
            </DisclosureCard>
            <DisclosureCard v-if="supportsDesktopPaths" title="AI 接入" icon="i-tabler-plug-connected">
              <SettingsMcpSection />
            </DisclosureCard>
          </div>
        </div>
      </SettingsSectionNav>
      <div v-if="settings.notice || hiddenFieldError || settings.error" class="settings-feedback">
        <UiInlineNotice v-if="hiddenFieldError" tone="danger" :action-label="hiddenFieldError.label" @action="showFieldError">
          {{ hiddenFieldError.message }}
        </UiInlineNotice>
        <UiInlineNotice v-if="settings.error" tone="danger">{{ settings.error }}</UiInlineNotice>
        <UiInlineNotice v-else-if="settings.notice" :tone="settings.notice.tone">{{ settings.notice.message }}</UiInlineNotice>
      </div>
      <footer v-if="!phone && hasDraftActions" class="settings-footer workspace-surface">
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
<style scoped src="./PhoneSettingsHeader.css"></style>
