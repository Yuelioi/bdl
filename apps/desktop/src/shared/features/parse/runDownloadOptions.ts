import type { DocumentTreeDirectory, DownloadWorkflow, SettingsSnapshot } from '../../api/dto';

export interface RunDownloadOptions {
  downloadWorkflow: DownloadWorkflow;
  downloadDir: string;
  namingTemplate: string;
  namingVersion: 1 | 2;
  duplicateNamingStrategy: SettingsSnapshot['duplicate_naming_strategy'];
  documentTreeOutput: DocumentTreeDirectory | null;
}

export function defaultRunOptions(saved: SettingsSnapshot): Omit<RunDownloadOptions, 'downloadWorkflow'> {
  return {
    downloadDir: saved.download_dir || 'downloads',
    namingTemplate: saved.naming_template,
    namingVersion: saved.naming_template_version ?? 2,
    duplicateNamingStrategy: saved.duplicate_naming_strategy,
    documentTreeOutput: saved.document_tree_output ?? null,
  };
}
