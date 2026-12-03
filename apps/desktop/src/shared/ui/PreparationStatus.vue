<script setup lang="ts">
import { problemMessage } from '../utils/publicError'
import { computed, onMounted, onUnmounted, ref } from 'vue'
import { useUiStore } from '../stores/ui'
import { usePreparationsStore } from '../stores/preparations'
import { commandDiagnostic } from '../utils/commandDiagnostic'
import type { PreparationJob } from '../api/dto'
import BatchTransferStatus from './BatchTransferStatus.vue'
import UiButton from './Button.vue'
import UiDialog from './Dialog.vue'
import ErrorDetails from './ErrorDetails.vue'
import UiInlineNotice from './InlineNotice.vue'
import { isMobilePlatform } from '../platform/environment'

const preparations = usePreparationsStore()
const ui = useUiStore()
const { showActive = false } = defineProps<{ showActive?: boolean }>()
const open = ref(false)
const mobile = isMobilePlatform()
const labels = {
  queued: '等待添加', preparing: '正在添加', paused: '已暂停添加', awaiting_confirmation: '等待确认重复项',
  completed: '添加完成', failed: '添加失败', cancelled: '已停止添加', interrupted: '添加已中断',
} as const
const attentionJobs = computed(() => preparations.jobs.filter(job => ['awaiting_confirmation', 'failed', 'interrupted'].includes(job.status)))
const activeJobs = computed(() => preparations.pending.filter(job => job.status !== 'awaiting_confirmation'))
const completed = computed(() => preparations.jobs.find(job => job.id === preparations.lastCompletedId && job.status === 'completed'))
const visibleJobs = computed(() => showActive
  ? [...activeJobs.value, ...attentionJobs.value, ...(completed.value ? [completed.value] : [])]
  : attentionJobs.value)
const selectedId = ref('');
const current = computed(() => visibleJobs.value.find(job => job.id === selectedId.value) ?? visibleJobs.value.find(job => job.status === 'awaiting_confirmation')
  ?? visibleJobs.value.find(job => job.status === 'preparing') ?? visibleJobs.value[0])
const transfer = computed(() => {
  const job = current.value
  if (job?.status !== 'completed') return null
  const batch = preparations.videoBatch
  if (batch?.jobIds.has(job.id) && batch.taskIds.size) return { ids: [...batch.taskIds], title: `本批下载 · ${batch.jobIds.size} 个视频` }
  return job.created_task_ids?.length ? { ids: job.created_task_ids, title: job.title } : null
})
const singleInQueue = computed(() => ui.activeTab === 'transfer' && visibleJobs.value.length === 1 &&
  transfer.value?.ids.length === 1 && !current.value?.skipped_existing)
const canPause = (job: PreparationJob) => ['queued', 'preparing', 'paused'].includes(job.status)
function togglePause(job: PreparationJob) {
  selectedId.value = job.id;
  void preparations.act(job.id, job.status === 'paused' ? 'resume' : 'pause');
}
const diagnostic = (job: PreparationJob) => job.error ? commandDiagnostic(job.error, `操作: 准备下载任务\n提交入口: ${job.origin}\n任务: ${job.id}\n来源: ${job.title}\n链接: ${job.input}\n进度: ${job.processed}/${job.total}`, job.created_at) : ''
onMounted(() => preparations.start())
onUnmounted(() => preparations.stop())
</script>

<template>
  <section v-if="(current && !singleInQueue) || preparations.error" class="preparation-status" :class="{ 'preparation-mobile': mobile }" aria-label="下载任务准备">
    <BatchTransferStatus v-if="transfer" v-bind="transfer" />
    <div v-else class="min-w-0 flex-1">
      <div class="flex min-w-0 flex-wrap items-baseline gap-x-2" role="status">
        <strong class="text-xs font-semibold">{{ current ? labels[current.status] : preparations.error }}</strong>
        <span v-if="current" class="truncate text-xs text-(--color-muted)" :title="current.title">{{ current.title }}</span>
      </div>
      <p v-if="current" class="m-0 text-xs tabular-nums">
        <template v-if="canPause(current)">已准备 {{ current.processed }} / {{ current.total }} 项 · 已加入 {{ current.created }} 个任务</template>
        <template v-else-if="current.status === 'completed'">已加入队列 {{ current.created }} 项<template v-if="current.skipped_existing"> · 已跳过 {{ current.skipped_existing }} 项</template></template>
        <template v-else-if="current.status === 'awaiting_confirmation'">{{ current.duplicates.length }} 项重复，等待处理</template>
        <template v-else-if="current.error">{{ problemMessage(current.error) }}</template>
        <template v-if="current.created && !canPause(current) && current.status !== 'completed'"> · 已加入 {{ current.created }} 个任务</template>
      </p>
      <p v-if="current && preparations.error" class="m-0 text-xs text-(--color-danger)">{{ preparations.error }}</p>
      <progress v-if="current && canPause(current) && current.total > 0" class="batch-progress" aria-label="任务准备进度" :value="current.processed" :max="current.total" />
    </div>
    <select
      v-if="visibleJobs.length > 1" class="batch-switch" aria-label="选择准备批次" :value="current?.id"
      @change="selectedId = ($event.target as HTMLSelectElement).value">
      <option v-for="job in visibleJobs" :key="job.id" :value="job.id">{{ labels[job.status] }} · {{ job.title }}</option>
    </select>
    <UiButton
      v-if="current && canPause(current)" size="compact" variant="secondary" :disabled="preparations.busyIds.includes(current.id)"
      @click="togglePause(current)">
      <UIcon :name="current.status === 'paused' ? 'i-tabler-download' : 'i-tabler-player-pause'" aria-hidden="true" />
      {{ current.status === 'paused' ? '继续添加' : '暂停添加' }}
    </UiButton>
    <UiButton
      v-if="current && canPause(current)" size="compact" variant="ghost" :disabled="preparations.busyIds.includes(current.id)"
      :title="current.created ? '已加入队列的任务会继续下载' : undefined" @click="preparations.act(current.id, 'cancel')">停止添加</UiButton>
    <UiButton v-if="current && (current.status === 'completed' || current.created > 0) && ui.activeTab !== 'transfer'" size="compact" variant="secondary" @click="ui.setTab('transfer')">查看队列</UiButton>
    <UiButton v-if="current?.status === 'completed' && visibleJobs.length === 1" size="compact" variant="ghost" @click="preparations.lastCompletedId = null">关闭</UiButton>
    <UiButton v-if="preparations.error || (current && attentionJobs.some(job => job.id === current.id))" size="compact" variant="secondary" @click="open = true">查看详情</UiButton>
  </section>
  <UiDialog v-model="open" title="添加下载任务" workspace-icon="i-tabler-download">
    <UiInlineNotice v-if="preparations.error" tone="danger">
      {{ preparations.error }}
      <ErrorDetails v-if="preparations.detail" :detail="preparations.detail" @open-settings="open = false" />
      <UiButton size="compact" variant="ghost" @click="preparations.load()">刷新</UiButton>
    </UiInlineNotice>
    <div class="grid min-w-0 gap-3" :class="{ 'preparation-mobile': mobile }">
      <article v-for="job in visibleJobs" :key="job.id" class="preparation-entry" :aria-label="job.title">
        <div class="min-w-0">
          <strong class="block break-words text-sm font-medium" :class="{ truncate: !mobile }" :title="job.title">{{ job.title }}</strong>
          <p class="mt-1 mb-0 text-xs text-(--color-muted)">
            {{ labels[job.status] }}
            <template v-if="job.status === 'preparing' && job.total"> · {{ job.processed }} / {{ job.total }} 项</template>
            <template v-if="job.created"> · 已加入队列 {{ job.created }} 项</template>
            <template v-if="job.skipped_existing"> · 跳过 {{ job.skipped_existing }} 项</template>
          </p>
        </div>
        <p v-if="job.error" class="m-0 break-words text-xs text-(--color-danger)">{{ problemMessage(job.error) }}</p>
        <ErrorDetails v-if="job.error" :detail="diagnostic(job)" @open-settings="open = false" />
        <template v-if="job.status === 'awaiting_confirmation'">
          <p class="m-0 text-xs">{{ job.duplicates.length }} 项已在传输记录中</p>
          <ul class="m-0 max-h-40 overflow-auto pl-5 text-xs" aria-label="重复任务">
            <li v-for="match in job.duplicates" :key="match.proposed_task_id" class="break-words">{{ match.title }}</li>
          </ul>
        </template>
        <div class="flex flex-wrap gap-2">
          <template v-if="job.status === 'awaiting_confirmation'">
            <UiButton size="compact" variant="secondary" :disabled="preparations.busyIds.includes(job.id)" @click="preparations.act(job.id, 'skip')">跳过重复项</UiButton>
            <UiButton size="compact" :disabled="preparations.busyIds.includes(job.id)" @click="preparations.act(job.id, 'create')">再下载一份</UiButton>
          </template>
          <UiButton v-if="job.status === 'awaiting_confirmation' || canPause(job)" size="compact" variant="ghost" :disabled="preparations.busyIds.includes(job.id)" @click="preparations.act(job.id, 'cancel')">停止添加</UiButton>
          <UiButton v-else size="compact" variant="ghost" :disabled="preparations.busyIds.includes(job.id)" @click="preparations.act(job.id, 'dismiss')">关闭记录</UiButton>
        </div>
      </article>
      <p v-if="!visibleJobs.length && !preparations.error" class="m-0 text-sm text-(--color-muted)">没有需要处理的下载</p>
    </div>
  </UiDialog>
</template>

<style scoped>
.preparation-status {
  display: flex;
  min-width: 0;
  align-items: center;
  gap: var(--space-sm);
  padding: var(--space-sm) var(--space-md);
  border-bottom: 1px solid var(--color-border);
  background: var(--color-surface);
}

.batch-switch {
  max-width: min(12rem, 35%);
  border: 1px solid var(--color-border);
  border-radius: var(--radius-6);
  font-size: var(--font-12);
  color: var(--color-text);
  background: var(--detail-surface);
}
.preparation-mobile { flex-wrap: wrap; }

@media (width <= 640px) {
  .preparation-status { flex-wrap: wrap; }
  .preparation-status > :first-child { flex-basis: 100%; }
}

.preparation-entry {
  display: grid;
  min-width: 0;
  gap: var(--space-sm);
  padding: var(--space-md);
  border: 1px solid var(--color-border);
  border-radius: var(--radius-8);
}

.preparation-mobile :deep(.ui-button) {
  min-height: 3rem;
  height: auto;
}
</style>
