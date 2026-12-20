<script setup lang="ts">
import { usePhoneLayout } from '../../ui/phoneLayout';
import { isSingleVideo } from '../../utils/sourceMedia';
import { commandDiagnostic } from '../../utils/commandDiagnostic';
import ErrorDetails from '../../ui/ErrorDetails.vue';
import { computed, onBeforeUnmount, onDeactivated, ref, watch } from 'vue';

import DownloadDialog from './DownloadDialog.vue';
import type { DownloadWorkflow } from '../../api/dto';
import type { RunDownloadOptions } from './runDownloadOptions';
import { collectPartIds, useParseStore, type CreateTaskOptions } from '../../stores/parse';
import { useSettingsStore } from '../../stores/settings';
import type { InlineNotice } from '../../stores/feedback';
import { isMobilePlatform } from '../../platform/environment';
import DownloadSummaryBar from './DownloadSummaryBar.vue';
import UiButton from '../../ui/Button.vue';
import UiInlineNotice from '../../ui/InlineNotice.vue';
import { sourcePartCount } from './parseResultTree';
import { orderedRows, videoRows } from './videoList';
import { groupPartIds } from './collectionSections';

const parse = useParseStore();
const settings = useSettingsStore();
const mobile = isMobilePlatform();
const phone = usePhoneLayout();
const { inline = false, pending = false, ensureFirstPage } = defineProps<{
  inline?: boolean;
  pending?: boolean;
  ensureFirstPage?: () => Promise<string | undefined>;
}>();
const viewRevision = ref(0);
onBeforeUnmount(() => { viewRevision.value++; });
onDeactivated(() => {
  viewRevision.value++;
  downloadDialogOpen.value = false;
});
const preparing = ref<'all' | 'selected' | null>(null);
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
const downloadNotice = ref<InlineNotice | null>(null);
const sizeEstimate = ref<{ estimated_bytes: number; estimated_parts: number; unknown_streams: number } | null>(null);
const sizeEstimateLoading = ref(false);
const sizeEstimateError = ref('');
let sizeEstimateRevision = 0;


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
  if (source && !singleVideo.value) {
    const count = allInBackground.value ? source.source.total_count : allPartIds.value.length;
    return `${allSection.value?.title ?? source.source.title} · ${count != null ? `全部 ${count.toLocaleString('zh-CN')} 个视频` : '全部内容'}`;
  }
  const titleLimit = phone.value ? 18 : 36;
  const title = selectionTitle.value;
  if (singleVideo.value) return title;
  return selectedCount.value ? `${title.length > titleLimit ? title.slice(0, titleLimit) + '…' : title} · ${selectedCount.value} 个视频` : undefined;
});
const downloadBusy = computed(() => Boolean(preparing.value) || submitting.value || activeLoading.value || settings.loading ||
  (mobile && Boolean(parse.loadingBySource.__create__)));
const selectionTitle = computed(() => parse.isBatch ? '批量链接' : activeSection.value?.title ?? activeSource.value?.source.title ?? '');
const activeLoading = computed(() => (downloadDialogOpen.value ? dialogSourceIds.value : selectedSourceIds.value)
  .some((sourceId) => parse.loadingBySource[sourceId] || (mobile && parse.pacedParsingBySource[sourceId])));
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
const refreshSizeEstimate = async (downloadWorkflow: DownloadWorkflow | null) => {
  if (!downloadDialogOpen.value || allInBackground.value || !dialogSourceIds.value.length) return;
  const revision = ++sizeEstimateRevision;
  sizeEstimate.value = null;
  sizeEstimateError.value = '';
  sizeEstimateLoading.value = Boolean(downloadWorkflow);
  if (!downloadWorkflow) return;
  try {
    const estimate = await parse.estimateDownloadSizeForSources(dialogSourceIds.value, {
      downloadWorkflow,
      partIdsBySource: allSourceId.value ? { [allSourceId.value]: allPartIds.value } : singlePartIdsBySource.value,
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
watch(downloadDialogOpen, (open) => {
  if (open) return;
  sizeEstimateRevision++;
  sizeEstimateLoading.value = false;
  allTarget.value = null;
});

const submitTasks = async (draft: RunDownloadOptions) => {
  const revision = viewRevision.value;
  downloadNotice.value = null;
  const sourceIds = [...dialogSourceIds.value];
  if (!sourceIds.length || backgroundUnavailable.value) return;
  const target = allSourceId.value;
  if (target && sourceBusy.value) {
    const epoch = parse.sourceEpochById[target];
    const current = () => downloadDialogOpen.value && viewRevision.value === revision &&
      parse.activeSourceId === target && parse.sourceEpochById[target] === epoch;
    if (parse.pacedParsingBySource[target]) await parse.stopPacedParsing(target);
    if (current() && sourceBusy.value) {
      await new Promise<void>((resolve) => {
        const stop = watch(() => current() && sourceBusy.value, (busy) => {
          if (!busy) { stop(); resolve(); }
        });
      });
    }
    if (!current() || backgroundUnavailable.value) return;
  }
  const source = allSource.value;
  const options: CreateTaskOptions = {
    ...draft,
    downloadDir: mobile ? null : draft.downloadDir,
    documentTreeOutput: mobile ? draft.documentTreeOutput : null,
    duplicatePolicy: 'ask',
  };
  if (source && allInBackground.value) {
    downloadDialogOpen.value = false;
    void parse.startBackgroundDownload(source.source.id, false, { ...options, duplicatePolicy: 'skip', silent: true });
    return;
  }
  options.partIdsBySource = source ? { [source.source.id]: allPartIds.value } : singlePartIdsBySource.value;
  const tree = source ?? activeSource.value;
  if (tree && !parse.isBatch && !singleVideo.value) {
    const id = tree.source.id;
    const section = activeSectionId.value ?? undefined;
    const sort = parse.videoSorts[id]?.[section ?? ''] ?? 'original';
    const rows = orderedRows(videoRows(tree, parse.pageItemsBySource[id], section), sort);
    const remaining = new Set(source ? allPartIds.value : parse.activeSelection);
    const ordered = rows.flatMap(row => row.partIds.filter(part => remaining.delete(part)));
    options.partIdsBySource = { [id]: [...ordered, ...remaining] };
  }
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

const createTasks = async (draft: RunDownloadOptions) => {
  if (submitting.value) return;
  submitting.value = true;
  try {
    await submitTasks(draft);
  } finally {
    submitting.value = false;
  }
};

const addingAll = computed(() => !activeSectionId.value && parse.backgroundJob?.status === 'running' && parse.backgroundJob.sourceId === activeSource.value?.source.id);
const openDownload = async (all = false) => {
  if (preparing.value || submitting.value || (all ? addingAll.value : downloadBusy.value || sourceBusy.value)) return;
  const revision = viewRevision.value;
  rememberTrigger();
  preparing.value = all ? 'all' : 'selected';
  try {
    const sourceId = all ? (pending ? await ensureFirstPage?.() : activeSource.value?.source.id) : null;
    if (viewRevision.value !== revision || (all && (!sourceId || parse.activeSourceId !== sourceId))) return;
    if (all && activeSectionId.value && !canDownloadAll.value) return;
    allTarget.value = sourceId ? { sourceId, sectionId: activeSectionId.value } : null;
    const activeId = parse.activeSourceId;
    const epoch = activeId ? parse.sourceEpochById[activeId] : undefined;
    const current = () => viewRevision.value === revision && parse.activeSourceId === activeId && (!activeId || parse.sourceEpochById[activeId] === epoch);
    if (!dialogSourceIds.value.length) {
      parse.setNotice('请选择要下载的内容', 'warning');
      return;
    }
    await settings.ensureLoaded();
    if (!current()) return;
    if (!settings.loaded) {
      parse.setNotice('下载设置未能读取，请到设置中重试。', 'warning');
      return;
    }
    downloadNotice.value = null;
    sizeEstimate.value = null;
    sizeEstimateError.value = '';
    downloadDialogOpen.value = true;
  } finally {
    preparing.value = null;
    if (!downloadDialogOpen.value) allTarget.value = null;
  }
};

</script>

<template>
  <DownloadSummaryBar v-if="inline" :mobile="phone">
    <div class="download-summary-actions">
      <UiButton
        v-if="pending || canDownloadAll || addingAll"
        class="download-summary-all"
        :aria-label="singleVideo || preparing || addingAll ? undefined : '全部下载'"
        :variant="singleVideo || !selectedCount ? 'primary' : 'secondary'"
        :disabled="Boolean(preparing) || submitting || addingAll"
        @click="openDownload(true)"
      >
        <UIcon :name="singleVideo ? 'i-tabler-download' : 'i-tabler-folder-down'" class="size-4" aria-hidden="true" />
        {{ addingAll ? '正在添加…' : preparing === 'all' ? '准备中…' : singleVideo ? '下载视频' : '全部下载' }}
      </UiButton>
      <UiButton
        v-if="!singleVideo"
        class="download-summary-submit"
        :variant="selectedCount ? 'primary' : 'secondary'"
        :aria-label="`下载所选 (${selectedCount})`"
        :disabled="downloadBusy || sourceBusy || selectedCount === 0"
        @click="openDownload()"
      >
        <UIcon name="i-tabler-download" aria-hidden="true" />
        {{ preparing === 'selected' ? '准备中…' : selectedCount ? `下载所选 (${selectedCount})` : '下载所选' }}
      </UiButton>
    </div>
  </DownloadSummaryBar>
  <DownloadDialog
    v-model="downloadDialogOpen"
    :description="dialogDescription"
    :content="{ onCloseAutoFocus: restoreTrigger }"
    :estimate="!allInBackground && dialogSourceIds.length ? sizeEstimateLabel : undefined"
    :disabled="(!allSourceId && activeLoading) || !dialogSourceIds.length || backgroundUnavailable"
    :submitting="submitting"
    @estimate="refreshSizeEstimate"
    @confirm="createTasks"
  >
      <UiInlineNotice v-if="downloadNotice" :tone="downloadNotice.tone" :detail="downloadNotice.detail" @open-settings="downloadDialogOpen = false">{{
        downloadNotice.message
      }}</UiInlineNotice>
      <ErrorDetails v-if="!allInBackground && sizeEstimateError && !downloadNotice" :detail="sizeEstimateError" @open-settings="downloadDialogOpen = false" />
      <p v-if="allInBackground" class="download-scope-note">
        剩余视频将在后台陆续加入下载队列。
      </p>
      <UiInlineNotice v-if="backgroundUnavailable" tone="warning">还有一批内容正在添加，请到传输页查看或停止添加。</UiInlineNotice>
  </DownloadDialog>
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

.is-mobile .download-summary-actions {
  display: flex;
  flex-shrink: 0;
  min-width: 0;
  align-items: center;
  justify-content: flex-end;
  flex-wrap: wrap;
  gap: var(--space-6);
}

.download-scope-note {
  margin: 0;
  color: var(--color-muted);
  font-size: var(--font-13);
  overflow-wrap: anywhere;
}

</style>
