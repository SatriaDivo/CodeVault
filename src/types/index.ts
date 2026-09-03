export interface ScanRoot {
  id: string;
  path: string;
  label: string | null;
  last_scan_started_at: number | null;
  last_scan_finished_at: number | null;
  total_projects_found: number;
  created_at: number;
}

export interface ProjectSummary {
  id: string;
  name: string;
  path: string;
  project_types: string[];
  total_size_bytes: number;
  source_size_bytes: number;
  env_size_bytes: number;
  score: number;
  star_rating: number;
  is_archived: boolean;
  git_present: boolean;
  last_modified_at: number | null;
  last_git_commit_at: number | null;
}

export interface Environment {
  id: string;
  project_id: string;
  kind: string;
  path: string;
  size_bytes: number;
  is_regenerable: boolean;
  scanned_at: number;
}

export interface ScoreBreakdown {
  git_recency_score: number | null;
  modified_recency_score: number;
  opened_recency_score: number | null;
  env_freshness_score: number;
  build_recency_score: number | null;
  signals_used: number;
}

export interface ProjectDetail {
  summary: ProjectSummary;
  environments: Environment[];
  score_breakdown: ScoreBreakdown;
}

export interface LanguageCount {
  language: string;
  count: number;
  total_bytes: number;
}

export interface DashboardStats {
  total_projects: number;
  total_storage_bytes: number;
  potential_savings_bytes: number;
  inactive_projects_count: number;
  archive_candidates_count: number;
  language_distribution: LanguageCount[];
  global_caches: any[];
  duplicate_dependencies: any[];
}

export interface Recommendation {
  id: string;
  project_id: string;
  project_name: string;
  project_path: string;
  environment_id: string | null;
  action_type: 'delete_env' | 'archive_project';
  target_folder_name: string | null;
  target_path: string;
  reason: string;
  potential_saving_bytes: number;
  star_rating: number;
  is_dismissed: boolean;
}

export interface ConfirmationToken {
  token: string;
  action_type: string;
  target_path: string;
  target_hash: string | null;
  expires_at: number;
}

export interface CleanupResult {
  success: boolean;
  error?: string;
  size_freed_bytes?: number;
}

export interface ArchiveRecord {
  id: string;
  project_id: string;
  original_path: string;
  archive_path: string;
  total_source_size_bytes: number;
  archive_size_bytes: number;
  compression_ratio: number;
  archived_at: number;
  archive_hash?: string | null;
  entry_count?: number | null;
  archive_format?: string | null;
}

export interface RestoreOutcome {
  archive_id: string;
  outcome: string; // "success" | "partial" | "failed"
  warnings: string[];
  error_message: string | null;
}

export interface EnvKindSize {
  kind: string;
  total_bytes: number;
}

export interface ProjectTypeSize {
  project_type: string;
  total_bytes: number;
}

export interface StorageAnalytics {
  total_disk_used_bytes: number;
  total_env_used_bytes: number;
  top_environments: EnvKindSize[];
  project_types_storage: ProjectTypeSize[];
}

export interface CleanupPolicy {
  id: string;
  name: string;
  condition_days_inactive: number;
  target_env_kind: string;
  auto_delete: boolean;
  created_at: number;
}

export interface ScanProgressPayload {
  files_scanned: number;
  projects_found: number;
  current_path: string;
}

export interface ScanCompletePayload {
  total_projects: number;
  total_size_bytes: number;
  duration_ms: number;
}
