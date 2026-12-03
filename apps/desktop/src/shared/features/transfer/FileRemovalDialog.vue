<script setup lang="ts">
import { computed } from 'vue';
import UiDialog from '../../ui/Dialog.vue';
import UiButton from '../../ui/Button.vue';
import UiInlineNotice from '../../ui/InlineNotice.vue';
import DisclosureCard from '../../ui/DisclosureCard.vue';
import type { FileRemovalController } from './useFileRemoval';
const { controller } = defineProps<{ controller: FileRemovalController }>();
const { kind, open, busy, executing, preview, error, errorDetails, copied, copyNotice, copyError, canConfirm, confirm, refresh } = controller;
const bytes = (value: number) => value >= 1024 ** 3 ? `${(value / 1024 ** 3).toFixed(1)} GB` : value >= 1024 ** 2 ? `${(value / 1024 ** 2).toFixed(1)} MB` : `${Math.ceil(value / 1024)} KB`;
const fileSummary = computed(() => {
  const files = preview.value;
  if (!files) return '';
  return `${files.file_count} 个${kind === 'tasks' ? '成品或附件' : '临时文件'} · ${bytes(files.total_bytes)}`;
});
</script>
<template>
  <UiDialog v-model="open" :title="kind === 'tasks' ? '删除任务及文件' : '清理临时文件'" workspace-icon="i-tabler-trash" :dismissible="!busy" :show-close="!busy">
    <p v-if="busy" role="status">{{ executing ? '正在停止任务并清理文件…' : '正在核对文件…' }}</p>
    <template v-if="preview">
      <p v-if="kind === 'tasks'">将删除 {{ preview.task_ids.length }} 个任务及其成品、附件和下载临时文件。<strong>此操作无法撤销。</strong></p>
      <p v-else>仅清理扫描目录中未被任务使用的下载临时文件。排队、暂停和下载中的任务文件会保留。</p>
      <DisclosureCard v-if="preview.files.length" title="查看将删除的文件" icon="i-tabler-files" class="removal-details">
        <template #meta>{{ fileSummary }}</template>
        <ul><li v-for="file in preview.files" :key="file">{{ file }}</li></ul>
      </DisclosureCard>
      <p v-else>{{ fileSummary }}</p>
      <DisclosureCard v-if="preview.preserved.length" title="查看保留的文件 / 限制" icon="i-tabler-folder" class="removal-details">
        <ul><li v-for="file in preview.preserved" :key="file">{{ file }}</li></ul>
      </DisclosureCard>
      <DisclosureCard v-if="kind === 'temp'" title="扫描目录" icon="i-tabler-folder-search" class="removal-details">
        <ul><li v-for="root in preview.roots" :key="root">{{ root }}</li></ul>
        <p>历史下载目录若未列在这里，请在文件管理器中检查。</p>
      </DisclosureCard>
    </template>
    <UiInlineNotice v-if="error" tone="danger">{{ error }}{{ kind === 'tasks' ? ' 删除失败的任务仍在列表中，部分文件可能已清理。' : '' }}</UiInlineNotice>
    <DisclosureCard v-if="errorDetails" title="错误详情" icon="i-tabler-alert-circle" class="removal-details">
      <ul><li>{{ errorDetails }}</li></ul>
    </DisclosureCard>
    <UiInlineNotice v-if="copyNotice" tone="danger">{{ copyNotice }}</UiInlineNotice>
    <template #footer>
      <UiButton v-if="error" variant="secondary" @click="copyError">{{ copied ? '已复制' : '复制错误信息' }}</UiButton>
      <UiButton variant="secondary" :disabled="busy" @click="open = false">取消</UiButton>
      <UiButton v-if="!canConfirm" variant="secondary" :disabled="busy" @click="refresh">重新查看文件</UiButton>
      <UiButton variant="danger" :disabled="busy || !canConfirm || (kind === 'temp' && !preview?.file_count)" @click="confirm">
        <UIcon name="i-tabler-trash" class="size-4" aria-hidden="true" />
        {{ kind === 'tasks' ? '确认删除任务及文件' : '确认清理' }}
      </UiButton>
    </template>
  </UiDialog>
</template>
<style scoped>
.removal-details {
  min-width: 0;
  font-size: var(--font-13);
}

.removal-details ul {
  margin: 0;
  padding: 0;
  color: var(--workspace-muted);
}

.removal-details li {
  overflow-wrap: anywhere;
}

.removal-details li + li {
  margin-top: var(--space-10);
  padding-top: var(--space-10);
  border-top: 1px solid var(--workspace-edge);
}
</style>
