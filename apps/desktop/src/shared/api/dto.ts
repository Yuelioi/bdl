import type { PublicError } from '../utils/publicError'
export type SourceKind =
  'video' | 'bangumi' | 'cheese' | 'favorite' | 'watch_later' | 'collection' | 'series' | 'uploader' | 'unknown';

export interface SourceSummary {
  cover_url?: string | null;
  id: string;
  kind: SourceKind;
  input: string;
  title: string;
  loaded_count: number;
  total_count: number | null;
  has_more: boolean;
}

export interface NormalizedSourceTree {
  source: SourceSummary;
  groups: NormalizedGroup[];
}

export interface NormalizedGroup {
  section_count?: number;
  section_cover_url?: string | null;
  id: string;
  kind: string;
  title: string;
  items: NormalizedItem[];
  page: PageState | null;
}

export interface PageState {
  page_number: number;
  page_size: number;
  loaded_count: number;
  total_count: number | null;
  has_more: boolean;
}

export interface CollectionEpisodeInfo {
  title?: string | null;
  play_count?: number | null;
  danmaku_count?: number | null;
}

export interface NormalizedItem {
  list_structure?: { kind: 'collection' } | { kind: 'multi_part'; count: number } | null;
  id: string;
  collection?: {
    cover_url?: string | null;
    section_cover_url?: string | null;
    section_episode_count?: number | null;
    episode?: CollectionEpisodeInfo | null;
    episode_count?: number | null;
    section_count?: number | null;
    season_id: number;
    title: string;
    section: string | null;
    index: number | null;
  } | null;
  episode_number?: number | null;
  statistics?: { view?: number | null; danmaku?: number | null; favorite?: number | null } | null;
  nfo_metadata?: { index: number; description?: string };
  title: string;
  owner_name: string | null;
  owner_mid?: number | null;
  owner_avatar_url?: string | null;
  publish_date?: string | null;
  cover_url: string | null;
  duration_seconds: number | null;
  parts: NormalizedPart[];
}

export interface NormalizedPart {
  id: string;
  title: string;
  aid: number | null;
  bvid: string | null;
  cid: number | null;
  duration_seconds: number | null;
  streams: MediaStream[];
  assets: DerivedAsset[];
}

export interface StreamDetails {
  width: number | null;
  height: number | null;
  frame_rate: string | null;
  size: number | null;
}

export interface StreamKey {
  quality: number;
  codec: StreamCodec;
  bandwidth: number | null;
}

export interface StreamFormat {
  kind: MediaKind;
  key: StreamKey;
  details: StreamDetails;
  preferred: boolean;
  selectable: boolean;
}

export interface MediaStream {
  details?: StreamDetails;
  id: string;
  kind: MediaKind;
  quality: StreamQuality;
  codec: StreamCodec;
  bandwidth: number | null;
  urls: string[];
  headers: HeaderPair[];
  acquired_at: string;
}

export interface HeaderPair {
  name: string;
  value: string;
}

export type MediaKind = 'video' | 'audio';

export type StreamQuality = { kind: 'best' } | { kind: 'quality'; value: number };

export type StreamCodec = 'auto' | 'avc' | 'hevc' | 'av1' | 'aac' | 'flac' | 'eac3' | 'unknown';

export type AssetKind = 'cover' | 'subtitle' | 'danmaku' | 'nfo';

export type FetchPolicy = 'never' | 'on_demand' | 'always';

export interface DerivedAsset {
  kind: AssetKind;
  format: string | null;
  fetch_policy: FetchPolicy;
  urls: string[];
  headers: HeaderPair[];
}

export type TaskStatus =
  'waiting' | 'parsing' | 'downloading' | 'mux_queued' | 'muxing' | 'completed' | 'failed' | 'paused' | 'cancelled';

export type ResourceStatus = 'pending' | 'downloading' | 'completed' | 'failed' | 'paused' | 'cancelled';

export type DownloadResourceKind = 'video' | 'audio' | 'asset';

export type DownloadResourceIntent = 'video' | 'audio' | 'cover' | 'subtitle' | 'danmaku' | 'nfo';

export interface DocumentTreeDirectory {
  tree_uri: string;
  display_name: string;
}

export interface DownloadTask {
  id: string;
  title: string;
  source_id: string;
  status: TaskStatus;
  completed_at?: string | null;
  resources: DownloadResource[];
  output_path: string;
  export_target?: { relative_path: string } | null;
  refresh_intent: DownloadTaskRefreshIntent | null;
  media_selection: DownloadTaskMediaSelection;
  scheduled_at: string | null;
  speed_limit_bytes_per_second: number | null;
}

export type DuplicateTaskPolicy = 'skip' | 'create' | 'ask';

export interface DuplicateTaskMatch {
  proposed_task_id: string;
  title: string;
  existing_task_id: string;
  existing_status: TaskStatus;
}

export interface CommandErrorShape {
  problem?: PublicError | null;
  code: string;
  message: string;
  detail?: string;
}

export interface PreparationFailure {
  part_id: string;
  title: string;
  error: CommandErrorShape;
}

export interface SelectionCreateTasksResult {
  created: DownloadTask[];
  duplicates: DuplicateTaskMatch[];
  skipped_existing: number;
  unavailable?: PreparationFailure[];
  requires_confirmation: boolean;
}

export type PreparationStatus = 'queued' | 'preparing' | 'paused' | 'awaiting_confirmation' | 'completed' | 'failed' | 'cancelled' | 'interrupted';
export interface PreparationJob {
  id: string;
  title: string;
  source_id: string;
  input: string;
  status: PreparationStatus;
  origin: string;
  processed: number;
  total: number;
  created: number;
  created_task_ids?: string[] | null;
  skipped_existing: number;
  duplicates: DuplicateTaskMatch[];
  failures?: PreparationFailure[];
  can_retry?: boolean;
  error: CommandErrorShape | null;
  created_at: string;
}

export interface SelectionSizeEstimate {
  estimated_bytes: number;
  estimated_parts: number;
  unknown_streams: number;
}

export interface DownloadTaskRefreshIntent {
  input: DownloadTaskRefreshInput;
  cid: number;
  page_number?: number | null;
  cover_url?: string | null;
  duration_seconds?: number | null;
}

export type DownloadTaskRefreshInput =
  | { kind: 'video_bvid'; bvid: string }
  | { kind: 'video_aid'; aid: number }
  | { kind: 'bangumi_episode'; ep_id: number }
  | { kind: 'cheese_episode'; ep_id: number };

export interface DownloadTaskMediaSelection {
  post?: { remaining: number; finished: Pick<DownloadTask, 'output_path' | 'refresh_intent'>[]; total: number };
  video_quality: string;
  audio_quality: string;
  video_codec: string;
  audio_codec?: string | null;
  audio_bandwidth?: number | null;
  container: string;
}

export interface DownloadResource {
  id: string;
  kind: DownloadResourceKind;
  intent: DownloadResourceIntent;
  cover_url?: string;
  target_path: string;
  status: ResourceStatus;
}

export interface QueueRemoveResponse {
  removed: boolean;
}

export interface BulkQueueFailure {
  problem?: PublicError | null;
  task_id: string;
  code: string;
  message: string;
  detail: string | null;
}

export interface BulkQueueResult {
  updated: DownloadTask[];
  removed: string[];
  failed: BulkQueueFailure[];
}

export interface QueueLogEntry {
  problem?: PublicError | null;
  task_id: string;
  level: 'info' | 'warning' | 'error';
  message: string;
  created_at: string;
}

export interface RuntimeEnvironment {
  app_version: string;
  os: string;
  arch: string;
  model: string | null;
  os_version: string | null;
  android_sdk: number | null;
  font_scale: number | null;
  webview_version: string | null;
  webview_package: string | null;
}

export interface DiagnosticEnvironment {
  app_version: string;
  os: string;
  arch: string;
  device: { os_version: string | null; android_sdk: number | null; webview_version: string | null };
  device_info_available: boolean;
  device_info_error?: string | null;
  segment_count: number;
  concurrent_tasks: number;
  retry_count: number;
  proxy_mode: ProxyMode;
}

export interface QueueProgressEntry {
  task_id: string;
  resource_id: string;
  downloaded_bytes: number;
  total_bytes: number | null;
  created_at: string;
}

export interface StartupRecoverySnapshot {
  task_ids: string[];
  auto_recovery_enabled: boolean;
}

export type DuplicateNamingStrategy = 'skip_existing' | 'overwrite_existing' | 'append_suffix';
export type VideoCodecPreference = 'auto' | 'avc' | 'hevc' | 'av1';
export type MissingQualityPolicy = 'lower' | 'skip' | 'ask';
export type LogLevel = 'debug' | 'info' | 'warning' | 'error';
export type ArchiveMode = 'fast' | 'complete_archive' | 'custom';
export type DownloadMediaMode = 'audio_video' | 'video_only' | 'audio_only';

export interface ArchiveAssetSelection {
  cover: boolean;
  subtitles: boolean;
  danmaku: boolean;
  nfo: boolean;
}

export interface VideoPreference {
  quality: string;
  codec: VideoCodecPreference;
}

export interface MediaPreferences {
  video: VideoPreference[];
  audio: string[];
  video_codecs?: Exclude<VideoCodecPreference, 'auto'>[];
  audio_codecs?: AudioCodecPreference[];
}

export type AudioCodecPreference = 'aac' | 'flac' | 'eac3';

export type ProxyMode = 'system' | 'direct' | 'custom';

export interface SettingsSnapshot {
  download_presets: DownloadPreset[];
  selected_download_preset: string;
  settings_schema_version: number;
  clipboard_monitor_enabled: boolean;
  usage_notice_acknowledged: boolean;
  auto_check_updates: boolean;
  theme_preference: 'system' | 'light' | 'dark';
  tray_enabled: boolean;
  close_to_tray: boolean;
  parse_rules: ParseRules;
  download_dir: string | null;
  document_tree_output: DocumentTreeDirectory | null;
  naming_template: string;
  naming_template_version?: 1 | 2;
  naming_presets: NamingPreset[];
  quality: string;
  archive_mode: ArchiveMode;
  archive_assets: ArchiveAssetSelection;
  output_extension: 'mp4' | 'mkv';
  media_mode: DownloadMediaMode;
  audio_output_format: 'm4s' | 'mp3';
  subtitle_format: 'srt' | 'ass';
  danmaku_format: 'xml' | 'html' | 'srt' | 'ass';
  duplicate_naming_strategy: DuplicateNamingStrategy;
  audio_quality: string;
  codec: VideoCodecPreference;
  media_preferences: MediaPreferences;
  missing_quality_policy: MissingQualityPolicy;
  ffmpeg_path: string | null;
  retain_raw_streams: boolean;
  embed_cover: boolean;
  embed_subtitles: boolean;
  proxy_mode: ProxyMode;
  proxy_url: string | null;
  log_level: LogLevel;
  data_dir: string | null;
  concurrent_tasks: number;
  task_start_interval_seconds: number;
  retry_count: number;
  segment_count: number;
  global_speed_limit_bytes_per_second: number | null;
  startup_auto_recovery: boolean;
  auto_refresh_expired_urls: boolean;
}

export interface NamingPreset {
  template_version?: 1 | 2;
  id: string;
  name: string;
  template: string;
}

export interface RemovalPreview {
  token: string;
  task_ids: string[];
  files: string[];
  file_count: number;
  total_bytes: number;
  preserved: string[];
  roots: string[];
}

export interface WorkflowMediaInput {
  enabled: boolean;
  save: boolean;
  format: 'm4s' | 'mp3';
  retain_original: boolean;
}
export interface WorkflowAssetOutput {
  enabled: boolean;
  save: boolean;
  embed: boolean;
  format: 'original' | 'srt' | 'ass' | 'xml' | 'html';
  retain_original: boolean;
}
export interface NfoExtraFields {
  sort_title: string;
  original_title: string;
  tagline: string;
  outline: string;
  genres: string;
  tags: string;
  collection: string;
  collection_overview: string;
  directors: string;
  writers: string;
  studios: string;
  countries: string;
}
export interface NfoOptions {
  title_template: string;
  plot_template: string;
  include_plot: boolean;
  include_date: boolean;
  include_runtime: boolean;
  include_genre: boolean;
  include_source: boolean;
  include_cover: boolean;
  uploader_as_actor: boolean;
  custom_tags: string;
  extra: NfoExtraFields;
}
export interface DownloadWorkflow {
  video: WorkflowMediaInput;
  audio: WorkflowMediaInput;
  cover: WorkflowAssetOutput;
  subtitles: WorkflowAssetOutput;
  danmaku: WorkflowAssetOutput;
  nfo: boolean;
  nfo_options?: NfoOptions;
  merge_media: boolean;
  container: 'mp4' | 'mkv';
  quality: string;
  audio_quality: string;
  codec: VideoCodecPreference;
  media_preferences: MediaPreferences;
  missing_quality_policy: MissingQualityPolicy;
}
export interface DownloadPreset {
  custom_media?: boolean;
  id: string;
  name: string;
  workflow: DownloadWorkflow;
}
export interface CleanupResult {
  removed_files: number;
  removed_bytes: number;
  unverified_exports: number;
}

export interface LogMaintenanceUsage {
  log_count: number;
  log_bytes: number;
  cleanable_log_count: number;
  diagnostic_files: number;
  diagnostic_bytes: number;
}

export interface TaskLogCleanup {
  removed_logs: number;
  task_ids: string[];
}

export interface OperationErrorRecord {
  problem?: PublicError | null;
  id: number;
  command: string;
  code: string;
  message: string;
  detail: string | null;
  environment: DiagnosticEnvironment;
  created_at: string;
}

export type DownloadDirectoryStatus = 'ready' | 'missing' | 'not_directory' | 'unwritable';
export type FfmpegStatus = 'ready' | 'missing' | 'invalid';
export type FfmpegSource = 'configured' | 'system' | 'native';

export interface DownloadDirectoryHealth {
  status: DownloadDirectoryStatus;
  path: string;
  message: string;
}

export interface FfmpegHealth {
  status: FfmpegStatus;
  source: FfmpegSource;
  path: string | null;
  version: string | null;
  message: string;
}

export interface EnvironmentHealthSnapshot {
  ready: boolean;
  download_directory: DownloadDirectoryHealth;
  ffmpeg: FfmpegHealth;
}

export interface DiagnosticsExportResponse {
  path: string;
  saved: boolean;
}

export interface AccountSummary {
  logged_in: boolean;
  name: string | null;
  avatar_url: string | null;
  mid: string | null;
  vip_label: string | null;
}

export type AccountLibraryFolderKind = 'created_favorite' | 'collected_favorite';

export interface AccountLibraryFolder {
  kind: AccountLibraryFolderKind;
  media_id: string;
  title: string;
  description: string | null;
  cover_url: string | null;
  owner_name: string | null;
  owner_mid: string | null;
  owner_avatar_url?: string | null;
  media_count: number;
  expired: boolean;
  source_url: string;
}

export interface AccountLibraryPage {
  items: AccountLibraryFolder[];
  total: number;
  page: number;
  page_size: number;
  has_more: boolean;
}

export type QrLoginStatus = 'waiting' | 'scanned' | 'confirmed' | 'expired' | 'unknown';

export interface QrLoginSession {
  qr_url: string;
  qrcode_key: string;
  qr_image_svg: string;
  expires_in_seconds: number;
}

export interface QrLoginPollResponse {
  status: QrLoginStatus;
  message: string;
  account: AccountSummary | null;
}

export interface ParseRules {
  auto_parse: boolean;
  interval_seconds: number;
}

export type LibraryCategory = AccountLibraryFolderKind | 'watch_later' | 'history';
export type LibraryContentSource = Pick<AccountLibraryFolder, 'title' | 'source_url' | 'owner_name' | 'owner_avatar_url' | 'media_count'> & {
  owner_mid?: string | null;
  kind?: LibraryCategory;
  parsed_source_id?: string;
  cover_url?: string | null;
};

export interface PlaybackCursor {
  max: number;
  view_at: number;
  business: string;
}
interface LibraryVideoMetadata {
  play_count?: number | null;
  duration_seconds?: number | null;
  bvid?: string | null;
  aid?: number | null;
  cid?: number | null;
  page_number?: number | null;
  grouped_video?: boolean;
}
export type PlaybackEntry = Pick<AccountLibraryFolder, 'media_id' | 'title' | 'source_url' | 'cover_url' | 'owner_name' | 'owner_mid' | 'owner_avatar_url'> & LibraryVideoMetadata & { viewed_at: number };
export interface PlaybackHistoryPage {
  items: PlaybackEntry[];
  next_cursor: PlaybackCursor | null;
}
export type LibraryBrowseItem = Omit<AccountLibraryFolder, 'kind'> & LibraryVideoMetadata & { kind: LibraryCategory; viewed_at?: number };
export type LibraryBrowsePage = Omit<AccountLibraryPage, 'items' | 'total'> & { items: LibraryBrowseItem[]; total: number | null };
