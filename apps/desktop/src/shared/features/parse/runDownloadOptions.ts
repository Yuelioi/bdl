import type { DocumentTreeDirectory, SettingsSnapshot } from '../../api/dto';

export interface RunDownloadOptions {
  downloadPresetId: string;
  downloadDir: string;
  namingTemplate: string;
  namingVersion: 1 | 2;
  duplicateNamingStrategy: SettingsSnapshot['duplicate_naming_strategy'];
  documentTreeOutput: DocumentTreeDirectory | null;
}

export function defaultRunOptions(saved: SettingsSnapshot): RunDownloadOptions {
  return {
    downloadPresetId: saved.selected_download_preset,
    downloadDir: saved.download_dir || 'downloads',
    namingTemplate: saved.naming_template,
    namingVersion: saved.naming_template_version ?? 2,
    duplicateNamingStrategy: saved.duplicate_naming_strategy,
    documentTreeOutput: saved.document_tree_output ?? null,
  };
}
