<script setup lang="ts">
import { contentType, isSingleVideo } from '../../utils/sourceMedia';
import { commandDiagnostic } from '../../utils/commandDiagnostic';
import ErrorDetails from '../../ui/ErrorDetails.vue';
import { computed, onBeforeUnmount, onDeactivated, ref, watch } from 'vue';

import type { SettingsSnapshot, DocumentTreeDirectory } from '../../api/dto';
import { mobilePickExportDirectory } from '../../api/tauri';
import { collectPartIds, useParseStore, type CreateTaskOptions } from '../../stores/parse';
import { validateNamingTemplate, useSettingsStore } from '../../stores/settings';
import type { InlineNotice } from '../../stores/feedback';
import { isAndroidPlatform, isMobilePlatform } from '../../platform/environment';
import DownloadOptionsFields from './DownloadOptionsFields.vue';
import type { RunDownloadOptions } from './runDownloadOptions';
import DownloadSummaryBar from './DownloadSummaryBar.vue';
import UiButton from '../../ui/Button.vue';
import UiDialog from '../../ui/Dialog.vue';
import UiInlineNotice from '../../ui/InlineNotice.vue';
import { downloadWorkflowError } from '../../utils/downloadWorkflow';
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
const downloadPresetId = ref('');
const selectedPreset = computed(() =>
  settings.saved.download_presets.find((preset) => preset.id === downloadPresetId.value),
);
const defaultsRevision = ref(0);
const appliedOptions = ref<RunDownloadOptions | null>(null);
const dialogPresetId = ref<string | null>(null);
const namingTemplate = ref('');
const namingVersion = ref<1 | 2>(2);
const duplicateNamingStrategy = ref<SettingsSnapshot['duplicate_naming_strategy']>('skip_existing');
const namingError = computed(() => validateNamingTemplate(namingTemplate.value));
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
const detailFooter = computed(() => !parse.isBatch && !!contentType(activeSource.value));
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
const downloadBusy = computed(() => Boolean(preparing.value) || submitting.value || activeLoading.value || settings.loading ||
  (mobile && Boolean(parse.loadingBySource.__create__)));
const selectionTitle = computed(() => parse.isBatch ? '批量链接' : activeSection.value?.title ?? activeSource.value?.source.title ?? '');
const activeLoading = computed(() => (downloadDialogOpen.value ? dialogSourceIds.value : selectedSourceIds.value)
  .some((sourceId) => parse.loadingBySource[sourceId] || (mobile && parse.pacedParsingBySource[sourceId])));
watch(
  () => settings.saved.download_presets,
  (items) => {
    if (downloadDialogOpen.value && !items.some((p) => p.id === downloadPresetId.value))
      downloadPresetId.value = settings.saved.selected_download_preset;
  },
);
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
  if (sizeEstimateLoading.value && !sizeEstimate.value) return '估算中…';
  if (!sizeEstimate.value) return '大小未知';
  if (sizeEstimate.value.estimated_bytes === 0 && sizeEstimate.value.unknown_streams > 0) {
    return '大小未知';
  }
  const unknown = sizeEstimate.value.unknown_streams > 0 ? ' + 部分未知' : '';
  return `约 ${formatEstimatedBytes(sizeEstimate.value.estimated_bytes)}${unknown}`;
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
  downloadPresetId.value = defaults.selected_download_preset || defaults.download_presets[0]?.id || '';
  namingTemplate.value = defaults.naming_template;
  namingVersion.value = defaults.naming_template_version ?? 2;
  duplicateNamingStrategy.value = defaults.duplicate_naming_strategy;
};

const resetRunOptions = () => {
  appliedOptions.value = null;
  dialogPresetId.value = null;
};
watch([() => activeSource.value?.source.id, activeSectionId, () => parse.isBatch ? parse.createGeneration : null], resetRunOptions);
const draftOptions = (): RunDownloadOptions => ({
  downloadDir: downloadDir.value.trim() || 'downloads',
  downloadPresetId: downloadPresetId.value, namingTemplate: namingTemplate.value,
  namingVersion: namingVersion.value, duplicateNamingStrategy: duplicateNamingStrategy.value,
  documentTreeOutput: documentTreeOutput.value,
});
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
  const applied = appliedOptions.value;
  if (applied) {
    downloadDir.value = applied.downloadDir;
    downloadPresetId.value = applied.downloadPresetId;
    namingTemplate.value = applied.namingTemplate;
    namingVersion.value = applied.namingVersion;
    duplicateNamingStrategy.value = applied.duplicateNamingStrategy;
    documentTreeOutput.value = applied.documentTreeOutput;
  }
  const previewPreset = dialogPresetId.value;
  if (settingsOnly && previewPreset && settings.saved.download_presets.some(preset => preset.id === previewPreset)) {
    downloadPresetId.value = previewPreset;
  }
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
    if (!mobile && !parse.isBatch && !selectedSourceIds.value.length) {
      const sourceId = pending ? await ensureFirstPage?.() : activeSource.value?.source.id;
      if (sourceId) allTarget.value = { sourceId, sectionId: activeSectionId.value };
    }
    if (await prepareOptions(true) && viewRevision.value === revision) downloadDialogOpen.value = true;
  } finally {
    preparing.value = null;
  }
};
const applyOptions = () => {
  appliedOptions.value = draftOptions();
  dialogPresetId.value = null;
  downloadDialogOpen.value = false;
};

function setDialogOpen(open: boolean) {
  if (!open) dialogPresetId.value = downloadPresetId.value;
  downloadDialogOpen.value = open;
}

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
    resetRunOptions();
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
  resetRunOptions();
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

const chooseDocumentTreeOutput = async () => {
  try {
    documentTreeOutput.value = await mobilePickExportDirectory();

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
  <DownloadSummaryBar v-if="inline" :mobile="mobile" :options="appliedOptions">
    <div class="download-summary-actions" :class="{ 'detail-footer-actions': detailFooter }">
      <span v-if="mobile && detailFooter && !singleVideo" class="detail-selected-count">已选 <strong>{{ selectedCount }}</strong> 项</span>
      <UiButton
        class="download-summary-settings"
        variant="secondary"
        :disabled="downloadBusy"
        aria-label="调整下载设置"
        @click="openDialog"
      >
        <UIcon name="i-tabler-settings" class="size-4" aria-hidden="true" />
        <span :class="{ 'sr-only': mobile && detailFooter }">下载设置</span>
      </UiButton>
      <UiButton
        v-if="pending || canDownloadAll || addingAll"
        class="download-summary-all"
        :aria-label="singleVideo || preparing || addingAll ? undefined : '全部下载'"
        :class="{ 'mobile-download-button': mobile }"
        :variant="singleVideo || (!selectedCount && (!mobile || detailFooter)) ? 'primary' : 'secondary'"
        :disabled="Boolean(preparing) || submitting || addingAll"
        @click="downloadSaved(true)"
      >
        <UIcon v-if="!mobile" :name="singleVideo ? 'i-tabler-download' : 'i-tabler-folder-down'" class="size-4" aria-hidden="true" />
        {{ addingAll ? '正在添加…' : preparing === 'all' ? '准备中…' : singleVideo ? '下载视频' : '全部下载' }}<span v-if="mobile && !detailFooter && !singleVideo && scopeCount != null && !addingAll && !preparing">{{ scopeCount }}</span>
      </UiButton>
      <UiButton
        v-if="!singleVideo && (!mobile || !detailFooter || selectedCount || !canDownloadAll)"
        :class="['download-summary-submit', { 'mobile-download-button': mobile }]"
        :variant="selectedCount ? 'primary' : 'secondary'"
        :aria-label="`下载所选 (${selectedCount})`"
        :disabled="downloadBusy || sourceBusy || selectedCount === 0"
        @click="downloadSaved()"
      >
        <UIcon v-if="!mobile" name="i-tabler-download" aria-hidden="true" />
        {{ mobile && detailFooter && !preparing ? '下载所选' : preparing === 'selected' ? '正在提交…' : selectedCount ? `下载所选 (${selectedCount})` : '下载所选' }}
      </UiButton>
    </div>
  </DownloadSummaryBar>
  <UiDialog
    :model-value="downloadDialogOpen"
    @update:model-value="setDialogOpen"
    :dismissible="!submitting"
    :show-close="!submitting"
    title="下载设置"
    workspace-icon="i-tabler-adjustments-horizontal"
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
      <UiButton v-if="mobile" variant="ghost" class="planner-advanced-toggle" :aria-expanded="advancedOpen" :disabled="submitting" @click="advancedOpen = !advancedOpen">
        <UIcon name="i-tabler-adjustments-horizontal" class="size-4" aria-hidden="true" />
        更多设置
        <UIcon :name="advancedOpen ? 'i-tabler-chevron-up' : 'i-tabler-chevron-down'" class="size-4" aria-hidden="true" />
      </UiButton>
      <div v-show="!mobile || advancedOpen" class="grid content-start gap-4">
        <DownloadOptionsFields
          :key="defaultsRevision" v-model:download-dir="downloadDir" v-model:download-preset-id="downloadPresetId"
          v-model:naming-template="namingTemplate" v-model:naming-version="namingVersion" v-model:duplicate-naming-strategy="duplicateNamingStrategy"
          :disabled="activeLoading || submitting" @manage="downloadDialogOpen = false"
          @error="(error) => downloadNotice = { tone: 'warning', message: String(error), detail: commandDiagnostic(error, '操作: 选择下载目录') }"
        />
      </div>
      <UiInlineNotice v-if="presetError || namingError" tone="danger">{{ presetError ?? namingError }}</UiInlineNotice>
    </div>
    <template #footer>
      <div class="planner-dialog-footer" :class="{ 'planner-mobile-footer': mobile }">
        <UiButton variant="secondary" :disabled="activeLoading || submitting" @click="setDialogOpen(false)">取消</UiButton>
        <UiButton v-if="!mobile || advancedOpen" class="planner-restore" variant="ghost" :disabled="activeLoading || submitting" @click="restoreDefaults"
          ><span class="restore-wide">恢复默认偏好</span><span class="restore-short">恢复</span></UiButton
        >
        <span v-if="!allSourceId && (!mobile || advancedOpen)" class="planner-estimate" title="按媒体轨道码率与时长估算，附加文件大小可能未知。">{{
          sizeEstimateLabel
        }}</span>
        <UiButton
          v-if="mobile && !allSourceId" :variant="dialogSourceIds.length ? 'secondary' : 'primary'"
          :disabled="submitting || Boolean(namingError || presetError) || (mobile && !documentTreeOutput)" @click="applyOptions">应用到本次下载</UiButton>
        <UiButton
          v-if="!mobile || dialogSourceIds.length"
          class="planner-confirm"
          :disabled="
            downloadBusy || dialogSourceIds.length === 0 || backgroundUnavailable ||
            (mobile && !documentTreeOutput) || Boolean(namingError || presetError)
          "
          @click="createTasks()"
          >{{ allSourceId ? (mobile ? '加入下载队列' : '全部下载') : '开始下载' }}</UiButton
        >
      </div>
    </template>
  </UiDialog>


</template>

<style scoped>
.download-summary-submit {
  min-width: 0;
  flex-shrink: 0;
}

.download-summary-submit :deep(svg) {
  width: 1rem;
  height: 1rem;
}

:where(.is-mobile) .download-summary-all.variant-secondary:not(:disabled) {
  color: var(--color-accent-strong);
  border-color: var(--color-accent);
}

:where(.is-mobile) .download-summary-all.variant-secondary:hover:not(:disabled) {
  background: var(--color-accent-faint);
}

.is-mobile .download-summary-actions {
  display: flex;
  flex-shrink: 0;
  min-width: 0;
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

.workspace-dialog .download-options-scroll {
  overflow: visible;
  scrollbar-gutter: auto;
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

.planner-dialog-footer {
  width: 100%;
  display: grid;
  grid-template-columns: auto auto minmax(0, 1fr) auto auto;
  align-items: center;
  gap: 0.5rem;
}

.planner-dialog-footer.planner-mobile-footer {
  grid-template-columns: auto minmax(0, 1fr) auto auto;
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
    grid-template-columns: auto minmax(0, 1fr) auto auto;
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

.detail-selected-count {
  margin-inline-end: auto;
  color: var(--color-muted);
  font-size: var(--font-13);
}

.detail-selected-count strong {
  color: var(--color-text);
}

.is-mobile .detail-footer-actions .download-summary-settings {
  margin-inline-end: 0;
  min-width: 2.75rem;
  min-height: 2.75rem;
}

.detail-footer-actions .mobile-download-button {
  min-width: 0;
}

.is-mobile .detail-footer-actions .download-summary-all.variant-secondary {
  width: auto;
  padding-inline: var(--space-8);
}
</style>
