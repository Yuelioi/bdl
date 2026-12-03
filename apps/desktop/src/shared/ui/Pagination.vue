<script setup lang="ts">
import UiButton from './Button.vue';
import { isMobilePlatform } from '../platform/environment';
import { usePagination, type PaginationProps } from './usePagination';
const props = withDefaults(defineProps<PaginationProps>(), { itemsPerPage: 20, disabled: false, label: '分页' });
const desktop = !isMobilePlatform();
const emit = defineEmits<{ 'update:page': [page: number] }>();
const { pageCount, targetPage, validTarget, jump } = usePagination(props, (page) => emit('update:page', page));
</script>
<template>
  <nav class="ui-pagination" :class="{ 'desktop-pagination': desktop }" :aria-label="label">
    <UPagination
      class="page-buttons"
      :page
      :total
      :items-per-page="itemsPerPage"
      :disabled
      :sibling-count="1"
      show-edges
      size="xs"
      color="neutral"
      variant="ghost"
      active-color="primary"
      active-variant="soft"
      :ui="{ item: 'page-number', ellipsis: 'page-gap' }"
      @update:page="emit('update:page', $event)"
    />
    <form class="page-jump" @submit.prevent="jump">
      <UInput
        v-model="targetPage"
        class="page-jump-input"
        color="neutral"
        variant="outline"
        size="xs"
        :ui="{ base: 'h-7 min-h-7 rounded-s-full rounded-e-none px-1.5 py-1 text-center text-(length:--font-12)' }"
        type="text"
        inputmode="numeric"
        :aria-label="`${label}：跳转页码`"
        :title="`输入 1–${pageCount} 页，按回车跳转`"
        :disabled
      />
      <UiButton type="submit" size="compact" variant="secondary" :disabled="disabled || !validTarget">跳转</UiButton>
    </form>
  </nav>
</template>

<style scoped>
.ui-pagination,
.page-jump {
  display: flex;
  align-items: center;
  gap: var(--space-8);
}

.ui-pagination {
  flex-wrap: wrap;
}

.page-jump {
  gap: 0;
  color: var(--color-muted);
  font-size: var(--font-12);
}

.page-jump-input {
  width: 2.75rem;
}

.page-jump :deep(.ui-button) {
  margin-inline-start: -0.0625rem;
  border-start-start-radius: 0;
  border-end-start-radius: 0;
}

.page-buttons :deep(button) {
  min-width: 1.75rem;
  height: 1.75rem;
  justify-content: center;
  border-radius: var(--radius-action);
  background: transparent;
}

.desktop-pagination .page-buttons :deep(button) {
  border: 1px solid var(--workspace-edge);
  background: var(--color-surface);
}

.desktop-pagination .page-buttons :deep(button[aria-current='page']) {
  border-color: var(--color-accent);
  background: var(--color-accent-soft);
}

.page-buttons :deep(button:hover:not(:disabled, [aria-current='page'])) {
  background: var(--color-hover-surface);
}

.ui-pagination :deep([aria-current='page']) {
  color: var(--color-accent-strong);
  background: var(--color-accent-soft);
  font-weight: 650;
}

@container media-results (max-width: 39rem) {
  .desktop-pagination .page-buttons :deep(.page-number:not([aria-current='page'])),
  .desktop-pagination .page-buttons :deep(.page-gap) {
    display: none;
  }
}

@container media-results (max-width: 30rem) {
  .page-buttons :deep(.page-number:not([aria-current='page'])),
  .page-buttons :deep(.page-gap) {
    display: none;
  }
}
</style>
