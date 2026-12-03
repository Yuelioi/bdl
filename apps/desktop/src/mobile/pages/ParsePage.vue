<script setup lang="ts">
import UiInlineNotice from '../../shared/ui/InlineNotice.vue';
import UiButton from '../../shared/ui/Button.vue';
import ParseSourceInput from '../../shared/features/parse/ParseSourceInput.vue';
import ParseDownloadPlanner from '../../shared/features/parse/ParseDownloadPlanner.vue';
import ParseBatchWorkspace from '../components/parse/ParseBatchWorkspace.vue';
import ParseResultWorkspace from '../components/parse/ParseResultWorkspace.vue';
import { useParsePage } from '../../shared/features/parse/useParsePage';
import { useMobileBack } from '../app/useMobileBack';
const {
  parse,
  inputMode,
  singleInput,
  createLoading,
  activeStage,
  submitInput, pasteSingleInput,
  returnToInput, navigateVideo, navigationStack, lookupId,
  pasteInput,
  downloadSelected,
  runNoticeAction,
} = useParsePage();

useMobileBack('parse', () => {
  if (activeStage.value !== 'content') return false;
  returnToInput();
  return true;
});
</script>

<template>
  <section class="mobile-page mobile-parse-page" :class="{ 'parse-entry': activeStage !== 'content' }">
    <small v-if="lookupId" role="status">正在解析…</small>
    <header v-if="activeStage === 'content' && parse.isBatch" class="mobile-detail-heading">
      <UButton
        variant="ghost"
        color="neutral"
        class="mobile-icon-button parse-back-button"
        aria-label="返回解析首页"
        @click="returnToInput"
      >
        <UIcon name="i-tabler-arrow-left" />
      </UButton>
      <div class="mobile-detail-copy"><h2>{{ parse.isBatch ? '批量解析结果' : '解析结果' }}</h2></div>
    </header>
    <template v-else-if="activeStage !== 'content'">
      <div class="parse-entry-intro">
        <header class="mobile-page-heading parse-entry-heading">
          <h2>解析链接</h2>
          <UiButton
            v-if="parse.activeSource"
            class="parse-results-button"
            variant="ghost"
            :disabled="createLoading"
            @click="activeStage = 'content'"
          >查看结果</UiButton>
        </header>
        <p class="parse-entry-hint">支持视频、合集、收藏夹、UP 主空间、番剧和课程。</p>
      </div>
      <ParseSourceInput
        v-model:mode="inputMode"
        v-model:input="parse.input"
        v-model:single-input="singleInput"
        :busy="createLoading"
        :stopping="Boolean(parse.pacedParsingStopRequestedBySource.__create__)"
        @stop="parse.stopPacedParsing('__create__')"
        mobile
        @submit="submitInput"
        @single-paste="pasteSingleInput"
        @paste="pasteInput"
      />
    </template>
    <UiInlineNotice
      v-if="parse.notice"
      :tone="parse.notice.tone"
      :detail="parse.notice.detail"
      :action-label="parse.notice.actionLabel"
      @action="runNoticeAction"
      >{{ parse.notice.message }}</UiInlineNotice
    >
    <template v-if="activeStage === 'content'">
      <ParseBatchWorkspace v-if="parse.isBatch" embedded inline-download @download="downloadSelected" />
      <ParseResultWorkspace v-else ref="download-planner" :source="parse.activeSource ?? null" :back-label="navigationStack.length ? '返回上一级' : '返回解析首页'" @back="returnToInput" @parse-video="navigateVideo" />
    </template>
    <ParseDownloadPlanner v-if="activeStage !== 'content' || parse.isBatch" ref="download-planner" :inline="activeStage === 'content'" />
  </section>
</template>

<style scoped>
.mobile-parse-page {
  gap: var(--space-12);
  padding: var(--space-12) var(--space-16) var(--space-8);
  overflow: hidden;
}

.mobile-parse-page:has(.phone-detail) {
  background: var(--detail-canvas);
}

.mobile-parse-page.parse-entry {
  overflow-y: auto;
}

.parse-entry-intro {
  position: relative;
  flex: none;
  padding-inline-end: clamp(5rem, 24vw, 8rem);
}

.parse-entry-intro::after {
  content: '';
  position: absolute;
  inset: 0 0 0 auto;
  width: clamp(4.5rem, 21vw, 7rem);
  background: url('../../assets/2233/home.webp') right center / contain no-repeat;
  pointer-events: none;
}

.parse-entry-heading {
  min-height: 2.75rem;
}

.parse-results-button {
  min-height: 2.75rem;
}

.parse-back-button {
  flex-basis: 2.75rem;
  width: 2.75rem;
  height: 2.75rem;
}

.parse-entry-hint {
  margin: 0 0 var(--space-4);
  color: var(--color-muted);
  font-size: var(--font-13);
  line-height: 1.6;
}

@media (orientation: landscape) and (height <= 480px) {
  .mobile-parse-page {
    gap: var(--space-6);
    padding: var(--space-8) var(--space-12);
  }

  .parse-back-button {
    flex-basis: 2.25rem;
    width: 2.25rem;
    height: 2.25rem;
  }
}
</style>
