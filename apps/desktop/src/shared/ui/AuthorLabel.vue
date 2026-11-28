<script setup lang="ts">
import { coverUrl } from '../utils/coverUrl';

defineProps<{ name: string; avatar?: string | null }>();
</script>

<template>
  <span class="author-label" :title="name">
    <UAvatar
      referrerpolicy="no-referrer"
      loading="lazy"
      :src="coverUrl(avatar) ?? undefined"
      alt=""
      icon="i-tabler-user"
      size="3xs"
      class="size-[1.125rem] shrink-0 rounded-full"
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
