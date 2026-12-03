<script setup lang="ts">
import { computed, ref } from 'vue';
import type { NormalizedSourceTree } from '../../api/dto';
import { originalTitle, contentType } from '../../utils/sourceMedia';
import ContentTypeBadge from '../../ui/ContentTypeBadge.vue';
import AuthorLabel from '../../ui/AuthorLabel.vue';
import UiDialog from '../../ui/Dialog.vue';
import { resultCountLabel, sourceKindLabels, sourcePartCount } from './parseResultTree';

const props = defineProps<{ source: NormalizedSourceTree; hideCount?: boolean }>();
const item = computed(() => props.source.groups.flatMap((group) => group.items)[0]);
const countLabel = computed(() =>
  props.source.source.kind === 'video'
    ? resultCountLabel(sourcePartCount(props.source))
    : resultCountLabel(props.source.source.total_count ?? props.source.source.loaded_count),
);
const detailsOpen = ref(false);
</script>
<template>
  <div class="source-summary-copy">
    <div class="flex min-w-0 items-center gap-2">
      <UButton
        variant="link"
        color="neutral"
        class="source-summary-title"
        aria-label="查看来源详情"
        :ui="{ label: 'line-clamp-2 whitespace-normal text-left' }"
        @click="detailsOpen = true"
      >
        <span class="source-summary-title-text">{{ originalTitle(source.source.title, contentType(source)) }}</span>
      </UButton>
    </div>
    <span class="source-summary-owner">
      <ContentTypeBadge :type="contentType(source)" />
      <AuthorLabel v-if="item?.owner_name" :name="item.owner_name" :avatar="item.owner_avatar_url" />
      <span v-else-if="!contentType(source)">{{ sourceKindLabels[source.source.kind] }}</span>
      <template v-if="!hideCount && contentType(source) !== '单集'">
        <span class="source-summary-count">{{ countLabel }}</span>
      </template>
    </span>
  </div>
  <UiDialog v-model="detailsOpen" title="来源详情" workspace-icon="i-tabler-link">
    <p class="source-detail-title">{{ originalTitle(source.source.title, contentType(source)) }}</p>
    <p v-if="item?.owner_name">{{ item.owner_name }}</p>
    <p class="source-detail-input">{{ source.source.input }}</p>
  </UiDialog>
</template>

<style scoped>
.source-summary-copy {
  display: grid;
  min-width: 0;
  gap: 0.375rem;
}

.source-summary-title {
  display: block;
  min-width: 0;
  overflow: hidden;
  color: var(--color-text-strong);
  padding: 0;
  text-align: left;
  font-size: var(--font-18);
  font-weight: 600;
  line-height: 1.5;
}

.source-summary-title-text {
  display: -webkit-box;
  -webkit-line-clamp: 2;
  -webkit-box-orient: vertical;
  overflow: hidden;
  white-space: normal;
}

.source-summary-owner {
  display: flex;
  align-items: center;
  gap: var(--space-8);
  overflow: hidden;
  color: var(--color-muted);
  text-overflow: ellipsis;
  white-space: nowrap;
  font-size: var(--font-12);
}

.source-detail-title,
.source-detail-input {
  overflow-wrap: anywhere;
}

@media (width <= 600px) {
  .source-summary-copy {
    gap: 0.25rem;
  }
}
</style>
