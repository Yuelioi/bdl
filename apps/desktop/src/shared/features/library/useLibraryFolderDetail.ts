import { useResultPages } from '../parse/useResultPages';
import { useLibraryFolderSource } from './useLibraryFolderSource';
import { computed, ref, watch } from 'vue';
import type { LibraryContentSource, NormalizedItem } from '../../api/dto';
import { useParseStore } from '../../stores/parse';
import { bilibiliVideoUrl } from '../../utils/bilibiliLinks';
import { useSourceParsing } from '../parse/useSourceParsing';
import { selectableParts, selectsWholePosts } from '../parse/parseResultTree';

export function useLibraryFolderDetail(
  props: { folder: LibraryContentSource; loadingInitial?: boolean },
) {
  const parse = useParseStore();
  const subscribedCollection = computed(() => props.folder.kind === 'collected_favorite');
  const failedCoverIds = ref<string[]>([]);
  const source = useLibraryFolderSource(() => props.folder);
  const { items, pageSize, currentPage, totalCount, totalPages, pageItems, goToPage } = useResultPages(source, () => props.folder.media_count);
  const parsing = useSourceParsing(source);
  const canOpenVideo = computed(() => !!source.value && selectsWholePosts(source.value.source.kind));
  const { sourceId, activeLoading } = parsing;
  const selectedSet = computed(() => new Set(parse.activeSelection));
  const selectedCount = computed(() => parse.activeSelection.length);
  const loading = computed(() => props.loadingInitial || activeLoading.value);
  watch(
    sourceId,
    () => {
      failedCoverIds.value = [];
    },
    { immediate: true },
  );
  const itemPartIds = (item: NormalizedItem): string[] =>
    selectableParts(item, source.value?.source.kind ?? 'unknown').map((part) => part.id);
  const itemOwnerName = (item: NormalizedItem): string =>
    item.owner_name?.trim() || props.folder.owner_name?.trim() || '未知 UP 主';
  const rows = computed(() => pageItems.value.map(item => ({
    id: item.id,
    title: item.title,
    meta: itemOwnerName(item),
    partIds: itemPartIds(item),
  })));
  const itemSelected = (item: NormalizedItem): boolean => {
    const partIds = itemPartIds(item);
    return partIds.length > 0 && partIds.every((partId) => selectedSet.value.has(partId));
  };
  const currentPageSelected = computed(
    () => pageItems.value.length > 0 && pageItems.value.every((item) => itemSelected(item)),
  );
  const toggleItem = (item: NormalizedItem) => {
    if (loading.value) return;
    if (sourceId.value) parse.togglePartIds(sourceId.value, itemPartIds(item));
  };
  const toggleCurrentPageSelection = () => {
    if (!sourceId.value) return;
    if (currentPageSelected.value) {
      pageItems.value.forEach((item) => parse.togglePartIds(sourceId.value!, itemPartIds(item)));
      return;
    }
    parse.selectPartIds(sourceId.value, pageItems.value.flatMap(itemPartIds));
  };
  const clearSelection = () => {
    if (sourceId.value) parse.clearSelection(sourceId.value);
  };
  const formatDuration = (seconds: number | null): string => {
    if (!seconds || seconds <= 0) return '--:--';
    const hours = Math.floor(seconds / 3600);
    const minutes = Math.floor((seconds % 3600) / 60);
    const remaining = Math.floor(seconds % 60);
    return hours > 0
      ? `${hours}:${String(minutes).padStart(2, '0')}:${String(remaining).padStart(2, '0')}`
      : `${minutes}:${String(remaining).padStart(2, '0')}`;
  };
  return {
    ...parsing,
    parse,
    subscribedCollection,
    pageSize,
    currentPage,
    failedCoverIds,
    source,
    canOpenVideo,
    items,
    totalCount,
    totalPages,
    pageItems,
    selectedCount,
    loading,
    rows,
    itemSelected,
    currentPageSelected,
    toggleItem,
    toggleCurrentPageSelection,
    clearSelection,
    goToPage,
    formatDuration,
    bilibiliVideoUrl,
  };
}
