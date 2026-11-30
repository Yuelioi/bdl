import type { NormalizedGroup, NormalizedSourceTree } from '../../api/dto';
import { selectableParts } from './parseResultTree';

export const hasMultipleCollectionSections = (source: NormalizedSourceTree | null): boolean =>
  source?.source.kind === 'collection' && source.groups.filter((group) => group.kind === 'collection_section').length > 1;

export const groupPartIds = (group: NormalizedGroup) =>
  group.items.flatMap((item) => selectableParts(item, 'collection').map((part) => part.id));
