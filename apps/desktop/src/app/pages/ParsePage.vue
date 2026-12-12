<script setup lang="ts">
import { computed, ref, watch } from 'vue';
import { useMobileBack } from '../../mobile/app/useMobileBack';
import { usePhoneLayout } from '../../shared/ui/phoneLayout';
import UiInlineNotice from '../../shared/ui/InlineNotice.vue';
import ParseSourceInput from '../../shared/features/parse/ParseSourceInput.vue';
import ParseDownloadPlanner from '../../shared/features/parse/ParseDownloadPlanner.vue';
import ParseBatchWorkspace from '../../shared/features/parse/ParseBatchWorkspace.vue';
import ParseResultWorkspace from '../../shared/features/parse/ParseResultWorkspace.vue';
import { useParsePage } from '../../shared/features/parse/useParsePage';
import { useUiStore } from '../../shared/stores/ui';
const {
  parse,
  createLoading,
  activeStage,
  submitInput,
  returnToInput, navigateVideo, navigationStack, lookupId,
  pasteInput,
  runNoticeAction,
} = useParsePage();
const ui = useUiStore();
const phone = usePhoneLayout();
useMobileBack('parse', () => {
  if (activeStage.value !== 'content') return false;
  returnToInput();
  return true;
});
const inputHeading = ref<InstanceType<typeof ParseSourceInput>>();
const resultNavigation = ref<HTMLElement>();
const backLabel = computed(() => parse.activeCollectionSection && !parse.sectionViews[parse.activeSourceId!]?.fromVideo ? '返回系列' : navigationStack.value.length ? '返回上一级' : phone.value ? '返回解析首页' : '返回解析');
watch(activeStage, (stage) => {
  if (ui.activeTab !== 'parse') return;
  const destination = stage === 'content' ? resultNavigation.value : inputHeading.value;
  destination?.focus({ preventScroll: true });
}, { flush: 'post' });
</script>

<template>
  <section class="page-grid grid-cols-1" :class="{ 'mobile-parse-page': phone }">
    <section
      class="panel parse-panel min-h-0 overflow-hidden"
      :class="{ 'parse-panel-entry': activeStage !== 'content' }"
    >
      <small v-if="lookupId" role="status">正在解析…</small>
      <ParseSourceInput
        v-if="activeStage !== 'content'"
        ref="inputHeading"
        v-model:input="parse.input"
        :previous-title="parse.activeSource?.source.title"
        :busy="createLoading"
        :stopping="Boolean(parse.pacedParsingStopRequestedBySource.__create__)"
        @stop="parse.stopPacedParsing('__create__')"
        @submit="submitInput"
        @paste="pasteInput"
        @reopen="activeStage = 'content'"
      />
      <UiInlineNotice
        v-if="parse.notice"
        :tone="parse.notice.tone"
        :detail="parse.notice.detail"
        :action-label="parse.notice.actionLabel"
        @action="runNoticeAction"
        >{{ parse.notice.message }}</UiInlineNotice
      >
      <section v-if="activeStage === 'content'" ref="resultNavigation" tabindex="-1" aria-label="解析结果" class="parse-content-stage">
        <ParseBatchWorkspace v-if="parse.isBatch" :back-label="backLabel" @back="returnToInput" />
        <ParseResultWorkspace v-else :refreshable="!navigationStack.length && !parse.activeCollectionSection" :back-label="backLabel" @back="returnToInput" @parse-video="navigateVideo" />
      </section>
      <ParseDownloadPlanner :inline="activeStage === 'content'" />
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
}

.parse-content-stage {
  display: flex;
  flex: 1;
  min-height: 0;
  flex-direction: column;
}

.parse-content-stage:focus {
  outline: none;
}

.mobile-parse-page {
  padding: var(--space-12) var(--space-16) var(--space-8);
}

.mobile-parse-page .parse-panel {
  gap: var(--space-12);
}

.mobile-parse-page .parse-panel-entry {
  padding: clamp(1.5rem, var(--bdl-viewport-height) * 0.07, 5rem) 0 0;
}

.short-landscape .mobile-parse-page .parse-panel-entry {
  padding-top: 0.25rem;
}
</style>
