<template>
  <button type="button" class="filter-tool-button refresh-button" aria-label="刷新" title="刷新">
    <UIcon name="i-tabler-refresh" aria-hidden="true" />
  </button>
</template>

<style scoped>
.filter-bar .filter-tools .refresh-button {
  width: var(--height-button);
  padding: 0;
  border-radius: 50%;
}

.filter-bar .filter-tools .refresh-button:disabled {
  opacity: 0.55;
  cursor: default;
}
</style>
