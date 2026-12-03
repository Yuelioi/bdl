<script setup lang="ts">
import { computed, ref, watch } from 'vue';
import type { LibraryCategory } from '../api/dto';
import type { ContentType } from '../utils/sourceMedia';
import { artworkCoverUrl } from '../utils/coverUrl';
import { formatDuration } from '../utils/duration';
const props = defineProps<{
  src?: string | null;
  illustration?: LibraryCategory | ContentType;
  sleeve?: 'cover' | 'corner';
  duration?: number | null;
  showFallbackIcon?: boolean;
  fallbackIcon?: string;
  expired?: boolean;
}>();
const failed = ref(false);
const imageUrl = computed(() => artworkCoverUrl(props.src));
const coverState = computed(() => {
  if (props.expired) return 'expired';
  if (props.illustration === 'created_favorite' && (!imageUrl.value || failed.value)) return 'favorite';
  return props.sleeve && !imageUrl.value ? 'missing' : undefined;
});
const coverLabel = computed(() => props.expired ? '已失效' : '暂无封面');
watch(imageUrl, () => { failed.value = false; });
</script>
<template>
  <span
    class="media-artwork"
    :data-sleeve="sleeve"
    :data-illustration="coverState === 'expired' ? undefined : illustration"
    :data-cover-state="coverState"
    :class="{ 'sleeve-placeholder': !coverState && sleeve && failed }"
  >
    <span v-if="coverState === 'favorite'" class="favorite-jacket" role="img" aria-label="2233 收藏夹封面" />
    <span v-else-if="coverState" class="artwork-status" role="img" :aria-label="coverLabel">
      <span class="artwork-status-icon">
        <UIcon :name="expired ? 'i-tabler-link-off' : 'i-tabler-photo'" aria-hidden="true" />
      </span>
      <span aria-hidden="true">{{ coverLabel }}</span>
    </span>
    <img
      v-else-if="imageUrl && !failed"
      referrerpolicy="no-referrer"
      :src="imageUrl"
      alt=""
      loading="lazy"
      @error="failed = true"
    />
    <UIcon v-else-if="showFallbackIcon !== false" :name="fallbackIcon || 'i-tabler-video'" class="artwork-fallback" aria-hidden="true" />
    <span
      v-if="illustration && sleeve && (sleeve === 'cover' || !coverState) && !expired"
      class="printed-sleeve" aria-hidden="true"
    />
    <slot />
    <span v-if="duration != null && duration > 0" class="artwork-duration">{{ formatDuration(duration) }}</span>
  </span>
</template>
<style scoped>
.media-artwork {
  position: relative;
  display: grid;
  place-items: center;
  overflow: hidden;
  background: var(--mobile-artwork, var(--color-inset));
  border-radius: 0.25rem;
  flex-shrink: 0;
}

img {
  width: 100%;
  height: 100%;
  object-fit: cover;
}

[data-illustration='created_favorite'] {
  --illustration: url('../../assets/2233/favorite.webp');
}

[data-illustration='collected_favorite'] {
  --illustration: url('../../assets/2233/subscription.webp');
}

[data-illustration='watch_later'] {
  --illustration: url('../../assets/2233/watchlater.webp');
}

[data-illustration='history'] {
  --illustration: url('../../assets/2233/history.webp');
}

[data-illustration='系列'] {
  --illustration: url('../../assets/2233/series.webp');
}

[data-illustration='合集'] {
  --illustration: url('../../assets/2233/collection.webp');
}

[data-illustration='单集'] {
  --illustration: url('../../assets/2233/single.webp');
}

[data-sleeve] {
  --sleeve-paper: url('../../assets/2233-sleeve.webp');

  grid-template: minmax(0, 1fr) / minmax(0, 1fr);
}

.printed-sleeve {
  --cut: polygon(0 100%, 100% 14%, 100% 100%);

  position: absolute;
  z-index: 1;
  right: 0;
  bottom: 0;
  width: 66%;
  aspect-ratio: 416 / 262;
  clip-path: var(--cut);
  background: #f399ac;
  pointer-events: none;
}

.printed-sleeve::before {
  content: '';
  position: absolute;
  inset: 0;

  /* Sample the unprinted lower-left paper, leaving a fine cut edge above it. */
  background: var(--sleeve-paper) 7.5% 95% / 500% auto no-repeat;
  clip-path: var(--cut);
  transform: translateY(0.65px);
}

.printed-sleeve::after {
  content: '';
  position: absolute;
  inset: auto 2.5% 0 auto;
  width: 57%;
  height: 55%;
  background: var(--illustration) right bottom / contain no-repeat;
  filter: grayscale(1) contrast(1.55) drop-shadow(0 0 0.55px white);
  mix-blend-mode: screen;
  opacity: 0.94;
}

[data-sleeve='cover'] {
  isolation: isolate;
  overflow: visible;
}

[data-sleeve='cover'] img {
  z-index: 1;
  border-radius: inherit;
}

[data-sleeve='cover']::before,
[data-sleeve='cover'] .printed-sleeve {
  position: absolute;
  inset: auto -1.85% -2px -1.5%;
  width: auto;
  aspect-ratio: 416 / 262;
  max-height: 55%;
  pointer-events: none;
}

[data-sleeve='cover'][data-illustration]::before {
  content: '';
  background: var(--sleeve-paper) center / 100% 100% no-repeat;
  filter: drop-shadow(0 2px 2px rgb(66 16 31 / 24%));
}

[data-sleeve='cover'] .printed-sleeve {
  --cut: polygon(0 67%, 3.9% 73%, 97.3% 11.1%, 100% 8%, 100% 100%, 0 100%);

  z-index: 2;
  mask: var(--sleeve-paper) center / 100% 100% no-repeat;
}

.media-artwork.sleeve-placeholder {
  color: var(--color-accent-strong);
  background-color: var(--color-accent-faint);
  background-image:
    repeating-radial-gradient(circle at 110% -30%, transparent 0 9px, color-mix(in srgb, var(--color-accent) 17%, transparent) 10px, transparent 11px 19px),
    linear-gradient(145deg, var(--color-accent-faint) 8%, var(--color-accent-soft));
}

.artwork-fallback {
  width: 1.75rem;
  height: 1.75rem;
  color: var(--color-muted);
}

.favorite-jacket {
  position: absolute;
  inset: 0;
  padding: 5%;
  background:
    var(--illustration) center / contain no-repeat content-box,
    linear-gradient(135deg, #f4f9ff, #d4e5f9);
}

[data-cover-state='expired'] {
  background:
    radial-gradient(circle at center, transparent 42%, var(--color-inset) 96%),
    repeating-linear-gradient(135deg, var(--color-inset) 0 0.375rem, var(--color-surface) 0.375rem 0.4375rem);
  color: var(--color-muted);
}

[data-cover-state='missing'] {
  background:
    repeating-radial-gradient(circle at 110% -30%, transparent 0 8px, color-mix(in srgb, var(--color-accent) 20%, transparent) 9px, transparent 10px 17px),
    linear-gradient(145deg, var(--color-accent-faint), var(--color-accent-soft));
  color: var(--color-accent-strong);
}

.artwork-status {
  display: grid;
  justify-items: center;
  align-content: center;
  gap: 0.25rem;
  font-size: var(--font-11);
  font-weight: 500;
  line-height: 1.125;
  white-space: nowrap;
}

.artwork-status-icon {
  display: grid;
  width: 1.5rem;
  height: 1.5rem;
  place-items: center;
  border: 1px solid color-mix(in srgb, currentcolor 25%, transparent);
  border-radius: 50%;
  background: var(--color-surface);
  font-size: 0.875rem;
}

.sleeve-placeholder > .artwork-fallback {
  place-self: start;
  margin: 12%;
  color: var(--color-accent-strong);
}

.artwork-duration {
  position: absolute;
  z-index: 1;
  right: 0.1875rem;
  bottom: 0.1875rem;
  padding: 0.0625rem 0.25rem;
  border-radius: 0.1875rem;
  background: rgb(0 0 0 / 52%);
  color: white;
  font-size: var(--mobile-font-micro, var(--font-12));
  line-height: 1.25;
  font-variant-numeric: tabular-nums;
}
</style>
