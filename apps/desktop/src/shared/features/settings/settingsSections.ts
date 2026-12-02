export type SettingsSectionId =
  | 'settings-download'
  | 'settings-tasks'
  | 'settings-media'
  | 'settings-presets'
  | 'settings-update'
  | 'settings-links'
  | 'settings-network'
  | 'settings-maintenance';

export type SettingsDetailPage = 'saving' | 'tasks' | 'media' | 'presets' | 'links' | 'network' | 'storage' | 'update';

export const settingsGroups = ['下载', '应用'] as const;

export const desktopSettingsSections = {
  general: { label: '通用', icon: 'i-tabler-adjustments-horizontal' },
  download: { label: '下载', icon: 'i-tabler-folder-down' },
  transfer: { label: '传输', icon: 'i-tabler-gauge' },
  presets: { label: '预设', icon: 'i-tabler-list-details' },
  advanced: { label: '高级', icon: 'i-tabler-tool' },
} as const;

export type DesktopSettingsSection = keyof typeof desktopSettingsSections;
export type SettingsTarget = 'ffmpeg' | 'parse' | 'tasks';

export interface SettingsSection {
  id: SettingsSectionId;
  mobilePage: SettingsDetailPage;
  label: string;
  group: (typeof settingsGroups)[number];
  icon: string;
}
