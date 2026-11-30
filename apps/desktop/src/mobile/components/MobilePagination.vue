<script setup lang="ts">
import { computed, nextTick, ref, watch } from 'vue';
import { usePagination, type PaginationProps } from '../../shared/ui/usePagination';
const props = withDefaults(defineProps<PaginationProps>(), { itemsPerPage: 20, disabled: false, label: '分页' });
const emit = defineEmits<{ 'update:page': [page: number] }>();
const { pageCount, targetPage, validTarget, jump } = usePagination(props, (page) => emit('update:page', page));
const editing = ref(false);
const field = ref<HTMLInputElement>();
const pages = computed(() => {
  const last = pageCount.value;
  const start = Math.max(1, Math.min(props.page - 1, last - 2));
  const numbers = [...new Set([1, start, start + 1, start + 2, last].filter((n) => n <= last))].sort((a, b) => a - b);
  const result: Array<number | string> = [];
  for (const [i, n] of numbers.entries()) {
    if (i && n - numbers[i - 1] > 1) result.push('gap-' + n);
    result.push(n);
  }
  return result;
});
async function edit() {
  editing.value = true;
  targetPage.value = String(props.page);
  await nextTick();
  field.value?.focus();
  field.value?.select();
}
function submit() {
  if (!validTarget.value) return;
  jump();
  editing.value = false;
}
watch(
  () => props.page,
  () => {
    editing.value = false;
  },
);
</script>
<template>
  <nav class="mobile-pagination" :aria-label="label">
    <button
      type="button"
      class="page-step"
      :disabled="disabled || page <= 1"
      aria-label="上一页"
      @click="emit('update:page', page - 1)"
    >
      <UIcon name="i-tabler-chevron-left" />
    </button>
    <form v-if="editing" class="page-jump" @submit.prevent="submit" @keydown.esc="editing = false">
      <input
        ref="field"
        v-model="targetPage"
        aria-label="目标页码"
        inputmode="numeric"
        enterkeyhint="go"
        :disabled="disabled"
      />
      <span>/ {{ pageCount }}</span>
      <button type="submit" :disabled="disabled || !validTarget">跳转</button>
      <button type="button" aria-label="取消跳页" @click="editing = false"><UIcon name="i-tabler-x" /></button>
    </form>
    <template v-else>
      <button
        v-for="entry in pages"
        :key="entry"
        type="button"
        class="page-step"
        :disabled="disabled"
        :aria-current="entry === page ? 'page' : undefined"
        :aria-label="typeof entry === 'number' ? `第 ${entry} 页` : '输入页码跳转'"
        @click="typeof entry === 'string' ? edit() : entry !== page && emit('update:page', entry)"
      >
        <span>{{ typeof entry === 'number' ? entry : '…' }}</span>
      </button>
    </template>
    <button
      type="button"
      class="page-step"
      :disabled="disabled || page >= pageCount"
      aria-label="下一页"
      @click="emit('update:page', page + 1)"
    >
      <UIcon name="i-tabler-chevron-right" />
    </button>
  </nav>
</template>
<style scoped>
.mobile-pagination,
.page-jump,
.page-step {
  display: flex;
  align-items: center;
  justify-content: center;
}

.mobile-pagination {
  min-width: 0;
  flex: 0 0 auto;
  width: 100%;
  font-size: var(--media-list-action-size, var(--font-13));
  font-variant-numeric: tabular-nums;
}

.page-step {
  min-width: 0;
  width: 2.625rem;
  height: 2.625rem;
  padding: 0;
}

.page-step span {
  min-width: 1.75rem;
  line-height: 1.75rem;
  border-radius: var(--radius-6);
}

.page-step[aria-current='page'] span {
  color: var(--color-accent-strong);
  background: var(--color-accent-faint);
  font-weight: 600;
}

.page-step:disabled {
  color: var(--color-dimmed);
}

.page-jump {
  gap: var(--space-8);
}

.page-jump input,
.page-jump button {
  border: 1px solid var(--color-border);
  border-radius: var(--radius-6);
  padding: var(--space-4) var(--space-8);
}

.page-jump input {
  width: 3.5rem;
  text-align: center;
}
</style>
