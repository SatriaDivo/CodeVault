use crate::db::connection::DbState;
use crate::db::queries::{
    get_dashboard_stats as query_dashboard_stats, get_project_detail as query_project_detail,
    get_projects as query_projects,
};
use crate::models::{DashboardStats, ProjectDetail, ProjectFilter, ProjectSort, ProjectSummary};
use tauri::{command, State};

#[command]
pub async fn get_projects(
    state: State<'_, DbState>,
    filter: Option<ProjectFilter>,
    sort: Option<ProjectSort>,
    limit: Option<i64>,
    offset: Option<i64>,
) -> Result<Vec<ProjectSummary>, String> {
    let conn = state.lock().map_err(|e| e.to_string())?;
    query_projects(&conn, filter, sort, limit, offset).map_err(|e| e.to_string())
}

#[command]
pub async fn get_project_detail(
    state: State<'_, DbState>,
    project_id: String,
) -> Result<Option<ProjectDetail>, String> {
    let conn = state.lock().map_err(|e| e.to_string())?;
    query_project_detail(&conn, &project_id).map_err(|e| e.to_string())
}

#[command]
pub async fn get_dashboard_stats(
    state: State<'_, DbState>,
    path_prefix: Option<String>,
) -> Result<DashboardStats, String> {
    // Acquire the lock ONCE and clone all data needed by the analyzer.
    // Re-locking DbState inside one Tauri command can deadlock if the mutex
    // is poisoned; single acquisition keeps the call atomic.
    let mut stats;
    let all_manifests;
    {
        let conn = state.lock().map_err(|e| e.to_string())?;
        stats = query_dashboard_stats(&conn, path_prefix).map_err(|e| e.to_string())?;
        all_manifests = crate::engines::analyzer::cache_analyzer::get_node_manifests(&conn);
    }

    stats.global_caches = crate::engines::analyzer::cache_analyzer::analyze_global_caches();
    stats.duplicate_dependencies =
        crate::engines::analyzer::cache_analyzer::analyze_duplicate_dependencies_from_manifests(
            all_manifests,
        );

    Ok(stats)
}
