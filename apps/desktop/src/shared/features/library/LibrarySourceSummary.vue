<script setup lang="ts">
import { resultCountLabel } from '../parse/parseResultTree';
import AuthorLabel from '../../ui/AuthorLabel.vue';
import type { LibraryContentSource } from '../../api/dto';
defineProps<{ folder: LibraryContentSource; total?: number | null }>();
</script>
<template>
  <div class="folder-summary-copy">
    <h2 class="folder-title-text" :title="folder.title">{{ folder.title }}</h2>
    <p v-if="folder.owner_name || total != null">
      <AuthorLabel v-if="folder.owner_name" :name="folder.owner_name" :avatar="folder.owner_avatar_url" />
      <span v-if="total != null" class="folder-count">{{ resultCountLabel(total) }}</span>
    </p>
  </div>
</template>
<style scoped>
.folder-summary-copy {
  min-width: 0;
  display: grid;
  gap: 0.375rem;
}

.folder-summary-copy h2 {
  min-width: 0;
  margin: 0;
  font-size: var(--font-18);
  color: var(--color-text-strong);
  font-weight: 600;
}

.folder-title-text {
  min-width: 0;
  line-height: 1.5;
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}

.folder-count {
  flex-shrink: 0;
}

.folder-summary-copy p {
  display: flex;
  align-items: center;
  gap: var(--space-8);
  margin: 0;
  color: var(--color-muted);
  font-size: var(--font-12);
}
</style>
