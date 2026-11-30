<script setup lang="ts">
import { computed, ref, watch } from 'vue';
import type { LibraryBrowseItem, DocumentTreeDirectory } from '../../../shared/api/dto';
import { mobilePickExportDirectory } from '../../../shared/api/tauri';
import { previewTemplate, useSettingsStore } from '../../../shared/stores/settings';
import { useUiStore } from '../../../shared/stores/ui';
import { writeClipboardText } from '../../../shared/utils/clipboard';
import { workflowExtension, downloadWorkflowError } from '../../../shared/utils/downloadWorkflow';
import { isAndroidPlatform } from '../../../shared/platform/environment';
import { coverUrl } from '../../../shared/utils/coverUrl';
import UiButton from '../../../shared/ui/Button.vue';
import MobileSheet from '../MobileSheet.vue';

const open = defineModel<boolean>({ required: true });
const props = defineProps<{ item: LibraryBrowseItem }>();
const emit = defineEmits<{ enter: []; download: [presetId: string, directory: DocumentTreeDirectory | null] }>();
const settings = useSettingsStore();
const ui = useUiStore();
const video = computed(() => ['history', 'watch_later'].includes(props.item.kind));
const presetId = ref('');
const directory = ref<DocumentTreeDirectory | null>(null);
const preview = ref(false);
const failedCover = ref(false);
const picking = ref(false);
const selected = computed(() => settings.saved.download_presets.find((p) => p.id === presetId.value));
const problem = computed(() => {
  if (!settings.loaded) return settings.error || '';
  const flow = selected.value?.workflow;
  if (!flow) return '请选择下载预设';
  return downloadWorkflowError(flow, isAndroidPlatform());
});
const filename = computed(() => {
  const item = props.item;
  const values: Record<string, string> = {
    title: item.title,
    owner_name: item.owner_name || '',
    owner_mid: item.owner_mid || '',
  };
  for (const key of ['bvid', 'aid', 'cid'] as const) if (item[key] != null) values[key] = String(item[key]);
  for (const key of Object.keys(values)) values[key] = values[key]!.replace(/[<>:"/\\|?*]/g, '_');
  return previewTemplate(
    settings.saved.naming_template,
    selected.value ? workflowExtension(selected.value.workflow) : settings.saved.output_extension,
    settings.saved.naming_template_version,
    values,
  );
});
watch(
  [open, () => props.item],
  async ([opened, item], _, onCleanup) => {
    if (!opened) return;
    let active = true;
    onCleanup(() => {
      active = false;
    });
    preview.value = false;
    failedCover.value = false;
    await settings.ensureLoaded();
    if (!active || props.item !== item) return;
    presetId.value = settings.saved.selected_download_preset;
    directory.value = settings.saved.document_tree_output;
  },
  { immediate: true },
);
async function copy() {
  try {
    await writeClipboardText(props.item.title);
    ui.pushToast('已复制标题', 'success');
  } catch (error) {
    ui.pushToast(String(error), 'danger');
  }
}
async function chooseDirectory() {
  picking.value = true;
  try {
    const picked = await mobilePickExportDirectory();
    if (picked) directory.value = picked;
  } catch (error) {
    ui.pushToast(String(error), 'danger');
  } finally {
    picking.value = false;
  }
}
</script>
<template>
  <MobileSheet v-model="open" title="更多操作">
    <div class="sheet-item">
      <div class="art">
        <img
          v-if="item.cover_url && !failedCover"
          :src="coverUrl(item.cover_url) ?? undefined"
          referrerpolicy="no-referrer"
          alt=""
          @error="failedCover = true"
        /><UIcon v-else name="i-tabler-folders" />
      </div>
      <div>
        <strong>{{ item.title }}</strong
        ><small>{{ video ? item.owner_name : item.media_count + ' 个视频' }}</small>
      </div>
    </div>
    <div class="shortcuts">
      <button type="button" @click="emit('enter')">
        <UIcon name="i-tabler-list-details" /><span>{{ video ? '进入视频' : '查看内容' }}</span>
      </button>
      <button type="button" @click="copy"><UIcon name="i-tabler-copy" /><span>复制标题</span></button>
      <button v-if="video" type="button" :aria-expanded="preview" @click="preview = !preview">
        <UIcon name="i-tabler-file-description" /><span>文件名预览</span>
      </button>
    </div>
    <div class="options">
      <label
        ><UIcon name="i-tabler-adjustments-horizontal" /><span>下载预设</span
        ><select v-model="presetId" :disabled="!settings.loaded">
          <option v-for="p in settings.saved.download_presets" :key="p.id" :value="p.id">{{ p.name }}</option>
        </select></label
      >
      <button type="button" :disabled="picking" @click="chooseDirectory">
        <UIcon name="i-tabler-folder" />保存位置<small>{{ directory?.display_name || '选择目录' }}</small
        ><UIcon name="i-tabler-chevron-right" />
      </button>
      <p v-if="preview">
        {{ filename }}<small v-if="filename.includes('{')">按列表标题预览。括号内的字段在解析后确定。</small>
      </p>
    </div>
    <small v-if="problem" role="alert">{{ problem }}</small>
    <div class="sheet-footer">
      <small>{{ video ? '1 个视频' : item.media_count + ' 个视频' }}</small
      ><UiButton
        class="mobile-download-button"
        :disabled="!settings.loaded || !!problem || picking || (!video && !item.media_count)"
        @click="emit('download', presetId, directory)"
        >{{ video ? '下载视频' : '全部下载' }}</UiButton
      >
    </div>
  </MobileSheet>
</template>
<style scoped>
.sheet-item,
.sheet-footer,
.shortcuts,
.options > button,
.options > label {
  display: flex;
  align-items: center;
  gap: var(--space-8);
}

.art {
  width: 5.25rem;
  aspect-ratio: 16/9;
  flex: none;
  border-radius: var(--radius-6);
  overflow: hidden;
  background: var(--color-control);
  display: grid;
  place-items: center;
}

.art img {
  width: 100%;
  height: 100%;
  object-fit: cover;
}

.sheet-item strong {
  display: -webkit-box;
  -webkit-box-orient: vertical;
  -webkit-line-clamp: 2;
  overflow: hidden;
  font-size: var(--font-14);
}

small {
  display: block;
  font-size: var(--font-12);
  color: var(--color-muted);
}

.shortcuts > button {
  flex: 1;
  display: grid;
  justify-items: center;
  gap: 0.3rem;
  font-size: var(--font-12);
}

.shortcuts .iconify {
  box-sizing: content-box;
  padding: 0.65rem;
  width: 1.2rem;
  height: 1.2rem;
  border-radius: var(--radius-8);
  color: var(--color-accent-strong);
  background: var(--color-accent-faint);
}

.shortcuts > button:nth-child(2) .iconify {
  color: var(--color-info);
  background: color-mix(in srgb, var(--color-info) 10%, var(--ui-bg));
}

.options {
  border-radius: var(--radius-8);
  background: var(--ui-bg);
  padding: 0 var(--space-12);
}

.options > button,
.options > label {
  width: 100%;
  min-height: 2.9rem;
  text-align: start;
  font-size: var(--font-13);
}

.options > button {
  border-top: 1px solid var(--color-border);
}

.options small,
.options select {
  margin-inline-start: auto;
  min-width: 0;
  max-width: 56%;
  overflow-wrap: anywhere;
}

.options select {
  background: var(--ui-bg);
  color: var(--color-text);
  text-overflow: ellipsis;
}

.options p {
  padding-block: var(--space-8);
  overflow-wrap: anywhere;
}

.sheet-footer {
  justify-content: space-between;
}
</style>
