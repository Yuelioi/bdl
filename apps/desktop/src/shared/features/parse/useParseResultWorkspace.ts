import { computed, type Ref } from 'vue';
import type { NormalizedSourceTree } from '../../api/dto';
import { useParseStore } from '../../stores/parse';
import { useSourceParsing } from './useSourceParsing';

import { flattenResultRows, sourceKindLabels, toTreeNodes } from './parseResultTree';

export function useParseResultWorkspace(displaySource?: Readonly<Ref<NormalizedSourceTree | null>>) {
  const parse = useParseStore();

  const activeSource = displaySource ?? computed(() => parse.activeSource);
  const parsing = useSourceParsing(activeSource);
  const { activeLoading } = parsing;
  const selectedIds = computed(() => activeSource.value ? parse.selectionBySource[activeSource.value.source.id] ?? [] : []);
  const selectedSet = computed(() => new Set(selectedIds.value));
  const selectedCount = computed(() => selectedIds.value.length);
  const tableRows = computed(() => (activeSource.value ? flattenResultRows(toTreeNodes(activeSource.value)) : []));
  const allRowsSelected = computed(
    () =>
      tableRows.value.length > 0 &&
      tableRows.value.flatMap((row) => row.partIds).every((partId) => selectedSet.value.has(partId)),
  );
  const canCreateTasks = computed(() => Boolean(activeSource.value && selectedCount.value > 0 && !activeLoading.value));
  const toggleAllResults = () => {
    if (!activeSource.value) return;
    if (allRowsSelected.value) {
      const matching = new Set(tableRows.value.flatMap((row) => row.partIds));
      parse.selectPartIds(
        activeSource.value.source.id,
        selectedIds.value.filter((id) => !matching.has(id)),
        'replace',
      );
      return;
    }
    parse.selectPartIds(
      activeSource.value.source.id,
      tableRows.value.flatMap((row) => row.partIds),
    );
  };
  const toggleNode = (nodeId: string) => {
    if (activeSource.value) parse.toggleNode(activeSource.value.source.id, nodeId);
  };
  return {
    ...parsing,
    parse,
    activeSource,
    selectedIds,
    selectedCount,
    tableRows,
    allRowsSelected,
    canCreateTasks,
    toggleAllResults,
    toggleNode,
    sourceKindLabels,
  };
}
