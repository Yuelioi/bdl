import type { RunDownloadOptions } from '../parse/runDownloadOptions';
import { computed, onActivated, onDeactivated, onMounted, ref, watch } from 'vue';
import type { LibraryBrowseItem, LibraryContentSource, LibraryCategory, NormalizedSourceTree } from '../../api/dto';
import { useVideoNavigation } from '../parse/useVideoNavigation';
import { BdlCommandError, parseCreateSource, type ParseCancelReason } from '../../api/tauri';
import { blocksPreparation, videoUnavailable } from '../../utils/preparationErrors';
import { useAccountStore } from '../../stores/account';
import { useLibraryStore } from '../../stores/library';
import { taskRequest, useParseStore, type DetailLocation } from '../../stores/parse';
import { useUiStore } from '../../stores/ui';
import { useQueueStore } from '../../stores/queue';
import { isMobilePlatform } from '../../platform/environment';
import { useSettingsStore } from '../../stores/settings';
import { usePreparationsStore } from '../../stores/preparations';
import { completedTaskForMedia, originalTitle, type VideoRequest } from '../../utils/sourceMedia';
import { bilibiliFavoriteCategoryUrl } from '../../utils/bilibiliLinks';
import { sourceKindLabels } from '../parse/parseResultTree';

const viewedAtFormat = new Intl.DateTimeFormat('zh-CN', { month: 'numeric', day: 'numeric', hour: '2-digit', minute: '2-digit' });
export function useLibraryPage(shortLabels: () => boolean) {
  const account = useAccountStore();
  const library = useLibraryStore();
  const queue = useQueueStore();
  const parse = useParseStore();
  const ui = useUiStore();
  const query = ref('');
  const selectedVideos = ref(new Map<string, LibraryBrowseItem>());
  const submitting = ref(false);
  const { lookupId, invalidateLookup, openVideo } = useVideoNavigation();
  let selectionEpoch = 0;
  const toggleVideo = (item: LibraryBrowseItem) => {
    if (submitting.value) return;
    if (!selectedVideos.value.delete(item.media_id)) selectedVideos.value.set(item.media_id, item);
  };
  const listVideos = computed(() => library.activeKind === 'watch_later' ? library.watchLaterItems ?? [] :
    library.activeKind === 'history' ? library.activePage?.items ?? [] : []);
  const optionsOpen = ref(false);
  const pendingVideos = ref<LibraryBrowseItem[]>([]);
  const downloadVideos = async (items: LibraryBrowseItem[]) => {
    if (submitting.value || !items.length || lookupId.value) return;
    const settings = useSettingsStore();
    const epoch = selectionEpoch;
    await settings.ensureLoaded();
    if (epoch !== selectionEpoch) return;
    if (!settings.loaded) {
      ui.pushToast('未能读取下载设置', 'danger');
      return;
    }
    pendingVideos.value = [...items];
    optionsOpen.value = true;
  };
  const libraryBatch = ref<{ total: number; processed: number; paused: boolean } | null>(null);
  let wakeBatch: (() => void) | undefined;
  const resumeBatch = () => {
    if (libraryBatch.value) libraryBatch.value.paused = false;
    wakeBatch?.();
    wakeBatch = undefined;
  };
  const toggleBatchPause = () => {
    if (libraryBatch.value?.paused) resumeBatch();
    else if (libraryBatch.value) libraryBatch.value.paused = true;
  };
  const downloadSelectedVideos = (all = false) =>
    downloadVideos(all ? listVideos.value : [...selectedVideos.value.values()]);
  const downloadWithSettings = async (options: RunDownloadOptions) => {
    const items = pendingVideos.value;
    if (!optionsOpen.value || submitting.value || !items.length) return;
    optionsOpen.value = false;
    const settings = useSettingsStore();
    const jobs = usePreparationsStore();
    const epoch = selectionEpoch;
    submitting.value = true;
    try {
      const defaults = settings.saved;
      const failures: string[] = [];
      let unavailable = 0;
      if (items.length > 1) libraryBatch.value = { total: items.length, processed: 0, paused: false };
      for (const [index, item] of items.entries()) {
        if (libraryBatch.value?.paused && epoch === selectionEpoch) await new Promise<void>(resolve => { wakeBatch = resolve; });
        if (epoch !== selectionEpoch) return;
        try {
          const tree = await parseCreateSource({ input: item.source_url.replace(/\?p=\d+$/, ''), fetch_streams: false, expand_video_collection: false }, crypto.randomUUID());
          if (epoch !== selectionEpoch) return;
          const parts = tree.groups.flatMap(group => group.items.flatMap(video => video.parts));
          const episode = item.source_url.match(/\/ep(\d+)/)?.[1];
          const target = episode
            ? parts.find(part => part.id.split(':').at(-2) === episode)
            : item.cid ? parts.find(part => part.cid === item.cid) : parts[(item.page_number ?? 1) - 1];
          if (!target) throw new Error('没有找到可下载的视频：' + item.title);
          const request = taskRequest(tree.source.id, [target.id], {
            ...options,
            downloadDir: isMobilePlatform() ? null : options.downloadDir,
            documentTreeOutput: isMobilePlatform() ? options.documentTreeOutput : null,
          }, defaults);
          await jobs.submit(request, tree, 'library');
          if (epoch === selectionEpoch) selectedVideos.value.delete(item.media_id);
        } catch (error) {
          if (epoch !== selectionEpoch) return;
          selectedVideos.value.set(item.media_id, item);
          if (error instanceof BdlCommandError && error.problem && items.length > 1) {
            if (blocksPreparation(error.problem.code)) {
              for (const pending of items.slice(index + 1)) selectedVideos.value.set(pending.media_id, pending);
              ui.pushToast(`${error.message} 已停止添加，未添加的视频已保留勾选。`, 'danger');
              return;
            }
            if (error.problem.code === videoUnavailable) unavailable++;
          }
          failures.push(error instanceof Error ? error.message : String(error));
        }
        if (libraryBatch.value) libraryBatch.value.processed++;
      }
      if (unavailable && unavailable === failures.length) {
        ui.pushToast(`已跳过 ${unavailable} 个不可见视频，已保留勾选。确认能播放后可重新下载所选视频。`, 'warning');
      } else if (failures.length) {
        ui.pushToast(failures.length === 1 ? failures[0]! : `有 ${failures.length} 个视频添加失败，已保留勾选。`, 'danger');
      }
    } catch (error) { ui.pushToast(error instanceof Error ? error.message : String(error), 'danger'); }
    finally { libraryBatch.value = null; submitting.value = false; }
  };
  const detailFolder = ref<LibraryContentSource | null>(null);
  const parents = ref<Array<{ folder: LibraryContentSource; location: DetailLocation }>>([]);
  const detailDepth = computed(() => parents.value.length);
  const backLabel = computed(() => {
    if (parse.activeCollectionSection && !parse.sectionViews[parse.activeSourceId!]?.fromVideo) return '返回系列';
    const parent = parents.value.at(-1)?.location;
    const id = parent?.sourceId;
    if (parent?.section) return '返回合集';
    return id && parse.sources[id] ? `返回${sourceKindLabels[parse.sources[id].source.kind]}` : '返回收藏';
  });
  const detailLoading = ref(false);
  const initialOperationSource = computed(() => parents.value.at(-1)?.location.sourceId ?? '__create__');
  const stoppingInitial = ref(false);
  let detailRequestId = 0;
  let pageActive = false;
  const categories: Array<{
    kind: LibraryCategory;
    label: string;
    shortLabel: string;
    icon: string;
  }> = [
    { kind: 'created_favorite', label: '我的收藏', shortLabel: '收藏', icon: 'i-tabler-bookmarks' },
    { kind: 'collected_favorite', label: '订阅合集', shortLabel: '订阅', icon: 'i-tabler-folders' },
    { kind: 'watch_later', label: '稍后再看', shortLabel: '待看', icon: 'i-tabler-clock' },
    { kind: 'history', label: '播放历史', shortLabel: '历史', icon: 'i-tabler-history' },
  ];
  const activeCategory = computed(() => categories.find((item) => item.kind === library.activeKind) ?? categories[0]);
  const activeCategoryUrl = computed(() => library.activeKind === 'history' ? 'https://www.bilibili.com/account/history' : library.activeKind === 'watch_later' ? 'https://www.bilibili.com/list/watchlater' : bilibiliFavoriteCategoryUrl(account.profile.mid, library.activeKind));
  const categoryFilter = computed({
    get: () => library.activeKind,
    set: (value: string) => void selectCategory(value as LibraryCategory),
  });
  const categoryTabs = computed(() =>
    categories.map((category) => ({
      label: shortLabels() ? category.shortLabel : category.label,
      value: category.kind,
      icon: category.icon,
      count: library.pages[category.kind]?.total ?? undefined,
    })),
  );
  const page = computed(() => library.activePage);

  const visibleItems = computed(() => {
    const profile = account.profile;
    const items = (page.value?.items ?? []).map(item => {
      const video = item.kind === 'history' || item.kind === 'watch_later';
      const completed = video ? completedTaskForMedia({
        part: item, url: item.source_url, page: item.page_number ?? 1, wholePost: false,
      }, queue.tasks) : undefined;
      const ownFolder = item.kind === 'created_favorite' && profile.mid && item.owner_mid === profile.mid;
      return {
        ...item,
        owner_name: ownFolder ? profile.name : item.owner_name,
        owner_avatar_url: ownFolder ? profile.avatar_url : item.owner_avatar_url,
        video,
        title: originalTitle(item.title, item.kind === 'collected_favorite' ? '合集' : undefined),
        downloaded: Boolean(completed),
      };
    });
    const keyword = query.value.trim().toLocaleLowerCase();
    if (!keyword) return items;
    return items.filter((item) =>
      [item.title, item.owner_name, item.description]
        .filter(Boolean)
        .some((value) => value!.toLocaleLowerCase().includes(keyword)),
    );
  });
  const pageVideos = computed(() => visibleItems.value.filter((item) => item.video));
  const checked = computed(() => {
    const count = pageVideos.value.filter((item) => selectedVideos.value.has(item.media_id)).length;
    return count > 0 && (count === pageVideos.value.length || ('indeterminate' as const));
  });
  function togglePage() {
    const remove = checked.value === true;
    for (const item of pageVideos.value) {
      if (selectedVideos.value.has(item.media_id) === remove) toggleVideo(item);
    }
  }
  const load = async (kind = library.activeKind, targetPage?: number) => {
    if (!pageActive || !account.profile.logged_in) return;
    await library.load(kind, targetPage);
  };
  watch([() => library.activeKind, () => account.profile.mid], () => {
    optionsOpen.value = false;
  });
  const selectCategory = async (kind: LibraryCategory) => {
    if (detailFolder.value || detailLoading.value) await clearFolder('library_folder_closed');
    invalidateLookup();
    selectedVideos.value.clear();
    optionsOpen.value = false;
    selectionEpoch++;
    resumeBatch();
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
      const tree = await parse.createSource(item.source_url) && parse.activeSource;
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
    invalidateLookup();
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
  watch(() => ui.libraryHomeRequest, () => {
    invalidateLookup();
    if (detailFolder.value) void clearFolder('library_folder_closed');
  });
  const openLibraryVideo = (request: VideoRequest) => {
    const folder = detailFolder.value;
    return openVideo(request, (tree, url, sectionId) => {
      if (folder?.parsed_source_id === tree.source.id) return;
      const previous = parents.value.at(-1)?.location;
      if (previous?.sourceId === tree.source.id && previous.section?.id === sectionId) {
        void closeFolder();
        return;
      }
      if (folder?.parsed_source_id) parents.value.push({ folder, location: parse.rememberDetail(folder.parsed_source_id) });
      parse.openDetail(tree, sectionId);
      showDetail({ title: tree.source.title, owner_name: null, source_url: url, media_count: tree.source.loaded_count }, tree);
      parse.autoParsePages(tree.source.id);
    });
  };
  const closeFolder = async () => {
    invalidateLookup();
    if (parse.leaveCollectionSection()) return;
    detailRequestId++;
    if (!parents.value.length) return clearFolder('library_folder_closed');
    if (detailLoading.value) stopInitial();
    detailLoading.value = false;
    const parent = parents.value.pop();
    if (!parent) return clearFolder('library_folder_closed');
    const childId = detailFolder.value?.parsed_source_id;
    parse.restoreDetail(parent.location);
    detailFolder.value = parent.folder;
    parse.clearNotice();
    if (childId && childId !== parent.location.sourceId && !parents.value.some(entry => entry.location.sourceId === childId)) await parse.removeSource(childId);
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
    invalidateLookup();
    optionsOpen.value = false;
    selectionEpoch++;
    resumeBatch();
    pageActive = false;
    if (detailFolder.value || detailLoading.value) void clearFolder('library_deactivated');
  });
  watch(
    () => [account.profile.logged_in, account.profile.mid] as const,
    ([loggedIn, mid], previous) => {
      if (!loggedIn || previous?.[1] !== mid) { invalidateLookup(); selectedVideos.value.clear(); optionsOpen.value = false; selectionEpoch++; resumeBatch(); }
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

    detailFolder,
    detailDepth,
    backLabel,
    detailLoading,
    activeCategory,
    activeCategoryUrl,
    categoryFilter,
    categoryTabs,
    libraryBatch, toggleBatchPause, pendingVideos, downloadWithSettings, optionsOpen, checked, togglePage, toggleVideo, selectedVideos, downloadSelectedVideos, submitting, lookupId, listVideos,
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
