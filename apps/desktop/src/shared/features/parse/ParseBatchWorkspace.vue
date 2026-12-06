<script setup lang="ts">
import { computed } from 'vue';
import DetailToolbar from './DetailToolbar.vue';
import SourceMediaList from '../../ui/SourceMediaList.vue';
import type { NormalizedSourceTree } from '../../api/dto';
import UiIconButton from '../../ui/IconButton.vue';
import { useParseBatchWorkspace } from './useParseBatchWorkspace';
defineProps<{ backLabel: string }>();
const emit = defineEmits<{ back: [] }>();
const { parse, entries, loading, toggleAll } = useParseBatchWorkspace();
const rows = computed(() =>
  entries.value.map((entry) => ({ id: entry.id, title: entry.title, meta: entry.input, partIds: [entry.partId] })),
);
const source = computed<NormalizedSourceTree>(() => ({
  source: {
    id: 'batch',
    kind: 'video',
    input: '',
    title: '批量视频',
    loaded_count: entries.value.length,
    total_count: entries.value.length,
    has_more: false,
  },
  groups: Object.values(parse.sources).flatMap((tree) =>
    tree.groups.map((group) => ({
      ...group,
      items: group.items.map((item) => ({ ...item, owner_name: item.owner_name || tree.source.title })),
    })),
  ),
}));
</script>
<template>
  <section class="flex min-h-0 flex-1 flex-col gap-3 overflow-hidden">
    <DetailToolbar
      :back-label="backLabel"
      refreshable
      :refreshing="parse.loadingBySource.__create__"
      :busy="loading || parse.backgroundJob?.status === 'running'"
      @refresh="parse.toggleRefresh()"
      @back="emit('back')"
    >
      <div class="flex min-w-0 items-baseline gap-2">
        <h2 class="m-0 font-semibold text-(--color-text)">批量解析结果</h2>
        <span class="text-xs text-(--color-muted)">{{ parse.batchEntries.length }} 个链接</span>
      </div>
    </DetailToolbar>

    <SourceMediaList
      class="batch-media-list workspace-surface min-h-0 flex-1"
      label="批量解析结果"
      selection-label="全选全部"
      :source="source"
      :rows="rows"
      :selected-ids="[]"
      :selected-row-ids="parse.selectedBatchEntryIds"
      :disabled="loading"
      @toggle="parse.toggleBatchEntry"
      @toggle-all="toggleAll"
    >
      <template #actions="{ row }">
        <UDropdownMenu
          :items="[{ label: '移除这个链接', icon: 'i-tabler-trash', onSelect: () => parse.removeBatchEntry(row.id) }]"
          :disabled="loading"
        >
          <UiIconButton icon="more" label="更多操作" variant="ghost" size="compact" :disabled="loading" />
        </UDropdownMenu>
      </template>
    </SourceMediaList>

  </section>
</template>
