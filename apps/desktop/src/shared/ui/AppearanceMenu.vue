<script setup lang="ts">
import { computed } from 'vue';

import { themeOptions, useThemeStore } from '../stores/theme';

const theme = useThemeStore();
const items = computed(() => [
  [
    ...themeOptions.map((item) => ({
      type: 'checkbox' as const,
      label: item.label,
      icon: item.icon,
      checked: theme.preference === item.value,
      onUpdateChecked: (checked: boolean) => {
        if (checked) theme.setPreference(item.value);
      },
    })),
  ],
]);
</script>

<template>
  <UDropdownMenu
    :items="items"
    :content="{ align: 'end', sideOffset: 6, collisionPadding: 12 }"
    :ui="{ content: 'min-w-36' }"
  >
    <slot :preference-label="theme.preferenceLabel" />
  </UDropdownMenu>
</template>
