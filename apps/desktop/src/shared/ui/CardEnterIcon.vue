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
  border-radius: 50%;
  color: var(--workspace-muted);
}

.enter-icon .iconify {
  width: var(--enter-icon-size, 0.875rem);
  height: var(--enter-icon-size, 0.875rem);
}

:where(button:enabled:is(:hover, :focus-visible)) .enter-icon,
.enter-icon.clickable:hover {
  cursor: pointer;
  color: var(--color-accent-strong);
  background: var(--color-accent-faint);
}
</style>
