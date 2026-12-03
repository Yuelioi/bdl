<script setup lang="ts">
const facts = {
  quality: { label: '分辨率', icon: 'i-tabler-device-desktop' },
  duration: { label: '时长', icon: 'i-tabler-clock' },
  size: { label: '文件大小', icon: 'i-tabler-file' },
  count: { label: '视频数', icon: 'i-tabler-stack-2' },
} as const;
defineProps<{ kind: keyof typeof facts; value: string }>();
</script>
<template>
  <span
    class="media-fact-badge" :data-kind="kind" :title="facts[kind].label + ' · ' + value" :aria-label="facts[kind].label + ' ' + value">
    <UIcon :name="facts[kind].icon" aria-hidden="true" /><span>{{ value }}</span>
  </span>
</template>
<style scoped>
.media-fact-badge {
  --fact-ink: var(--color-muted);

  display: inline-flex;
  align-items: center;
  flex: 0 1 auto;
  min-width: 0;
  max-width: 100%;
  height: 1.25rem;
  gap: 0.25rem;
  padding: 0 0.4375rem;
  border: 1px solid color-mix(in srgb, var(--fact-ink) 20%, transparent);
  border-radius: 999px;
  background: color-mix(in srgb, var(--fact-ink) 6%, var(--detail-surface));
  color: var(--fact-ink);
  font-size: var(--font-11);
  font-weight: 500;
  line-height: 1;
  font-variant-numeric: tabular-nums;
  white-space: nowrap;
}

.media-fact-badge[data-kind='quality'],
.media-fact-badge[data-kind='count'] {
  --fact-ink: var(--color-accent-strong);
}

.media-fact-badge[data-kind='size'] {
  --fact-ink: var(--color-success);
}

.media-fact-badge > .iconify {
  flex: none;
  width: 0.8125rem;
  height: 0.8125rem;
}

.media-fact-badge > span:last-child {
  overflow: hidden;
  text-overflow: ellipsis;
}
</style>
