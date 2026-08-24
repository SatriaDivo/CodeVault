use std::fs::File;
use std::io::{BufRead, BufReader};
use std::path::Path;

pub struct GitInfo {
    pub present: bool,
    pub last_commit_at: Option<i64>,
}

pub fn inspect_git(dir: &Path) -> GitInfo {
    let git_dir = dir.join(".git");
    if !git_dir.exists() {
        return GitInfo {
            present: false,
            last_commit_at: None,
        };
    }

    let mut last_commit = None;

    // Check HEAD log (.git/logs/HEAD) which records the timestamp of the latest git actions
    let head_log = git_dir.join("logs").join("HEAD");
    if head_log.exists() {
        if let Ok(file) = File::open(&head_log) {
            let reader = BufReader::new(file);
            let mut last_line = None;
            for line in reader.lines().flatten() {
                if !line.trim().is_empty() {
                    last_line = Some(line);
                }
            }

            if let Some(line) = last_line {
                // Line format: <old-sha> <new-sha> Name <email> <unix-timestamp> <timezone-offset>\t<message>
                if let Some(tab_idx) = line.find('\t') {
                    let author_part = &line[..tab_idx];
                    let tokens: Vec<&str> = author_part.split_whitespace().collect();
                    if tokens.len() >= 2 {
                        // The second to last token is usually the unix timestamp
                        if let Ok(ts) = tokens[tokens.len() - 2].parse::<i64>() {
                            last_commit = Some(ts);
                        }
                    }
                }
            }
        }
    }

    // Fallback: check mtime of .git/index or .git/HEAD
    if last_commit.is_none() {
        if let Ok(meta) = git_dir.join("index").metadata() {
            if let Ok(modified) = meta.modified() {
                if let Ok(duration) = modified.duration_since(std::time::UNIX_EPOCH) {
                    last_commit = Some(duration.as_secs() as i64);
                }
            }
        }
    }

    GitInfo {
        present: true,
        last_commit_at: last_commit,
    }
}
