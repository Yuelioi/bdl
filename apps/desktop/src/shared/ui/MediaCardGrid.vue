<script setup lang="ts">
import { computed, nextTick, onBeforeUnmount, onMounted, ref, watch } from 'vue';
import { useShortLandscape } from './phoneLayout';
import { calculateVirtualWindow, LARGE_LIST_VIRTUALIZATION_THRESHOLD } from '../utils/virtualWindow';

const props = defineProps<{ label: string; count?: number; compact?: boolean; extraLine?: boolean; list?: boolean }>();
const emit = defineEmits<{ range: [start: number, end: number] }>();
const viewport = ref<HTMLElement>();
const width = ref(0);
const height = ref(600);
const offset = ref(0);
// Keep the virtual scroll offsets in CSS pixels while sizing cards in the app's rem scale.
const rem = ref(16);
const shortLandscape = useShortLandscape();
const gap = computed(() => (props.list ? 0 : shortLandscape.value ? 0.1875 : props.compact ? 0.25 : 0.5) * rem.value);
const columns = computed(() => {
  if (props.list) return 1;
  const available = width.value / rem.value;
  if (available >= (shortLandscape.value ? 46 : 63)) return 3;
  return available >= (shortLandscape.value ? 22 : props.compact ? 27 : 34) ? 2 : 1;
});
const cardHeight = computed(() => {
  if (props.list) return (props.extraLine ? 3.25 : 2.75) * rem.value;
  if (props.compact && !shortLandscape.value) {
    const minimum = props.extraLine ? 4.625 : 3.375;
    const sixRows = (height.value - 5 * gap.value) / 6;
    return Math.floor(Math.max(minimum * rem.value, Math.min(5.25 * rem.value, sixRows)));
  }
  const [normal, extra, maximum] = shortLandscape.value ? [2.625, 3.625, 3.875] : [5, 6.875, 7];
  const minimum = (props.extraLine ? extra : normal) * rem.value;
  const available = height.value + gap.value;
  const fullRows = Math.max(1, Math.floor(available / (minimum + gap.value)));
  return Math.floor(Math.min(maximum * rem.value, Math.max(minimum, available / fullRows - gap.value)));
});
const stride = computed(() => cardHeight.value + gap.value);
watch([() => props.list, columns, stride], async ([list, nextColumns, nextStride], [previousList, previousColumns, previousStride]) => {
  if (list === previousList || !viewport.value) return;
  const first = Math.floor(viewport.value.scrollTop / previousStride) * previousColumns;
  await nextTick();
  if (!viewport.value) return;
  viewport.value.scrollTop = Math.floor(first / nextColumns) * nextStride;
  offset.value = viewport.value.scrollTop;
});
const rows = computed(() => Math.ceil((props.count ?? 0) / columns.value));
const visible = computed(() =>
  calculateVirtualWindow(
    rows.value,
    offset.value,
    height.value,
    stride.value,
    Math.ceil(LARGE_LIST_VIRTUALIZATION_THRESHOLD / columns.value),
    4,
  ),
);
watch(
  () => [visible.value.start * columns.value, Math.min(props.count ?? 0, visible.value.end * columns.value)] as const,
  ([start, end]) => emit('range', start, end),
  { immediate: true },
);
let observer: ResizeObserver;
onMounted(() => {
  observer = new ResizeObserver(([entry]) => {
    if (!entry?.contentRect.width) return;
    rem.value = Number.parseFloat(getComputedStyle(document.documentElement).fontSize);
    width.value = entry.contentRect.width;
    height.value = entry.contentRect.height;
  });
  observer.observe(viewport.value!);
});
onBeforeUnmount(() => observer.disconnect());
</script>

<template>
  <div
    ref="viewport"
    class="media-grid-scroll workspace-scroll"
    :class="{ 'compact-grid': compact && !list, 'text-list': list }"
    role="list"
    :aria-label="label"
    @scroll="offset = viewport!.scrollTop"
  >
    <div
      class="media-card-grid"
      :style="{
        gridTemplateColumns: 'repeat(' + columns + ', minmax(0, 1fr))',
        '--media-row-height': cardHeight + 'px',
        gridAutoRows: 'var(--media-row-height)',
        gap: gap + 'px',
        paddingTop: visible.offset + 'px',
        paddingBottom: (rows - visible.end) * stride + 'px',
      }"
    >
      <slot />
    </div>
  </div>
</template>

<style scoped>
.media-grid-scroll {
  min-height: 0;
  min-width: 0;
  flex: 1 1 auto;
  padding: var(--space-12);
}

.detail-list-heading + .media-grid-scroll {
  padding-top: 0;
}

.media-grid-scroll.compact-grid {
  padding: 0.25rem 0.375rem;
  scrollbar-gutter: auto;
}

.media-grid-scroll.text-list {
  padding-block: 0 0.25rem;
}

.media-card-grid {
  display: grid;
  align-content: start;
}
</style>
