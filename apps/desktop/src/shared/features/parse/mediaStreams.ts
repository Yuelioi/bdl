import type { StreamCodec, StreamFormat } from '../../api/dto';
import { formatBytes } from '../../stores/transferView';
import { audioQualityOptions, videoQualityLevels } from '../settings/settingsCatalog';

const codecNames: Record<StreamCodec, string> = {
  avc: 'AVC', hevc: 'HEVC', av1: 'AV1', aac: 'AAC', eac3: 'E-AC-3', flac: 'FLAC',
  auto: '未知编码', unknown: '未知编码',
};

function frameRate(raw: string | null) {
  if (!raw) return '';
  const [n, d = 1] = raw.split('/').map(Number);
  const fps = n / d;
  return Number.isFinite(fps) && fps > 0 ? Number(fps.toFixed(3)) + ' fps' : '';
}

export function streamRow(format: StreamFormat, duration: number | null) {
  const { details, key, kind } = format;
  const options = kind === 'video' ? videoQualityLevels : audioQualityOptions;
  const name = options.find(o => o.value === String(key.quality))?.label ?? '其他';
  const codec = codecNames[key.codec];
  const bps = key.bandwidth;
  const rate = bps && bps > 0
    ? bps >= 1_000_000 ? Number((bps / 1_000_000).toFixed(2)) + ' Mbps' : Math.round(bps / 1000) + ' Kbps'
    : '—';
  const { width, height, size, frame_rate } = details;
  const resolution = width && height ? width + '×' + height : '';
  const picture = [resolution, frameRate(frame_rate)].filter(Boolean).join(' · ') || '—';
  const exact = size != null && size > 0;
  const bytes = exact ? size : bps && duration && bps > 0 && duration > 0 ? Math.ceil(bps * duration / 8) : null;
  const sizeText = bytes ? (exact ? '' : '约 ') + formatBytes(bytes) : '—';
  return { format, name, codec, rate, picture, bytes, sizeText };
}

export type StreamRow = ReturnType<typeof streamRow>;

export function streamsSummary(rows: StreamRow[]) {
  return rows.map(({ format, name, picture, codec, rate, sizeText }) =>
    [format.kind === 'video' ? '视频' : '音频', 'ID ' + format.key.quality, name,
      format.kind === 'video' ? picture : '', codec, rate, sizeText,
      format.preferred ? '当前设置' : ''].filter(Boolean).join(' | '),
  ).join('\n');
}
