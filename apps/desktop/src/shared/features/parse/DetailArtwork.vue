<script setup lang="ts">
import MediaArtwork from '../../ui/MediaArtwork.vue';
import type { ContentType } from '../../utils/sourceMedia';

defineProps<{ src?: string | null; type: ContentType; sleeve: 'corner' | 'cover' }>();
</script>

<template>
  <MediaArtwork :src="src" :sleeve="sleeve" :illustration="type" :fallback-icon="type === '单集' ? 'i-tabler-video' : 'i-tabler-folders'">
    <span class="sleeve-type">{{ type }}</span>
  </MediaArtwork>
</template>

<style scoped>
.sleeve-type {
  position: absolute;
  z-index: 2;
  top: 5%;
  left: 5%;
  background: rgb(18 20 26 / 90%);
  color: white;
  padding: 1px 5px;
  border-radius: 3px;
  font-size: var(--font-11);
}
</style>
