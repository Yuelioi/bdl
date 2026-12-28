<script setup lang="ts">
import { computed, onMounted, onUnmounted, ref, watch } from 'vue'
import type { PreparationJob } from '../api/dto'
import { selectsWholePosts } from '../features/parse/parseResultTree'
import { isMobilePlatform } from '../platform/environment'
import { useParseStore } from '../stores/parse'
import { usePreparationsStore } from '../stores/preparations'
import { useUiStore } from '../stores/ui'
import { commandDiagnostic } from '../utils/commandDiagnostic'
import { problemMessage } from '../utils/publicError'
import { videoUnavailable } from '../utils/preparationErrors'
import UiButton from './Button.vue'
import UiDialog from './Dialog.vue'
import UiInlineNotice from './InlineNotice.vue'
import UiSelect from './Select.vue'
import PreparationFailures from './PreparationFailures.vue'

const { showActive = false } = defineProps<{ showActive?: boolean }>()
const preparations = usePreparationsStore()
const parse = useParseStore()
const ui = useUiStore()
const mobile = isMobilePlatform()
const open = ref(false)
const selectedId = ref('')
const labels = {
  queued: '等待添加', preparing: '正在添加', paused: '已暂停添加', awaiting_confirmation: '等待确认重复项',
  completed: '添加完成', failed: '添加失败', cancelled: '已停止添加', interrupted: '添加已中断',
  running: '正在添加下载任务', stopped: '已暂停添加',
} as const

function completionLabel(created: number, skipped: number, onlyUnavailable: boolean) {
  if (onlyUnavailable) return created || skipped ? '已跳过不可见视频' : '所选视频均不可见'
  return created || skipped ? '部分添加失败' : '添加失败'
}

// Only the presentation is shared. Native jobs and the in-session background job
// keep their own checkpoints, retry operations and dismissal rules.
const batches = computed(() => {
  const jobs = preparations.jobs
    .filter(job => ['awaiting_confirmation', 'failed', 'interrupted'].includes(job.status)
      || (job.status === 'completed' && job.failures?.length) || (showActive && canPause(job)))
    .map(job => ({
      id: job.id, kind: 'preparation' as const, job,
      label: job.status === 'completed'
        ? completionLabel(job.created, job.skipped_existing, !!job.failures?.every(failure => failure.error.problem?.code === videoUnavailable))
        : labels[job.status],
    }))
  const job = parse.backgroundJob
  if (!job || (job.status === 'completed' && !job.failures.length)) return jobs
  const label = job.status === 'completed'
    ? completionLabel(job.created, job.skipped, job.failures.every(failure => failure.code === videoUnavailable))
    : labels[job.status]
  return [{ id: `background:${job.sourceId}`, kind: 'background' as const, job, label }, ...jobs]
})
const current = computed(() => batches.value.find(item => item.id === selectedId.value)
  ?? batches.value.find(item => item.job.status === 'awaiting_confirmation')
  ?? batches.value.find(item => item.kind === 'background' && item.job.status !== 'running')
  ?? batches.value.find(item => item.job.status === 'preparing')
  ?? batches.value[0])
const options = computed(() => batches.value.map(item => ({ value: item.id, label: `${item.label} · ${item.job.title}` })))
const native = computed(() => current.value?.kind === 'preparation' ? current.value.job : null)
const background = computed(() => current.value?.kind === 'background' ? current.value.job : null)
const busy = computed(() => !!native.value && preparations.busyIds.includes(native.value.id))
const stopping = computed(() => !!background.value && parse.pacedParsingStopRequestedBySource[background.value.sourceId])
const canRetry = computed(() => native.value?.can_retry || (!!background.value && background.value.status !== 'running'))
const failures = computed(() => {
  const job = native.value
  if (!job) return background.value?.failures ?? []
  return job.failures?.map(({ part_id: partId, title, error }) => ({
    partId, title, message: problemMessage(error), code: error.problem?.code,
    get detail() {
      return commandDiagnostic(error, `操作: 准备下载任务\n提交入口: ${job.origin}\n任务: ${job.id}\n来源: ${job.title}\n条目: ${title}`, job.created_at)
    },
  })) ?? []
})
const hiddenCount = computed(() => failures.value.filter(failure => failure.code === videoUnavailable).length)
const progressTotal = computed(() => {
  if (native.value && canPause(native.value)) return native.value.total
  const job = background.value
  if (!job || !['running', 'stopped'].includes(job.status)) return null
  const source = parse.sources[job.sourceId]?.source
  return source && selectsWholePosts(source.kind) ? source.total_count : null
})
const summary = computed(() => {
  const batch = current.value
  if (!batch) return ''
  const parts: string[] = []
  if (batch.kind === 'preparation') {
    const job = batch.job
    if (job.total && job.status !== 'awaiting_confirmation' && job.status !== 'completed') parts.push(`已处理 ${job.processed} / ${job.total} 项`)
    if (job.status === 'awaiting_confirmation') parts.push(`${job.duplicates.length} 项重复`)
  } else {
    if (['running', 'stopped'].includes(batch.job.status)) {
      parts.push(`已处理 ${batch.job.processed}${progressTotal.value ? ' / ' + progressTotal.value : ''} 项`)
    }
  }
  const skipped = batch.kind === 'background' ? batch.job.skipped : batch.job.skipped_existing
  parts.push(`已入队 ${batch.job.created} 个任务`)
  if (hiddenCount.value) parts.push(`${hiddenCount.value} 项不可见`)
  const otherFailures = failures.value.length - hiddenCount.value
  if (otherFailures) parts.push(`${otherFailures} 项失败`)
  if (skipped) parts.push(`${skipped} 项已存在`)
  return parts.join(' · ')
})
const error = computed(() => native.value?.error ? problemMessage(native.value.error) : background.value?.error)
const diagnostic = computed(() => {
  const job = native.value
  return job?.error
    ? commandDiagnostic(job.error, `操作: 准备下载任务\n提交入口: ${job.origin}\n任务: ${job.id}\n来源: ${job.title}\n链接: ${job.input}\n进度: ${job.processed}/${job.total}`, job.created_at)
    : background.value?.detail
})
function canPause(job: PreparationJob) {
  return ['queued', 'preparing', 'paused'].includes(job.status)
}
function showDetails() {
  selectedId.value = current.value?.id ?? ''
  open.value = true
}
watch([current, () => preparations.error], ([batch, failure]) => {
  if (!batch && !failure) open.value = false
})
function togglePause(job: PreparationJob) {
  selectedId.value = job.id
  void preparations.act(job.id, job.status === 'paused' ? 'resume' : 'pause')
}
function resume() {
  if (!background.value) return
  open.value = false
  void parse.startBackgroundDownload(background.value.sourceId)
}
function retry(partId?: string) {
  if (!canRetry.value || busy.value) return
  open.value = false
  if (native.value) void preparations.act(native.value.id, 'retry', partId)
  else if (background.value) void parse.startBackgroundDownload(background.value.sourceId, partId ? { partId } : true)
}
onMounted(() => preparations.start())
onUnmounted(() => preparations.stop())
</script>

<template>
  <section
    v-if="current || preparations.error"
    class="@container flex min-w-0 items-center gap-3 border-b border-(--workspace-edge) bg-(--color-surface) px-4 py-2"
    :class="{ 'preparation-mobile': mobile }"
    :aria-label="background ? '后台添加下载' : '下载任务准备'"
  >
    <div class="flex min-w-0 flex-1 items-center gap-2" role="status">
      <UIcon
        v-if="error || preparations.error || failures.length > hiddenCount"
        name="i-tabler-alert-circle" class="size-5 shrink-0 text-(--color-danger)" aria-hidden="true"
      />
      <UIcon v-else-if="hiddenCount" name="i-tabler-eye-off" class="size-5 shrink-0 text-(--color-warning)" aria-hidden="true" />
      <UIcon v-else name="i-tabler-download" class="size-5 shrink-0 text-(--color-accent-strong)" aria-hidden="true" />
      <div class="min-w-0 flex-1">
        <div class="flex min-w-0 items-baseline gap-2 text-(length:--font-13)">
          <strong v-if="preparations.error" class="truncate font-semibold">{{ preparations.error }}</strong>
          <template v-else-if="current">
            <strong class="truncate font-semibold">{{ current.label }}</strong>
            <span class="min-w-0 flex-1 truncate" :title="current.job.title">{{ current.job.title }}</span>
          </template>
        </div>
        <p v-if="summary" class="m-0 truncate text-xs text-(--color-muted) tabular-nums">{{ summary }}</p>
        <progress
          v-if="current && progressTotal" class="batch-progress" :aria-label="background ? '后台添加进度' : '任务准备进度'"
          :value="current.job.processed" :max="progressTotal"
        />
      </div>
    </div>
    <div class="hidden shrink-0 items-center gap-2 @xl:flex">
      <template v-if="native && canPause(native)">
        <UiButton size="compact" variant="secondary" :disabled="busy" @click="togglePause(native)">
          {{ native.status === 'paused' ? '继续添加' : '暂停添加' }}
        </UiButton>
        <UiButton
          size="compact" variant="ghost" :disabled="busy" :title="native.created ? '已加入队列的任务会继续下载' : undefined"
          @click="preparations.act(native.id, 'cancel')"
        >停止添加</UiButton>
      </template>
      <UiButton
        v-if="background?.status === 'running'" size="compact" variant="secondary" :disabled="stopping"
        @click="parse.stopPacedParsing(background.sourceId)"
      >{{ stopping ? '正在暂停…' : '暂停添加' }}</UiButton>
      <UiButton v-else-if="background?.status === 'stopped'" size="compact" variant="secondary" @click="resume()">继续添加</UiButton>
      <UiButton
        v-if="native?.created && ui.activeTab !== 'transfer'" size="compact" variant="secondary" @click="ui.setTab('transfer')"
      >查看队列</UiButton>
    </div>
    <UiButton size="compact" variant="secondary" class="shrink-0" @click="showDetails">
      查看详情<template v-if="batches.length > 1">（{{ batches.length }}）</template>
    </UiButton>
  </section>
  <UiDialog v-model="open" title="添加下载任务" workspace-icon="i-tabler-download">
    <div class="grid min-w-0 gap-3" :class="{ 'preparation-mobile': mobile }">
      <UiInlineNotice v-if="preparations.error" tone="danger" :detail="preparations.detail ?? undefined" action-label="刷新" @action="preparations.load()" @open-settings="open = false">
        {{ preparations.error }}
      </UiInlineNotice>
      <UiSelect
        v-if="current && batches.length > 1" label="选择准备批次" :options :model-value="current.id"
        @update:model-value="selectedId = $event"
      />
      <article v-if="current" :key="current.id" class="grid min-w-0 gap-3" :aria-label="current.job.title">
        <div class="grid min-w-0 gap-1">
          <strong v-if="batches.length === 1" class="line-clamp-2 text-sm font-medium wrap-anywhere" :title="current.job.title">{{ current.job.title }}</strong>
          <p class="m-0 text-xs text-pretty text-(--color-muted) tabular-nums">
            <template v-if="batches.length === 1">{{ current.label }} · </template>{{ summary }}
          </p>
        </div>
        <UiInlineNotice v-if="error" tone="danger" :detail="diagnostic" @open-settings="open = false">
          <strong v-if="background?.blockedTitle" :title="background.blockedTitle" class="mb-1 line-clamp-2 font-semibold">
            添加「{{ background.blockedTitle }}」时出错
          </strong>
          {{ error }}
        </UiInlineNotice>
        <div v-if="native?.status === 'awaiting_confirmation'" class="grid min-w-0 gap-2">
          <p class="m-0 text-(length:--font-13) font-medium">以下任务已存在，是否再下载一份？</p>
          <ul aria-label="重复任务" class="m-0 max-h-40 list-disc space-y-1 overflow-auto pl-5 text-sm">
            <li v-for="match in native.duplicates" :key="match.proposed_task_id">
              <span class="line-clamp-2 wrap-anywhere" :title="match.title">{{ match.title }}</span>
            </li>
          </ul>
        </div>
        <PreparationFailures
          v-if="failures.length" :failures :can-retry="canRetry && !busy"
          @retry="retry" @open-settings="open = false"
        />
        <p v-if="native?.status === 'completed' && !canRetry" class="m-0 text-xs text-(--color-muted)">
          请返回来源，重新选择未添加的视频。
        </p>
        <p v-else-if="(background && background.status !== 'running') || native?.status === 'completed'" class="m-0 text-xs text-(--color-muted)">
          关闭记录会清除本次添加进度，已加入队列的任务不受影响。
        </p>
      </article>
      <p v-else-if="!preparations.error" class="m-0 text-sm text-(--color-muted)">没有需要处理的下载</p>
    </div>
    <template v-if="current" #footer>
      <div class="flex w-full flex-wrap items-center justify-end gap-2" :class="{ 'preparation-mobile': mobile }">
        <template v-if="native">
          <UiButton v-if="native.status === 'awaiting_confirmation' || canPause(native)" size="compact" variant="ghost" :disabled="busy" @click="preparations.act(native.id, 'cancel')">停止添加</UiButton>
          <UiButton v-else size="compact" variant="secondary" :disabled="busy" @click="preparations.act(native.id, 'dismiss')">关闭记录</UiButton>
          <template v-if="native.status === 'awaiting_confirmation'">
            <UiButton size="compact" variant="secondary" :disabled="busy" @click="preparations.act(native.id, 'skip')">跳过重复项</UiButton>
            <UiButton size="compact" :disabled="busy" @click="preparations.act(native.id, 'create')">再下载一份</UiButton>
          </template>
          <UiButton v-if="canPause(native)" size="compact" :disabled="busy" @click="togglePause(native)">{{ native.status === 'paused' ? '继续添加' : '暂停添加' }}</UiButton>
        </template>
        <UiButton
          v-else-if="background?.status === 'running'" size="compact" :disabled="stopping"
          @click="parse.stopPacedParsing(background.sourceId)"
        >{{ stopping ? '正在暂停…' : '暂停添加' }}</UiButton>
        <template v-else-if="background">
          <UiButton size="compact" variant="ghost" class="mr-auto" @click="parse.backgroundJob = null">关闭记录</UiButton>
          <UiButton v-if="background.status === 'stopped' || background.status === 'failed'" size="compact" @click="resume()">继续添加</UiButton>
        </template>
        <UiButton
          v-if="canRetry && failures.length" size="compact" :variant="current.job.status === 'completed' ? 'primary' : 'secondary'"
          :disabled="busy" @click="retry()"
        >{{ failures.length > 1 ? '重试全部失败项' : '重试失败项' }}</UiButton>
      </div>
    </template>
  </UiDialog>
</template>

<style scoped>
.preparation-mobile {
  --height-input: 3rem;
}

.preparation-mobile :deep(.ui-button) {
  min-height: 3rem;
  height: auto;
}
</style>
