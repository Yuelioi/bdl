<script setup lang="ts">
import { computed, ref } from 'vue';
import type { CleanupResult } from '../../api/dto';
import { maintenanceCleanupCache, maintenanceCleanupTemp, maintenanceTempPreview, mobilePickExportDirectory } from '../../api/tauri';
import { isAndroidPlatform } from '../../platform/environment';
import { formatBytes } from '../../stores/transferView';
import UiButton from '../../ui/Button.vue';
import UiInlineNotice from '../../ui/InlineNotice.vue';
import FileRemovalDialog from '../transfer/FileRemovalDialog.vue';
import { useFileRemoval } from '../transfer/useFileRemoval';
import SettingsCard from './SettingsCard.vue';

defineProps<{ disabled: boolean }>();
const android = isAndroidPlatform();
const busy = ref(false);
const checked = ref(false);
const removedBytes = ref(0);
const removedFiles = ref(0);
const unverified = ref(0);
const pendingTemp = ref(false);
const checkedFolder = ref('');
const error = ref('');

function addRemoved(result: CleanupResult) {
  removedBytes.value += result.removed_bytes;
  removedFiles.value += result.removed_files;
}

const review = useFileRemoval('temp', maintenanceTempPreview, async (token) => {
  addRemoved(await maintenanceCleanupTemp(token));
  pendingTemp.value = false;
});

const summary = computed(() => {
  if (removedFiles.value) return `已释放 ${formatBytes(removedBytes.value)}，共清理 ${removedFiles.value} 个文件。`;
  if (error.value || !checked.value) return '';
  return unverified.value || pendingTemp.value ? '本次释放 0 B。' : '没有需要清理的文件。';
});

async function clean(selectFolder = false) {
  if (busy.value || review.open.value) return;
  busy.value = true;
  error.value = '';
  try {
    let treeUri: string | undefined;
    if (selectFolder) {
      const folder = await mobilePickExportDirectory(false);
      if (!folder) return;
      treeUri = folder.tree_uri;
      checkedFolder.value = folder.display_name;
    } else {
      checked.value = false;
      removedBytes.value = 0;
      removedFiles.value = 0;
      unverified.value = 0;
      pendingTemp.value = false;
      checkedFolder.value = '';
    }
    const result = await maintenanceCleanupCache(treeUri);
    addRemoved(result);
    unverified.value = result.unverified_exports;
    if (!selectFolder) {
      const preview = await maintenanceTempPreview();
      pendingTemp.value = preview.file_count > 0;
      review.reviewTemp(preview);
    }
    checked.value = true;
  } catch (cause) {
    error.value = cause instanceof Error ? cause.message : String(cause);
  } finally {
    busy.value = false;
  }
}
</script>

<template>
  <SettingsCard title="清理空间">
    <p class="settings-note">清理应用缓存和下载留下的临时文件。已保存的视频会保留。</p>
    <div>
      <UiButton variant="secondary" :disabled="disabled || busy || review.open.value" @click="clean()">
        <UIcon name="i-tabler-eraser" class="size-4" aria-hidden="true" />{{ busy ? '正在检查…' : '开始清理' }}
      </UiButton>
    </div>
    <UiInlineNotice v-if="summary && !busy" :tone="removedFiles ? 'success' : 'info'">{{ summary }}</UiInlineNotice>
    <div v-if="android && unverified" class="grid justify-items-start gap-2">
      <p class="settings-note">{{ checkedFolder ? `在「${checkedFolder}」中仍有 ${unverified} 份文件未能核对。` : `还有 ${unverified} 份文件需要核对。` }}选择当时保存视频的文件夹，找到相同文件后就能清理应用里的副本。</p>
      <UiButton variant="secondary" :disabled="disabled || busy || review.open.value" @click="clean(true)">
        <UIcon name="i-tabler-folder" class="size-4" aria-hidden="true" />选择原保存文件夹
      </UiButton>
    </div>
    <UiInlineNotice v-if="error" tone="danger">{{ error }}</UiInlineNotice>
    <FileRemovalDialog :controller="review" />
  </SettingsCard>
</template>
