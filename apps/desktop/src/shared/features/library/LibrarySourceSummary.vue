<script setup lang="ts">
import { resultCountLabel } from '../parse/parseResultTree';
import { ref, watch } from 'vue';
import { originalTitle, type ContentType } from '../../utils/sourceMedia';
import ContentTypeBadge from '../../ui/ContentTypeBadge.vue';
import AuthorLabel from '../../ui/AuthorLabel.vue';
import type { LibraryContentSource } from '../../api/dto';
import { coverUrl } from '../../utils/coverUrl';
const props = defineProps<{ folder: LibraryContentSource; total: number | null; typeLabel?: ContentType; loading?: boolean }>();
const failed = ref(false);
watch(
  () => props.folder.cover_url,
  () => {
    failed.value = false;
  },
);
</script>
<template>
  <div class="library-source-summary">
    <span class="folder-artwork"
      ><img
        v-if="folder.cover_url && !failed"
        :src="coverUrl(folder.cover_url) ?? undefined"
        alt=""
        referrerpolicy="no-referrer"
        @error="failed = true" /><UIcon v-else name="i-tabler-folder" class="size-6" aria-hidden="true"
    /></span>
    <div class="folder-summary-copy">
      <h2 class="flex min-w-0 items-center gap-2" :title="originalTitle(folder.title, typeLabel)">
        <span class="folder-title-text">{{ originalTitle(folder.title, typeLabel) }}</span>
      </h2>
      <p v-if="typeLabel || folder.owner_name || loading || total != null">
        <ContentTypeBadge :type="typeLabel" />
        <AuthorLabel v-if="folder.owner_name" :name="folder.owner_name" :avatar="folder.owner_avatar_url" />
        <span v-if="loading || (typeLabel !== '单集' && total != null)" class="folder-count">{{ loading ? '正在加载…' : resultCountLabel(total!) }}</span>
      </p>
      <slot name="collection" />
    </div>
  </div>
</template>
<style scoped>
.library-source-summary {
  min-width: 0;
  display: flex;
  align-items: center;
  gap: 0.75rem;
}

.folder-artwork {
  width: 7rem;
  height: 3.9375rem;
  flex-shrink: 0;
  display: grid;
  grid-template: minmax(0, 1fr) / minmax(0, 1fr);
  place-items: center;
  border-radius: var(--radius-4);
  overflow: hidden;
  background: var(--color-inset);
  color: var(--color-muted);
}

.folder-artwork img {
  width: 100%;
  height: 100%;
  object-fit: contain;
}

.folder-summary-copy {
  min-width: 0;
  display: grid;
  gap: 0.375rem;
}

.folder-summary-copy h2 {
  display: flex;
  min-width: 0;
  margin: 0;
  font-size: var(--font-14);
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

@media (width <= 600px) {
  .folder-artwork {
    width: 4.5rem;
    height: 2.5rem;
  }
}
</style>
