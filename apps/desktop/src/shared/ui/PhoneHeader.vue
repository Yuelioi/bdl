<script setup lang="ts">
import { computed, inject, onActivated, onDeactivated, ref } from 'vue';
import { phoneHeaderKey } from './phoneLayout';

const props = defineProps<{ inline?: boolean }>();
const phone = inject(phoneHeaderKey, ref(false));
// KeepAlive parks the page, but a teleported toolbar would stay in the header.
const active = ref(true);
const inHeader = computed(() => phone.value && active.value && !props.inline);
onActivated(() => { active.value = true; });
onDeactivated(() => { active.value = false; });
</script>

<template>
  <Teleport to="#mobile-header-tools" :disabled="!inHeader">
    <slot :in-header="inHeader" />
  </Teleport>
</template>
