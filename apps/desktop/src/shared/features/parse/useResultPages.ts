import { computed, watch, type Ref } from 'vue';
import type { NormalizedSourceTree } from '../../api/dto';
import { useParseStore } from '../../stores/parse';

export function useResultPages(source: Readonly<Ref<NormalizedSourceTree | null>>, defaultTotal = () => 0) {
  const parse = useParseStore();
  const sourceId = computed(() => source.value?.source.id);
  const pageState = computed(() => source.value?.groups.find((group) => group.page)?.page);
  const remote = computed(() => !!pageState.value);
  const pageSize = computed(() => pageState.value?.page_size || 20);
  const currentPage = computed({
    get: () => sourceId.value ? parse.resultPageBySource[sourceId.value] ?? 1 : 1,
    set: (page: number) => { if (sourceId.value) parse.resultPageBySource[sourceId.value] = page; },
  });
  const pageItemIds = computed(() => (sourceId.value ? parse.pageItemsBySource[sourceId.value] : undefined));
  const items = computed(() => {
    const entries = source.value?.groups.flatMap((group) => group.items) ?? [];
    return source.value?.source.kind === 'video'
      ? entries.flatMap((item) =>
          item.parts.map((part) => ({ ...item, id: part.id, title: part.title || item.title, parts: [part] })),
        )
      : entries;
  });
  const totalCount = computed(() => {
    if (!source.value) return defaultTotal();
    if (!remote.value) return items.value.length;
    return source.value.source.total_count ?? Math.max(items.value.length, defaultTotal());
  });
  const totalPages = computed(() => Math.max(1, Math.ceil(totalCount.value / pageSize.value)));
  const pageItems = computed(() => {
    if (totalPages.value === 1) return items.value;
    if (!remote.value) {
      const start = (currentPage.value - 1) * pageSize.value;
      return items.value.slice(start, start + pageSize.value);
    }
    const byId = new Map(items.value.map((item) => [item.id, item]));
    return (pageItemIds.value?.[currentPage.value] ?? []).flatMap((id) => {
      const item = byId.get(id);
      return item ? [item] : [];
    });
  });
  watch(
    () => sourceId.value && parse.sourceEpochById[sourceId.value],
    () => {
      if (sourceId.value && remote.value) {
        const pages = (parse.pageItemsBySource[sourceId.value] ??= {});
        if (!Object.keys(pages).length) {
          const entries = items.value;
          for (let start = 0; start < entries.length; start += pageSize.value) {
            pages[1 + start / pageSize.value] = entries.slice(start, start + pageSize.value).map((item) => item.id);
          }
        }
      }
    },
    { immediate: true },
  );
  async function goToPage(page: number) {
    const id = sourceId.value;
    if (!id || !Number.isInteger(page) || page < 1 || page > totalPages.value) return;
    if (remote.value && !pageItemIds.value?.[page]) {
      const ids = await parse.loadPage(id, page);
      if (ids === null || id !== sourceId.value) return;
    }
    currentPage.value = page;
  }
  return { items, pageSize, currentPage, totalCount, totalPages, pageItems, goToPage };
}
