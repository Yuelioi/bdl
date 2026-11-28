import { computed } from 'vue';
import type { LibraryContentSource } from '../../api/dto';
import { useParseStore } from '../../stores/parse';

export function useLibraryFolderSource(folder: () => LibraryContentSource) {
  const parse = useParseStore();
  return computed(() => {
    const { parsed_source_id, owner_mid, owner_name, owner_avatar_url } = folder();
    const source = parse.sources[parsed_source_id ?? ''] ?? null;
    if (source?.source.kind !== 'collection' || !owner_mid || !owner_avatar_url) return source;
    // Archive rows identify the UP by mid. The subscription already carries that UP's profile.
    return {
      ...source,
      groups: source.groups.map(group => ({
        ...group,
        items: group.items.map(item => item.owner_mid?.toString() === owner_mid
          ? { ...item, owner_name: item.owner_name || owner_name, owner_avatar_url: item.owner_avatar_url || owner_avatar_url }
          : item),
      })),
    };
  });
}
