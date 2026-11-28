import { computed, onActivated, onDeactivated, onMounted, ref, watch } from 'vue';
import type { LibraryContentSource, LibraryCategory, NormalizedSourceTree } from '../../api/dto';
import type { ParseCancelReason } from '../../api/tauri';
import { useAccountStore } from '../../stores/account';
import { useLibraryStore } from '../../stores/library';
import { useParseStore } from '../../stores/parse';
import { useUiStore } from '../../stores/ui';
import { bilibiliFavoriteCategoryUrl, bilibiliVideoUrl } from '../../utils/bilibiliLinks';
import { sourceKindLabels } from '../parse/parseResultTree';

const viewedAtFormat = new Intl.DateTimeFormat('zh-CN', { month: 'numeric', day: 'numeric', hour: '2-digit', minute: '2-digit' });
export function useLibraryPage() {
  const account = useAccountStore();
  const library = useLibraryStore();
  const parse = useParseStore();
  const ui = useUiStore();
  const query = ref('');
  const failedCoverIds = ref<string[]>([]);
  const detailFolder = ref<LibraryContentSource | null>(null);
  const parents = ref<LibraryContentSource[]>([]);
  const detailDepth = computed(() => parents.value.length);
  const backLabel = computed(() => {
    const id = parents.value.at(-1)?.parsed_source_id;
    return id && parse.sources[id] ? `返回${sourceKindLabels[parse.sources[id].source.kind]}` : '返回内容库';
  });
  const detailLoading = ref(false);
  const initialOperationSource = computed(() => parents.value.at(-1)?.parsed_source_id ?? '__create__');
  const stoppingInitial = ref(false);
  let detailRequestId = 0;
  let pageActive = false;
  const categories: Array<{
    kind: LibraryCategory;
    label: string;
    description: string;
    icon: string;
  }> = [
    { kind: 'created_favorite', label: '我的收藏', description: '我创建的', icon: 'i-tabler-bookmarks' },
    { kind: 'collected_favorite', label: '订阅合集', description: '我收藏的', icon: 'i-tabler-folders' },
    { kind: 'watch_later', label: '稍后再看', description: '稍后观看的视频', icon: 'i-tabler-clock' },
    { kind: 'history', label: '播放历史', description: '观看过的视频', icon: 'i-tabler-history' },
  ];
  const activeCategory = computed(() => categories.find((item) => item.kind === library.activeKind) ?? categories[0]);
  const activeCategoryUrl = computed(() => library.activeKind === 'history' ? 'https://www.bilibili.com/account/history' : library.activeKind === 'watch_later' ? 'https://www.bilibili.com/list/watchlater' : bilibiliFavoriteCategoryUrl(account.profile.mid, library.activeKind));
  const categoryFilter = computed({
    get: () => library.activeKind,
    set: (value: string) => void selectCategory(value as LibraryCategory),
  });
  const categoryTabs = computed(() =>
    categories.map((category) => ({
      label: category.label,
      value: category.kind,
      count: library.pages[category.kind]?.total ?? undefined,
    })),
  );
  const page = computed(() => library.activePage);
  const visibleItems = computed(() => {
    const profile = account.profile;
    const items = (page.value?.items ?? []).map(item =>
      item.kind === 'created_favorite' && profile.mid && item.owner_mid === profile.mid
        ? { ...item, owner_name: profile.name, owner_avatar_url: profile.avatar_url }
        : item,
    );
    const keyword = query.value.trim().toLocaleLowerCase();
    if (!keyword) return items;
    return items.filter((item) =>
      [item.title, item.owner_name, item.description]
        .filter(Boolean)
        .some((value) => value!.toLocaleLowerCase().includes(keyword)),
    );
  });
  const load = async (kind = library.activeKind, targetPage = 1) => {
    if (!pageActive || !account.profile.logged_in) return;
    await library.load(kind, targetPage);
  };
  const selectCategory = async (kind: LibraryCategory) => {
    if (detailFolder.value || detailLoading.value) await clearFolder('library_folder_closed');
    query.value = '';
    await library.selectKind(kind);
  };
  const showDetail = (item: LibraryContentSource, tree: NormalizedSourceTree) => {
    const resolved = tree.source;
    parse.clearSelection(resolved.id);
    const video = resolved.kind === 'video' ? tree.groups[0]?.items[0] : undefined;
    detailFolder.value = {
      ...item,
      title: resolved.title,
      parsed_source_id: resolved.id,
      owner_name: video?.owner_name ?? item.owner_name,
      owner_avatar_url: video?.owner_avatar_url ?? item.owner_avatar_url,
      cover_url: resolved.cover_url ?? video?.cover_url ?? item.cover_url,
      source_url: /^https?:\/\//.test(resolved.input) ? resolved.input : item.source_url,
    };
  };
  let firstPage: Promise<string | undefined> | undefined;
  const loadFirstPage = async (item: LibraryContentSource, requestId: number) => {
    const current = () => requestId === detailRequestId;
    stoppingInitial.value = false;
    detailLoading.value = true;
    try {
      const tree = parents.value.length
        ? await parse.openLibraryVideo(item.source_url, current)
        : await parse.createSource(item.source_url) && parse.activeSource;
      if (!current() || !tree || stoppingInitial.value) return;
      showDetail(item, tree);
      return tree.source.id;
    } finally {
      if (current()) detailLoading.value = false;
    }
  };
  const ensureFirstPage = () => {
    const item = detailFolder.value;
    if (!item || item.parsed_source_id) return Promise.resolve(item?.parsed_source_id);
    if (detailLoading.value && firstPage) return firstPage;
    firstPage = loadFirstPage(item, ++detailRequestId);
    return firstPage;
  };
  const stopInitial = () => {
    stoppingInitial.value = true;
    void parse.stopPacedParsing(initialOperationSource.value);
  };
  const openFolder = (item: LibraryContentSource) => {
    detailRequestId++;
    stoppingInitial.value = false;
    detailFolder.value = item;
    parse.clearNotice();
    void ensureFirstPage();
  };
  const clearFolder = async (reason: ParseCancelReason) => {
    const ownsWorkspace = detailLoading.value || detailFolder.value?.parsed_source_id || parents.value.length;
    detailRequestId += 1;
    parents.value = [];
    detailFolder.value = null;
    detailLoading.value = false;
    if (ownsWorkspace) await parse.clearWorkspace(reason);
  };
  const openLibraryVideo = (url: string) => {
    const folder = detailFolder.value;
    if (!folder?.parsed_source_id) return;
    const item = parse.sources[folder.parsed_source_id]?.groups.flatMap(group => group.items)
      .find(entry => bilibiliVideoUrl(entry) === url);
    if (!item) return;
    parents.value.push(folder);
    openFolder({
      title: item.title,
      source_url: url,
      owner_name: item.owner_name,
      owner_mid: item.owner_mid?.toString(),
      owner_avatar_url: item.owner_avatar_url,
      cover_url: item.cover_url,
      media_count: 1,
    });
  };
  const closeFolder = async () => {
    detailRequestId++;
    if (!parents.value.length) return clearFolder('library_folder_closed');
    if (detailLoading.value) stopInitial();
    detailLoading.value = false;
    const parent = parents.value.pop();
    if (!parent?.parsed_source_id) return clearFolder('library_folder_closed');
    const childId = detailFolder.value?.parsed_source_id;
    parse.activeSourceId = parent.parsed_source_id;
    detailFolder.value = parent;
    parse.clearNotice();
    if (childId) await parse.removeSource(childId);
  };
  onMounted(() => {
    if (pageActive) return;
    pageActive = true;
    if (account.profile.logged_in) void load();
  });
  onActivated(() => {
    if (pageActive) return;
    pageActive = true;
    if (account.profile.logged_in) void load();
  });
  onDeactivated(() => {
    pageActive = false;
    if (detailFolder.value || detailLoading.value) void clearFolder('library_deactivated');
  });
  watch(
    () => [account.profile.logged_in, account.profile.mid] as const,
    ([loggedIn, mid], previous) => {
      if (!loggedIn) {
        if (detailFolder.value || detailLoading.value) void clearFolder('account_changed');
        library.clear();
        return;
      }
      if (!previous?.[0] || previous[1] !== mid) {
        library.clear();
        if (detailFolder.value || detailLoading.value) void clearFolder('account_changed').then(() => load());
        else void load();
      }
    },
  );
  return {
    account,
    library,
    ui,
    query,
    failedCoverIds,
    detailFolder,
    detailDepth,
    backLabel,
    detailLoading,
    activeCategory,
    activeCategoryUrl,
    categoryFilter,
    categoryTabs,
    page,
    visibleItems,
    viewedAtFormat,
    load,
    openFolder,
    openLibraryVideo,
    closeFolder,
    ensureFirstPage,
    stopInitial,
    stoppingInitial,
    initialOperationSource,
  };
}
