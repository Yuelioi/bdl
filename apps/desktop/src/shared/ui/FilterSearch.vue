<script setup lang="ts">
import { nextTick, ref } from 'vue';

const query = defineModel<string>({ required: true });
defineProps<{ label: string }>();
const open = ref(Boolean(query.value));
const input = ref<HTMLInputElement>();
const trigger = ref<HTMLButtonElement>();

defineExpose({
  close() {
    if (!open.value) return false;
    void toggle();
    return true;
  },
});

async function toggle() {
  open.value = !open.value;
  if (!open.value) query.value = '';
  await nextTick();
  (open.value ? input.value : trigger.value)?.focus();
}
</script>
<template>
  <div v-if="open" class="filter-search-box">
    <UIcon name="i-tabler-search" aria-hidden="true" />
    <input ref="input" v-model="query" type="search" :aria-label="label" placeholder="搜索" @keydown.esc.stop.prevent="toggle" />
    <button type="button" aria-label="关闭搜索" title="关闭搜索" @click="toggle"><UIcon name="i-tabler-x" /></button>
  </div>
  <button v-else ref="trigger" type="button" class="filter-tool-button" :aria-label="label" title="搜索" aria-expanded="false" @click="toggle">
    <UIcon name="i-tabler-search" aria-hidden="true" /><span class="filter-tool-label">搜索</span>
  </button>
</template>
<style scoped>
.filter-search-box {
  display: flex;
  align-items: center;
  gap: var(--space-6);
  width: min(14rem, 100%);
  min-width: 0;
  height: var(--height-button);
  padding-inline: var(--space-8) var(--space-4);
  border: 1px solid var(--color-border);
  border-radius: var(--radius-6);
  color: var(--color-muted);
  background: var(--detail-surface);
}

.filter-search-box:focus-within {
  border-color: var(--color-focus-outline);
}

.filter-search-box input {
  flex: 1;
  min-width: 0;
  outline: 0;
  font-size: var(--font-13);
  color: var(--color-text);
}

.filter-search-box input::-webkit-search-cancel-button {
  appearance: none;
}

.filter-search-box button {
  display: grid;
  place-items: center;
  width: 1.75rem;
  height: 1.75rem;
  cursor: pointer;
}
</style>
