<script setup lang="ts">
defineProps<{ title?: string; icon?: string; framed?: boolean }>();
</script>
<template>
  <section class="settings-card" :class="{ 'is-framed': framed }" :aria-label="title">
    <div v-if="title" class="settings-card-heading">
      <UIcon v-if="icon" :name="icon" class="size-4 shrink-0 text-muted" aria-hidden="true" />
      <h3 class="settings-card-title">{{ title }}</h3>
      <slot name="title-actions" />
    </div>
    <slot />
  </section>
</template>
<style scoped>
.settings-card {
  min-width: 0;
  display: grid;
  align-content: start;
  gap: 1rem;
  border: 0;
  border-bottom: 1px solid var(--color-border);
  border-radius: 0;
  background: transparent;
  padding: 0 0 1rem;
  box-shadow: none;
}

.settings-card:last-child {
  border-bottom: 0;
}

.workspace-canvas .settings-card:where(:not(.settings-card .settings-card, .disclosure-card .settings-card)),
.settings-card.is-framed {
  gap: var(--space-12);
  padding: var(--space-16);
}

.settings-card.is-framed {
  border: 1px solid var(--detail-edge);
  border-radius: var(--radius-8);
  background: var(--detail-surface);
}

.settings-card-heading {
  display: flex;
  align-items: center;
  gap: var(--space-4);
}

.is-framed > .settings-card-heading {
  min-height: 2.5rem;
  gap: var(--space-8);
  margin: calc(-1 * var(--space-16)) calc(-1 * var(--space-16)) 0;
  padding: var(--space-8) var(--space-16);
  border-bottom: 1px solid var(--detail-edge);
  border-radius: var(--radius-8) var(--radius-8) 0 0;
  background: var(--detail-tint);
}

.workspace-canvas .settings-card-heading {
  min-height: 1.5rem;
  gap: var(--space-8);
  margin: 0;
  padding: 0;
  border: 0;
  background: transparent;
}

.workspace-canvas .disclosure-card .settings-card,
.workspace-canvas .disclosure-card .settings-card .settings-card-heading {
  min-height: 0;
  margin: 0;
  border: 0;
  padding: 0;
  background: transparent;
  box-shadow: none;
}

.workspace-canvas .disclosure-card .settings-card .settings-card-heading {
  padding-bottom: var(--space-6);
}

.workspace-canvas .settings-card-heading > .iconify {
  width: 1.125rem;
  height: 1.125rem;
  color: var(--color-accent-strong);
}

.settings-card-title {
  margin: 0;
  color: var(--color-text-strong);
  font-size: var(--font-14);
  font-weight: 600;
  line-height: 1.5;
}

</style>
