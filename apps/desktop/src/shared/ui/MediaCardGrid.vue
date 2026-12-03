<script setup lang="ts">
import { computed, onBeforeUnmount, onMounted, ref, watch } from 'vue';
import { calculateVirtualWindow, LARGE_LIST_VIRTUALIZATION_THRESHOLD } from '../utils/virtualWindow';

const props = defineProps<{ label: string; count?: number }>();
const emit = defineEmits<{ range: [start: number, end: number] }>();
const viewport = ref<HTMLElement>();
const width = ref(0);
const height = ref(600);
const offset = ref(0);
const gap = 12;
const columns = computed(() => (width.value >= 760 ? 2 : 1));
const cardWidth = computed(() => (width.value - gap * (columns.value - 1)) / columns.value);
const cardHeight = computed(() => Math.round(Math.min(134, Math.max(110, cardWidth.value * 0.21 + 18))));
const stride = computed(() => cardHeight.value + gap);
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
    role="list"
    :aria-label="label"
    @scroll="offset = viewport!.scrollTop"
  >
    <div
      class="media-card-grid"
      :style="{
        gridTemplateColumns: 'repeat(' + columns + ', minmax(0, 1fr))',
        gridAutoRows: cardHeight + 'px',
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

.media-card-grid {
  display: grid;
  align-content: start;
}
</style>
