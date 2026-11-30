<script setup lang="ts">
defineProps<{ downloaded?: boolean }>();
</script>

<template>
  <UBadge v-if="downloaded" size="sm" color="success" variant="soft" class="downloaded-badge shrink-0 whitespace-nowrap">已下载</UBadge>
</template>

<style scoped>
.downloaded-badge {
  background-color: var(--color-success-soft);
  color: var(--color-success);
}
</style>
