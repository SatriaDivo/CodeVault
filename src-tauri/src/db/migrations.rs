use rusqlite::{Connection, Result};

pub fn run_migrations(conn: &Connection) -> Result<()> {
    conn.execute_batch(
        "
        CREATE TABLE IF NOT EXISTS scan_roots (
            id                    TEXT PRIMARY KEY,
            path                  TEXT NOT NULL UNIQUE,
            label                 TEXT,
            last_scan_started_at  INTEGER,
            last_scan_finished_at INTEGER,
            total_projects_found  INTEGER DEFAULT 0,
            created_at            INTEGER NOT NULL
        );

        CREATE TABLE IF NOT EXISTS projects (
            id                    TEXT PRIMARY KEY,
            scan_root_id          TEXT REFERENCES scan_roots(id) ON DELETE CASCADE,
            path                  TEXT NOT NULL UNIQUE,
            name                  TEXT NOT NULL,
            project_types         TEXT NOT NULL,
            manifest_files        TEXT NOT NULL,
            manifest_hash         TEXT,
            root_mtime            INTEGER,
            git_present           INTEGER NOT NULL DEFAULT 0,
            last_git_commit_at    INTEGER,
            last_opened_at        INTEGER,
            last_modified_at      INTEGER,
            last_env_updated_at   INTEGER,
            last_build_at         INTEGER,
            total_size_bytes      INTEGER NOT NULL DEFAULT 0,
            source_size_bytes     INTEGER NOT NULL DEFAULT 0,
            env_size_bytes        INTEGER NOT NULL DEFAULT 0,
            is_archived           INTEGER NOT NULL DEFAULT 0,
            last_scanned_at       INTEGER,
            created_at            INTEGER NOT NULL,
            updated_at            INTEGER NOT NULL
        );

        CREATE INDEX IF NOT EXISTS idx_projects_scan_root ON projects(scan_root_id);
        CREATE INDEX IF NOT EXISTS idx_projects_archived  ON projects(is_archived);
        CREATE INDEX IF NOT EXISTS idx_projects_types     ON projects(project_types);

        CREATE TABLE IF NOT EXISTS environments (
            id             TEXT PRIMARY KEY,
            project_id     TEXT NOT NULL REFERENCES projects(id) ON DELETE CASCADE,
            kind           TEXT NOT NULL,
            path           TEXT NOT NULL,
            size_bytes     INTEGER NOT NULL DEFAULT 0,
            is_regenerable INTEGER NOT NULL DEFAULT 1,
            scanned_at     INTEGER NOT NULL
        );

        CREATE INDEX IF NOT EXISTS idx_env_project ON environments(project_id);
        CREATE INDEX IF NOT EXISTS idx_env_kind    ON environments(kind);

        CREATE TABLE IF NOT EXISTS project_scores (
            id                     TEXT PRIMARY KEY,
            project_id             TEXT NOT NULL REFERENCES projects(id) ON DELETE CASCADE,
            total_score            INTEGER NOT NULL,
            star_rating            INTEGER NOT NULL,
            git_recency_score      REAL,
            modified_recency_score REAL,
            opened_recency_score   REAL,
            env_freshness_score    REAL,
            build_recency_score    REAL,
            signals_used           INTEGER NOT NULL,
            computed_at            INTEGER NOT NULL
        );

        CREATE INDEX IF NOT EXISTS idx_scores_project ON project_scores(project_id);
        CREATE INDEX IF NOT EXISTS idx_scores_rating  ON project_scores(star_rating);

        CREATE TABLE IF NOT EXISTS recommendations (
            id                     TEXT PRIMARY KEY,
            project_id             TEXT NOT NULL REFERENCES projects(id) ON DELETE CASCADE,
            environment_id         TEXT REFERENCES environments(id) ON DELETE CASCADE,
            action_type            TEXT NOT NULL,
            target_path            TEXT NOT NULL,
            target_folder_name     TEXT,
            reason                 TEXT NOT NULL,
            potential_saving_bytes INTEGER NOT NULL,
            is_dismissed           INTEGER NOT NULL DEFAULT 0,
            created_at             INTEGER NOT NULL
        );

        CREATE INDEX IF NOT EXISTS idx_rec_project   ON recommendations(project_id);
        CREATE INDEX IF NOT EXISTS idx_rec_dismissed ON recommendations(is_dismissed);

        CREATE TABLE IF NOT EXISTS confirmation_tokens (
            token       TEXT PRIMARY KEY,
            action_type TEXT NOT NULL,
            target_path TEXT NOT NULL,
            target_hash TEXT,
            created_at  INTEGER NOT NULL,
            expires_at  INTEGER NOT NULL,
            consumed_at INTEGER
        );

        CREATE TABLE IF NOT EXISTS archive_records (
            id                      TEXT PRIMARY KEY,
            project_id              TEXT NOT NULL REFERENCES projects(id) ON DELETE CASCADE,
            original_path           TEXT NOT NULL,
            archive_path            TEXT NOT NULL,
            manifest_snapshot       TEXT NOT NULL,
            total_source_size_bytes INTEGER NOT NULL,
            archive_size_bytes      INTEGER NOT NULL,
            compression_ratio       REAL NOT NULL,
            archived_at             INTEGER NOT NULL,
            archive_hash            TEXT,
            entry_count             INTEGER,
            archive_format          TEXT NOT NULL DEFAULT 'tar.zst'
        );

        CREATE TABLE IF NOT EXISTS cleanup_history (
            id               TEXT PRIMARY KEY,
            project_id       TEXT REFERENCES projects(id) ON DELETE SET NULL,
            environment_id   TEXT,
            path_deleted     TEXT NOT NULL,
            size_freed_bytes INTEGER NOT NULL,
            token_used       TEXT NOT NULL,
            deleted_at       INTEGER NOT NULL
        );

        CREATE TABLE IF NOT EXISTS restore_history (
            id               TEXT PRIMARY KEY,
            archive_id       TEXT REFERENCES archive_records(id) ON DELETE SET NULL,
            destination_path TEXT NOT NULL,
            outcome          TEXT NOT NULL,
            warnings         TEXT,
            error_message    TEXT,
            restored_at      INTEGER NOT NULL
        );

        CREATE TABLE IF NOT EXISTS settings (
            key        TEXT PRIMARY KEY,
            value      TEXT NOT NULL,
            updated_at INTEGER NOT NULL
        );

        CREATE TABLE IF NOT EXISTS cleanup_policies (
            id                      TEXT PRIMARY KEY,
            name                    TEXT NOT NULL,
            condition_days_inactive INTEGER NOT NULL,
            target_env_kind         TEXT NOT NULL,
            auto_delete             INTEGER NOT NULL DEFAULT 0,
            created_at              INTEGER NOT NULL
        );

        -- Seed initial default settings if empty
        INSERT OR IGNORE INTO settings (key, value, updated_at) VALUES
            ('archive_destination', '', strftime('%s', 'now')),
            ('scanner_threads', '4', strftime('%s', 'now')),
            ('auto_scan_interval', 'never', strftime('%s', 'now')),
            ('auto_recompute_scores', 'true', strftime('%s', 'now'));

        -- Phase 6: archive integrity columns. ALTER TABLE is idempotent only when
        -- the column does not exist. We detect each column via pragma_table_info
        -- inside a separate execute_block to avoid hard failure on re-runs.
        ",
    )?;

    // Idempotent column adds for archive_records integrity (Phase 6).
    let has_hash = conn
        .prepare("SELECT 1 FROM pragma_table_info('archive_records') WHERE name = 'archive_hash'")?
        .exists([])?;
    if !has_hash {
        conn.execute_batch("ALTER TABLE archive_records ADD COLUMN archive_hash TEXT;")?;
    }
    let has_count = conn
        .prepare("SELECT 1 FROM pragma_table_info('archive_records') WHERE name = 'entry_count'")?
        .exists([])?;
    if !has_count {
        conn.execute_batch("ALTER TABLE archive_records ADD COLUMN entry_count INTEGER;")?;
    }
    let has_fmt = conn
        .prepare(
            "SELECT 1 FROM pragma_table_info('archive_records') WHERE name = 'archive_format'",
        )?
        .exists([])?;
    if !has_fmt {
        conn.execute_batch(
            "ALTER TABLE archive_records ADD COLUMN archive_format TEXT NOT NULL DEFAULT 'tar.zst';",
        )?;
    }

    // F-901 P0 fix: prevent double-consumption of confirmation tokens.
    // Add a partial UNIQUE index on confirmation_tokens.token where
    // consumed_at IS NOT NULL. This guarantees at the DB level that a
    // single token can only be marked consumed once.
    conn.execute_batch(
        "CREATE UNIQUE INDEX IF NOT EXISTS idx_conf_tokens_consumed
         ON confirmation_tokens(token) WHERE consumed_at IS NOT NULL;",
    )?;

    Ok(())
}
