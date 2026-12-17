<script setup lang="ts">
import type { MediaKind } from '../../api/dto';
import SelectionMark from '../../ui/SelectionMark.vue';
import type { StreamRow } from './mediaStreams';

const selected = defineModel<StreamRow | null>({ required: true });
defineProps<{ kind: MediaKind; rows: StreamRow[]; disabled: boolean }>();
</script>

<template>
  <section class="stream-group" :class="kind" :aria-label="kind === 'video' ? '视频流' : '音频流'">
    <h3>
      <UIcon :name="kind === 'video' ? 'i-tabler-video' : 'i-tabler-headphones'" aria-hidden="true" />
      {{ kind === 'video' ? '视频流' : '音频流' }}
      <span>{{ rows.length }}</span>
    </h3>
    <p v-if="!rows.length" class="empty">{{ kind === 'video' ? '未找到视频流' : '未找到音频流' }}</p>
    <template v-else>
      <div aria-hidden="true" class="columns labels">
        <span>{{ kind === 'video' ? '画质' : '音质' }}</span>
        <span v-if="kind === 'video'">分辨率 / 帧率</span>
        <span>编码</span><span>码率</span><span>ID</span><span>大小</span>
      </div>
      <button
        v-for="(row, index) in rows"
        :key="index"
        type="button"
        class="columns stream"
        :disabled="disabled || !row.format.selectable"
        :aria-pressed="selected === row"
        @click="selected = selected === row ? null : row"
      >
        <SelectionMark :checked="selected === row" />
        <span class="quality">{{ row.name }}<small v-if="row.format.preferred">当前设置</small></span>
        <span v-if="kind === 'video'" class="picture">{{ row.picture }}</span>
        <span class="stats">
          <span class="codec">{{ row.codec }}</span>
          <span class="rate">{{ row.rate }}</span>
          <span class="number"><span>ID </span>{{ row.format.key.quality }}</span>
        </span>
        <span class="size">{{ row.sizeText }}</span>
      </button>
    </template>
  </section>
</template>

<style scoped>
.stream-group {
  min-width: 0;
  font-size: var(--font-13);
  font-variant-numeric: tabular-nums;
}

h3 {
  display: flex;
  align-items: center;
  gap: var(--space-6);
  color: var(--color-text-strong);
  font-size: var(--font-14);
  font-weight: 600;
  margin-bottom: var(--space-6);
}

h3 .iconify {
  font-size: var(--font-16);
}

h3 span,
.empty,
.labels,
.number {
  color: var(--color-muted);
  font-weight: 400;
}

.columns {
  width: 100%;
  display: grid;
  grid-template-columns: 1.25rem minmax(10rem, 1fr) minmax(11rem, 1.25fr) 4rem 5.75rem 3.5rem 5.5rem;
  gap: var(--space-8);
  align-items: center;
  padding: var(--space-8) var(--space-10);
  text-align: start;
}

.audio .columns {
  grid-template-columns: 1.25rem minmax(10rem, 1fr) 4rem 5.75rem 3.5rem 5.5rem;
}

.labels {
  font-size: var(--font-12);
}

.labels::before {
  content: '';
}

.stats {
  display: contents;
}

.labels > :last-child,
.size {
  text-align: end;
}

.stream {
  border-block-start: 1px solid var(--workspace-edge);
  min-height: 2.625rem;
  cursor: pointer;
}

.stream:hover:where(:enabled) {
  background: var(--workspace-highlight);
}

.stream[aria-pressed='true'] {
  background: var(--color-accent-faint);
}

.stream:disabled {
  cursor: default;
  opacity: 0.65;
}

.quality {
  display: flex;
  align-items: center;
  flex-wrap: wrap;
  gap: var(--space-6);
  font-weight: 500;
}

small {
  color: var(--color-muted);
  font-size: var(--font-12);
  font-weight: 400;
}

.stream[aria-pressed='true'] small {
  color: var(--color-accent-strong);
}

.number span {
  display: none;
}

@media (width < 52rem) {
  .labels {
    display: none;
  }

  .stream,
  .audio .stream {
    grid-template-columns: 1.25rem minmax(0, 1fr) auto;
    grid-template-areas:
      'mark quality size'
      'mark picture picture'
      'mark stats stats';
    gap: var(--space-4) var(--space-8);
    padding-inline: var(--space-6);
  }

  .selection-mark {
    grid-area: mark;
  }

  .quality {
    grid-area: quality;
  }

  .size {
    grid-area: size;
  }

  .picture {
    grid-area: picture;
  }

  .codec,
  .rate,
  .number,
  .picture {
    font-size: var(--font-12);
    color: var(--color-muted);
  }

  .stats {
    grid-area: stats;
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: var(--space-8);
  }

  .number {
    margin-inline-start: auto;
  }

  .number span {
    display: inline;
  }
}
</style>
