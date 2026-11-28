import type { NormalizedSourceTree } from '../../api/dto';
import { selectableParts } from './parseResultTree';

export interface CollectionTreeNode {
  id: string;
  label: string;
  kind: 'source' | 'group' | 'video';
  partIds: string[];
  cover?: string | null;
  meta?: string;
  children?: CollectionTreeNode[];
}

export const hasMultipleCollectionSections = (source: NormalizedSourceTree | null): boolean =>
  source?.source.kind === 'collection' && source.groups.filter((group) => group.kind === 'collection_section').length > 1;

export function collectionTree(source: NormalizedSourceTree, itemIds?: string[]): CollectionTreeNode[] {
  const allowed = itemIds ? new Set(itemIds) : null;
  const groups = source.groups.flatMap((group): CollectionTreeNode[] => {
    const videos = group.items.flatMap((item): CollectionTreeNode[] => {
      if (allowed && !allowed.has(item.id)) return [];
      return [
        {
          id: item.id,
          label: item.title,
          kind: 'video',
          cover: item.cover_url,
          meta: item.owner_name ?? undefined,
          partIds: selectableParts(item, source.source.kind).map((part) => part.id),
        },
      ];
    });
    if (!videos.length && (allowed || group.kind !== 'collection_section')) return [];
    return [
      {
        id: group.id,
        label: group.title,
        kind: 'group',
        meta: `${videos.length} 个视频`,
        partIds: videos.flatMap((video) => video.partIds),
        children: videos,
      },
    ];
  });
  return [
    {
      id: source.source.id,
      label: source.source.title,
      kind: 'source',
      partIds: groups.flatMap((group) => group.partIds),
      children: groups,
    },
  ];
}

export function treeSelection(ids: string[], selected: Set<string>): boolean | 'indeterminate' {
  const count = ids.filter((id) => selected.has(id)).length;
  return count === 0 ? false : count === ids.length ? true : 'indeterminate';
}
