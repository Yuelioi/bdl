import type { NormalizedSourceTree } from '../../api/dto';
import { flattenResultRows, toTreeNodes, selectsWholePosts } from './parseResultTree';

export const sorts = {
  original: '默认顺序',
  reverse: '倒序',
  newest: '最新发布',
  oldest: '最早发布',
  title: '标题升序',
  titleDesc: '标题降序',
  shortest: '时长从短到长',
  longest: '时长从长到短',
} as const;
export type VideoSort = keyof typeof sorts;
const titles = new Intl.Collator('zh-CN', { numeric: true, sensitivity: 'base' });

export function videoRows(tree: NormalizedSourceTree, pages: Record<number, string[]> = {}, section?: string) {
  const groups = section ? tree.groups.filter((group) => group.id === section) : tree.groups;
  const size = !section && groups.find((group) => group.page)?.page?.page_size;
  const numbers = new Map<string, number>();
  if (size) {
    for (const [page, ids] of Object.entries(pages)) {
      ids.forEach((id, index) => numbers.set(id, (Number(page) - 1) * size + index + 1));
    }
  }
  const whole = selectsWholePosts(tree.source.kind);
  const details = new Map(
    groups.flatMap((group) =>
      group.items.flatMap((item) =>
        item.parts.map(
          (part) =>
            [
              part.id,
              {
                number: numbers.get(item.id),
                date: item.publish_date || null,
                duration: whole ? item.duration_seconds : (part.duration_seconds ?? item.duration_seconds),
              },
            ] as const,
        ),
      ),
    ),
  );
  return flattenResultRows(toTreeNodes({ ...tree, groups })).map((row, index) => {
    const info = details.get(row.partIds[0]);
    return { ...row, number: info?.number ?? index + 1, date: info?.date, duration: info?.duration };
  });
}
export type VideoRow = ReturnType<typeof videoRows>[number];

export function orderedRows(rows: VideoRow[], sort: VideoSort) {
  return [...rows].sort((a, b) => {
    const natural = a.number - b.number;
    if (sort === 'original') return natural;
    if (sort === 'reverse') return -natural;
    if (sort === 'title' || sort === 'titleDesc') {
      return titles.compare(a.title, b.title) * (sort === 'title' ? 1 : -1) || natural;
    }
    const field = sort === 'newest' || sort === 'oldest' ? 'date' : 'duration';
    const left = a[field],
      right = b[field];
    if (left == null || right == null) return Number(left == null) - Number(right == null) || natural;
    if (left === right) return natural;
    return (left < right ? -1 : 1) * (sort === 'newest' || sort === 'longest' ? -1 : 1);
  });
}

// Keep input compact even for very large selections. Validate bounds before expanding ranges.
export function readNumbers(text: string, total: number) {
  const numbers = new Set<number>();
  for (const token of text
    .trim()
    .replace(/\s*-\s*/g, '-')
    .split(/[,，、\s]+/)
    .filter(Boolean)) {
    const match = /^P?(\d+)(?:-P?(\d+))?$/i.exec(token);
    if (!match) return { numbers, error: '请输入序号或范围，例如 1-10, 15, 17' };
    const start = Number(match[1]),
      end = Number(match[2] ?? match[1]);
    if (start < 1 || end > total || start > end)
      return { numbers, error: `序号范围为 1–${total}，起始序号不能大于结束序号` };
    for (let i = start; i <= end; i++) numbers.add(i);
  }
  return { numbers, error: '' };
}

export function formatNumbers(numbers: Iterable<number>) {
  const sorted = [...numbers].sort((a, b) => a - b);
  const parts: string[] = [];
  for (let i = 0; i < sorted.length; i++) {
    const start = sorted[i];
    while (sorted[i + 1] === sorted[i] + 1) i++;
    parts.push(start === sorted[i] ? String(start) : start + '-' + sorted[i]);
  }
  return parts.join(', ');
}
