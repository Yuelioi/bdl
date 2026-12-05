<script setup lang="ts">
defineProps<{ count: number }>();
</script>

<template>
  <span v-if="count > 0" class="transfer-count">{{ count > 99 ? '99+' : count }}</span>
</template>

<style scoped>
.transfer-count {
  display: inline-grid;
  place-items: center;
  flex: none;
  box-sizing: border-box;
  min-width: var(--badge-size, 1.25rem);
  height: var(--badge-size, 1.25rem);
  padding-inline: 0.25rem;
  border-radius: var(--radius-action);
  background: var(--brand-pink);
  color: white;
  font-size: var(--badge-font, var(--font-12));
  font-weight: 700;
  line-height: 1;
  font-variant-numeric: tabular-nums;
}
</style>
