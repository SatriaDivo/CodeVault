use crate::models::{Project, ScoreBreakdown};
use chrono::Utc;

pub struct ComputedScore {
    pub total_score: i64,
    pub star_rating: i64,
    pub breakdown: ScoreBreakdown,
}

fn exp_decay(days: f64, half_life_days: f64) -> f64 {
    if days < 0.0 {
        return 100.0;
    }
    // Score = 100 * (0.5 ^ (days / half_life))
    100.0 * (0.5_f64.powf(days / half_life_days))
}

fn linear_decay(days: f64, max_days: f64) -> f64 {
    if days <= 0.0 {
        100.0
    } else if days >= max_days {
        0.0
    } else {
        100.0 * (1.0 - (days / max_days))
    }
}

pub fn calculate_project_score(project: &Project) -> ComputedScore {
    let now = Utc::now().timestamp();
    let mut total_weight = 0.0;
    let mut weighted_sum = 0.0;
    let mut signals_used = 0;

    // 1. Git Recency (Weight: 30%, Half-life: 60 days)
    let git_score = if let Some(commit_at) = project.last_git_commit_at {
        let days = ((now - commit_at).max(0) as f64) / 86400.0;
        let score = exp_decay(days, 60.0);
        total_weight += 0.30;
        weighted_sum += score * 0.30;
        signals_used += 1;
        Some(score)
    } else {
        None
    };

    // 2. Last Modified Recency (Weight: 20%, Half-life: 45 days)
    let mod_score = {
        let mod_at = project.last_modified_at.unwrap_or(project.created_at);
        let days = ((now - mod_at).max(0) as f64) / 86400.0;
        let score = exp_decay(days, 45.0);
        total_weight += 0.20;
        weighted_sum += score * 0.20;
        signals_used += 1;
        score
    };

    // 3. IDE Recent Files (Weight: 25%, Half-life: 30 days) - best effort
    let opened_score = if let Some(opened_at) = project.last_opened_at {
        let days = ((now - opened_at).max(0) as f64) / 86400.0;
        let score = exp_decay(days, 30.0);
        total_weight += 0.25;
        weighted_sum += score * 0.25;
        signals_used += 1;
        Some(score)
    } else {
        None
    };

    // 4. Dependency / Env Freshness (Weight: 15%, Linear: 180 days)
    let env_freshness_score = {
        let env_at = project
            .last_env_updated_at
            .or(project.last_modified_at)
            .unwrap_or(project.created_at);
        let days = ((now - env_at).max(0) as f64) / 86400.0;
        let score = linear_decay(days, 180.0);
        total_weight += 0.15;
        weighted_sum += score * 0.15;
        signals_used += 1;
        score
    };

    // 5. Build Recency (Weight: 10%, Half-life: 30 days)
    let build_score = if let Some(build_at) = project.last_build_at {
        let days = ((now - build_at).max(0) as f64) / 86400.0;
        let score = exp_decay(days, 30.0);
        total_weight += 0.10;
        weighted_sum += score * 0.10;
        signals_used += 1;
        Some(score)
    } else {
        None
    };

    // Renormalize if some signals are missing
    let final_score_val = if total_weight > 0.0 {
        (weighted_sum / total_weight).round() as i64
    } else {
        50
    };

    let total_score = final_score_val.clamp(0, 100);

    // Map to star rating: 1 to 5
    let star_rating = match total_score {
        81..=100 => 5,
        61..=80 => 4,
        41..=60 => 3,
        21..=40 => 2,
        _ => 1,
    };

    ComputedScore {
        total_score,
        star_rating,
        breakdown: ScoreBreakdown {
            git_recency_score: git_score,
            modified_recency_score: mod_score,
            opened_recency_score: opened_score,
            env_freshness_score,
            build_recency_score: build_score,
            signals_used,
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_recent_project_scores_5_stars() {
        let now = Utc::now().timestamp();
        let project = Project {
            id: "test1".to_string(),
            scan_root_id: None,
            path: "/path/to/active".to_string(),
            name: "active-app".to_string(),
            project_types: vec!["node".to_string()],
            manifest_files: vec!["package.json".to_string()],
            manifest_hash: None,
            root_mtime: Some(now),
            git_present: true,
            last_git_commit_at: Some(now - 3600), // 1 hour ago
            last_opened_at: Some(now - 7200),
            last_modified_at: Some(now - 1800),
            last_env_updated_at: Some(now - 86400),
            last_build_at: Some(now - 3600),
            total_size_bytes: 500_000_000,
            source_size_bytes: 100_000_000,
            env_size_bytes: 400_000_000,
            is_archived: false,
            last_scanned_at: Some(now),
            created_at: now - 86400 * 30,
            updated_at: now,
        };

        let result = calculate_project_score(&project);
        assert!(result.total_score >= 80);
        assert_eq!(result.star_rating, 5);
    }

    #[test]
    fn test_dormant_project_scores_1_or_2_stars() {
        let now = Utc::now().timestamp();
        let one_year_ago = now - (86400 * 365);
        let project = Project {
            id: "test2".to_string(),
            scan_root_id: None,
            path: "/path/to/dormant".to_string(),
            name: "dormant-app".to_string(),
            project_types: vec!["python".to_string()],
            manifest_files: vec!["requirements.txt".to_string()],
            manifest_hash: None,
            root_mtime: Some(one_year_ago),
            git_present: true,
            last_git_commit_at: Some(one_year_ago),
            last_opened_at: None,
            last_modified_at: Some(one_year_ago),
            last_env_updated_at: Some(one_year_ago),
            last_build_at: None,
            total_size_bytes: 2_000_000_000,
            source_size_bytes: 200_000_000,
            env_size_bytes: 1_800_000_000,
            is_archived: false,
            last_scanned_at: Some(now),
            created_at: one_year_ago,
            updated_at: now,
        };

        let result = calculate_project_score(&project);
        assert!(result.total_score <= 40);
        assert!(result.star_rating <= 2);
    }
}
