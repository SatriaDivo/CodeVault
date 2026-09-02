pub mod cache_analyzer;
pub mod recommendation;
pub mod scorer;

pub use recommendation::generate_recommendations;
pub use scorer::calculate_project_score;
pub use cache_analyzer::{analyze_global_caches, analyze_duplicate_dependencies_from_manifests};
