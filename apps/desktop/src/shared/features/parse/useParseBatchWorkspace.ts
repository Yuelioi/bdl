import { computed } from 'vue';
import { useParseStore } from '../../stores/parse';
import { allBatchEntriesSelected } from '../../stores/parseBatch';

export function useParseBatchWorkspace() {
  const parse = useParseStore();

  const entries = computed(() => parse.batchEntries);
  const selectedSet = computed(() => new Set(parse.selectedBatchEntryIds));
  const selectedCount = computed(() => parse.selectedBatchEntryIds.length);
  const allSelected = computed(() => allBatchEntriesSelected(parse.batchEntries, parse.selectedBatchEntryIds));
  const loading = computed(() => !!parse.loadingBySource.__create__ || parse.sourceOrder.some((sourceId) => parse.loadingBySource[sourceId]));
  const toggleAll = () => {
    if (allSelected.value) {
      parse.clearBatchSelection();
    } else {
      parse.selectAllBatchEntries();
    }
  };
  const handleRowKeydown = (event: KeyboardEvent, entryId: string) => {
    if (event.key !== 'Enter' && event.key !== ' ') return;
    event.preventDefault();
    parse.toggleBatchEntry(entryId);
  };
  const returnToSource = () => {
    if (!loading.value) void parse.clearWorkspace();
  };
  return {
    parse,
    entries,
    selectedSet,
    selectedCount,
    allSelected,
    loading,
    toggleAll,
    handleRowKeydown,
    returnToSource,
  };
}
