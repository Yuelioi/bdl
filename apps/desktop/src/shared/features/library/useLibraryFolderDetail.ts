import { useResultPages } from '../parse/useResultPages';
import { useLibraryFolderSource } from './useLibraryFolderSource';
import { computed } from 'vue';
import type { LibraryContentSource } from '../../api/dto';
import { useParseStore } from '../../stores/parse';
import { useSourceParsing } from '../parse/useSourceParsing';
import { selectsWholePosts } from '../parse/parseResultTree';

export function useLibraryFolderDetail(
  props: { folder: LibraryContentSource; loadingInitial?: boolean },
) {
  const parse = useParseStore();
  const source = useLibraryFolderSource(() => props.folder);
  const parsing = useSourceParsing(source);
  const canOpenVideo = computed(() => !!source.value && selectsWholePosts(source.value.source.kind));
  const { sourceId, activeLoading } = parsing;
  const selectedCount = computed(() => parse.activeSelection.length);
  const loading = computed(() => props.loadingInitial || activeLoading.value);
  const clearSelection = () => {
    if (sourceId.value) parse.clearSelection(sourceId.value);
  };
  return {
    ...parsing,
    ...useResultPages(source, () => props.folder.media_count),
    parse, source, canOpenVideo, selectedCount, loading, clearSelection,
  };
}
