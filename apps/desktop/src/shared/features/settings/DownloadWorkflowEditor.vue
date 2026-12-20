<script setup lang="ts">
import SettingsCard from './SettingsCard.vue';
import MediaPreferenceCard from './MediaPreferenceCard.vue';
import NfoOptionsEditor from './NfoOptionsEditor.vue';
import { createNfoOptions } from '../../utils/nfo';
import { computed, ref, watch } from 'vue';
import type { DownloadWorkflow, WorkflowAssetOutput } from '../../api/dto';
import { useSettingsStore } from '../../stores/settings';
import { applyMediaSelectionToWorkflow, presetMediaSelection } from './mediaPreferenceOptions';
import UiCheckbox from '../../ui/Checkbox.vue';
import UiSelect from '../../ui/Select.vue';
import UiInlineNotice from '../../ui/InlineNotice.vue';
import UiTabs from '../../ui/Tabs.vue';
import { hasMp3Output, workflowError, workflowOutputs } from '../../utils/downloadWorkflow';
import { isAndroidPlatform } from '../../platform/environment';

const flow = defineModel<DownloadWorkflow>({ required: true });
const { disabled = false } = defineProps<{ disabled?: boolean }>();
const settings = useSettingsStore();
const mediaSelection = ref(presetMediaSelection({ workflow: flow.value }, settings.saved));
const useGlobalMedia = computed({
  get: () => flow.value.use_global_media_preferences ?? true,
  set: (value: boolean) => {
    mediaSelection.value.useGlobalMediaPreferences = value;
    flow.value = applyMediaSelectionToWorkflow(flow.value, {
      ...mediaSelection.value,
      useGlobalMediaPreferences: value,
    });
  },
});
watch(
  () => [
    mediaSelection.value.quality,
    mediaSelection.value.videoCodec,
    mediaSelection.value.audioQuality,
    mediaSelection.value.audioCodec,
    mediaSelection.value.missingQualityPolicy,
  ],
  () => {
    if (useGlobalMedia.value) return;
    flow.value = applyMediaSelectionToWorkflow(flow.value, {
      ...mediaSelection.value,
      useGlobalMediaPreferences: false,
    });
  },
);
const nfoOptions = computed({
  get: () => flow.value.nfo_options ?? createNfoOptions(),
  set: (value) => {
    flow.value.nfo_options = value;
  },
});
const android = isAndroidPlatform();
const output = computed(() => workflowOutputs(flow.value));
const tab = ref('conversion');
const tabs = [
  { label: '转换', value: 'conversion', icon: 'i-tabler-arrows-exchange' },
  { label: '封装', value: 'packaging', icon: 'i-tabler-package' },
];
const error = computed(() => workflowError(flow.value));
const mp3Output = computed(() => hasMp3Output(flow.value));
const clearUnsupportedEmbeds = () => {
  const mkv = flow.value.video.enabled && flow.value.merge_media && flow.value.container === 'mkv';
  for (const key of ['cover', 'subtitles'] as const) {
    if (mkv || (key === 'cover' && mp3Output.value)) continue;
    const rule = flow.value[key];
    if (rule.embed && !rule.save && !rule.retain_original) rule.save = true;
    rule.embed = false;
  }
};
watch(() => [mp3Output.value, flow.value.video.enabled, flow.value.merge_media, flow.value.container], clearUnsupportedEmbeds, { flush: 'sync' });
const merge = computed({
  get: () => flow.value.merge_media && flow.value.video.enabled,
  set: (value: boolean) => {
    flow.value.merge_media = value;
    if (!value) {
      for (const rule of [flow.value.video, flow.value.audio]) if (rule.enabled) rule.save = true;
      clearUnsupportedEmbeds();
    }
  },
});
const mediaEnabled = (kind: 'video' | 'audio') =>
  computed({
    get: () => flow.value[kind].enabled,
    set: (value: boolean) => {
      flow.value[kind].enabled = value;
      if (!flow.value.video.enabled) merge.value = false;
      if (value && !flow.value.merge_media) flow.value[kind].save = true;
    },
  });
const video = mediaEnabled('video');
const audio = mediaEnabled('audio');
const format = computed({
  get: () => flow.value.container,
  set: (value: string) => {
    flow.value.container = value === 'mkv' ? 'mkv' : 'mp4';
    clearUnsupportedEmbeds();
  },
});
const assetEnabled = (key: 'cover' | 'subtitles' | 'danmaku') =>
  computed({
    get: () => flow.value[key].enabled,
    set: (value: boolean) => {
      flow.value[key].enabled = value;
      if (!value) flow.value[key].embed = false;
    },
  });
const cover = assetEnabled('cover');
const subtitles = assetEnabled('subtitles');
const danmaku = assetEnabled('danmaku');
const embed = (key: 'cover' | 'subtitles') =>
  computed({
    get: () => flow.value[key].embed,
    set: (value: boolean) => {
      flow.value[key].embed = value;
      if (value) {
        flow.value[key].enabled = true;
        if (key !== 'cover' || !mp3Output.value) {
          flow.value.container = 'mkv';
          flow.value.merge_media = true;
          flow.value[key].embed = true;
        }
        if (key === 'subtitles' && flow.value.subtitles.format === 'original') flow.value.subtitles.format = 'srt';
      }
    },
  });
const embedCover = embed('cover');
const embedSubtitles = embed('subtitles');
const videoSave = computed({
  get: () => flow.value.video.save || flow.value.video.retain_original,
  set: (value: boolean) => {
    flow.value.video.save = value;
    flow.value.video.retain_original = false;
  },
});
const subtitleFormat = computed({
  get: () => flow.value.subtitles.format,
  set: (value: WorkflowAssetOutput['format']) => {
    flow.value.subtitles.format = value;
    if (value === 'original') flow.value.subtitles.embed = false;
  },
});
</script>

<template>
  <div class="workflow-editor">
    <SettingsCard title="下载内容" icon="i-tabler-download" framed>
      <div class="grid grid-cols-3 gap-3">
        <UiCheckbox v-model="video" label="下载视频" :disabled="disabled" />
        <UiCheckbox v-model="audio" label="下载音频" :disabled="disabled" />
        <UiCheckbox v-model="subtitles" label="下载字幕" :disabled="disabled" />
        <UiCheckbox v-model="cover" label="下载封面" :disabled="disabled" />
        <UiCheckbox v-model="danmaku" label="下载弹幕" :disabled="disabled" />
        <UiCheckbox v-model="flow.nfo" label="生成 NFO" :disabled="disabled" />
      </div>
    </SettingsCard>
    <MediaPreferenceCard
      v-model:use-global="useGlobalMedia"
      v-model:quality="mediaSelection.quality"
      v-model:video-codec="mediaSelection.videoCodec"
      v-model:audio-quality="mediaSelection.audioQuality"
      v-model:audio-codec="mediaSelection.audioCodec"
      v-model:missing-quality-policy="mediaSelection.missingQualityPolicy"
      :includes-video="video"
      :includes-audio="audio"
      :disabled="disabled"
    />
    <SettingsCard class="workflow-output-options" aria-label="转换与封装" framed>
      <UiTabs v-model="tab" :tabs="tabs" embedded />
      <div class="workflow-tab-content">
        <template v-if="tab === 'conversion'">
          <SettingsCard v-if="video" title="视频">
            <UiCheckbox v-model="videoSave" label="保存独立原始视频（m4s）" :disabled="disabled" />
          </SettingsCard>
          <SettingsCard v-if="audio" title="音频">
            <UiCheckbox v-model="flow.audio.save" label="保存独立音频" :disabled="disabled" />
            <UiSelect
              v-if="flow.audio.save"
              v-model="flow.audio.format"
              label="独立音频格式"
              :options="[
                { label: '不转换（m4s）', value: 'm4s' },
                { label: '转为 MP3', value: 'mp3' },
              ]"
              :disabled="disabled"
            />
            <UiCheckbox
              v-if="mp3Output"
              v-model="embedCover"
              label="嵌入封面"
              :disabled="disabled || (android && video && merge && format === 'mkv' && !flow.cover.embed)"
            />
            <p v-if="mp3Output && android && video && merge && format === 'mkv'" class="settings-note">
              Android 的视频附件请独立保存。如需为 MP3 嵌入封面，请改用 MP4 视频或取消下载视频。
            </p>
            <UiCheckbox
              v-if="!flow.audio.save || flow.audio.format === 'mp3' || flow.audio.retain_original"
              v-model="flow.audio.retain_original"
              label="额外保留原始音频（m4s）"
              :disabled="disabled"
            />
          </SettingsCard>
          <SettingsCard v-if="subtitles" title="字幕">
            <UiSelect
              v-model="subtitleFormat"
              label="字幕格式"
              :options="[
                { label: '不转换（原始 JSON）', value: 'original' },
                { label: 'SRT', value: 'srt' },
                { label: 'ASS', value: 'ass' },
              ]"
              :disabled="disabled"
            />
            <UiCheckbox v-model="flow.subtitles.save" label="保存独立字幕" :disabled="disabled" />
            <UiCheckbox
              v-if="flow.subtitles.format !== 'original'"
              v-model="flow.subtitles.retain_original"
              label="额外保留原始字幕（JSON）"
              :disabled="disabled"
            />
          </SettingsCard>
          <SettingsCard v-if="cover" title="封面"
            ><UiCheckbox v-model="flow.cover.save" label="保存独立封面" :disabled="disabled"
          /></SettingsCard>
          <SettingsCard v-if="danmaku" title="弹幕">
            <UiSelect
              v-model="flow.danmaku.format"
              label="弹幕格式"
              :options="[
                { label: '不转换（XML）', value: 'xml' },
                { label: 'HTML（离线播放）', value: 'html' },
                { label: 'SRT（字幕显示）', value: 'srt' },
                { label: 'ASS（滚动弹幕）', value: 'ass' },
              ]"
              :disabled="disabled"
            />
            <p class="settings-note">
              SRT 按普通字幕显示；ASS 保留滚动和固定位置，需要播放器支持 ASS 特效。高级与脚本弹幕不转换。
            </p>
            <UiCheckbox v-model="flow.danmaku.save" label="保存独立弹幕" :disabled="disabled" />
            <UiCheckbox
              v-if="flow.danmaku.format !== 'xml'"
              v-model="flow.danmaku.retain_original"
              label="额外保留原始弹幕（XML）"
              :disabled="disabled"
            />
          </SettingsCard>
          <NfoOptionsEditor v-if="flow.nfo" v-model="nfoOptions" :disabled="disabled" />
          <p v-if="!video && !audio && !subtitles && !cover && !danmaku && !flow.nfo" class="settings-note">
            当前没有需要转换的内容。
          </p>
        </template>
        <template v-else>
          <template v-if="video">
            <UiCheckbox v-model="merge" label="生成媒体成品" :disabled="disabled" />
            <UiSelect
              v-if="merge"
              v-model="format"
              class="packaging-format"
              label="封装格式"
              :options="[
                { label: 'MP4', value: 'mp4' },
                { label: 'MKV', value: 'mkv' },
              ]"
              :disabled="disabled"
            />

            <UiCheckbox
              v-if="subtitles"
              v-model="embedSubtitles"
              label="嵌入字幕"
              :disabled="disabled || (android && !flow.subtitles.embed)"
            />
            <UiCheckbox
              v-if="cover && !mp3Output"
              v-model="embedCover"
              label="嵌入封面"
              :disabled="disabled || (android && !flow.cover.embed)"
            />
            <p v-if="!android && (subtitles || (cover && !mp3Output))" class="settings-note">视频嵌入字幕或封面时使用 MKV。</p>
            <UiInlineNotice v-if="android && ((cover && (!mp3Output || (merge && format === 'mkv'))) || subtitles)" tone="warning"
              >Android 仅支持在 MP3 中嵌入封面，视频附件请保存独立文件。</UiInlineNotice
            >
          </template>
          <p v-else class="settings-note">没有视频时，按转换设置保存独立文件。</p>
          <div class="workflow-preview" aria-label="预设输出预览">
            <strong class="text-sm">最终输出</strong>
            <p class="m-0 text-sm text-(--color-muted)">{{ output.join('、') || '尚未选择输出内容' }}</p>
          </div>
        </template>
      </div>
    </SettingsCard>
    <UiInlineNotice v-if="error" tone="danger">{{ error }}</UiInlineNotice>
  </div>
</template>

<style scoped>
.workflow-editor,
.workflow-tab-content {
  min-width: 0;
  display: grid;
  align-content: start;
  gap: var(--space-16);
}

.workflow-tab-content {
  padding-top: var(--space-12);
  border-top: 1px solid var(--detail-edge);
}

.workflow-preview {
  display: flex;
  flex-wrap: wrap;
  align-items: baseline;
  gap: var(--space-4) var(--space-12);
  padding: var(--space-12);
  background: var(--workspace-highlight);
  border-radius: var(--radius-12);
}
</style>
