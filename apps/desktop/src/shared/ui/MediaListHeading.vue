<script setup lang="ts">
import type { MediaListScope } from '../stores/ui';
import MediaListViewSwitch from './MediaListViewSwitch.vue';

withDefaults(defineProps<{ title?: string; icon?: string; viewScope?: MediaListScope }>(), {
  title: '视频列表',
  icon: 'i-tabler-list-details',
});
</script>

<template>
  <header class="detail-list-heading">
    <h3><UIcon :name="icon" aria-hidden="true" />{{ title }}</h3>
    <div class="list-tools">
      <MediaListViewSwitch v-if="viewScope" :scope="viewScope" />
      <slot />
    </div>
  </header>
</template>

<style scoped>
.detail-list-heading {
  container: media-heading / inline-size;
}

.detail-list-heading h3 {
  flex: none;
}

.list-tools {
  display: flex;
  flex-wrap: wrap;
  align-items: center;
  justify-content: flex-end;
  gap: var(--space-8);
}

@container media-heading (max-width: 21rem) {
  .list-tools {
    gap: var(--space-4);
  }
}

@container media-heading (max-width: 18rem) {
  h3 .iconify {
    display: none;
  }
}
</style>
