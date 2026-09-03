use crate::models::{Environment, Project, Recommendation};
use chrono::Utc;
use ulid::Ulid;

pub fn generate_recommendations(
    project: &Project,
    environments: &[Environment],
    star_rating: i64,
) -> Vec<Recommendation> {
    let mut recs = Vec::new();
    let now = Utc::now().timestamp();
    let days_inactive = if let Some(last_mod) = project.last_modified_at {
        ((now - last_mod).max(0) / 86400).max(1)
    } else {
        30
    };

    // 1. Environment cleanup recommendations (for inactive or large regenerable envs)
    for env in environments {
        if env.is_regenerable && env.size_bytes > 50 * 1024 * 1024 {
            // > 50MB
            if star_rating <= 2 || days_inactive >= 60 {
                let folder_name = std::path::Path::new(&env.path)
                    .file_name()
                    .map(|f| f.to_string_lossy().to_string())
                    .unwrap_or_else(|| env.kind.clone());

                let reason = format!(
                    "Unused for {} days — {} can be cleanly re-installed later",
                    days_inactive, folder_name
                );

                recs.push(Recommendation {
                    id: Ulid::new().to_string(),
                    project_id: project.id.clone(),
                    project_name: project.name.clone(),
                    project_path: project.path.clone(),
                    environment_id: Some(env.id.clone()),
                    action_type: "delete_env".to_string(),
                    target_folder_name: Some(folder_name),
                    target_path: env.path.clone(),
                    reason,
                    potential_saving_bytes: env.size_bytes,
                    star_rating,
                    is_dismissed: false,
                });
            }
        }
    }

    // 2. Full project archive recommendation (for 1-star projects)
    if star_rating == 1 && project.total_size_bytes > 100 * 1024 * 1024 && !project.is_archived {
        let reason = format!(
            "Archive Candidate — untouched for {} days. Compress source & remove heavy packages.",
            days_inactive
        );

        let potential_savings = project.env_size_bytes + (project.source_size_bytes / 2); // ~50% zstd source reduction

        recs.push(Recommendation {
            id: Ulid::new().to_string(),
            project_id: project.id.clone(),
            project_name: project.name.clone(),
            project_path: project.path.clone(),
            environment_id: None,
            action_type: "archive_project".to_string(),
            target_folder_name: Some(project.name.clone()),
            target_path: project.path.clone(),
            reason,
            potential_saving_bytes: potential_savings,
            star_rating,
            is_dismissed: false,
        });
    }

    recs
}
