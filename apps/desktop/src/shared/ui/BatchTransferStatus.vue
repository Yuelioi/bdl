<script setup lang="ts">
import { computed, ref } from 'vue';
import { isPausable } from '../features/transfer/transferQueries';
import { useQueueStore } from '../stores/queue';
import UiButton from './Button.vue';

const props = defineProps<{ ids: string[]; title?: string }>();
const queue = useQueueStore();
const updating = ref(false);
const tasks = computed(() => {
  const ids = new Set(props.ids);
  return queue.tasks.filter((task) => ids.has(task.id));
});
const completed = computed(() => tasks.value.filter((task) => task.status === 'completed').length);
const failed = computed(() => tasks.value.filter((task) => task.status === 'failed').length);
const paused = computed(() => tasks.value.filter((task) => task.status === 'paused'));
const pausable = computed(() => tasks.value.filter((task) => isPausable(task.status)));
const percent = computed(() =>
  tasks.value.length
    ? Math.round(tasks.value.reduce((sum, t) => sum + queue.taskProgress(t), 0) / tasks.value.length)
    : 0,
);
async function toggleTransfer() {
  if (updating.value) return;
  updating.value = true;
  try {
    if (pausable.value.length) await queue.bulkPause(pausable.value.map((task) => task.id));
    else if (paused.value.length) await queue.bulkResume(paused.value.map((task) => task.id));
  } finally {
    updating.value = false;
  }
}
</script>
<template>
  <div class="flex min-w-0 flex-1 flex-wrap items-center gap-3" aria-label="本批下载">
    <div class="min-w-0 flex-1 text-xs">
      <strong v-if="title" class="block truncate" :title="title">{{ title }}</strong>
      <span v-if="tasks.length" class="tabular-nums"
        >{{ ids.length > 1 ? '本批平均进度' : '下载进度' }} {{ percent }}% · 已完成 {{ completed }} / {{ tasks.length }} 项<template v-if="paused.length">
          · 已暂停 {{ paused.length }} 项</template
        ><template v-if="failed"> · 失败 {{ failed }} 项</template></span
      >
      <span v-else>已加入队列 {{ ids.length }} 项</span>
      <progress v-if="tasks.length" class="batch-progress" aria-label="本批下载进度" :value="percent" max="100" />
    </div>
    <UiButton
      v-if="pausable.length || paused.length"
      variant="secondary"
      size="compact"
      :disabled="updating"
      @click="toggleTransfer"
    >
      <UIcon :name="pausable.length ? 'i-tabler-player-pause' : 'i-tabler-download'" aria-hidden="true" />{{
        pausable.length ? '暂停下载' : '继续下载'
      }}
    </UiButton>
  </div>
</template>
