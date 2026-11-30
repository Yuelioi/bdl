<script setup lang="ts">
import { computed } from 'vue';

const props = defineProps<{
  title: string;
  url?: string | null;
  disabled?: boolean;
  action: string;
}>();
const emit = defineEmits<{ activate: []; parse: [url: string] }>();
function activate() {
  if (props.disabled) return;
  if (props.url) emit('parse', props.url);
  else emit('activate');
}
function clickCard(event: MouseEvent) {
  if (event.target instanceof Element && !event.target.closest('button, input, a, label, [role="checkbox"]')) activate();
}
const trigger = computed(() => ({
  'aria-label': `${props.url ? '进入' : props.action} ${props.title}`,
  onClick: activate,
}));
</script>

<template>
  <article @click="clickCard">
    <slot :trigger="trigger" />
  </article>
</template>
