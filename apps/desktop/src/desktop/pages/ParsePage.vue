<script setup lang="ts">
import { computed, ref, watch } from 'vue';
import UiButton from '../../shared/ui/Button.vue';
import UiInlineNotice from '../../shared/ui/InlineNotice.vue';
import ParseSourceInput from '../../shared/features/parse/ParseSourceInput.vue';
import ParseDownloadPlanner from '../../shared/features/parse/ParseDownloadPlanner.vue';
import ParseBatchWorkspace from '../components/parse/ParseBatchWorkspace.vue';
import ParseResultWorkspace from '../components/parse/ParseResultWorkspace.vue';
import { useParsePage } from '../../shared/features/parse/useParsePage';
import { useUiStore } from '../../shared/stores/ui';
const {
  parse,
  inputMode,
  singleInput,
  createLoading,
  activeStage,
  submitInput,
  returnToInput, navigateVideo, navigationStack, lookupId,
  pasteSingleInput,
  pasteInput,
  downloadSelected,
  runNoticeAction,
} = useParsePage();
const ui = useUiStore();
const inputHeading = ref<HTMLElement>();
const resultNavigation = ref<HTMLElement>();
const backLabel = computed(() => parse.activeCollectionSection && !parse.sectionViews[parse.activeSourceId!]?.fromVideo ? '返回系列' : navigationStack.value.length ? '返回上一级' : '返回解析');
watch(activeStage, (stage) => {
  if (ui.activeTab !== 'parse') return;
  const destination = stage === 'content' ? resultNavigation.value : inputHeading.value;
  destination?.focus({ preventScroll: true });
}, { flush: 'post' });
</script>

<template>
  <section class="page-grid grid-cols-1">
    <section
      class="panel parse-panel min-h-0 overflow-hidden"
      :class="{ 'parse-panel-entry': activeStage !== 'content' }"
    >
      <small v-if="lookupId" role="status">正在解析…</small>
      <section v-if="activeStage !== 'content'" class="parse-entry-card workspace-surface">
        <header class="parse-entry-heading">
          <span class="entry-symbol" aria-hidden="true"><UIcon name="i-tabler-link" /></span>
          <div>
            <h2 ref="inputHeading" tabindex="-1">解析链接</h2>
            <p>支持视频、合集、收藏夹、UP 主空间、番剧和课程。</p>
          </div>
        </header>
        <ParseSourceInput
          v-model:mode="inputMode"
          v-model:input="parse.input"
          v-model:single-input="singleInput"
          :busy="createLoading"
          :stopping="Boolean(parse.pacedParsingStopRequestedBySource.__create__)"
          @stop="parse.stopPacedParsing('__create__')"
          @submit="submitInput"
          @paste="pasteInput"
          @single-paste="pasteSingleInput"
        />
        <footer v-if="parse.activeSource" class="previous-result">
          <UiButton variant="secondary" size="compact" :disabled="createLoading" @click="activeStage = 'content'">
            <UIcon name="i-tabler-history" aria-hidden="true" />查看上次结果
          </UiButton>
          <span class="truncate">{{ parse.activeSource.source.title }}</span>
        </footer>
      </section>
      <UiInlineNotice
        v-if="parse.notice"
        :tone="parse.notice.tone"
        :detail="parse.notice.detail"
        :action-label="parse.notice.actionLabel"
        @action="runNoticeAction"
        >{{ parse.notice.message }}</UiInlineNotice
      >
      <section v-if="activeStage === 'content'" ref="resultNavigation" tabindex="-1" aria-label="解析结果" class="parse-content-stage">
        <ParseBatchWorkspace v-if="parse.isBatch" embedded inline-download :back-label="backLabel" @back="returnToInput" @download="downloadSelected" />
        <ParseResultWorkspace v-else :back-label="backLabel" @back="returnToInput" @parse-video="navigateVideo" />
      </section>
      <ParseDownloadPlanner ref="download-planner" :inline="activeStage === 'content'" />
    </section>
  </section>
</template>

<style scoped>
.parse-panel {
  gap: 1rem;
  padding: 0;
  background: transparent;
}

.parse-panel-entry {
  width: min(100%, 56rem);
  margin-inline: auto;
  padding: clamp(0.25rem, 6vh, 3rem) 0.25rem 1rem;
  overflow-y: auto;
  container: parse-entry / inline-size;
}

.parse-entry-card {
  flex: none;
  overflow: hidden;
}

.parse-entry-heading {
  position: relative;
  display: flex;
  align-items: center;
  gap: 1rem;
  min-height: 8rem;
  padding: 1.5rem clamp(1rem, 4cqi, 2rem);
  padding-inline-end: clamp(8rem, 25cqi, 13rem);
  border-bottom: 1px solid var(--workspace-edge);
  background: linear-gradient(110deg, var(--detail-surface), var(--color-accent-faint));
}

.parse-entry-heading::after {
  content: '';
  position: absolute;
  inset: 0.5rem clamp(0.75rem, 3cqi, 2rem) 0.5rem auto;
  width: clamp(6rem, 21cqi, 10.5rem);
  background: url('../../assets/2233/home.webp') right center / contain no-repeat;
  pointer-events: none;
}

.entry-symbol {
  flex: none;
  display: grid;
  place-items: center;
  width: 2.75rem;
  height: 2.75rem;
  border-radius: 0.875rem;
  color: var(--color-accent-strong);
  background: var(--color-accent-soft);
  font-size: 1.5rem;
}

.previous-result {
  display: flex;
  align-items: center;
  gap: 0.75rem;
  margin: 0 clamp(1rem, 4cqi, 2rem);
  padding-block: 0.875rem;
  border-top: 1px solid var(--workspace-edge);
  color: var(--workspace-muted);
  font-size: var(--font-13);
}

@container parse-entry (max-width: 26rem) {
  .parse-entry-heading {
    min-height: 6.25rem;
    gap: 0.625rem;
    padding-inline-end: 6.25rem;
  }

  .parse-entry-heading::after {
    width: 4.75rem;
  }

  .entry-symbol {
    display: none;
  }
}

.parse-content-stage {
  display: flex;
  flex: 1;
  min-height: 0;
  flex-direction: column;
}

.parse-entry-heading h2,
.parse-entry-heading p {
  margin: 0;
}

.parse-entry-heading p {
  margin-top: 0.375rem;
  color: var(--workspace-muted);
  font-size: var(--font-13);
}

.parse-entry-heading h2 {
  font-size: clamp(1.375rem, 3.5cqi, 1.75rem);
  font-weight: 650;
  line-height: 1.25;
}

.parse-content-stage:focus,
.parse-entry-heading h2:focus {
  outline: none;
}
</style>
