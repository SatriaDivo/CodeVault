use crate::models::*;
use rusqlite::{params, Connection, Result};
use std::collections::HashMap;

pub fn get_scan_roots(conn: &Connection) -> Result<Vec<ScanRoot>> {
    let mut stmt = conn.prepare(
        "SELECT id, path, label, last_scan_started_at, last_scan_finished_at, total_projects_found, created_at 
         FROM scan_roots ORDER BY created_at DESC"
    )?;

    let rows = stmt.query_map([], |row| {
        Ok(ScanRoot {
            id: row.get(0)?,
            path: row.get(1)?,
            label: row.get(2)?,
            last_scan_started_at: row.get(3)?,
            last_scan_finished_at: row.get(4)?,
            total_projects_found: row.get(5)?,
            created_at: row.get(6)?,
        })
    })?;

    let mut list = Vec::new();
    for r in rows {
        list.push(r?);
    }
    Ok(list)
}

pub fn upsert_scan_root(conn: &Connection, root: &ScanRoot) -> Result<String> {
    let mut stmt = conn.prepare(
        "INSERT INTO scan_roots (id, path, label, last_scan_started_at, last_scan_finished_at, total_projects_found, created_at)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)
         ON CONFLICT(path) DO UPDATE SET
            last_scan_started_at = excluded.last_scan_started_at,
            last_scan_finished_at = excluded.last_scan_finished_at,
            total_projects_found = excluded.total_projects_found
         RETURNING id"
    )?;

    let actual_id: String = stmt.query_row(
        params![
            root.id,
            root.path,
            root.label,
            root.last_scan_started_at,
            root.last_scan_finished_at,
            root.total_projects_found,
            root.created_at
        ],
        |row| row.get(0),
    )?;

    Ok(actual_id)
}

pub fn seed_scan_root(conn: &Connection, root: &ScanRoot) -> Result<()> {
    conn.execute(
        "INSERT OR IGNORE INTO scan_roots (id, path, label, last_scan_started_at, last_scan_finished_at, total_projects_found, created_at)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
        params![
            root.id,
            root.path,
            root.label,
            root.last_scan_started_at,
            root.last_scan_finished_at,
            root.total_projects_found,
            root.created_at
        ],
    )?;
    Ok(())
}

pub fn upsert_project(conn: &Connection, project: &Project) -> Result<String> {
    let types_json =
        serde_json::to_string(&project.project_types).unwrap_or_else(|_| "[]".to_string());
    let manifests_json =
        serde_json::to_string(&project.manifest_files).unwrap_or_else(|_| "[]".to_string());

    let actual_id: String = conn.query_row(
        "INSERT INTO projects (
            id, scan_root_id, path, name, project_types, manifest_files, manifest_hash,
            root_mtime, git_present, last_git_commit_at, last_opened_at, last_modified_at,
            last_env_updated_at, last_build_at, total_size_bytes, source_size_bytes,
            env_size_bytes, is_archived, last_scanned_at, created_at, updated_at
        ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15, ?16, ?17, ?18, ?19, ?20, ?21)
        ON CONFLICT(path) DO UPDATE SET
            scan_root_id = excluded.scan_root_id,
            name = excluded.name,
            project_types = excluded.project_types,
            manifest_files = excluded.manifest_files,
            manifest_hash = excluded.manifest_hash,
            root_mtime = excluded.root_mtime,
            git_present = excluded.git_present,
            last_git_commit_at = excluded.last_git_commit_at,
            last_opened_at = excluded.last_opened_at,
            last_modified_at = excluded.last_modified_at,
            last_env_updated_at = excluded.last_env_updated_at,
            last_build_at = excluded.last_build_at,
            total_size_bytes = excluded.total_size_bytes,
            source_size_bytes = excluded.source_size_bytes,
            env_size_bytes = excluded.env_size_bytes,
            is_archived = excluded.is_archived,
            last_scanned_at = excluded.last_scanned_at,
            updated_at = excluded.updated_at RETURNING id",
        params![
            project.id,
            project.scan_root_id,
            project.path,
            project.name,
            types_json,
            manifests_json,
            project.manifest_hash,
            project.root_mtime,
            if project.git_present { 1 } else { 0 },
            project.last_git_commit_at,
            project.last_opened_at,
            project.last_modified_at,
            project.last_env_updated_at,
            project.last_build_at,
            project.total_size_bytes,
            project.source_size_bytes,
            project.env_size_bytes,
            if project.is_archived { 1 } else { 0 },
            project.last_scanned_at,
            project.created_at,
            project.updated_at
        ],
        |row| row.get(0)
    )?;
    Ok(actual_id)
}

pub fn upsert_environment(conn: &Connection, env: &Environment) -> Result<()> {
    conn.execute(
        "INSERT INTO environments (id, project_id, kind, path, size_bytes, is_regenerable, scanned_at)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)
         ON CONFLICT(id) DO UPDATE SET
            size_bytes = excluded.size_bytes,
            is_regenerable = excluded.is_regenerable,
            scanned_at = excluded.scanned_at",
        params![
            env.id,
            env.project_id,
            env.kind,
            env.path,
            env.size_bytes,
            if env.is_regenerable { 1 } else { 0 },
            env.scanned_at
        ],
    )?;
    Ok(())
}

pub fn delete_project_environments(conn: &Connection, project_id: &str) -> Result<()> {
    conn.execute(
        "DELETE FROM environments WHERE project_id = ?1",
        params![project_id],
    )?;
    Ok(())
}

pub fn get_projects(
    conn: &Connection,
    filter: Option<ProjectFilter>,
    sort: Option<ProjectSort>,
    limit: Option<i64>,
    offset: Option<i64>,
) -> Result<Vec<ProjectSummary>> {
    let mut query = String::from(
        "SELECT p.id, p.name, p.path, p.project_types, p.total_size_bytes, p.source_size_bytes, 
                p.env_size_bytes, COALESCE(s.total_score, 0), COALESCE(s.star_rating, 3), 
                p.is_archived, p.git_present, p.last_modified_at, p.last_git_commit_at
         FROM projects p
         LEFT JOIN (
             SELECT project_id, total_score, star_rating, MAX(computed_at)
             FROM project_scores GROUP BY project_id
         ) s ON p.id = s.project_id
         WHERE 1=1 ",
    );

    let mut params_vec: Vec<rusqlite::types::Value> = Vec::new();

    if let Some(f) = filter {
        if let Some(archived) = f.is_archived {
            query.push_str(" AND p.is_archived = ? ");
            params_vec.push(rusqlite::types::Value::Integer(if archived {
                1
            } else {
                0
            }));
        } else {
            query.push_str(" AND p.is_archived = 0 ");
        }

        if let Some(min) = f.min_score {
            query.push_str(" AND COALESCE(s.star_rating, 3) >= ? ");
            params_vec.push(rusqlite::types::Value::Integer(min));
        }

        if let Some(max) = f.max_score {
            query.push_str(" AND COALESCE(s.star_rating, 3) <= ? ");
            params_vec.push(rusqlite::types::Value::Integer(max));
        }

        if let Some(search) = f.search_query {
            if !search.trim().is_empty() {
                query.push_str(" AND (p.name LIKE ? OR p.path LIKE ?) ");
                let pattern = format!("%{}%", search.trim());
                params_vec.push(rusqlite::types::Value::Text(pattern.clone()));
                params_vec.push(rusqlite::types::Value::Text(pattern));
            }
        }

        if let Some(prefix) = f.path_prefix {
            if !prefix.trim().is_empty() {
                // Ensure proper path prefixing for Windows
                let mut p = prefix.trim().to_string();
                if !p.ends_with('\\') && !p.ends_with('/') {
                    p.push('\\');
                }
                // Also handle old DB entries that may have \\?\ prefix from canonicalize()
                let unc_prefix = format!(r"\\?\{}", prefix.trim());
                let mut unc_p = unc_prefix.clone();
                if !unc_p.ends_with('\\') && !unc_p.ends_with('/') {
                    unc_p.push('\\');
                }
                query
                    .push_str(" AND (p.path = ? OR p.path LIKE ? OR p.path = ? OR p.path LIKE ?) ");
                params_vec.push(rusqlite::types::Value::Text(prefix.trim().to_string()));
                params_vec.push(rusqlite::types::Value::Text(format!("{}%", p)));
                params_vec.push(rusqlite::types::Value::Text(unc_prefix));
                params_vec.push(rusqlite::types::Value::Text(format!("{}%", unc_p)));
            }
        }
    } else {
        query.push_str(" AND p.is_archived = 0 ");
    }

    // Sort order
    if let Some(s) = sort {
        let dir = if s.order.to_lowercase() == "asc" {
            "ASC"
        } else {
            "DESC"
        };
        match s.field.as_str() {
            "size" => query.push_str(&format!(" ORDER BY p.total_size_bytes {}", dir)),
            "score" => query.push_str(&format!(" ORDER BY s.total_score {}", dir)),
            "name" => query.push_str(&format!(" ORDER BY p.name {}", dir)),
            "recent" => query.push_str(&format!(" ORDER BY p.last_modified_at {}", dir)),
            _ => query.push_str(" ORDER BY p.total_size_bytes DESC"),
        }
    } else {
        query.push_str(" ORDER BY p.total_size_bytes DESC");
    }

    if let Some(l) = limit {
        query.push_str(" LIMIT ? ");
        params_vec.push(rusqlite::types::Value::Integer(l));
        if let Some(o) = offset {
            query.push_str(" OFFSET ? ");
            params_vec.push(rusqlite::types::Value::Integer(o));
        }
    }

    let mut stmt = conn.prepare(&query)?;
    let param_refs: Vec<&dyn rusqlite::ToSql> = params_vec
        .iter()
        .map(|v| v as &dyn rusqlite::ToSql)
        .collect();
    let rows = stmt.query_map(param_refs.as_slice(), |row| {
        let types_str: String = row.get(3)?;
        let project_types: Vec<String> = serde_json::from_str(&types_str).unwrap_or_default();
        let is_archived_int: i64 = row.get(9)?;
        let git_present_int: i64 = row.get(10)?;

        Ok(ProjectSummary {
            id: row.get(0)?,
            name: row.get(1)?,
            path: row.get(2)?,
            project_types,
            total_size_bytes: row.get(4)?,
            source_size_bytes: row.get(5)?,
            env_size_bytes: row.get(6)?,
            score: row.get(7)?,
            star_rating: row.get(8)?,
            is_archived: is_archived_int == 1,
            git_present: git_present_int == 1,
            last_modified_at: row.get(11)?,
            last_git_commit_at: row.get(12)?,
        })
    })?;

    let mut list = Vec::new();
    for r in rows {
        list.push(r?);
    }
    Ok(list)
}

pub fn get_project_detail(conn: &Connection, project_id: &str) -> Result<Option<ProjectDetail>> {
    let summaries = get_projects(
        conn,
        Some(ProjectFilter {
            is_archived: None,
            ..Default::default()
        }),
        None,
        None,
        None,
    )?;

    let summary = match summaries.into_iter().find(|p| p.id == project_id) {
        Some(s) => s,
        None => return Ok(None),
    };

    // Query environments
    let mut env_stmt = conn.prepare(
        "SELECT id, project_id, kind, path, size_bytes, is_regenerable, scanned_at
         FROM environments WHERE project_id = ?1 ORDER BY size_bytes DESC",
    )?;
    let env_rows = env_stmt.query_map(params![project_id], |row| {
        let regen: i64 = row.get(5)?;
        Ok(Environment {
            id: row.get(0)?,
            project_id: row.get(1)?,
            kind: row.get(2)?,
            path: row.get(3)?,
            size_bytes: row.get(4)?,
            is_regenerable: regen == 1,
            scanned_at: row.get(6)?,
        })
    })?;
    let mut environments = Vec::new();
    for e in env_rows {
        environments.push(e?);
    }

    // Query score breakdown
    let mut score_stmt = conn.prepare(
        "SELECT git_recency_score, modified_recency_score, opened_recency_score,
                env_freshness_score, build_recency_score, signals_used
         FROM project_scores WHERE project_id = ?1 ORDER BY computed_at DESC LIMIT 1",
    )?;

    let score_breakdown = score_stmt
        .query_row(params![project_id], |row| {
            Ok(ScoreBreakdown {
                git_recency_score: row.get(0)?,
                modified_recency_score: row.get(1).unwrap_or(0.0),
                opened_recency_score: row.get(2)?,
                env_freshness_score: row.get(3).unwrap_or(0.0),
                build_recency_score: row.get(4)?,
                signals_used: row.get(5).unwrap_or(1),
            })
        })
        .unwrap_or(ScoreBreakdown {
            git_recency_score: None,
            modified_recency_score: 50.0,
            opened_recency_score: None,
            env_freshness_score: 50.0,
            build_recency_score: None,
            signals_used: 2,
        });

    Ok(Some(ProjectDetail {
        summary,
        environments,
        score_breakdown,
    }))
}

pub fn get_dashboard_stats(
    conn: &Connection,
    path_prefix: Option<String>,
) -> Result<DashboardStats> {
    let mut path_filter = String::new();
    let mut params_vec: Vec<rusqlite::types::Value> = Vec::new();

    if let Some(ref prefix) = path_prefix {
        if !prefix.trim().is_empty() {
            let mut p = prefix.trim().to_string();
            if !p.ends_with('\\') && !p.ends_with('/') {
                p.push('\\');
            }
            path_filter =
                String::from(" AND (p.path = ? OR p.path LIKE ? OR p.path = ? OR p.path LIKE ?) ");
            // We'll push these parameters multiple times if we use them in subqueries,
            // or we can just join the subqueries.
        }
    }

    // To make it simpler, we join the projects table in the subqueries if we have a path_filter
    let savings_query = if path_prefix.is_some() && !path_filter.is_empty() {
        "SELECT SUM(r.potential_saving_bytes) FROM recommendations r INNER JOIN projects p ON r.project_id = p.id WHERE r.is_dismissed = 0 AND p.is_archived = 0 "
    } else {
        "SELECT SUM(r.potential_saving_bytes) FROM recommendations r WHERE r.is_dismissed = 0"
    };

    let inactive_query = if path_prefix.is_some() && !path_filter.is_empty() {
        "SELECT COUNT(DISTINCT s.project_id) FROM project_scores s INNER JOIN projects p ON s.project_id = p.id WHERE s.star_rating <= 2 AND p.is_archived = 0 "
    } else {
        "SELECT COUNT(DISTINCT s.project_id) FROM project_scores s WHERE s.star_rating <= 2"
    };

    let archive_query = if path_prefix.is_some() && !path_filter.is_empty() {
        "SELECT COUNT(DISTINCT s.project_id) FROM project_scores s INNER JOIN projects p ON s.project_id = p.id WHERE s.star_rating = 1 AND p.is_archived = 0 "
    } else {
        "SELECT COUNT(DISTINCT s.project_id) FROM project_scores s WHERE s.star_rating = 1"
    };

    let query = format!(
        "SELECT 
            COUNT(p.id) as total_projects,
            COALESCE(SUM(p.total_size_bytes), 0) as total_storage,
            COALESCE((
                {} {}
            ), 0) as potential_savings,
            COALESCE((
                {} {}
            ), 0) as inactive_projects,
            COALESCE((
                {} {}
            ), 0) as archive_candidates
         FROM projects p
         WHERE p.is_archived = 0 {}",
        savings_query,
        path_filter,
        inactive_query,
        path_filter,
        archive_query,
        path_filter,
        path_filter
    );

    if let Some(prefix) = path_prefix {
        if !prefix.trim().is_empty() {
            let mut p = prefix.trim().to_string();
            if !p.ends_with('\\') && !p.ends_with('/') {
                p.push('\\');
            }
            let unc_prefix = format!(r"\\?\{}", prefix.trim());
            let mut unc_p = unc_prefix.clone();
            if !unc_p.ends_with('\\') && !unc_p.ends_with('/') {
                unc_p.push('\\');
            }
            let exact = rusqlite::types::Value::Text(prefix.trim().to_string());
            let like = rusqlite::types::Value::Text(format!("{}%", p));
            let unc_exact = rusqlite::types::Value::Text(unc_prefix);
            let unc_like = rusqlite::types::Value::Text(format!("{}%", unc_p));
            // We have 4 path_filters in the query, so we push the quad 4 times
            for _ in 0..4 {
                params_vec.push(exact.clone());
                params_vec.push(like.clone());
                params_vec.push(unc_exact.clone());
                params_vec.push(unc_like.clone());
            }
        }
    }

    let mut stmt = conn.prepare(&query)?;
    let param_refs: Vec<&dyn rusqlite::ToSql> = params_vec
        .iter()
        .map(|v| v as &dyn rusqlite::ToSql)
        .collect();

    let (
        total_projects,
        total_storage_bytes,
        potential_savings_bytes,
        inactive_projects_count,
        archive_candidates_count,
    ) = stmt.query_row(param_refs.as_slice(), |row| {
        Ok((
            row.get(0)?,
            row.get(1)?,
            row.get(2)?,
            row.get(3)?,
            row.get(4)?,
        ))
    })?;

    // Language distribution
    let lang_query = format!(
        "SELECT project_types, total_size_bytes FROM projects p WHERE is_archived = 0 {}",
        path_filter
    );
    let mut lang_stmt = conn.prepare(&lang_query)?;
    // We need 1 set of 4 params for the lang query path_filter
    let mut lang_params = Vec::new();
    if params_vec.len() >= 4 {
        lang_params.push(params_vec[0].clone());
        lang_params.push(params_vec[1].clone());
        lang_params.push(params_vec[2].clone());
        lang_params.push(params_vec[3].clone());
    }
    let lang_param_refs: Vec<&dyn rusqlite::ToSql> = lang_params
        .iter()
        .map(|v| v as &dyn rusqlite::ToSql)
        .collect();

    let mut lang_map: HashMap<String, (i64, i64)> = HashMap::new();
    let rows = lang_stmt.query_map(lang_param_refs.as_slice(), |row| {
        let types_str: String = row.get(0)?;
        let size: i64 = row.get(1)?;
        Ok((types_str, size))
    })?;

    for r in rows {
        let (types_str, size) = r?;
        let types: Vec<String> = serde_json::from_str(&types_str).unwrap_or_default();
        for t in types {
            let entry = lang_map.entry(t).or_insert((0, 0));
            entry.0 += 1;
            entry.1 += size;
        }
    }

    let mut language_distribution: Vec<LanguageCount> = lang_map
        .into_iter()
        .map(|(language, (count, total_bytes))| LanguageCount {
            language,
            count,
            total_bytes,
        })
        .collect();

    language_distribution.sort_by(|a, b| b.total_bytes.cmp(&a.total_bytes));

    Ok(DashboardStats {
        total_projects,
        total_storage_bytes,
        potential_savings_bytes,
        inactive_projects_count,
        archive_candidates_count,
        language_distribution,
        global_caches: vec![],
        duplicate_dependencies: vec![],
    })
}

pub fn get_recommendations(
    conn: &Connection,
    include_dismissed: bool,
) -> Result<Vec<Recommendation>> {
    let sql = if include_dismissed {
        "SELECT r.id, r.project_id, p.name, p.path, r.environment_id, r.action_type, 
                r.target_folder_name, r.target_path, r.reason, r.potential_saving_bytes, 
                COALESCE(s.star_rating, 2), r.is_dismissed
         FROM recommendations r
         JOIN projects p ON r.project_id = p.id
         LEFT JOIN (
             SELECT project_id, star_rating FROM project_scores GROUP BY project_id
         ) s ON p.id = s.project_id
         ORDER BY r.potential_saving_bytes DESC"
    } else {
        "SELECT r.id, r.project_id, p.name, p.path, r.environment_id, r.action_type, 
                r.target_folder_name, r.target_path, r.reason, r.potential_saving_bytes, 
                COALESCE(s.star_rating, 2), r.is_dismissed
         FROM recommendations r
         JOIN projects p ON r.project_id = p.id
         LEFT JOIN (
             SELECT project_id, star_rating FROM project_scores GROUP BY project_id
         ) s ON p.id = s.project_id
         WHERE r.is_dismissed = 0
         ORDER BY r.potential_saving_bytes DESC"
    };

    let mut stmt = conn.prepare(sql)?;
    let rows = stmt.query_map([], |row| {
        let dismissed_int: i64 = row.get(11)?;
        Ok(Recommendation {
            id: row.get(0)?,
            project_id: row.get(1)?,
            project_name: row.get(2)?,
            project_path: row.get(3)?,
            environment_id: row.get(4)?,
            action_type: row.get(5)?,
            target_folder_name: row.get(6)?,
            target_path: row.get(7)?,
            reason: row.get(8)?,
            potential_saving_bytes: row.get(9)?,
            star_rating: row.get(10)?,
            is_dismissed: dismissed_int == 1,
        })
    })?;

    let mut list = Vec::new();
    for r in rows {
        list.push(r?);
    }
    Ok(list)
}

pub fn get_archives(conn: &Connection) -> Result<Vec<ArchiveRecord>> {
    let mut stmt = conn.prepare(
        "SELECT id, project_id, original_path, archive_path, total_source_size_bytes,
                archive_size_bytes, compression_ratio, archived_at,
                archive_hash, entry_count, archive_format
         FROM archive_records ORDER BY archived_at DESC",
    )?;

    let rows = stmt.query_map([], |row| {
        Ok(ArchiveRecord {
            id: row.get(0)?,
            project_id: row.get(1)?,
            original_path: row.get(2)?,
            archive_path: row.get(3)?,
            total_source_size_bytes: row.get(4)?,
            archive_size_bytes: row.get(5)?,
            compression_ratio: row.get(6)?,
            archived_at: row.get(7)?,
            archive_hash: row.get(8)?,
            entry_count: row.get(9)?,
            archive_format: row.get(10)?,
        })
    })?;

    let mut list = Vec::new();
    for r in rows {
        list.push(r?);
    }
    Ok(list)
}

pub fn get_settings(conn: &Connection) -> Result<HashMap<String, String>> {
    let mut stmt = conn.prepare("SELECT key, value FROM settings")?;
    let rows = stmt.query_map([], |row| {
        Ok((row.get::<_, String>(0)?, row.get::<_, String>(1)?))
    })?;

    let mut map = HashMap::new();
    for r in rows {
        let (k, v) = r?;
        map.insert(k, v);
    }
    Ok(map)
}

pub fn set_setting(conn: &Connection, key: &str, value: &str) -> Result<()> {
    conn.execute(
        "INSERT INTO settings (key, value, updated_at) VALUES (?1, ?2, strftime('%s', 'now'))
         ON CONFLICT(key) DO UPDATE SET value = excluded.value, updated_at = excluded.updated_at",
        params![key, value],
    )?;
    Ok(())
}

pub fn get_storage_analytics(conn: &Connection) -> Result<crate::models::StorageAnalytics> {
    // Total space
    let total_disk_used_bytes: i64 = conn.query_row(
        "SELECT COALESCE(SUM(total_size_bytes), 0) FROM projects WHERE is_archived = 0",
        [],
        |row| row.get(0),
    )?;

    let total_env_used_bytes: i64 = conn.query_row(
        "SELECT COALESCE(SUM(env_size_bytes), 0) FROM projects WHERE is_archived = 0",
        [],
        |row| row.get(0),
    )?;

    // Top environments
    let mut stmt = conn.prepare(
        "SELECT kind, SUM(size_bytes) as total_size 
         FROM environments 
         GROUP BY kind 
         ORDER BY total_size DESC 
         LIMIT 10",
    )?;

    let env_rows = stmt.query_map([], |row| {
        Ok(crate::models::EnvKindSize {
            kind: row.get(0)?,
            total_bytes: row.get(1)?,
        })
    })?;

    let mut top_environments = Vec::new();
    for r in env_rows {
        top_environments.push(r?);
    }

    // Project types space
    let mut stmt =
        conn.prepare("SELECT project_types, total_size_bytes FROM projects WHERE is_archived = 0")?;
    let proj_rows = stmt.query_map([], |row| {
        let types_str: String = row.get(0)?;
        let size: i64 = row.get(1)?;
        Ok((types_str, size))
    })?;

    let mut lang_map: std::collections::HashMap<String, i64> = std::collections::HashMap::new();
    for r in proj_rows {
        let (types_str, size) = r?;
        let types: Vec<String> = serde_json::from_str(&types_str).unwrap_or_default();
        for t in types {
            *lang_map.entry(t).or_insert(0) += size;
        }
    }

    let mut project_types_storage: Vec<crate::models::ProjectTypeSize> = lang_map
        .into_iter()
        .map(
            |(project_type, total_bytes)| crate::models::ProjectTypeSize {
                project_type,
                total_bytes,
            },
        )
        .collect();

    project_types_storage.sort_by(|a, b| b.total_bytes.cmp(&a.total_bytes));

    Ok(crate::models::StorageAnalytics {
        total_disk_used_bytes,
        total_env_used_bytes,
        top_environments,
        project_types_storage,
    })
}

pub fn get_cleanup_policies(conn: &Connection) -> Result<Vec<crate::models::CleanupPolicy>> {
    let mut stmt = conn.prepare("SELECT id, name, condition_days_inactive, target_env_kind, auto_delete, created_at FROM cleanup_policies")?;
    let rows = stmt.query_map([], |row| {
        Ok(crate::models::CleanupPolicy {
            id: row.get(0)?,
            name: row.get(1)?,
            condition_days_inactive: row.get(2)?,
            target_env_kind: row.get(3)?,
            auto_delete: row.get::<_, i64>(4)? == 1,
            created_at: row.get(5)?,
        })
    })?;

    let mut policies = Vec::new();
    for r in rows {
        policies.push(r?);
    }
    Ok(policies)
}

pub fn add_cleanup_policy(conn: &Connection, policy: &crate::models::CleanupPolicy) -> Result<()> {
    conn.execute(
        "INSERT INTO cleanup_policies (id, name, condition_days_inactive, target_env_kind, auto_delete, created_at)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
        params![
            policy.id,
            policy.name,
            policy.condition_days_inactive,
            policy.target_env_kind,
            if policy.auto_delete { 1 } else { 0 },
            policy.created_at
        ],
    )?;
    Ok(())
}

pub fn delete_cleanup_policy(conn: &Connection, id: &str) -> Result<()> {
    conn.execute("DELETE FROM cleanup_policies WHERE id = ?1", params![id])?;
    Ok(())
}
