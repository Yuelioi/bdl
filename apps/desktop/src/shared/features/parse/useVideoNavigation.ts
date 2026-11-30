import { onDeactivated, onBeforeUnmount, ref } from 'vue';
import { parseCreateSource, parseCancel } from '../../api/tauri';
import type { NormalizedSourceTree } from '../../api/dto';
import type { VideoRequest } from '../../utils/sourceMedia';
import { useUiStore } from '../../stores/ui';

export function useVideoNavigation() {
  const lookupId = ref('');
  const ui = useUiStore();
  function invalidateLookup() {
    if (lookupId.value) void parseCancel(lookupId.value, 'library_folder_closed').catch(() => {});
    lookupId.value = '';
  }
  const openVideo = async (request: VideoRequest, enter: (tree: NormalizedSourceTree, url: string) => void) => {
    if (lookupId.value) return;
    const url = request.url.replace(/\?p=\d+$/, '');
    const operation = crypto.randomUUID();
    lookupId.value = operation;
    const resolve = (expand: boolean) => parseCreateSource({ input: url, fetch_streams: false, expand_video_collection: expand }, operation);
    try {
      const findCollection = request.action === 'collection';
      const tree = await resolve(findCollection);
      if (lookupId.value !== operation) return;
      if (findCollection && tree.source.kind === 'video') {
        ui.pushToast('没有找到所属合集', 'info');
        return;
      }
      enter(tree, url);
    } catch (error) {
      if (lookupId.value === operation) ui.pushToast(error instanceof Error ? error.message : String(error), 'danger');
    } finally { if (lookupId.value === operation) lookupId.value = ''; }
  };
  onDeactivated(invalidateLookup);
  onBeforeUnmount(invalidateLookup);
  return { openVideo, invalidateLookup, lookupId };
}
