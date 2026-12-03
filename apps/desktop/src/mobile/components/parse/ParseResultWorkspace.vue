<script setup lang="ts">
import SourceDetailLayout from '../../../shared/features/parse/SourceDetailLayout.vue';
import UiCheckbox from '../../../shared/ui/Checkbox.vue';
import SingleVideoDetail from '../../../shared/features/parse/SingleVideoDetail.vue';
import VideoCollectionButton from '../../../shared/features/parse/VideoCollectionButton.vue';
import ContentTypeBadge from '../../../shared/ui/ContentTypeBadge.vue';
import { originalTitle, contentType, isSingleVideo } from '../../../shared/utils/sourceMedia';
import type { VideoRequest } from '../../../shared/utils/sourceMedia';
import { computed, ref, watch } from 'vue';
import ParseDownloadPlanner from '../../../shared/features/parse/ParseDownloadPlanner.vue';
import MediaListHeading from '../MediaListHeading.vue';
import MediaSelectionBar from '../MediaSelectionBar.vue';
import MediaDownloadBar from '../MediaDownloadBar.vue';
import { useMobileBack } from '../../app/useMobileBack';
import MobilePagination from '../MobilePagination.vue';
import ParseResultListMobile from './ParseResultListMobile.vue';
import type { LibraryContentSource, NormalizedSourceTree } from '../../../shared/api/dto';
import { hasMultipleCollectionSections } from '../../../shared/features/parse/collectionSections';
import { resultCountLabel, sourcePartCount, selectsWholePosts } from '../../../shared/features/parse/parseResultTree';
import { useParseResultWorkspace } from '../../../shared/features/parse/useParseResultWorkspace';
import { useResultPages } from '../../../shared/features/parse/useResultPages';
import SourceParseControls from '../../../shared/features/parse/SourceParseControls.vue';
import DetailToolbar from '../../../shared/features/parse/DetailToolbar.vue';
import CollectionSections from '../../../shared/ui/CollectionSections.vue';
import UiButton from '../../../shared/ui/Button.vue';
import UiDialog from '../../../shared/ui/Dialog.vue';
import UiEmptyState from '../../../shared/ui/EmptyState.vue';
import UiInlineNotice from '../../../shared/ui/InlineNotice.vue';

const props = defineProps<{
  source: NormalizedSourceTree | null;
  ensureFirstPage?: () => Promise<string | undefined>;
  backLabel: string;
  folder?: LibraryContentSource;
  loadingInitial?: boolean;
  stoppingInitial?: boolean;
  initialOperationSource?: string;
}>();
const emit = defineEmits<{ back: []; parseVideo: [request: VideoRequest]; retry: []; stopInitial: [] }>();
const source = computed(() => props.source);
const { pageSize, currentPage, totalCount, totalPages, pageItems, goToPage } = useResultPages(
  source,
  () => props.folder?.media_count ?? 0,
);
const pageIds = computed(() => new Set(pageItems.value.map((item) => item.id)));
const pageTree = computed(() => {
  const tree = source.value;
  if (!tree || totalPages.value === 1) return tree;
  const groups = tree.groups.map((group) => ({
    ...group,
    items:
      tree.source.kind === 'video'
        ? group.items.map((item) => ({ ...item, parts: item.parts.filter((part) => pageIds.value.has(part.id)) }))
        : group.items.filter((item) => pageIds.value.has(item.id)),
  }));
  return { ...tree, groups };
});
const {
  parse,
  selectedIds,
  tableRows,
  sourceRequestLoading,
  pacedParsing,
  pacedStopping,
  activeLoading,
  activeError,
  activeErrorDetail,
  hasMore,
  allRowsSelected,
  toggleAllResults,
  parseAll,
  stopParsing,
  toggleNode,
} = useParseResultWorkspace(pageTree);
const busy = computed(() => props.loadingInitial || activeLoading.value);
const canOpenVideo = computed(() => !!source.value && selectsWholePosts(source.value.source.kind));
const title = computed(() =>
  originalTitle(source.value?.source.title || props.folder?.title || '', contentType(source.value)),
);
const loaded = computed(() =>
  source.value?.source.kind === 'video' ? totalCount.value : (source.value?.source.loaded_count ?? 0),
);
const selectPageOnly = computed(() => !!props.folder && !hasMultipleCollectionSections(source.value));
const selectionState = computed(() => {
  if (!selectPageOnly.value && source.value) {
    if (!selectedIds.value.length) return false;
    return selectedIds.value.length === sourcePartCount(source.value) || 'indeterminate';
  }
  if (allRowsSelected.value) return true;
  const selected = new Set(selectedIds.value);
  return tableRows.value.some((row) => row.partIds.some((id) => selected.has(id))) ? 'indeterminate' : false;
});
function toggleSelection() {
  if (selectPageOnly.value || !source.value) return toggleAllResults();
  if (selectionState.value === true) parse.clearSelection(source.value.source.id);
  else parse.selectAllLoaded(source.value.source.id);
}
const detailType = computed(() => contentType(source.value));
const single = computed(() => isSingleVideo(source.value));
const planner = ref<InstanceType<typeof ParseDownloadPlanner>>();
const directory = ref<InstanceType<typeof CollectionSections>>();
const managing = ref(false);
const details = ref(false);
const grouped = computed(() => hasMultipleCollectionSections(source.value));
const section = computed(() => (grouped.value ? parse.activeCollectionSection : null));
const locked = computed(
  () => !!(planner.value?.preparing || planner.value?.submitting || directory.value?.selectionBusy),
);
function toggleManage() {
  if (locked.value || !source.value) return;
  parse.clearSelection(source.value.source.id);
  managing.value = !managing.value;
}
function back() {
  if (managing.value) toggleManage();
  else emit('back');
}
useMobileBack(
  props.folder ? 'library' : 'parse',
  () => {
    if (!managing.value) return false;
    toggleManage();
    return true;
  },
  10,
);
watch([() => props.source?.source.id, () => section.value?.id], () => {
  managing.value = false;
});
async function downloadRow(ids: string[]) {
  if (!source.value || !ids.length || !planner.value || planner.value.downloadBusy || planner.value.sourceBusy) return;
  parse.selectPartIds(source.value.source.id, ids, 'replace');
  await planner.value.downloadSaved();
}
defineExpose({ openDialog: () => planner.value?.openDialog(), downloadSaved: () => planner.value?.downloadSaved() });
</script>

<template>
  <section class="mobile-result-workspace" :aria-busy="busy">
    <DetailToolbar v-if="detailType" class="mobile-result-toolbar" :back-label="section ? '返回系列' : backLabel" status-label="解析进度与操作" @back="emit('back')">
      <template v-if="!section && (hasMore || pacedParsing || sourceRequestLoading)" #default>
        <span class="mobile-load-count" role="status">已解析 {{ loaded }}<template v-if="source?.source.total_count != null"> / {{ totalCount }}</template></span>
        <SourceParseControls :source-id="source?.source.id" :has-more="hasMore" :loading="sourceRequestLoading" :parsing-all="pacedParsing" :stopping="pacedStopping" @parse-all="parseAll" @stop="stopParsing" />
      </template>
    </DetailToolbar>
    <template v-else>
      <MediaListHeading
        :title="section?.title ?? (title || '解析结果')"
        :back-label="section ? '返回系列' : backLabel"
        :can-manage="!!source && (tableRows.length > 0 || grouped)"
        :managing="managing"
        :disabled="locked"
        @back="back"
        @manage="toggleManage"
      >
        <template v-if="!section && !folder && source" #title
          ><button type="button" class="truncate" aria-label="查看来源详情" @click="details = true">
            {{ title }}
          </button></template
        >
      </MediaListHeading>
      <div class="result-tools">
        <div class="result-info">
          <ContentTypeBadge :type="section ? '合集' : contentType(source)" />
          <span v-if="source && grouped && !section">{{ source.groups.length }} 个合集 · {{ resultCountLabel(totalCount) }}</span>
          <span v-else-if="source && !section && (hasMore || pacedParsing)"
            >已解析 {{ loaded }}<template v-if="source.source.total_count != null"> / {{ totalCount }}</template></span
          >
          <span v-else-if="source">{{ resultCountLabel(section?.items.length ?? totalCount) }}</span>
          <span v-else-if="loadingInitial" role="status">正在加载…</span>
        </div>
        <SourceParseControls
          v-if="!section && (!grouped || pacedParsing)"
          :source-id="source?.source.id ?? initialOperationSource"
          :has-more="hasMore"
          :loading="loadingInitial || sourceRequestLoading"
          :parsing-all="pacedParsing"
          :stopping="loadingInitial ? stoppingInitial : pacedStopping"
          @parse-all="parseAll"
          @stop="loadingInitial ? emit('stopInitial') : stopParsing()"
        />
      </div>
    </template>
    <SourceDetailLayout :source="source" :folder="folder" mobile>
      <VideoCollectionButton
        v-if="!single"
        :source="source"
        :url="folder?.source_url"
        :disabled="busy"
        class="result-parent"
        @open="emit('parseVideo', $event)"
      />
      <progress
        v-if="
          source &&
          !hasMultipleCollectionSections(source) &&
          (hasMore || pacedParsing) &&
          totalCount > 0 &&
          source.source.total_count != null
        "
        class="result-progress"
        :value="loaded"
        :max="totalCount"
        aria-label="解析进度"
      />
      <UiDialog v-model="details" title="来源详情"
        ><p>{{ title }}</p>
        <p class="break-all">{{ source?.source.input }}</p></UiDialog
      >
      <slot name="notice" />
      <UiInlineNotice v-if="activeError" tone="danger" :detail="activeErrorDetail ?? undefined">{{
        activeError
      }}</UiInlineNotice>
      <UiButton v-if="!source && !loadingInitial" variant="secondary" class="self-start" @click="emit('retry')"
        >重新加载</UiButton
      >
      <template v-if="source">
        <SingleVideoDetail
          v-if="single"
          :source="source"
          :url="folder?.source_url"
          :disabled="busy"
          mobile
          @open="emit('parseVideo', $event)"
        />
        <CollectionSections
          v-else-if="hasMultipleCollectionSections(source)"
          ref="directory"
          mobile
          :pagination="MobilePagination"
          :source="source"
          :folder="folder"
          :can-open-video="canOpenVideo"
          :disabled="busy"
        >
          <template #videos="{ rows, toggle, page }">
            <ParseResultListMobile
              :key="page"
              :managing="true"
              separate-selection
              :download-disabled="planner?.sourceBusy || planner?.downloadBusy"
          @download="downloadRow"
              :source="source"
              :rows="rows"
              :selected-ids="selectedIds"
              :disabled="busy"
              :can-parse-video="canOpenVideo"
              @toggle="toggle"
              @parse-video="emit('parseVideo', $event)"
            />
          </template>
        </CollectionSections>
        <div v-else :class="detailType ? 'mobile-detail-list' : 'generic-result-list'">
          <div v-if="detailType" class="detail-list-heading">
            <h3><UIcon name="i-tabler-list-details" aria-hidden="true" />视频列表</h3>
            <UiCheckbox select-all :label="selectPageOnly ? '全选本页' : '全选'" :model-value="selectionState" :disabled="busy" @update:model-value="toggleSelection" />
          </div>
          <ParseResultListMobile
            v-if="tableRows.length"
            :key="currentPage"
            :managing="!!detailType || managing"
            :separate-selection="!!detailType"
            :download-disabled="planner?.sourceBusy || planner?.downloadBusy"
            @download="downloadRow"
            :source="source"
            :rows="tableRows"
            :selected-ids="selectedIds"
            :disabled="busy"
            :can-parse-video="canOpenVideo"
            @toggle="toggleNode"
            @parse-video="emit('parseVideo', $event)"
          />
          <UiEmptyState v-else-if="!activeError" title="没有可选择内容" icon="i-tabler-folder-open" compact embedded />
          <footer v-if="totalPages > 1" class="media-list-footer">
            <MobilePagination
              :page="currentPage"
              :total="totalCount"
              :items-per-page="pageSize"
              :disabled="
                loadingInitial || !!parse.browsingPageBySource[source.source.id] || (sourceRequestLoading && !pacedParsing)
              "
              :label="folder ? '集合内容分页' : '解析结果分页'"
              @update:page="goToPage"
            />
          </footer>
        </div>
      </template>
    </SourceDetailLayout>
    <MediaSelectionBar
      v-if="managing"
      settings
      :settings-disabled="planner?.downloadBusy"
      :checked="grouped ? (directory?.visibleSelection ?? false) : selectionState"
      :count="selectedIds.length"
      :disabled="!!(busy || locked || planner?.sourceBusy)"
      :submitting="planner?.preparing === 'selected'"
      @toggle="grouped ? directory?.toggleVisible() : toggleSelection()"
      @download="planner?.downloadSaved()"
      @settings="planner?.openDialog()"
    />
    <MediaDownloadBar
      v-else-if="source && !detailType"
      settings
      :settings-disabled="planner?.downloadBusy"
      :label="planner?.addingAll || planner?.preparing === 'all' ? '正在添加…' : planner?.canDownloadAll ? '全部下载' : undefined"
      :disabled="locked || planner?.addingAll"
      @settings="planner?.openDialog()"
      @download="planner?.downloadSaved(true)"
    />
    <ParseDownloadPlanner ref="planner" :inline="!!detailType" :pending="!source" :ensure-first-page="ensureFirstPage" />
  </section>
</template>

<style scoped>
.mobile-result-workspace {
  display: flex;
  flex: 1;
  min-height: 0;
  min-width: 0;
  flex-direction: column;
  gap: var(--space-4);
  overflow: hidden;
}

.mobile-result-workspace:has(.phone-detail) {
  background: var(--detail-canvas);
}

.generic-result-list {
  display: contents;
}

.result-tools,
.result-info {
  display: flex;
  align-items: center;
}

.result-tools {
  flex: none;
  gap: 0.4rem;
  min-height: 2.15rem;
  padding-inline: var(--space-6);
  border-bottom: 1px solid var(--color-border);
}

.result-info {
  min-width: 0;
  margin-right: auto;
  flex-wrap: wrap;
  gap: 0.3rem;
  color: var(--media-list-secondary, var(--color-muted));
  font-size: var(--media-list-meta-size, var(--font-11));
}

.result-info :deep(.content-type) {
  font-size: inherit;
}

.result-parent {
  width: 100%;
  flex-shrink: 0;
}

.result-progress {
  appearance: none;
  width: 100%;
  height: 3px;
  flex-shrink: 0;
  border: 0;
  background: var(--color-inset);
}

.result-progress::-webkit-progress-bar {
  background: var(--color-inset);
}

.result-progress::-webkit-progress-value {
  background: var(--color-accent);
}

@media (orientation: landscape) and (height <= 480px) {
  .mobile-result-workspace {
    --result-list-flex: 0 0 auto;
    --result-list-overflow: visible;

    overflow: hidden auto;
  }
}

.mobile-result-toolbar {
  padding: var(--space-4) var(--space-8);
}

.mobile-result-toolbar :deep(.ui-button) {
  min-height: 2.75rem;
}

.mobile-load-count {
  color: var(--color-muted);
  font-size: var(--font-12);
  font-variant-numeric: tabular-nums;
}
</style>
