<script setup lang="ts">
import { isSingleVideo } from '../../utils/sourceMedia';
import { commandDiagnostic } from '../../utils/commandDiagnostic';
import ErrorDetails from '../../ui/ErrorDetails.vue';
import { open } from '@tauri-apps/plugin-dialog';
import { computed, onBeforeUnmount, onDeactivated, ref, watch } from 'vue';

import type { SettingsSnapshot, DocumentTreeDirectory } from '../../api/dto';
import { mobilePickExportDirectory } from '../../api/tauri';
import { collectPartIds, useParseStore, type CreateTaskOptions } from '../../stores/parse';
import { validateNamingTemplate, useSettingsStore } from '../../stores/settings';
import type { InlineNotice } from '../../stores/feedback';
import { duplicateNamingOptions } from '../settings/settingsCatalog';
import NamingPresetSelect from '../settings/NamingPresetSelect.vue';
import DownloadPresetDialog from '../settings/DownloadPresetDialog.vue';
import { useUiStore } from '../../stores/ui';
import PresetSelectActions from '../settings/PresetSelectActions.vue';
import { isAndroidPlatform, isMobilePlatform } from '../../platform/environment';
import UiCheckbox from '../../ui/Checkbox.vue';
import UiButton from '../../ui/Button.vue';
import UiDialog from '../../ui/Dialog.vue';
import UiInlineNotice from '../../ui/InlineNotice.vue';
import UiSelect from '../../ui/Select.vue';
import UiTextField from '../../ui/TextField.vue';
import { downloadWorkflowError, workflowExtension, workflowOutputs } from '../../utils/downloadWorkflow';
import { sourcePartCount } from './parseResultTree';
import { groupPartIds } from './collectionSections';

const parse = useParseStore();
const settings = useSettingsStore();
const mobile = isMobilePlatform();
const { inline = false, pending = false, ensureFirstPage } = defineProps<{
  inline?: boolean;
  pending?: boolean;
  ensureFirstPage?: () => Promise<string | undefined>;
}>();
const viewRevision = ref(0);
onBeforeUnmount(() => { viewRevision.value++; });
onDeactivated(() => { viewRevision.value++; });
const preparing = ref<'settings' | 'all' | 'selected' | null>(null);
const submitting = ref(false);
let dialogTrigger: HTMLElement | null = null;
const rememberTrigger = () => {
  dialogTrigger = document.activeElement instanceof HTMLElement ? document.activeElement : null;
};
const restoreTrigger = (event: Event) => {
  if (!downloadDialogOpen.value && dialogTrigger?.isConnected) {
    event.preventDefault();
    dialogTrigger.focus();
  }
};
const downloadDialogOpen = ref(false);
const allTarget = ref<{ sourceId: string; sectionId: string | null } | null>(null);
const allSourceId = computed(() => allTarget.value?.sourceId);
const advancedOpen = ref(false);
const downloadNotice = ref<InlineNotice | null>(null);
const downloadDir = ref('');
const documentTreeOutput = ref<DocumentTreeDirectory | null>(null);
const rememberDocumentTreeOutput = ref(false);
const downloadPresetId = ref('');
const selectedPreset = computed(() =>
  settings.saved.download_presets.find((preset) => preset.id === downloadPresetId.value),
);
const effectiveOutputExtension = computed(() =>
  selectedPreset.value ? workflowExtension(selectedPreset.value.workflow) : 'mp4',
);
const outputPreview = computed(() => (selectedPreset.value ? workflowOutputs(selectedPreset.value.workflow) : []));
const defaultsRevision = ref(0);
const namingTemplate = ref('');
const namingVersion = ref<1 | 2>(2);
const duplicateNamingStrategy = ref<SettingsSnapshot['duplicate_naming_strategy']>('skip_existing');
const namingError = computed(() => validateNamingTemplate(namingTemplate.value));
const downloadPresetOpen = ref(false);
const downloadPresetMode = ref<'create' | 'edit' | 'copy'>('create');
const openDownloadPreset = (mode: 'create' | 'edit' | 'copy' = 'create') => {
  downloadPresetMode.value = mode;
  downloadPresetOpen.value = true;
};
const ui = useUiStore();
const managePresets = () => {
  downloadDialogOpen.value = false;
  ui.openPresetSettings('download');
};
const sizeEstimate = ref<{ estimated_bytes: number; estimated_parts: number; unknown_streams: number } | null>(null);
const sizeEstimateLoading = ref(false);
const sizeEstimateError = ref('');
let sizeEstimateRevision = 0;

const androidPlatform = isAndroidPlatform();
const activeSource = computed(() => pending ? null : parse.activeSource);
const activeSectionId = computed(() => activeSource.value ? parse.sectionViews[activeSource.value.source.id]?.id ?? null : null);
const activeSection = computed(() => pending ? null : parse.activeCollectionSection);
watch(activeSectionId, () => {
  viewRevision.value++;
  downloadDialogOpen.value = false;
}, { flush: 'sync' });
const canDownloadAll = computed(() => !parse.isBatch && (activeSectionId.value ? activeSection.value?.items.some(item => item.parts.length)
  : activeSource.value && (activeSource.value.source.has_more || sourcePartCount(activeSource.value) > 0)));
const singleVideo = computed(() => !parse.isBatch && isSingleVideo(activeSource.value));
const singlePartIdsBySource = computed(() => {
  const tree = activeSource.value;
  return singleVideo.value && tree ? { [tree.source.id]: collectPartIds(tree) } : undefined;
});
const scopeCount = computed(() => {
  if (activeSection.value) return activeSection.value.section_count ?? activeSection.value.items.length;
  const tree = activeSource.value;
  return tree?.source.kind === 'video' ? sourcePartCount(tree) : tree?.source.total_count;
});
const sourceBusy = computed(() => {
  const id = parse.activeSourceId;
  return !!id && (parse.loadingBySource[id] || parse.pacedParsingBySource[id]);
});
const selectedSourceIds = computed(() =>
  pending ? [] : parse.isBatch
    ? parse.selectedSourceIds
    : activeSource.value && (singleVideo.value || parse.activeSelection.length > 0)
      ? [activeSource.value.source.id]
      : [],
);
const selectedCount = computed(() =>
  pending ? 0 : parse.isBatch ? parse.selectedBatchEntryIds.length : parse.activeSelection.length,
);
const allSource = computed(() => allSourceId.value ? parse.sources[allSourceId.value] : undefined);
const allSection = computed(() => allSource.value?.groups.find(group => group.id === allTarget.value?.sectionId));
const allPartIds = computed(() => {
  if (allTarget.value?.sectionId) return allSection.value ? groupPartIds(allSection.value) : [];
  return allSource.value ? collectPartIds(allSource.value) : [];
});
const dialogSourceIds = computed(() => allSourceId.value ? (allSource.value ? [allSourceId.value] : []) : selectedSourceIds.value);
const allInBackground = computed(() => !allTarget.value?.sectionId && Boolean(allSource.value?.source.has_more));
const backgroundUnavailable = computed(() => allInBackground.value && parse.backgroundJob?.status === 'running');
const dialogDescription = computed(() => {
  const source = allSource.value;
  if (source) {
    const count = allInBackground.value ? source.source.total_count : allPartIds.value.length;
    return `${allSection.value?.title ?? source.source.title} · ${count != null ? `全部 ${count.toLocaleString('zh-CN')} 个视频` : '全部内容'}`;
  }
  const titleLimit = mobile ? 18 : 36;
  const title = selectionTitle.value;
  if (singleVideo.value) return title;
  return selectedCount.value ? `${title.length > titleLimit ? title.slice(0, titleLimit) + '…' : title} · ${selectedCount.value} 个视频` : undefined;
});
const savedPreset = computed(() =>
  settings.saved.download_presets.find((preset) => preset.id === settings.saved.selected_download_preset),
);
const savedOutput = computed(() =>
  savedPreset.value ? workflowOutputs(savedPreset.value.workflow).join('、') : '请选择下载预设',
);
const savedDirectory = computed(() =>
  isMobilePlatform()
    ? settings.saved.document_tree_output?.display_name || '选择导出目录'
    : settings.saved.download_dir || 'downloads',
);
const downloadBusy = computed(() => Boolean(preparing.value) || submitting.value || activeLoading.value || settings.loading ||
  (mobile && Boolean(parse.loadingBySource.__create__)));
const selectionTitle = computed(() => parse.isBatch ? '批量链接' : activeSection.value?.title ?? activeSource.value?.source.title ?? '');
const activeLoading = computed(() => (downloadDialogOpen.value ? dialogSourceIds.value : selectedSourceIds.value)
  .some((sourceId) => parse.loadingBySource[sourceId] || (mobile && parse.pacedParsingBySource[sourceId])));
watch(downloadPresetId, (id) => {
  if (downloadDialogOpen.value && id && id !== settings.saved.selected_download_preset)
    void settings.saveAppPreferences({ selected_download_preset: id });
});
watch(
  () => settings.saved.download_presets,
  (items) => {
    if (downloadDialogOpen.value && !items.some((p) => p.id === downloadPresetId.value))
      downloadPresetId.value = settings.saved.selected_download_preset;
  },
);
watch(
  () => [settings.saved.naming_template, settings.saved.naming_template_version ?? 2] as const,
  ([template, version], [previous, previousVersion]) => {
    if (downloadDialogOpen.value && namingTemplate.value === previous && namingVersion.value === previousVersion) {
      namingTemplate.value = template;
      namingVersion.value = version;
    }
  },
);
watch([namingTemplate, namingVersion], ([template, version]) => {
  if (downloadDialogOpen.value && (template !== settings.saved.naming_template || version !== settings.saved.naming_template_version) && !validateNamingTemplate(template))
    void settings.saveAppPreferences({ naming_template: template, naming_template_version: version });
});
const presetError = computed(() => {
  const flow = selectedPreset.value?.workflow;
  if (!flow) return '请选择已保存的下载预设';
  return downloadWorkflowError(flow, androidPlatform);
});
const formatEstimatedBytes = (bytes: number) => {
  const units = ['B', 'KB', 'MB', 'GB', 'TB'];
  let value = Math.max(0, bytes);
  let unitIndex = 0;
  while (value >= 1024 && unitIndex < units.length - 1) {
    value /= 1024;
    unitIndex += 1;
  }
  const digits = unitIndex === 0 || value >= 100 ? 0 : value >= 10 ? 1 : 2;
  return `${value.toFixed(digits)} ${units[unitIndex]}`;
};
const sizeEstimateLabel = computed(() => {
  if (sizeEstimateLoading.value && !sizeEstimate.value) return '正在估算下载大小…';
  if (!sizeEstimate.value) return '预计大小暂不可用';
  if (sizeEstimate.value.estimated_bytes === 0 && sizeEstimate.value.unknown_streams > 0) {
    return '预计大小暂不可用';
  }
  const unknown = sizeEstimate.value.unknown_streams > 0 ? ' + 部分未知' : '';
  return `预计下载 ${formatEstimatedBytes(sizeEstimate.value.estimated_bytes)}${unknown}`;
});
const refreshSizeEstimate = async () => {
  if (!downloadDialogOpen.value || allSourceId.value || selectedSourceIds.value.length === 0) return;
  const revision = ++sizeEstimateRevision;
  sizeEstimateLoading.value = true;
  sizeEstimateError.value = '';
  try {
    const estimate = await parse.estimateDownloadSizeForSources(selectedSourceIds.value, {
      downloadPresetId: downloadPresetId.value,
      partIdsBySource: singlePartIdsBySource.value,
    });
    if (revision === sizeEstimateRevision) sizeEstimate.value = estimate;
  } catch (error) {
    if (revision === sizeEstimateRevision) {
      sizeEstimate.value = null;
      sizeEstimateError.value = commandDiagnostic(error, `操作: 估算下载大小\n来源: ${selectionTitle.value}`);
    }
  } finally {
    if (revision === sizeEstimateRevision) sizeEstimateLoading.value = false;
  }
};
watch(
  [downloadDialogOpen, downloadPresetId, () => selectedPreset.value?.workflow],
  () => {
    if (downloadDialogOpen.value) void refreshSizeEstimate();
  },
  { deep: true },
);
const restoreDefaults = () => {
  defaultsRevision.value += 1;
  const defaults = settings.saved;
  downloadDir.value = defaults.download_dir ?? '';
  documentTreeOutput.value = defaults.document_tree_output ? { ...defaults.document_tree_output } : null;
  rememberDocumentTreeOutput.value = false;
  downloadPresetId.value = defaults.selected_download_preset || defaults.download_presets[0]?.id || '';
  namingTemplate.value = defaults.naming_template;
  namingVersion.value = defaults.naming_template_version ?? 2;
  duplicateNamingStrategy.value = defaults.duplicate_naming_strategy;
};

const prepareOptions = async (settingsOnly = false) => {
  if (!settingsOnly && dialogSourceIds.value.length === 0) {
    parse.setNotice('请选择要下载的内容', 'warning');
    return false;
  }

  await settings.ensureLoaded();
  if (!settings.loaded) {
    parse.setNotice('下载设置未能读取，请到设置中重试。', 'warning');
    return false;
  }
  restoreDefaults();
  downloadNotice.value = null;
  sizeEstimate.value = null;
  sizeEstimateError.value = '';
  return true;
};

const openDialog = async () => {
  if (preparing.value || submitting.value) return;
  const revision = viewRevision.value;
  rememberTrigger();
  allTarget.value = null;
  advancedOpen.value = true;
  preparing.value = 'settings';
  try {
    if (await prepareOptions(true) && viewRevision.value === revision) downloadDialogOpen.value = true;
  } finally {
    preparing.value = null;
  }
};
const saveDefaults = async () => {
  submitting.value = true;
  try {
    const saved = await settings.saveAppPreferences({
      duplicate_naming_strategy: duplicateNamingStrategy.value,
      ...(mobile ? { document_tree_output: documentTreeOutput.value } : { download_dir: downloadDir.value }),
    });
    if (saved) downloadDialogOpen.value = false;
  } finally { submitting.value = false; }
};

const updateDownloadDir = (value: string) => {
  downloadDir.value = value;
};

const submitTasks = async () => {
  const revision = viewRevision.value;
  downloadNotice.value = null;
  const sourceIds = [...dialogSourceIds.value];
  if (sourceIds.length === 0) return;
  if (namingError.value || presetError.value) {
    downloadNotice.value = {
      message: namingError.value ?? presetError.value ?? '请检查下载设置',
      tone: 'warning',
    };
    return;
  }
  if (isMobilePlatform() && !documentTreeOutput.value) {
    downloadNotice.value = {
      message: '请选择 Android 导出目录。',
      tone: 'warning',
    };
    return;
  }
  const source = allSource.value;
  if (backgroundUnavailable.value) return;
  if (isMobilePlatform() && rememberDocumentTreeOutput.value && documentTreeOutput.value) {
    void settings.saveDefaultDocumentTreeOutput({ ...documentTreeOutput.value });
  }
  const options: CreateTaskOptions = {
    downloadDir: isMobilePlatform() ? null : downloadDir.value.trim() || 'downloads',
    documentTreeOutput: isMobilePlatform() ? documentTreeOutput.value : null,
    downloadPresetId: downloadPresetId.value,
    namingTemplate: namingTemplate.value,
    namingVersion: namingVersion.value,
    duplicateNamingStrategy: duplicateNamingStrategy.value,
    duplicatePolicy: 'ask',
  };
  if (source && allInBackground.value) {
    downloadDialogOpen.value = false;
    void parse.startBackgroundDownload(source.source.id, false, { ...options, duplicatePolicy: 'skip', silent: true });
    return;
  }
  options.partIdsBySource = source ? { [source.source.id]: allPartIds.value } : singlePartIdsBySource.value;
  parse.clearNotice();
  const result = await parse.submitTasksForSources(sourceIds, options);
  if (result?.failures.length) {
    const firstFailure = result.failures[0];
    if (viewRevision.value !== revision || (source && !downloadDialogOpen.value)) {
      parse.setNotice(firstFailure.message, 'danger', undefined, firstFailure.detail);
      return;
    }
    downloadNotice.value = {
      message:
        result.failures.length === 1
          ? firstFailure.message
          : `${result.failures.length} 个来源创建任务失败：${firstFailure.message}`,
      tone: result.submitted > 0 ? 'warning' : 'danger',
      detail: result.failures.map((failure) => failure.detail ?? failure.message).join('\n\n'),
    };
    downloadDialogOpen.value = true;
    return;
  }
  if (!result) {
    parse.setNotice('当前没有可加入队列的内容。', 'warning');
    return;
  }
  downloadDialogOpen.value = false;
};

const createTasks = async () => {
  if (submitting.value) return;
  submitting.value = true;
  try {
    await submitTasks();
  } finally {
    submitting.value = false;
  }
};

const addingAll = computed(() => !activeSectionId.value && parse.backgroundJob?.status === 'running' && parse.backgroundJob.sourceId === activeSource.value?.source.id);
const downloadSaved = async (all = false, overrides?: { presetId: string; directory: DocumentTreeDirectory | null }) => {
  if (preparing.value || submitting.value || (all ? addingAll.value : downloadBusy.value || sourceBusy.value)) return;
  const revision = viewRevision.value;
  rememberTrigger();
  advancedOpen.value = false;
  preparing.value = all ? 'all' : 'selected';
  try {
    const sourceId = all ? (pending ? await ensureFirstPage?.() : activeSource.value?.source.id) : null;
    if (viewRevision.value !== revision || (all && (!sourceId || parse.activeSourceId !== sourceId))) return;
    if (all && activeSectionId.value && !canDownloadAll.value) return;
    allTarget.value = sourceId ? { sourceId, sectionId: activeSectionId.value } : null;
    const activeId = parse.activeSourceId;
    const epoch = activeId ? parse.sourceEpochById[activeId] : undefined;
    const current = () => viewRevision.value === revision && parse.activeSourceId === activeId && (!activeId || parse.sourceEpochById[activeId] === epoch);
    if (!(await prepareOptions()) || !current()) return;
    if (overrides) {
      downloadPresetId.value = overrides.presetId;
      documentTreeOutput.value = overrides.directory;
    }
    if (sourceId && (presetError.value || namingError.value)) {
      parse.setNotice(`${presetError.value ?? namingError.value}，请打开下载设置调整后重试。`, 'warning');
      return;
    }
    if (backgroundUnavailable.value) {
      parse.setNotice('还有一批内容正在添加，请到传输页查看或停止添加。', 'warning');
      return;
    }
    if (sourceId && mobile && !documentTreeOutput.value) {
      await chooseDocumentTreeOutput();
      rememberDocumentTreeOutput.value = false;
      if (!documentTreeOutput.value || !current()) {
        if (current() && downloadNotice.value) parse.setNotice(downloadNotice.value.message, 'danger', undefined, downloadNotice.value.detail);
        return;
      }
    }
    if (presetError.value || namingError.value || (isMobilePlatform() && !documentTreeOutput.value)) {
      downloadDialogOpen.value = true;
      return;
    }
    if (sourceId && sourceBusy.value) {
      if (parse.pacedParsingBySource[sourceId]) await parse.stopPacedParsing(sourceId);
      if (current() && sourceBusy.value) {
        await new Promise<void>((resolve) => {
          const stop = watch(() => current() && sourceBusy.value, (busy) => {
            if (!busy) { stop(); resolve(); }
          });
        });
      }
    }
    if (current()) await createTasks();
  } finally {
    preparing.value = null;
    if (!downloadDialogOpen.value) allTarget.value = null;
  }
};

const chooseDownloadDir = async () => {
  if (isMobilePlatform()) return;
  try {
    const selected = await open({
      directory: true,
      multiple: false,
      title: '选择保存目录',
      defaultPath: downloadDir.value || settings.saved.download_dir || undefined,
    });
    if (typeof selected === 'string') {
      downloadDir.value = selected;
    }
  } catch (error) {
    downloadNotice.value = {
      message: error instanceof Error ? error.message : String(error),
      detail: commandDiagnostic(error, '操作: 选择下载目录'),
      tone: 'warning',
    };
  }
};

const chooseDocumentTreeOutput = async () => {
  try {
    documentTreeOutput.value = await mobilePickExportDirectory();
    if (!settings.saved.document_tree_output) rememberDocumentTreeOutput.value = true;
  } catch (error) {
    downloadNotice.value = {
      message: error instanceof Error ? error.message : String(error),
      detail: commandDiagnostic(error, '操作: 选择下载目录'),
      tone: 'warning',
    };
  }
};

defineExpose({ openDialog, downloadSaved, canDownloadAll, downloadBusy, sourceBusy, addingAll, preparing, submitting });
</script>

<template>
  <footer
    v-if="inline"
    class="parse-download-summary"
    :class="{ 'is-mobile': mobile }"
    aria-label="下载操作"
  >
    <div v-if="!mobile" class="download-summary-details">
      <span class="truncate" :title="savedOutput">{{ savedPreset?.name || '下载预设' }} · {{ savedOutput }}</span>
      <span v-if="savedDirectory" class="download-summary-directory">
        <UIcon name="i-tabler-folder" class="size-4 shrink-0" aria-hidden="true" />
        <span class="truncate" :title="savedDirectory">{{ savedDirectory }}</span>
      </span>
    </div>
    <div class="download-summary-actions">
      <UiButton
        class="download-summary-settings"
        variant="secondary"
        :size="mobile ? 'default' : 'compact'"
        :disabled="downloadBusy"
        aria-label="调整下载设置"
        @click="openDialog"
      >
        <UIcon name="i-tabler-settings" class="size-4" aria-hidden="true" />
        下载设置
      </UiButton>
      <UiButton
        v-if="pending || canDownloadAll || addingAll"
        class="download-summary-all"
        :size="singleVideo && !mobile ? 'compact' : 'default'"
        :class="{ 'mobile-download-button': mobile }"
        :variant="singleVideo ? 'primary' : 'secondary'"
        :disabled="Boolean(preparing) || submitting || addingAll"
        @click="downloadSaved(true)"
      >
        <UIcon v-if="!mobile" :name="singleVideo ? 'i-tabler-download' : 'i-tabler-folder-down'" class="size-4" aria-hidden="true" />
        {{ addingAll ? '正在添加…' : preparing === 'all' ? '准备中…' : singleVideo ? '下载视频' : '全部下载' }}<span v-if="mobile && !singleVideo && scopeCount != null && !addingAll && !preparing">{{ scopeCount }}</span>
      </UiButton>
      <UiButton
        v-if="!singleVideo"
        :class="['download-summary-submit', { 'mobile-download-button': mobile }]"
        :variant="selectedCount ? 'primary' : 'secondary'"
        :aria-label="`下载所选 (${selectedCount})`"
        :disabled="downloadBusy || sourceBusy || selectedCount === 0"
        @click="downloadSaved()"
      >
        <UIcon v-if="!mobile" name="i-tabler-download" aria-hidden="true" />
        {{ preparing === 'selected' ? '正在提交…' : selectedCount ? `下载所选 (${selectedCount})` : '下载所选' }}
      </UiButton>
    </div>
  </footer>
  <UiDialog
    v-model="downloadDialogOpen"
    :dismissible="!submitting"
    :show-close="!submitting"
    title="下载设置"
    :content="{ onCloseAutoFocus: restoreTrigger }"
    :description="dialogDescription"
  >
    <div class="download-options-scroll">
      <UiInlineNotice v-if="downloadNotice" :tone="downloadNotice.tone" :detail="downloadNotice.detail" @open-settings="downloadDialogOpen = false">{{
        downloadNotice.message
      }}</UiInlineNotice>
      <ErrorDetails v-if="!allSourceId && sizeEstimateError && !downloadNotice" :detail="sizeEstimateError" @open-settings="downloadDialogOpen = false" />
      <p v-if="allInBackground" class="download-scope-note">
        剩余内容会在后台继续添加，已加入队列的任务会陆续下载。
      </p>
      <UiInlineNotice v-if="backgroundUnavailable" tone="warning">还有一批内容正在添加，请到传输页查看或停止添加。</UiInlineNotice>
      <div v-if="mobile" class="mobile-save-location">
        <div class="mobile-save-location-copy">
          <strong>保存位置</strong>
          <span class="mobile-save-location-path">{{ documentTreeOutput?.display_name || '尚未选择目录' }}</span>
        </div>
        <UiButton :variant="documentTreeOutput ? 'secondary' : 'primary'" :disabled="activeLoading || submitting" @click="chooseDocumentTreeOutput">
          <UIcon name="i-tabler-folder-open" class="size-4" aria-hidden="true" />
          {{ documentTreeOutput ? '更换目录' : '选择目录' }}
        </UiButton>
      </div>
      <UiCheckbox v-if="mobile && documentTreeOutput && dialogSourceIds.length" v-model="rememberDocumentTreeOutput" label="设为默认保存位置" />
      <UiButton v-if="mobile" variant="ghost" class="planner-advanced-toggle" :aria-expanded="advancedOpen" :disabled="submitting" @click="advancedOpen = !advancedOpen">
        <UIcon name="i-tabler-adjustments-horizontal" class="size-4" aria-hidden="true" />
        更多设置
        <UIcon :name="advancedOpen ? 'i-tabler-chevron-up' : 'i-tabler-chevron-down'" class="size-4" aria-hidden="true" />
      </UiButton>
      <div v-show="!mobile || advancedOpen" class="grid content-start gap-4">
        <div class="grid gap-4">
          <div class="planner-preset-row">
            <UiSelect
              v-model="downloadPresetId"
              label="下载预设"
              :options="settings.saved.download_presets.map((preset) => ({ label: preset.name, value: preset.id }))"
              :disabled="activeLoading || submitting"
            />
            <PresetSelectActions
              manage-label="管理下载预设"
              :disabled="activeLoading || submitting"
              :create-disabled="settings.saved.download_presets.length >= 32"
              @create="openDownloadPreset()"
              @manage="managePresets"
            />
          </div>
          <div class="planner-output-preview" aria-label="本次输出预览">
            <strong>将生成</strong>
            <ul class="m-0 grid list-none gap-1 p-0">
              <li v-for="item in outputPreview" :key="item">{{ item }}</li>
            </ul>
          </div>
          <div v-if="!isMobilePlatform()" class="directory-row">
            <UiTextField
              :model-value="downloadDir"
              label="保存目录"
              placeholder="留空时使用 downloads"
              @update:model-value="updateDownloadDir"
            />
            <UiButton variant="secondary" :disabled="activeLoading || submitting" @click="chooseDownloadDir">选择</UiButton>
          </div>
          <NamingPresetSelect
            @manage="downloadDialogOpen = false"
            :key="defaultsRevision"
            v-model="namingTemplate"
            v-model:version="namingVersion"
            :disabled="activeLoading || submitting"
            :extension="effectiveOutputExtension"
          />
          <UiSelect v-model="duplicateNamingStrategy" label="重名处理" :options="duplicateNamingOptions">
            <template #hint>
              <UPopover :content="{ side: 'top', align: 'start', collisionPadding: 16 }">
                <UButton
                  icon="i-tabler-help-circle"
                  aria-label="重名处理说明"
                  variant="ghost"
                  color="neutral"
                  size="xs"
                  class="planner-help"
                  :ui="{ leadingIcon: 'size-3.5' }"
                />
                <template #content>
                  <p class="m-0 max-w-64 p-3 text-(length:--font-12) leading-5 text-(--color-muted)">
                    目标文件已存在时使用此策略；传输记录中的重复任务会另外提示。
                  </p>
                </template>
              </UPopover>
            </template>
          </UiSelect>
        </div>
      </div>
      <UiInlineNotice v-if="presetError || namingError" tone="danger">{{ presetError ?? namingError }}</UiInlineNotice>
    </div>
    <template #footer>
      <div class="planner-dialog-footer" :class="{ 'planner-mobile-footer': mobile }">
        <UiButton variant="secondary" :disabled="activeLoading || submitting" @click="downloadDialogOpen = false">取消</UiButton>
        <UiButton v-if="!mobile || advancedOpen" class="planner-restore" variant="ghost" :disabled="activeLoading || submitting" @click="restoreDefaults"
          ><span class="restore-wide">恢复默认偏好</span><span class="restore-short">恢复</span></UiButton
        >
        <span v-if="!allSourceId && (!mobile || advancedOpen)" class="planner-estimate" title="按媒体轨道码率与时长估算，附加文件大小可能未知。">{{
          sizeEstimateLabel
        }}</span>
        <UiButton v-if="!dialogSourceIds.length" :disabled="submitting || Boolean(namingError || presetError)" @click="saveDefaults">保存设置</UiButton>
        <UiButton
          v-else
          class="planner-confirm"
          :disabled="
            downloadBusy || (!allSourceId && sizeEstimateLoading) || dialogSourceIds.length === 0 || backgroundUnavailable ||
            (mobile && !documentTreeOutput) || Boolean(namingError || presetError)
          "
          @click="createTasks()"
          >{{ allSourceId ? '加入下载队列' : '开始下载' }}</UiButton
        >
      </div>
    </template>
  </UiDialog>

  <DownloadPresetDialog
    v-model="downloadPresetOpen"
    :mode="downloadPresetMode"
    :preset-id="downloadPresetId"
    @saved="
      (id) => {
        downloadPresetId = id;
      }
    "
  />

</template>

<style scoped>
.parse-download-summary {
  display: flex;
  flex-shrink: 0;
  align-items: center;
  justify-content: space-between;
  gap: 1rem;
  padding-top: 0.75rem;
  border-top: 1px solid var(--color-border);
}

.download-summary-actions {
  display: flex;
  gap: var(--space-8);
  flex-shrink: 0;
  min-width: 0;
}

:where(.parse-download-summary:not(.is-mobile)) .download-summary-actions {
  align-items: center;
}

.download-summary-details {
  display: grid;
  gap: var(--space-4);
  min-width: 0;
  max-width: 25rem;
  color: var(--color-muted);
  font-size: var(--font-12);
}

.download-summary-directory {
  display: flex;
  align-items: center;
  gap: var(--space-4);
}

.download-summary-submit {
  min-width: 0;
  min-height: 1.875rem;
  flex-shrink: 0;
  border-radius: var(--radius-6);
  padding: 0.375rem 0.75rem;
  font-size: var(--font-13);
  font-weight: 500;
}

.download-summary-submit :deep(svg) {
  width: 1rem;
  height: 1rem;
}

.download-summary-all.variant-secondary:not(:disabled) {
  color: var(--color-accent-strong);
  border-color: var(--color-accent);
}

.download-summary-all.variant-secondary:hover:not(:disabled) {
  background: var(--color-accent-faint);
}

.parse-download-summary.is-mobile {
  display: block;
  container-type: inline-size;
  padding-block: var(--space-8);
}

.is-mobile .download-summary-actions {
  display: flex;
  align-items: center;
  justify-content: flex-end;
  gap: var(--space-6);
}

.is-mobile .download-summary-settings {
  margin-inline-end: auto;
  min-width: 0;
  padding-inline: var(--space-8);
}

.mobile-save-location {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: var(--space-12);
  padding: var(--space-12);
  border: 1px solid var(--color-border);
  border-radius: var(--radius-6);
}

.mobile-save-location-copy {
  min-width: 0;
  display: grid;
  gap: var(--space-4);
  font-size: var(--font-13);
}

.mobile-save-location-copy strong {
  font-weight: 500;
}

.mobile-save-location-path,
.download-scope-note {
  color: var(--color-muted);
  overflow-wrap: anywhere;
}

.download-scope-note {
  margin: 0;
  font-size: var(--font-13);
}

.planner-advanced-toggle {
  justify-self: start;
  padding-inline: var(--space-4);
}

.download-options-scroll {
  min-height: 0;
  display: grid;
  align-content: start;
  gap: var(--space-16);
  overflow: auto;
  overscroll-behavior: contain;
  scrollbar-gutter: stable;
  scrollbar-width: thin;
  scrollbar-color: color-mix(in oklab, var(--color-muted) 35%, transparent) transparent;
}

.download-options-scroll::-webkit-scrollbar {
  width: 0.5rem;
}

.download-options-scroll::-webkit-scrollbar-thumb {
  border: 0.125rem solid transparent;
  border-radius: 62.4375rem;
  background: color-mix(in oklab, var(--color-muted) 35%, transparent);
  background-clip: padding-box;
}

.download-options-scroll::-webkit-scrollbar-thumb:hover {
  background-color: color-mix(in oklab, var(--color-muted) 60%, transparent);
}

.planner-preset-row {
  min-width: 0;
  display: grid;
  grid-template-columns: minmax(0, 1fr) auto;
  align-items: end;
  gap: var(--space-8);
}

.planner-help {
  min-height: 1.25rem;
  padding: 0.125rem;
  border-radius: var(--radius-6);
}

.planner-output-preview {
  display: flex;
  align-items: center;
  gap: 0.75rem;
  padding: 0.5rem 0.75rem;
  border-radius: var(--radius-6);
  background: var(--color-inset);
  color: var(--color-muted);
  font-size: var(--font-12);
}

.planner-output-preview strong {
  font-weight: 400;
}

@media (width >= 640px) {
  .download-options-scroll :deep(.ui-form-field) {
    display: grid;
    grid-template-columns: 5.5rem minmax(0, 1fr);
    align-items: center;
    gap: 0.5rem;
  }

  .download-options-scroll :deep(.field-control) {
    margin-top: 0;
    min-width: 0;
  }

  .planner-output-preview {
    margin-left: 6rem;
  }
}

.directory-row {
  min-width: 0;
  display: grid;
  grid-template-columns: minmax(0, 1fr) auto;
  align-items: end;
  gap: var(--space-8);
}

.planner-dialog-footer {
  width: 100%;
  display: grid;
  grid-template-columns: auto auto minmax(0, 1fr) auto;
  align-items: center;
  gap: 0.5rem;
}

.planner-dialog-footer.planner-mobile-footer {
  grid-template-columns: auto minmax(0, 1fr) auto;
}

.planner-confirm {
  grid-column: -2;
}

.planner-mobile-footer .planner-confirm {
  min-height: 2.75rem;
}

.planner-estimate {
  min-width: 0;
  overflow: hidden;
  color: var(--color-muted);
  font-size: var(--font-12);
  text-align: right;
  text-overflow: ellipsis;
  white-space: nowrap;
}

.restore-short {
  display: none;
}

@media (width <= 600px) {
  .planner-dialog-footer {
    grid-template-columns: auto minmax(0, 1fr) auto;
  }

  .planner-restore {
    justify-self: start;
  }

  .planner-estimate {
    grid-row: 1;
    grid-column: 1 / -1;
    text-align: left;
  }

  .restore-wide {
    display: none;
  }

  .restore-short {
    display: inline;
  }
}
</style>
