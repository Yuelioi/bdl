<script setup lang="ts">
import { open as pickDirectory } from '@tauri-apps/plugin-dialog';
import { computed, onBeforeUnmount, onDeactivated, onMounted, ref, shallowRef, watch } from 'vue';
import type { MediaKind, NormalizedSourceTree } from '../../api/dto';
import { inspectMediaStreams, mobilePickExportDirectory, parseCancel } from '../../api/tauri';
import { isMobilePlatform } from '../../platform/environment';
import { usePreparationsStore } from '../../stores/preparations';
import { useSettingsStore } from '../../stores/settings';
import { formatBytes } from '../../stores/transferView';
import { useUiStore } from '../../stores/ui';
import UiButton from '../../ui/Button.vue';
import UiDialog from '../../ui/Dialog.vue';
import UiInlineNotice from '../../ui/InlineNotice.vue';
import { writeClipboardText } from '../../utils/clipboard';
import type { SourceMedia } from '../../utils/sourceMedia';
import { streamRow, streamsSummary, type StreamRow } from './mediaStreams';
import StreamGroup from './StreamGroup.vue';

const visible = defineModel<boolean>({ required: true });
const props = defineProps<{ source: NormalizedSourceTree; media: SourceMedia }>();
const ui = useUiStore();
const settings = useSettingsStore();
const preparations = usePreparationsStore();
const mobile = isMobilePlatform();
const directory = ref(settings.saved.download_dir || 'downloads');
const documentTree = ref(settings.saved.document_tree_output);
const location = computed(() => mobile ? documentTree.value?.display_name : directory.value);
const container = computed(() => settings.saved.download_presets.find(
  preset => preset.id === settings.saved.selected_download_preset,
)?.workflow.container);
const rows = shallowRef<StreamRow[]>([]);
const video = shallowRef<StreamRow | null>(null);
const audio = shallowRef<StreamRow | null>(null);
const selected = computed(() => [video.value, audio.value].filter((r): r is StreamRow => !!r));
const size = computed(() => selected.value.some(row => row.bytes === null)
  ? '大小未知'
  : '约 ' + formatBytes(selected.value.reduce((sum, row) => sum + (row.bytes ?? 0), 0)));
const selectionText = computed(() => selected.value.map(row => row.name + ' ' + row.codec).join(' + '));
const output = computed(() => video.value && audio.value
  ? container.value?.toUpperCase()
  : (video.value ? '仅视频' : '仅音频') + ' · M4S');
const loading = ref(true);
const busy = ref(false);
const error = ref('');
const changed = ref(false);
const inspectionError = ref('');
let operation = '';

function cancelInspection() {
  if (operation) void parseCancel(operation, 'stop_requested').catch(() => {});
  operation = '';
}
function close() {
  cancelInspection();
  visible.value = false;
}
onBeforeUnmount(cancelInspection);
onDeactivated(close);
watch(() => props.media.part.id, close);

async function refresh() {
  if (operation || busy.value) return;
  loading.value = true;
  error.value = '';
  inspectionError.value = '';
  changed.value = false;
  const id = crypto.randomUUID();
  operation = id;
  try {
    const formats = await inspectMediaStreams(props.source, props.media.part.id, id);
    if (operation !== id) return;
    const next = formats.map(format => streamRow(format, props.media.duration));
    const retain = (kind: MediaKind, previous: StreamRow | null) => {
      const available = next.filter(row => row.format.kind === kind && row.format.selectable);
      if (!rows.value.length) return available.find(row => row.format.preferred) ?? null;
      if (!previous) return null;
      const key = previous.format.key;
      const match = available.find(({ format }) => format.key.quality === key.quality &&
        format.key.codec === key.codec && format.key.bandwidth === key.bandwidth);
      if (!match) changed.value = true;
      return match ?? null;
    };
    video.value = retain('video', video.value);
    audio.value = retain('audio', audio.value);
    rows.value = next;
  } catch (cause) {
    if (operation === id) inspectionError.value = cause instanceof Error ? cause.message : String(cause);
  } finally {
    if (operation === id) {
      loading.value = false;
      operation = '';
    }
  }
}
onMounted(refresh);

async function copy() {
  try {
    await writeClipboardText(streamsSummary(rows.value));
    ui.pushToast('已复制媒体流信息', 'success');
  } catch {
    error.value = '复制失败，请检查剪贴板权限后重试。';
  }
}

async function chooseDirectory() {
  busy.value = true;
  error.value = '';
  try {
    if (mobile) {
      const picked = await mobilePickExportDirectory();
      if (picked) documentTree.value = picked;
    } else {
      const path = await pickDirectory({ directory: true, multiple: false, title: '选择保存目录', defaultPath: directory.value });
      if (typeof path === 'string') directory.value = path;
    }
  } catch (cause) {
    error.value = cause instanceof Error ? cause.message : String(cause);
  } finally {
    busy.value = false;
  }
}

async function download() {
  if (!selected.value.length || busy.value || loading.value || (mobile && !documentTree.value)) return;
  busy.value = true;
  error.value = '';
  try {
    const partId = props.media.part.id;
    const job = await preparations.submit({
      source_id: props.source.source.id,
      part_ids: [partId],
      manual_streams: { part_id: partId, video: video.value?.format.key ?? null, audio: audio.value?.format.key ?? null },
      output_extension: container.value,
      output_dir: mobile ? undefined : directory.value,
      document_tree_output: mobile ? documentTree.value ?? undefined : undefined,
      duplicate_policy: 'ask',
    }, props.source, ui.activeTab);
    if (job.status === 'failed') {
      error.value = job.error?.message || '创建下载任务失败，请重试。';
    } else {
      visible.value = false;
    }
  } catch (cause) {
    error.value = cause instanceof Error ? cause.message : String(cause);
  } finally {
    busy.value = false;
  }
}
</script>

<template>
  <UiDialog
    v-model="visible" title="媒体流详情" :description="source.source.title"
    workspace-icon="i-tabler-list-details" size="wide" :dismissible="!busy" :show-close="!busy"
  >
    <div v-if="!loading" class="stream-tools">
      <p v-if="rows.length">每类可选一条，再次点击可取消。仅对本次下载生效。</p>
      <div>
        <UiButton v-if="rows.length" size="compact" variant="ghost" :disabled="busy" @click="copy">
          <UIcon name="i-tabler-copy" aria-hidden="true" />复制信息
        </UiButton>
        <UiButton size="compact" variant="ghost" :disabled="busy" @click="refresh">
          <UIcon name="i-tabler-refresh" aria-hidden="true" />刷新
        </UiButton>
      </div>
    </div>
    <UiInlineNotice v-if="inspectionError" tone="danger">
      {{ inspectionError }}{{ rows.length ? ' 列表仍显示上次的结果。' : '' }}
    </UiInlineNotice>
    <p v-if="loading" class="stream-status" role="status">
      <UIcon name="i-tabler-loader-2" class="animate-spin" aria-hidden="true" />正在获取媒体流…
    </p>
    <template v-else-if="rows.length">
      <UiInlineNotice v-if="changed" tone="warning">部分已选流不再可用，请重新选择。</UiInlineNotice>
      <StreamGroup v-model="video" @update:model-value="changed = false" kind="video" :rows="rows.filter(r => r.format.kind === 'video')" :disabled="busy" />
      <StreamGroup v-model="audio" @update:model-value="changed = false" kind="audio" :rows="rows.filter(r => r.format.kind === 'audio')" :disabled="busy" />
      <p v-if="rows.some(row => !row.format.selectable)" class="stream-note">灰色条目无法唯一识别或没有可用地址，仅供查看。</p>
      <div v-if="!mobile || documentTree" class="destination">
        <UIcon name="i-tabler-folder" aria-hidden="true" />
        <span :title="location || undefined">{{ location }}</span>
        <UiButton size="compact" variant="ghost" :disabled="busy" @click="chooseDirectory">更改目录</UiButton>
      </div>
    </template>
    <p v-else-if="!inspectionError" role="status" class="stream-status">没有可用的媒体流，请确认当前账号能播放该视频后刷新。</p>
    <UiInlineNotice v-if="error" tone="danger">{{ error }}</UiInlineNotice>
    <template v-if="rows.length && !loading" #footer>
      <div class="stream-summary" aria-live="polite">
        <template v-if="selected.length">
          <strong>{{ selectionText }}</strong>
          <span>{{ output }} · {{ size }}</span>
        </template>
        <span v-else>请选择媒体流</span>
      </div>
      <UiButton v-if="mobile && !documentTree && selected.length" :disabled="busy" @click="chooseDirectory">
        <UIcon name="i-tabler-folder" aria-hidden="true" />选择目录
      </UiButton>
      <UiButton v-else :disabled="busy || loading || !selected.length" @click="download">
        <UIcon name="i-tabler-download" aria-hidden="true" />下载所选流
      </UiButton>
    </template>
  </UiDialog>
</template>

<style scoped>
.stream-tools,
.stream-tools > div,
.stream-status,
.destination,
.stream-summary {
  display: flex;
  align-items: center;
  gap: var(--space-8);
  color: var(--color-muted);
  font-size: var(--font-13);
}

.stream-tools {
  flex-wrap: wrap;
  justify-content: space-between;
}

.stream-tools > div {
  gap: var(--space-4);
}

.stream-note {
  color: var(--color-muted);
  font-size: var(--font-13);
}

.stream-status {
  min-height: 8rem;
  justify-content: center;
}

.destination {
  min-width: 0;
  border-top: 1px solid var(--workspace-edge);
  padding-top: var(--space-10);
}

.destination span {
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}

.destination > :not(span) {
  flex-shrink: 0;
}

.stream-summary {
  flex: 1;
  min-width: 0;
  flex-wrap: wrap;
  gap: var(--space-4) var(--space-10);
  font-variant-numeric: tabular-nums;
}

.stream-summary strong {
  color: var(--color-text-strong);
  font-weight: 500;
}

@media (width < 40rem) {
  .stream-summary {
    align-items: start;
    flex-direction: column;
    line-height: 1.35;
  }
}
</style>
