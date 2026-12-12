<script setup lang="ts">
import { computed, ref, watch } from 'vue';
import UiButton from '../../ui/Button.vue';
import { extractBilibiliInputs } from '../../utils/bilibiliLinks';

const input = defineModel<string>('input', { required: true });
const props = defineProps<{ busy: boolean; stopping: boolean; previousTitle?: string }>();
const emit = defineEmits<{ submit: []; stop: []; paste: []; reopen: [] }>();
const inputHeading = ref<HTMLElement>();
defineExpose({ focus: (options?: { preventScroll?: boolean }) => inputHeading.value?.focus(options) });
const primaryLabel = computed(() => props.stopping && props.busy ? '正在停止…' : props.busy ? '停止解析' : '解析');
const submit = () => {
  if (!props.busy) emit('submit');
  else if (!props.stopping) emit('stop');
};
const multiline = ref(input.value.includes('\n'));
watch(input, (text) => {
  if (text.includes('\n')) multiline.value = true;
});
const paste = (event: ClipboardEvent) => {
  const text = event.clipboardData?.getData('text/plain') ?? '';
  if (!text.includes('\n')) return;
  event.preventDefault();
  const links = extractBilibiliInputs(text);
  input.value = links.length ? links.join('\n') : text;
  multiline.value = input.value.includes('\n');
};
</script>

<template>
  <section class="parse-entry-card workspace-surface">
    <header class="parse-entry-heading">
      <span class="entry-symbol" aria-hidden="true"><UIcon name="i-tabler-link" /></span>
      <h2 ref="inputHeading" tabindex="-1">解析链接</h2>
      <p>支持视频、合集、收藏夹、UP 主空间、番剧和课程。</p>
    </header>
    <form
      class="parse-source-input"
      @submit.prevent="submit"
      @keydown.ctrl.enter.prevent="submit"
    >
      <UTextarea
        v-if="multiline"
        v-model="input"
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
        v-model="input"
        class="source-input-control"
        type="text"
        aria-label="Bilibili 链接或 BV / AV"
        placeholder="链接或 BV / AV"
        icon="i-tabler-link"
        :disabled="busy"
        color="neutral"
        variant="outline"
        size="sm"
        @paste="paste"
      />
      <UiButton
        class="source-submit"
        type="submit"
        :disabled="busy && stopping"
        :aria-label="busy ? primaryLabel : '开始解析'"
      >
        <UIcon :name="busy ? 'i-tabler-player-stop' : 'i-tabler-arrow-right'" aria-hidden="true" />
        {{ primaryLabel }}
      </UiButton>
      <div class="source-input-actions">
        <UButton
          variant="ghost"
          color="neutral"
          icon="i-tabler-clipboard"
          size="xs"
          :disabled="busy"
          @click="emit('paste')"
        >粘贴链接</UButton>
        <UButton
          variant="ghost"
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
    </form>
    <footer v-if="previousTitle != null" class="previous-result">
      <UiButton variant="secondary" size="compact" :disabled="busy" @click="emit('reopen')">
        <UIcon name="i-tabler-history" aria-hidden="true" />查看上次结果
      </UiButton>
      <span class="truncate">{{ previousTitle }}</span>
    </footer>
  </section>
</template>

<style scoped>
.parse-entry-card {
  container: parse-entry / inline-size;
  flex: none;
  width: min(100%, 55.5rem);
  margin-inline: auto;
  overflow: hidden;
}

.parse-entry-heading {
  position: relative;
  display: grid;
  grid-template-columns: auto minmax(0, 1fr);
  align-content: center;
  align-items: center;
  column-gap: 1rem;
  min-height: 8rem;
  padding: 1.5rem clamp(1rem, 4%, 2rem);
  padding-inline-end: clamp(8rem, 25%, 13rem);
  border-bottom: 1px solid var(--workspace-edge);
  background: linear-gradient(110deg, var(--detail-surface), var(--color-accent-faint));
}

:root[data-theme='dark'] .parse-entry-heading {
  background:
    radial-gradient(ellipse 37% 170% at 86% 85%, rgb(126 143 222 / 29%), transparent),
    radial-gradient(ellipse 42% 180% at 6% 0%, rgb(255 86 148 / 15%), transparent),
    linear-gradient(110deg, #26222e, #20202c 52%, #28283a);
  box-shadow: inset 0 1px rgb(255 226 251 / 9%);
}

.parse-entry-heading::after {
  content: '';
  position: absolute;
  inset: 0.5rem clamp(0.75rem, 3%, 2rem) 0.5rem auto;
  width: clamp(6rem, 21%, 10.5rem);
  background: url('../../../assets/2233/home.webp') right center / contain no-repeat;
  pointer-events: none;
}

.entry-symbol {
  grid-row: 1 / 3;
  display: grid;
  place-items: center;
  width: 2.75rem;
  height: 2.75rem;
  border-radius: 0.875rem;
  color: var(--color-accent-strong);
  background: var(--color-accent-soft);
  font-size: 1.5rem;
}

:root[data-theme='dark'] .entry-symbol {
  background: rgb(255 126 178 / 15%);
  box-shadow: inset 0 0 0 1px rgb(255 177 207 / 19%), 0 4px 18px rgb(255 92 164 / 12%);
  color: #ffc0d8;
}

.previous-result {
  display: flex;
  align-items: center;
  gap: 0.75rem;
  margin: 0 clamp(1rem, 4%, 2rem);
  padding-block: 0.875rem;
  border-top: 1px solid var(--workspace-edge);
  color: var(--workspace-muted);
  font-size: var(--font-13);
}

@container parse-entry (max-width: 26rem) {
  .parse-entry-heading {
    min-height: 6.25rem;
    padding-block: 1rem;
    column-gap: 0.625rem;
    padding-inline-end: calc(28cqi + 1.5rem);
  }

  .parse-entry-heading::after {
    width: 28cqi;
  }

  .entry-symbol {
    grid-row: 1;
    width: 2.125rem;
    height: 2.125rem;
    border-radius: 0.75rem;
    font-size: 1.25rem;
  }

  .parse-entry-heading p {
    grid-column: 1 / -1;
  }
}

.parse-entry-heading h2,
.parse-entry-heading p {
  margin: 0;
}

.parse-entry-heading p {
  margin-top: 0.375rem;
  text-wrap: pretty;
  color: var(--workspace-muted);
  font-size: var(--font-13);
}

.parse-entry-heading h2 {
  font-size: 1.375rem;
  font-size: clamp(1.375rem, 3.5cqi, 1.75rem);
  font-weight: 650;
  line-height: 1.25;
}

.parse-entry-heading h2:focus {
  outline: none;
}

.parse-source-input {
  display: grid;
  grid-template-columns: minmax(0, 1fr) auto;
  align-items: start;
  padding: clamp(1rem, 4%, 2rem);
  gap: 1rem 0.625rem;
}

.source-input-control {
  min-width: 0;
}

.source-input-control :deep(:is(input, textarea)),
.source-submit {
  min-height: 2.875rem;
  border-radius: 0.8125rem;
  font-size: var(--font-14);
}

:root[data-theme='dark'] .source-input-control :deep(:is(input, textarea)) {
  background-color: var(--detail-canvas);
}

.source-submit {
  padding-inline: 1.125rem;
}

.source-input-actions {
  display: flex;
  flex-wrap: wrap;
  gap: 0.5rem;
  grid-column: 1 / -1;
}

.source-input-actions > button {
  min-height: 2rem;
  border: 1px solid var(--workspace-edge);
  border-radius: var(--radius-action);
  padding-inline: 0.75rem;
  background: var(--detail-surface);
  color: var(--workspace-muted);
}

.source-input-actions > button:hover {
  border-color: var(--color-accent);
  color: var(--color-accent-strong);
}

@media (pointer: coarse) {
  .source-input-actions > button,
  .previous-result > button {
    min-height: 2.75rem;
  }
}

@container parse-entry (max-width: 26rem) {
  .parse-source-input {
    gap: 0.75rem 0.5rem;
  }

  .source-submit {
    padding-inline: 0.75rem;
  }
}

@supports not (container-type: inline-size) {
  @media (width <= 28rem) {
    .parse-entry-heading {
      min-height: 6.25rem;
      padding: 1rem calc(28% + 1.5rem) 1rem 1rem;
      column-gap: 0.625rem;
    }

    .parse-entry-heading::after {
      width: 28%;
    }

    .entry-symbol {
      grid-row: 1;
      width: 2.125rem;
      height: 2.125rem;
      font-size: 1.25rem;
    }

    .parse-entry-heading p {
      grid-column: 1 / -1;
    }

    .source-submit {
      padding-inline: 0.75rem;
    }
  }
}

@media (orientation: landscape) and (height <= 500px) {
  .parse-entry-heading {
    min-height: 5.5rem;
    padding-block: 0.75rem;
    column-gap: 0.625rem;
  }

  .entry-symbol {
    width: 2rem;
    height: 2rem;
    border-radius: 0.625rem;
    font-size: 1.125rem;
  }

  .parse-entry-heading h2 {
    font-size: 1.125rem;
  }

  .parse-entry-heading p {
    margin-top: 0.25rem;
    font-size: var(--font-12);
  }

  .parse-source-input {
    gap: 0.625rem 0.5rem;
    padding-block: 0.875rem;
  }
}

@media (width <= 480px), (orientation: landscape) and (height <= 500px) {
  .parse-source-input .source-input-control :deep(input),
  .parse-source-input .source-submit {
    height: 2.25rem;
    min-height: 2.25rem;
    border-radius: 0.625rem;
    font-size: var(--font-13);
  }

  .parse-source-input .source-input-actions > button {
    min-height: 2rem;
    padding-inline: 0.625rem;
    font-size: var(--font-12);
  }
}
</style>
