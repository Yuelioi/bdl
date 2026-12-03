<script lang="ts">
export interface DetailHeading {
  title: string;
  cover?: string | null;
  url?: string;
  owner: { name: string; avatar?: string | null } | null;
  metadata: string;
  type?: string;
}
</script>
<script setup lang="ts">
import { openExternalUrl } from '../../api/tauri';
import { useUiStore } from '../../stores/ui';
import AuthorLabel from '../../ui/AuthorLabel.vue';
import MediaFactBadge from '../../ui/MediaFactBadge.vue';

const props = defineProps<{ heading: DetailHeading; compact?: boolean }>();
const ui = useUiStore();
async function openSource() {
  if (!props.heading.url) return;
  try {
    await openExternalUrl(props.heading.url);
  } catch (error) {
    ui.pushToast(error instanceof Error ? error.message : String(error), 'danger');
  }
}
</script>
<template>
  <header class="detail-source-copy" :class="{ compact }">
    <h2>
      <a v-if="heading.url" :href="heading.url" title="在 B 站打开" @click.prevent="openSource">
        {{ heading.title }}<UIcon name="i-tabler-external-link" class="origin-icon" aria-hidden="true" />
      </a>
      <template v-else>{{ heading.title }}</template>
    </h2>
    <div v-if="heading.owner || heading.metadata || $slots.default" class="source-byline">
      <AuthorLabel v-if="heading.owner" :name="heading.owner.name" :avatar="heading.owner.avatar" :large="!compact" />
      <MediaFactBadge v-if="heading.metadata" :kind="heading.type === '单集' ? 'duration' : 'count'" :value="heading.metadata" />
      <slot />
    </div>
  </header>
</template>
<style scoped>
.detail-source-copy {
  display: grid;
  align-content: center;
  justify-items: start;
  gap: var(--space-8);
  padding: var(--space-12) var(--space-16);
  min-width: 0;
}

.detail-source-copy:not(.compact) {
  gap: var(--space-12);
  padding: var(--space-16) 1.25rem;
  color: var(--workspace-muted);
}

.source-byline {
  display: flex;
  flex-wrap: wrap;
  align-items: center;
  gap: var(--space-6) var(--space-16);
  max-width: 100%;
  font-size: var(--font-13);
}

.detail-source-copy h2 {
  color: var(--color-text-strong);
  font-size: clamp(var(--font-18), 1.65vw, var(--font-22));
  line-height: 1.35;
  font-weight: 600;
  margin: 0;
  overflow-wrap: anywhere;
}

.detail-source-copy a {
  color: var(--color-text-strong);
  text-decoration: none;
  text-underline-offset: 0.18em;
}

.compact a,
.detail-source-copy a:is(:hover, :focus-visible) {
  text-decoration: underline;
  text-decoration-color: var(--color-dimmed);
  text-decoration-thickness: 1px;
}

.detail-source-copy a:is(:hover, :focus-visible) {
  color: var(--color-accent-strong);
  text-decoration-color: var(--color-accent-strong);
}

.detail-source-copy a:focus-visible {
  outline: 2px solid var(--color-accent-strong);
  outline-offset: 3px;
}

.origin-icon {
  display: inline-block;
  vertical-align: -0.08em;
  width: 0.8em;
  height: 0.8em;
  margin-inline-start: 0.25em;
  color: var(--color-muted);
}

.compact .source-byline {
  display: grid;
  justify-items: start;
  gap: var(--space-8);
}

.compact h2 {
  font-size: var(--font-16);
}
</style>
