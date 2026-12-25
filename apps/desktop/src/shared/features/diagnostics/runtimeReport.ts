import type { DownloadDirectoryStatus, FfmpegHealth, RuntimeEnvironment } from '../../api/dto';
import type { runtimeChecks } from '../../api/tauri';
import { formatSpeedLimit } from '../../utils/speedLimit';
import { logLevelOptions, proxyModeOptions } from '../settings/settingsCatalog';

type Checks = Awaited<ReturnType<typeof runtimeChecks>>;
type Rows = { label: string; value: string }[];
export type RuntimeReport = { title: string; rows: Rows }[];

const systems: Record<string, [string, string]> = {
  android: ['Android', 'WebView'],
  windows: ['Windows', 'WebView2'],
  macos: ['macOS', 'WebKit'],
  linux: ['Linux', 'WebKitGTK'],
};

const directoryStatus: Record<DownloadDirectoryStatus, string> = {
  ready: '可写',
  missing: '尚未创建，下载时自动创建',
  not_directory: '指向文件，请重新选择目录',
  unwritable: '无法写入，请检查目录权限',
};

// The first line of `ffmpeg -version` can contain arbitrary build metadata and paths.
function ffmpegStatus(ffmpeg: FfmpegHealth) {
  const source = { configured: '手动指定', system: '系统路径', native: '应用内置' }[ffmpeg.source];
  if (ffmpeg.status === 'missing') return `未找到 · ${source}`;
  if (ffmpeg.status === 'invalid') return `无法运行 · ${source}`;
  const version = /^ffmpeg version (n?\d+(?:\.\d+){1,3}|N-\d+)(?=[\s+-]|$)/i.exec(ffmpeg.version ?? '')?.[1];
  return ['可用', version, source].filter(Boolean).join(' · ');
}

function downloadRows({ environment, loggedIn, settings, health }: Checks): Rows {
  const rows: Rows = [
    { label: '本地登录状态', value: loggedIn == null ? '读取失败' : loggedIn ? '已登录' : '未登录' },
  ];
  if (environment.os === 'android') {
    rows.push(
      { label: 'FFmpeg', value: '应用内置' },
      { label: '保存目录', value: !settings ? '读取失败' : settings.document_tree_output ? '已选择，未检查写入权限' : '尚未选择' },
    );
  } else {
    rows.push(
      { label: 'FFmpeg', value: health ? ffmpegStatus(health.ffmpeg) : '未能检查' },
      { label: '保存目录', value: health ? directoryStatus[health.download_directory.status] : '未能检查' },
    );
  }
  if (!settings) {
    rows.push({ label: '下载设置', value: '读取失败' });
    return rows;
  }
  rows.push(
    { label: '代理模式', value: proxyModeOptions.find(option => option.value === settings.proxy_mode)?.label ?? '未知' },
    { label: '并发与分段', value: `${settings.concurrent_tasks} 个任务 · 每任务 ${settings.segment_count} 段` },
    { label: '失败重试', value: `${settings.retry_count} 次` },
    { label: '全局限速', value: formatSpeedLimit(settings.global_speed_limit_bytes_per_second) },
  );
  return rows;
}

// A WebView can understand CSS grid while ignoring the layer containing our utilities.
function gridStyleApplied() {
  const probe = document.createElement('span');
  probe.className = 'grid';
  document.body.append(probe);
  try {
    return getComputedStyle(probe).display === 'grid';
  } finally {
    probe.remove();
  }
}

function systemRows({ environment: info, settings }: Checks): Rows {
  const [os, engine] = systems[info.os] ?? [info.os, 'WebView'];
  const sdk = info.android_sdk == null ? '' : ` (API ${info.android_sdk})`;
  const rows: Rows = [
    { label: '应用', value: `BDL ${info.app_version} · ${info.arch}` },
    { label: '系统', value: `${os} ${info.os_version || '版本未知'}${sdk}` },
  ];
  if (info.model) rows.push({ label: '设备型号', value: info.model });
  rows.push({ label: engine, value: info.webview_version || '未能获取版本' });
  if (info.webview_package) rows.push({ label: 'WebView 包名', value: info.webview_package });
  const chromium = /\bChrome\/(\d+)/.exec(navigator.userAgent)?.[1];
  if (chromium) rows.push({ label: 'Chromium', value: chromium });
  if (settings) {
    rows.push({ label: '日志级别', value: logLevelOptions.find(option => option.value === settings.log_level)?.label ?? '未知' });
  }
  rows.push({ label: '自检时间', value: new Date().toLocaleString('zh-CN') });
  return rows;
}

function displayRows(info: RuntimeEnvironment): Rows {
  const root = document.documentElement;
  const rows: Rows = [
    { label: '屏幕', value: `${screen.width} × ${screen.height} CSS px` },
    { label: '窗口', value: `${window.innerWidth} × ${window.innerHeight} CSS px` },
    { label: '设备像素比', value: String(window.devicePixelRatio) },
  ];
  if (window.visualViewport) {
    rows.push({ label: '页面缩放', value: `${Math.round(window.visualViewport.scale * 100)}%` });
  }
  if (info.font_scale != null) rows.push({ label: '系统字体缩放', value: `${Math.round(info.font_scale * 100)}%` });
  rows.push(
    { label: '根字号', value: getComputedStyle(root).fontSize },
    { label: '界面', value: `${root.classList.contains('bdl-phone') ? '紧凑' : '标准'}布局 · ${root.dataset.theme === 'dark' ? '深色' : '浅色'}` },
  );
  return rows;
}

function styleRows(): Rows {
  const rows: Rows = [
    { label: 'CSS @layer', value: 'CSSLayerBlockRule' in window ? '支持' : '不支持' },
    { label: '样式检查', value: gridStyleApplied() ? '网格布局已生效' : '网格布局未生效' },
  ];
  const features = {
    '@container': CSS.supports('container-type', 'inline-size'),
    ':has()': CSS.supports('selector(:has(*))'),
    dvh: CSS.supports('height', '100dvh'),
    oklch: CSS.supports('color', 'oklch(0.5 0.1 0)'),
    'color-mix': CSS.supports('color', 'color-mix(in srgb, red, blue)'),
    'light-dark': CSS.supports('color', 'light-dark(black, white)'),
  };
  for (const supported of [true, false]) {
    const names = Object.entries(features).filter(([, available]) => available === supported).map(([name]) => name);
    if (names.length) rows.push({ label: supported ? '支持的 CSS' : '不支持的 CSS', value: names.join('、') });
  }
  return rows;
}

// Only these rows reach the preview and clipboard. Do not serialize the API responses.
export function runtimeReport(checks: Checks): RuntimeReport {
  return [
    { title: '系统与内核', rows: systemRows(checks) },
    { title: '账号与下载', rows: downloadRows(checks) },
    { title: '显示与缩放', rows: displayRows(checks.environment) },
    { title: '界面样式', rows: styleRows() },
  ];
}

export const runtimeReportText = (report: RuntimeReport) =>
  report.map(({ title, rows }) => [`【${title}】`, ...rows.map(({ label, value }) => `${label}：${value}`)].join('\n')).join('\n\n');
