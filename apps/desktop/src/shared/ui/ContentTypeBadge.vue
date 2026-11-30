<script setup lang="ts">
import type { ContentType } from '../utils/sourceMedia';
defineProps<{ type?: ContentType; cover?: boolean }>();
</script>
<template>
  <span v-if="type" class="content-type" :class="{ 'on-cover': cover, single: type === '单集' }">
    {{ type }}
  </span>
</template>
<style scoped>
.content-type {
  display: inline-flex;
  flex: none;
  align-items: center;
  border-radius: var(--radius-4);
  padding: 0.125rem 0.375rem;
  background: var(--color-accent-faint);
  color: var(--color-accent-strong);
  font-size: var(--font-11);
  font-weight: 500;
  line-height: 1rem;
  white-space: nowrap;
}

.single {
  background: var(--color-inset);
  color: var(--color-muted);
}

.on-cover {
  position: absolute;
  inset: 0.125rem auto auto 0.125rem;
  z-index: 1;
  background: rgb(20 21 24 / 80%);
  color: white;
  pointer-events: none;
}
</style>
