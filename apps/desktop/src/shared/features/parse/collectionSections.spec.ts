import { describe, expect, it } from 'vitest';
import type { NormalizedSourceTree } from '../../api/dto';
import { groupPartIds, hasMultipleCollectionSections } from './collectionSections';

const source: NormalizedSourceTree = {
  source: {
    id: 'collection:1',
    kind: 'collection',
    title: '合集',
    input: '',
    loaded_count: 2,
    total_count: 4,
    has_more: true,
  },
  groups: [1, 2].map((id) => ({
    id: `g${id}`,
    kind: 'collection_section',
    title: `分组 ${id}`,
    page: null,
    items: [
      {
        id: `v${id}`,
        title: `视频 ${id}`,
        owner_name: 'UP',
        cover_url: null,
        duration_seconds: 0,
        parts: [1, 2].map((part) => ({
          id: `p${id}-${part}`,
          title: `分 P ${part}`,
          aid: id,
          bvid: null,
          cid: part,
          duration_seconds: 0,
          streams: [],
          assets: [],
        })),
      },
    ],
  })),
};
describe('collection section selection scope', () => {
  it('selects each collection video as a whole within its section', () => {
    expect(hasMultipleCollectionSections(source)).toBe(true);
    const singleSection = { ...source.groups[0]!, title: '正片' };
    expect(hasMultipleCollectionSections({ ...source, groups: [singleSection] })).toBe(false);
    expect(hasMultipleCollectionSections({
      ...source,
      groups: [singleSection, { ...source.groups[1]!, kind: 'collection', title: '其他视频' }],
    })).toBe(false);
    expect(source.groups.map(groupPartIds)).toEqual([['p1-1'], ['p2-1']]);
  });
});
