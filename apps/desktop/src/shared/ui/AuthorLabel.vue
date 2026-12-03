<script setup lang="ts">
import { coverUrl } from '../utils/coverUrl';

defineProps<{ name: string; avatar?: string | null; large?: boolean }>();
</script>

<template>
  <span class="author-label" :title="name">
    <UAvatar
      referrerpolicy="no-referrer"
      loading="lazy"
      :src="coverUrl(avatar) ?? undefined"
      alt=""
      icon="i-tabler-user"
      :size="large ? 'xs' : '3xs'"
      class="shrink-0 rounded-full"
      :class="large ? 'size-6' : 'size-[1.125rem]'"
      aria-hidden="true"
    />
    <span class="truncate">{{ name }}</span>
  </span>
</template>

<style scoped>
.author-label {
  display: inline-flex;
  align-items: center;
  gap: var(--space-4);
  min-width: 0;
  max-width: 100%;
  vertical-align: middle;
}
</style>
