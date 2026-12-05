<script setup lang="ts">
import { ref } from 'vue';
import LibraryWorkspace from '../../shared/features/library/LibraryWorkspace.vue';
import { usePhoneLayout } from '../../shared/ui/phoneLayout';
import { useMobileBack } from '../../mobile/app/useMobileBack';

const phone = usePhoneLayout();
const workspace = ref<InstanceType<typeof LibraryWorkspace>>();
useMobileBack('library', () => workspace.value?.back() ?? false);
</script>

<template>
  <LibraryWorkspace
    ref="workspace"
    :phone="phone"
  />
</template>
