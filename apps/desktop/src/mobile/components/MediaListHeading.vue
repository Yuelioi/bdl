<script setup lang="ts">
defineProps<{ title: string; backLabel?: string; managing?: boolean; canManage?: boolean; disabled?: boolean }>();
const emit = defineEmits<{ back: []; manage: [] }>();
</script>
<template>
  <header class="media-list-heading">
    <div class="heading-left">
      <button v-if="backLabel" type="button" :aria-label="backLabel" @click="emit('back')">
        <UIcon name="i-tabler-chevron-left" />
      </button>
      <slot v-else name="leading" />
    </div>
    <h2 :title="title">
      <slot name="title">{{ title }}</slot>
    </h2>
    <button
      v-if="canManage"
      class="manage"
      type="button"
      :disabled="disabled"
      :aria-pressed="!!managing"
      @click="emit('manage')"
    >
      {{ managing ? '取消管理' : '管理' }}
    </button>
  </header>
</template>
<style scoped>
.media-list-heading {
  display: grid;
  grid-template-columns: minmax(3.75rem, 1fr) minmax(0, auto) minmax(3.75rem, 1fr);
  align-items: center;
  flex: none;
  min-height: 2.65rem;
}

h2 {
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
  text-align: center;
  font-size: var(--media-list-heading-size, var(--font-16));
  font-weight: 550;
  color: var(--color-text-strong);
}

h2 :deep(button) {
  max-width: 100%;
  font: inherit;
  color: inherit;
}

button {
  min-height: 2.5rem;
  color: var(--color-text);
}

.heading-left button {
  display: grid;
  place-items: center;
  min-width: 2.25rem;
  font-size: 1.2rem;
}

.manage {
  justify-self: end;
  padding-inline: 0.25rem;
  font-size: var(--media-list-action-size, var(--font-13));
}
</style>
