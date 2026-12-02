import { onDeactivated, onBeforeUnmount, ref } from 'vue';
import { parseCreateSource, parseCancel } from '../../api/tauri';
import type { NormalizedSourceTree } from '../../api/dto';
import { useParseStore } from '../../stores/parse';
import type { VideoRequest } from '../../utils/sourceMedia';
import { useUiStore } from '../../stores/ui';

export function useVideoNavigation() {
  const parse = useParseStore();
  const lookupId = ref('');
  const ui = useUiStore();
  function invalidateLookup() {
    if (lookupId.value) void parseCancel(lookupId.value, 'library_folder_closed').catch(() => {});
    lookupId.value = '';
  }
  const openVideo = async (
    request: VideoRequest,
    enter: (tree: NormalizedSourceTree, url: string, sectionId?: string) => void,
  ) => {
    if (lookupId.value) return;
    const url = request.url.replace(/\?p=\d+$/, '');
    const operation = crypto.randomUUID();
    lookupId.value = operation;
    const resolve = (expand: boolean) =>
      parseCreateSource({ input: url, fetch_streams: false, expand_video_collection: expand }, operation);
    try {
      const findCollection = request.action === 'collection';
      const tree = await resolve(findCollection);
      if (lookupId.value !== operation) return;
      if (findCollection && tree.source.kind === 'video') {
        ui.pushToast('没有找到所属合集', 'info');
        return;
      }
      const sectionName = request.action === 'collection' ? request.section : undefined;
      const matches = sectionName
        ? tree.groups.filter((group) => group.kind === 'collection_section' && group.title === sectionName)
        : [];
      const section =
        matches.length === 1
          ? matches[0]
          : matches.find((group) =>
              group.items.some((item) => item.parts.some((part) => part.bvid && url.includes(part.bvid))),
            );
      if (sectionName && !section) {
        ui.pushToast('来源中的合集目录已变化，请重新解析视频。', 'warning');
        return;
      }
      enter(tree, url, section?.id);
      if (!section || lookupId.value !== operation || parse.activeSourceId !== tree.source.id) return;
      if (
        section.section_count != null &&
        section.items.length < section.section_count &&
        !(await parse.loadSection(tree.source.id, section.id))
      )
        return;
      if (lookupId.value === operation) parse.enterCollectionSection(tree.source.id, section.id);
    } catch (error) {
      if (lookupId.value === operation) ui.pushToast(error instanceof Error ? error.message : String(error), 'danger');
    } finally {
      if (lookupId.value === operation) lookupId.value = '';
    }
  };
  onDeactivated(invalidateLookup);
  onBeforeUnmount(invalidateLookup);
  return { openVideo, invalidateLookup, lookupId };
}
