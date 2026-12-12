<script setup lang="ts">
import { computed, inject, onActivated, onDeactivated, ref } from 'vue';
import { useUiStore, type AppTab } from '../stores/ui';
import { phoneHeaderKey } from './phoneLayout';

const props = defineProps<{ tab?: AppTab }>();
const ui = useUiStore();
const phone = inject(phoneHeaderKey, ref(false));
// KeepAlive deactivates the page before its leave transition finishes.
// Hide the returned tools during that interval so they don't reflow the page.
const active = ref(true);
const placement = computed(() => {
  if (!phone.value || !props.tab) return 'inline';
  // Rotation can mount a new toolbar inside an already deactivated page.
  return active.value && ui.activeTab === props.tab ? 'header' : 'hidden';
});
onActivated(() => { active.value = true; });
onDeactivated(() => { active.value = false; });
</script>

<template>
  <Teleport to="#mobile-header-tools" :disabled="placement !== 'header'">
    <slot :in-header="placement === 'header'" :visible="placement !== 'hidden'" />
  </Teleport>
</template>
