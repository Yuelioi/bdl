<script setup lang="ts">
import { useLibraryFolderSource } from '../../../shared/features/library/useLibraryFolderSource';
import ParseResultWorkspace from '../parse/ParseResultWorkspace.vue';
import ParseDownloadPlanner from '../../../shared/features/parse/ParseDownloadPlanner.vue';
import UiInlineNotice from '../../../shared/ui/InlineNotice.vue';
import { useParseStore } from '../../../shared/stores/parse';
import type { LibraryContentSource } from '../../../shared/api/dto';
const props = defineProps<{
  folder: LibraryContentSource;
  backLabel: string;
  loadingInitial?: boolean;
  stoppingInitial: boolean;
  initialOperationSource: string;
  ensureFirstPage: () => Promise<string | undefined>;
}>();
const emit = defineEmits<{ back: []; parseVideo: [url: string]; stopInitial: [] }>();
const parse = useParseStore();
const source = useLibraryFolderSource(() => props.folder);
</script>
<template>
  <ParseResultWorkspace
    :source="source"
    :folder="folder"
    :back-label="backLabel"
    :loading-initial="loadingInitial"
    :initial-operation-source="initialOperationSource"
    :stopping-initial="stoppingInitial"
    @back="emit('back')"
    @retry="ensureFirstPage()"
    @stop-initial="emit('stopInitial')"
    @parse-video="emit('parseVideo', $event)"
  >
    <template #notice>
      <UiInlineNotice v-if="parse.notice" :tone="parse.notice.tone" :detail="parse.notice.detail">{{
        parse.notice.message
      }}</UiInlineNotice>
    </template>
    <template #download>
      <div class="mt-auto"><ParseDownloadPlanner inline :pending="!source" :ensure-first-page="ensureFirstPage" /></div>
    </template>
  </ParseResultWorkspace>
</template>
