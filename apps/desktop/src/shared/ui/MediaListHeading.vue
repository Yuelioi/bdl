<script setup lang="ts">
withDefaults(defineProps<{ title?: string; icon?: string }>(), {
  title: '视频列表',
  icon: 'i-tabler-list-details',
});
</script>

<template>
  <header class="detail-list-heading">
    <h3><UIcon :name="icon" aria-hidden="true" />{{ title }}</h3>
    <div class="list-tools"><slot /></div>
  </header>
</template>

<style scoped>
.list-tools {
  display: flex;
  flex-wrap: wrap;
  align-items: center;
  justify-content: flex-end;
  gap: var(--space-8);
}
</style>
