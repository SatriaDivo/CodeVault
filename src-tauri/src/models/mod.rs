use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ScanRoot {
    pub id: String,
    pub path: String,
    pub label: Option<String>,
    pub last_scan_started_at: Option<i64>,
    pub last_scan_finished_at: Option<i64>,
    pub total_projects_found: i64,
    pub created_at: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Project {
    pub id: String,
    pub scan_root_id: Option<String>,
    pub path: String,
    pub name: String,
    pub project_types: Vec<String>,
    pub manifest_files: Vec<String>,
    pub manifest_hash: Option<String>,
    pub root_mtime: Option<i64>,
    pub git_present: bool,
    pub last_git_commit_at: Option<i64>,
    pub last_opened_at: Option<i64>,
    pub last_modified_at: Option<i64>,
    pub last_env_updated_at: Option<i64>,
    pub last_build_at: Option<i64>,
    pub total_size_bytes: i64,
    pub source_size_bytes: i64,
    pub env_size_bytes: i64,
    pub is_archived: bool,
    pub last_scanned_at: Option<i64>,
    pub created_at: i64,
    pub updated_at: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ProjectSummary {
    pub id: String,
    pub name: String,
    pub path: String,
    pub project_types: Vec<String>,
    pub total_size_bytes: i64,
    pub source_size_bytes: i64,
    pub env_size_bytes: i64,
    pub score: i64,
    pub star_rating: i64,
    pub is_archived: bool,
    pub git_present: bool,
    pub last_modified_at: Option<i64>,
    pub last_git_commit_at: Option<i64>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Environment {
    pub id: String,
    pub project_id: String,
    pub kind: String,
    pub path: String,
    pub size_bytes: i64,
    pub is_regenerable: bool,
    pub scanned_at: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ScoreBreakdown {
    pub git_recency_score: Option<f64>,
    pub modified_recency_score: f64,
    pub opened_recency_score: Option<f64>,
    pub env_freshness_score: f64,
    pub build_recency_score: Option<f64>,
    pub signals_used: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ProjectDetail {
    pub summary: ProjectSummary,
    pub environments: Vec<Environment>,
    pub score_breakdown: ScoreBreakdown,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GlobalCache {
    pub name: String,
    pub path: String,
    pub size_bytes: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DuplicateDependency {
    pub package_name: String,
    pub count: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DashboardStats {
    pub total_projects: i64,
    pub total_storage_bytes: i64,
    pub potential_savings_bytes: i64,
    pub inactive_projects_count: i64,
    pub archive_candidates_count: i64,
    pub language_distribution: Vec<LanguageCount>,
    pub global_caches: Vec<GlobalCache>,
    pub duplicate_dependencies: Vec<DuplicateDependency>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LanguageCount {
    pub language: String,
    pub count: i64,
    pub total_bytes: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Recommendation {
    pub id: String,
    pub project_id: String,
    pub project_name: String,
    pub project_path: String,
    pub environment_id: Option<String>,
    pub action_type: String, // "delete_env" | "archive_project"
    pub target_folder_name: Option<String>,
    pub target_path: String,
    pub reason: String,
    pub potential_saving_bytes: i64,
    pub star_rating: i64,
    pub is_dismissed: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ConfirmationToken {
    pub token: String,
    pub action_type: String,
    pub target_path: String,
    pub target_hash: Option<String>,
    pub expires_at: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CleanupResult {
    pub success: bool,
    pub error: Option<String>,
    pub size_freed_bytes: Option<i64>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ArchiveRecord {
    pub id: String,
    pub project_id: String,
    pub original_path: String,
    pub archive_path: String,
    pub total_source_size_bytes: i64,
    pub archive_size_bytes: i64,
    pub compression_ratio: f64,
    pub archived_at: i64,
    pub archive_hash: Option<String>,
    pub entry_count: Option<i64>,
    pub archive_format: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ArchiveResult {
    pub success: bool,
    pub error: Option<String>,
    pub archive_path: Option<String>,
    pub archive_size_bytes: Option<i64>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RestoreOutcome {
    pub archive_id: String,
    pub outcome: String, // "success" | "partial" | "failed"
    pub warnings: Vec<String>,
    pub error_message: Option<String>,
}

// IPC Filter and Sort Options
#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct ProjectFilter {
    pub types: Option<Vec<String>>,
    pub min_score: Option<i64>,
    pub max_score: Option<i64>,
    pub is_archived: Option<bool>,
    pub search_query: Option<String>,
    pub path_prefix: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct ProjectSort {
    pub field: String, // "size" | "score" | "name" | "recent"
    pub order: String, // "asc" | "desc"
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EnvKindSize {
    pub kind: String,
    pub total_bytes: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ProjectTypeSize {
    pub project_type: String,
    pub total_bytes: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StorageAnalytics {
    pub total_disk_used_bytes: i64,
    pub total_env_used_bytes: i64,
    pub top_environments: Vec<EnvKindSize>,
    pub project_types_storage: Vec<ProjectTypeSize>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CleanupPolicy {
    pub id: String,
    pub name: String,
    pub condition_days_inactive: i64,
    pub target_env_kind: String, // e.g. "node_modules", "target", "venv", or "ALL"
    pub auto_delete: bool,
    pub created_at: i64,
}
