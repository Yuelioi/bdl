/** Bilibili image URLs may use HTTP or omit the scheme; Android requires HTTPS. */
export function coverUrl(value: string | null | undefined): string | null {
  const url = value?.trim();
  if (!url) return null;
  if (url.startsWith('//')) return `https:${url}`;
  if (url.startsWith('http://')) return `https://${url.slice(7)}`;
  return url;
}

export function artworkCoverUrl(value: string | null | undefined): string | null {
  const url = coverUrl(value);
  // Bilibili's generic collection artwork, including CDN resize suffixes.
  if (url && /^https:\/\/[a-z0-9-]+\.hdslb\.com\/bfs\/templar\/york-static\/viedeo_material_default\.png(?:[@?#]|$)/i.test(url)) {
    return null;
  }
  return url;
}
