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
const backLabel = computed(() => parse.activeCollectionSection ? '返回系列' : navigationStack.value.length ? '返回上一级' : '返回解析');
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
      <template v-if="activeStage !== 'content'">
        <header class="parse-entry-heading">
          <div class="parse-entry-heading-row">
            <h2 ref="inputHeading" tabindex="-1">解析链接</h2>
            <UiButton
              v-if="parse.activeSource"
              variant="secondary"
              size="compact"
              :disabled="createLoading"
              @click="activeStage = 'content'"
            >
              查看上次结果
              <UIcon name="i-tabler-arrow-right" class="size-4" aria-hidden="true" />
            </UiButton>
          </div>
          <p>支持视频、合集、收藏夹、UP 主空间、番剧和课程。</p>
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
      </template>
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
}

.page-grid:has(.source-detail-layout),
.parse-panel:has(.source-detail-layout) {
  background: var(--detail-canvas);
}

.parse-panel-entry {
  width: min(100%, 44rem);
  margin-inline: auto;
  padding-top: clamp(1rem, 10vh, 5rem);
  overflow-y: auto;
}

.parse-entry-heading {
  display: grid;
  gap: var(--space-4);
}

.parse-entry-heading-row {
  display: flex;
  flex-wrap: wrap;
  align-items: center;
  justify-content: space-between;
  gap: var(--space-8);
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

.parse-content-stage:focus,
.parse-entry-heading h2:focus {
  outline: none;
}

.parse-entry-heading p {
  color: var(--color-muted);
  font-size: var(--font-13);
}
</style>
