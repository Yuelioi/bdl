import { useVideoNavigation } from './useVideoNavigation';
import type { VideoRequest } from '../../utils/sourceMedia';
import { commandDiagnostic } from '../../utils/commandDiagnostic';
import { useClipboardStore } from '../../stores/clipboard';
import type { WorkflowStep } from '../../ui/WorkflowSteps.vue';
import { computed, onActivated, onDeactivated, onMounted, ref, useTemplateRef, watch } from 'vue';
import { useParseStore, type DetailLocation } from '../../stores/parse';
import { useUiStore } from '../../stores/ui';
import { extractBilibiliInputs } from '../../utils/bilibiliLinks';
import { readClipboardText } from '../../utils/clipboard';

export function useParsePage() {
  const parse = useParseStore();

  const { openVideo, invalidateLookup, lookupId } = useVideoNavigation();
  const navigationStack = ref<DetailLocation[]>([]);
  const navigateVideo = (request: VideoRequest) => {
    const parent = parse.activeSourceId;
    if (!parent) return;
    return openVideo(request, (tree, _url, sectionId) => {
      if (parse.activeSourceId !== parent || tree.source.id === parent) return;
      const previous = navigationStack.value.at(-1);
      if (previous?.sourceId === tree.source.id && previous.section?.id === sectionId) {
        returnToInput();
        return;
      }
      navigationStack.value.push(parse.rememberDetail(parent));
      parse.openDetail(tree, sectionId);
      parse.autoParsePages(tree.source.id);
    });
  };
  const inputMode = ref<'batch' | 'single'>('batch');
  const singleInput = ref('');
  const ui = useUiStore();
  const downloadPlanner = useTemplateRef<{ openDialog: () => Promise<void>; downloadSaved: () => Promise<void> }>(
    'download-planner',
  );
  const createLoading = computed(() => Boolean(parse.loadingBySource.__create__));
  const hasResults = computed(() => Boolean(parse.activeSource));
  const activeStage = ref<'source' | 'content'>(hasResults.value ? 'content' : 'source');
  const submittedInput = ref('');
  const clipboard = useClipboardStore();
  let pageActive = false;
  const acceptClipboard = () => {
    const links = clipboard.additions;
    if (!pageActive || !links.length) return;
    parse.input = [
      ...new Set(
        [parse.input.trim(), ...(inputMode.value === 'single' ? [singleInput.value.trim()] : []), ...links].filter(
          Boolean,
        ),
      ),
    ].join('\n');
    inputMode.value = 'batch';
    activeStage.value = 'source';
    clipboard.additions = [];
  };
  onMounted(() => {
    pageActive = true;
    acceptClipboard();
  });
  onActivated(() => {
    pageActive = true;
    acceptClipboard();
  });
  onDeactivated(() => {
    pageActive = false;
  });
  watch(() => clipboard.additions, acceptClipboard);
  const workflowSteps = computed<WorkflowStep[]>(() => [
    { value: 'source', label: '解析来源', description: '输入链接', complete: hasResults.value },
    {
      value: 'content',
      label: '选择内容',
      description: hasResults.value ? '筛选并下载' : '等待解析',
      disabled: !hasResults.value,
    },
  ]);
  const submitInput = async () => {
    if (createLoading.value) return;

    navigationStack.value = [];
    const mode = inputMode.value;
    const draft = parse.input;
    const parsed =
      mode === 'single'
        ? await parse.createSource(singleInput.value, { singleVideo: true })
        : await parse.createSource();
    if (parsed) {
      if (mode === 'batch') submittedInput.value = draft;
      activeStage.value = 'content';
    }
  };
  const returnToInput = () => {
    invalidateLookup();
    if (parse.leaveCollectionSection()) return;
    const parent = navigationStack.value.pop();
    if (parent && parse.sources[parent.sourceId]) {
      const child = parse.activeSourceId;
      parse.restoreDetail(parent);
      if (child && child !== parent.sourceId && !navigationStack.value.some(entry => entry.sourceId === child)) void parse.removeSource(child);
      return;
    }
    if (inputMode.value === 'batch' && !parse.input) parse.input = submittedInput.value;
    submittedInput.value = '';
    activeStage.value = 'source';
  };
  const setSingleInput = (text: string) => {
    const extracted = extractBilibiliInputs(text);
    if (extracted.length > 1 || (extracted.length === 0 && text.trim().includes('\n'))) {
      parse.setNotice('单个视频模式一次只解析一个链接，请只粘贴一个视频或切换到批量解析。', 'warning');
      return;
    }
    singleInput.value = extracted[0] ?? text.trim();
    parse.clearNotice();
  };
  const switchInputMode = (mode: 'batch' | 'single') => {
    inputMode.value = mode;
    parse.clearNotice();
  };
  const pasteSingleInput = (event: ClipboardEvent) => {
    setSingleInput(event.clipboardData?.getData('text/plain') ?? '');
  };
  const pasteInput = async () => {
    try {
      const text = (await readClipboardText()).trim();
      if (!text) {
        parse.setNotice('剪贴板里没有可粘贴的链接', 'warning');
        return;
      }

      if (inputMode.value === 'single') {
        setSingleInput(text);
      } else {
        const extracted = extractBilibiliInputs(text);
        parse.input = extracted.length > 0 ? extracted.join('\n') : text;
        parse.clearNotice();
      }
    } catch (error) {
      parse.setNotice(
        `读取剪贴板失败：${error instanceof Error ? error.message : String(error)}`,
        'danger',
        undefined,
        commandDiagnostic(error, '操作: 读取剪贴板'),
      );
    }
  };
  const openDownloadSettings = () => {
    void downloadPlanner.value?.openDialog();
  };
  watch(inputMode, () => parse.clearNotice());
  const downloadSelected = () => {
    void downloadPlanner.value?.downloadSaved();
  };
  watch(hasResults, (available) => {
    activeStage.value = available ? 'content' : 'source';
  });
  const runNoticeAction = () => {
    if (parse.notice?.actionLabel !== '查看传输') return;
    ui.setTab('transfer');
    parse.clearNotice();
  };
  return {
    parse,
    inputMode,
    singleInput,
    createLoading,
    activeStage,
    submittedInput,
    workflowSteps,
    submitInput,
    returnToInput,
    navigateVideo, navigationStack, lookupId,
    switchInputMode,
    pasteSingleInput,
    pasteInput,
    openDownloadSettings,
    downloadSelected,
    runNoticeAction,
  };
}
