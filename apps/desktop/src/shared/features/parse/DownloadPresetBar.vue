<script setup lang="ts">
import { computed, ref } from 'vue';
import type { DownloadPreset } from '../../api/dto';
import { useSettingsStore } from '../../stores/settings';
import { downloadDraft, workflowError } from '../../utils/downloadWorkflow';
import UiSelect from '../../ui/Select.vue';
import UiButton from '../../ui/Button.vue';
import DownloadPresetDialog from '../settings/DownloadPresetDialog.vue';

const draft = defineModel<DownloadPreset>({ required: true });
defineProps<{ disabled?: boolean }>();
const emit = defineEmits<{ manage: [] }>();
const settings = useSettingsStore();
const dialogOpen = ref(false);
const mode = ref<'create' | 'edit'>('create');
const presets = computed(() => settings.saved.download_presets);
const source = computed(() => presets.value.find(p => p.id === draft.value.id));
const changed = computed(() => {
  if (!source.value) return false;
  const saved = downloadDraft(settings.saved, source.value);
  return saved.custom_media !== draft.value.custom_media ||
    JSON.stringify(saved.workflow) !== JSON.stringify(draft.value.workflow);
});
const options = computed(() => [
  { label: '不使用预设', value: 'none' },
  ...presets.value.map(p => ({ label: p.name, value: p.id })),
]);
const invalid = computed(() => Boolean(workflowError(draft.value.workflow)));
function load(id: string) {
  draft.value = downloadDraft(settings.saved, presets.value.find(p => p.id === id));
}
function save(action: 'create' | 'edit') {
  mode.value = action;
  dialogOpen.value = true;
}
</script>

<template>
  <div class="preset-bar">
    <div class="preset-actions">
      <UiSelect
        :model-value="source?.id ?? 'none'" label="下载预设" :options="options"
        :disabled="disabled" hide-label @update:model-value="load"
      >
        <template #value>
          <span class="truncate">{{ source?.name ?? '不使用预设' }}</span>
          <span v-if="changed" class="changed">已修改</span>
        </template>
      </UiSelect>
      <UiButton
        variant="secondary" aria-label="另存为预设" title="另存为预设"
        :disabled="disabled || invalid || presets.length >= 32" @click="save('create')"
      >
        <UIcon name="i-tabler-bookmark-plus" class="size-4" aria-hidden="true" />
        <span class="action-text">另存为预设</span>
        <span class="short-label">另存</span>
      </UiButton>
      <UiButton variant="secondary" aria-label="管理下载预设" title="管理下载预设" :disabled="disabled" @click="emit('manage')">
        <UIcon name="i-tabler-settings" class="size-4" aria-hidden="true" />
        <span class="action-text">管理</span>
      </UiButton>
    </div>
    <div v-if="changed && source" class="preset-changes">
      <UiButton variant="ghost" size="compact" :disabled="disabled" @click="load(source.id)">还原预设</UiButton>
      <UiButton variant="secondary" size="compact" :disabled="disabled || invalid" @click="save('edit')">更新预设</UiButton>
    </div>
    <p v-if="presets.length >= 32" class="settings-note">已保存 32 个预设。要另存为新预设，请先删除不用的预设。</p>
    <DownloadPresetDialog
      v-model="dialogOpen" :mode="mode" :preset-id="source?.id" :snapshot="draft" @saved="load"
    />
  </div>
</template>

<style scoped>
.preset-bar {
  container: preset-bar / inline-size;
  display: grid;
  gap: var(--space-6);
  min-width: 0;
}

.preset-actions {
  display: grid;
  grid-template-columns: minmax(0, 1fr) auto auto;
  align-items: center;
  gap: var(--space-6);
}

.changed {
  flex-shrink: 0;
  margin-inline-start: var(--space-8);
  color: var(--color-accent-strong);
  font-size: var(--font-12);
}

.preset-changes {
  display: flex;
  gap: var(--space-6);
  justify-content: flex-end;
}

.short-label {
  display: none;
}

@container preset-bar (width < 26rem) {
  .preset-actions .ui-button {
    padding-inline: var(--space-8);
    min-width: 2.5rem;
    min-height: 2.25rem;
  }

  .short-label {
    display: inline;
  }

  .action-text {
    display: none;
  }
}
</style>
