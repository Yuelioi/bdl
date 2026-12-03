<template>
  <span class="enter-icon" aria-hidden="true">
    <UIcon name="i-tabler-corner-down-left" />
  </span>
</template>

<style scoped>
.enter-icon {
  display: grid;
  flex: none;
  place-items: center;
  width: 2rem;
  height: 2rem;
  border: 1px solid var(--workspace-edge);
  border-radius: 50%;
  background: var(--detail-surface);
  color: var(--workspace-muted);
}

.enter-icon .iconify {
  width: 1.0625rem;
  height: 1.0625rem;
}

:where(button:enabled:is(:hover, :focus-visible)) .enter-icon,
.enter-icon.clickable:hover {
  cursor: pointer;
  color: var(--color-accent-strong);
  border-color: var(--color-accent);
  background: var(--color-accent-faint);
}
</style>
