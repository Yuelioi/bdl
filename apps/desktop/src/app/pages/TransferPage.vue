<script setup lang="ts">
import { ref } from 'vue';
import TransferWorkspace from '../../shared/features/transfer/TransferWorkspace.vue';
import { usePhoneLayout } from '../../shared/ui/phoneLayout';
import { useMobileBack } from '../../mobile/app/useMobileBack';

const phone = usePhoneLayout();
const workspace = ref<InstanceType<typeof TransferWorkspace>>();
useMobileBack('transfer', () => workspace.value?.back() ?? false);
</script>

<template>
  <TransferWorkspace ref="workspace" :phone="phone" />
</template>
