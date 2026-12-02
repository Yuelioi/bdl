<script setup lang="ts">
import UiButton from '../../ui/Button.vue';
defineProps<{ batch: { total: number; processed: number; paused: boolean } }>();
defineEmits<{ toggle: [] }>();
</script>
<template>
  <div class="flex min-w-0 items-center gap-3" aria-label="批量添加视频">
    <div class="min-w-0 flex-1 text-xs tabular-nums" role="status">
      {{ batch.paused ? '已暂停' : '正在添加' }} · 已处理 {{ batch.processed }} / {{ batch.total }} 项
      <progress class="batch-progress" aria-label="批量添加进度" :value="batch.processed" :max="batch.total" />
    </div>
    <UiButton size="compact" variant="secondary" @click="$emit('toggle')">
      <UIcon :name="batch.paused ? 'i-tabler-player-play' : 'i-tabler-player-pause'" aria-hidden="true" />
      {{ batch.paused ? '继续添加' : '暂停添加' }}
    </UiButton>
  </div>
</template>
