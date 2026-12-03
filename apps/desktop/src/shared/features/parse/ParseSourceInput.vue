<script setup lang="ts">
import { computed, ref, watch } from 'vue';
import UiButton from '../../ui/Button.vue';
import { extractBilibiliInputs } from '../../utils/bilibiliLinks';

const mode = defineModel<'single' | 'batch'>('mode', { required: true });
const input = defineModel<string>('input', { required: true });
const singleInput = defineModel<string>('singleInput', { required: true });
const props = defineProps<{ busy: boolean; stopping: boolean; mobile?: boolean }>();
const emit = defineEmits<{ submit: []; stop: []; paste: []; singlePaste: [event: ClipboardEvent] }>();
const primaryLabel = computed(() => props.stopping && props.busy ? '正在停止…' : props.busy ? '停止解析' : '解析');
const submit = () => {
  if (!props.busy) emit('submit');
  else if (!props.stopping) emit('stop');
};
const modeOptions = [
  { label: '视频及所属合集', value: 'batch' },
  { label: '仅当前视频', value: 'single' },
] as const;
const multiline = ref(input.value.includes('\n'));
const value = computed({
  get: () => (mode.value === 'single' ? singleInput.value : input.value),
  set: (text: string) => {
    if (mode.value === 'single') singleInput.value = text;
    else input.value = text;
  },
});
watch(input, (text) => {
  if (text.includes('\n')) multiline.value = true;
});
const paste = (event: ClipboardEvent) => {
  if (mode.value === 'single') {
    event.preventDefault();
    emit('singlePaste', event);
    return;
  }
  const text = event.clipboardData?.getData('text/plain') ?? '';
  if (!text.includes('\n')) return;
  event.preventDefault();
  const links = extractBilibiliInputs(text);
  input.value = links.length ? links.join('\n') : text;
  multiline.value = input.value.includes('\n');
};
</script>

<template>
  <form
    class="parse-source-input"
    :class="{ 'is-mobile': mobile }"
    @submit.prevent="submit"
    @keydown.ctrl.enter.prevent="submit"
  >
    <UTextarea
      v-if="mode === 'batch' && multiline"
      v-model="value"
      class="source-input-control"
      aria-label="Bilibili 链接或 BV / AV"
      placeholder="每行一个视频链接或 BV / AV，合集或系列请单独解析"
      :rows="3"
      :disabled="busy"
      color="neutral"
      variant="outline"
      size="sm"
      :ui="{ base: 'max-h-40 resize-y text-(length:--font-13)' }"
      @paste="paste"
    />
    <UInput
      v-else
      v-model="value"
      class="source-input-control"
      type="text"
      :aria-label="mode === 'single' ? '视频链接或 BV / AV' : 'Bilibili 链接或 BV / AV'"
      :placeholder="mobile ? 'Bilibili 链接或 BV / AV' : '粘贴 Bilibili 链接 / BV / AV'"
      icon="i-tabler-link"
      :disabled="busy"
      color="neutral"
      variant="outline"
      size="sm"
      :ui="{ base: mobile ? 'min-h-12 text-(length:--font-14)' : 'min-h-[2.125rem] text-(length:--font-13)' }"
      @paste="paste"
    />
    <div class="source-input-tools">
      <div class="source-range">
        <USelect
          v-model="mode"
          :items="modeOptions"
          value-key="value"
          label-key="label"
          :disabled="busy"
          aria-label="解析范围"
          color="neutral"
          variant="outline"
          size="xs"
          :portal="true"
          :content="{ position: 'popper', align: 'start', sideOffset: 4, collisionPadding: 12 }"
          :ui="{
            base: mobile ? 'min-h-11 text-(length:--font-13)' : 'min-h-7 text-(length:--font-12)',
            content: 'z-50',
            item: 'text-(length:--font-12)',
          }"
        />
      </div>
      <div class="source-input-actions">
        <UButton
          :variant="mobile ? 'outline' : 'ghost'"
          color="neutral"
          icon="i-tabler-clipboard"
          :aria-label="mobile ? '粘贴链接' : undefined"
          size="xs"
          :disabled="busy"
          @click="emit('paste')"
        >{{ mobile ? '粘贴' : '粘贴链接' }}</UButton>
        <UButton
          v-if="mode === 'batch'"
          :variant="mobile ? 'outline' : 'ghost'"
          color="neutral"
          icon="i-tabler-align-left"
          size="xs"
          :disabled="busy"
          :aria-expanded="multiline"
          @click="multiline = !multiline"
        >
          {{ multiline ? '收起输入' : '多行输入' }}
        </UButton>
      </div>
    </div>
    <UiButton
      class="source-submit"
      :size="mobile ? 'compact' : 'default'"
      type="submit"
      :disabled="busy && stopping"
      :aria-label="busy ? primaryLabel : '开始解析'"
    >
      <UIcon v-if="!mobile" :name="busy ? 'i-tabler-player-stop' : 'i-tabler-arrow-right'" aria-hidden="true" />
      {{ primaryLabel }}
    </UiButton>
  </form>
</template>

<style scoped>
.parse-source-input {
  display: grid;
  grid-template-columns: minmax(0, 1fr) auto;
  align-items: center;
  flex-shrink: 0;
  gap: 0.375rem var(--space-8);
  min-width: 0;
}

.source-input-control {
  grid-column: 1;
  grid-row: 1;
  min-width: 0;
}

.source-submit {
  grid-column: 2;
  grid-row: 1;
  min-width: 4.5rem;
  min-height: var(--height-input);
  border-radius: var(--radius-6);
  padding-inline: 1rem;
  font-weight: 500;
}

.source-input-tools,
.source-range,
.source-input-actions {
  display: flex;
  align-items: center;
  gap: 0.5rem;
  min-width: 0;
}

.source-input-tools {
  grid-column: 1 / -1;
  justify-content: flex-start;
  flex-wrap: wrap;
}

.source-range {
  color: var(--color-muted);
  font-size: var(--font-12);
}

.parse-source-input.is-mobile {
  row-gap: var(--space-6);
}

.is-mobile .source-input-control {
  grid-column: 1 / -1;
}

.is-mobile .source-submit {
  grid-area: 2 / 2;
  min-height: 2rem;
  height: auto;
  padding-inline: var(--space-12);
}

.is-mobile .source-input-tools {
  grid-area: 2 / 1;
}

.is-mobile .source-input-actions {
  flex-wrap: wrap;
  gap: var(--space-6);
}

.is-mobile .source-input-actions > button {
  min-height: 2rem;
  border: 1px solid var(--color-border-strong);
  border-radius: var(--radius-6);
  background: var(--color-surface);
  padding-inline: var(--space-8);
  font-size: var(--font-12);
}

.parse-source-input:not(.is-mobile) {
  align-items: start;
  padding: clamp(1rem, 4cqi, 2rem);
  gap: 1rem 0.625rem;
}

.parse-source-input:not(.is-mobile) .source-input-control :deep(:is(input, textarea)),
.parse-source-input:not(.is-mobile) .source-submit {
  min-height: 2.875rem;
  border-radius: 0.8125rem;
  font-size: var(--font-14);
}

.parse-source-input:not(.is-mobile) .source-submit {
  padding-inline: 1.125rem;
}

.parse-source-input:not(.is-mobile) .source-range :deep([role='combobox']),
.parse-source-input:not(.is-mobile) .source-input-actions > button {
  min-height: 2rem;
  border: 1px solid var(--workspace-edge);
  border-radius: 999px;
  padding-inline: 0.75rem;
  background: var(--detail-surface);
  color: var(--workspace-muted);
}

.parse-source-input:not(.is-mobile) .source-input-actions > button:hover {
  border-color: var(--color-accent);
  color: var(--color-accent-strong);
}

.parse-source-input:not(.is-mobile) .source-range :deep([role='combobox']) {
  padding-inline-end: 1.875rem;
}

@container parse-entry (max-width: 30rem) {
  .parse-source-input:not(.is-mobile) {
    grid-template-columns: minmax(0, 1fr);
    gap: 0.75rem;
  }

  .source-input-tools,
  .source-submit {
    grid-column: 1;
    grid-row: auto;
  }
}
</style>
