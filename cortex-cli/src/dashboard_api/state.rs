use std::{path::PathBuf, time::Instant};

use anyhow::Context;
use cortex_storage::db::Database;

#[derive(Clone)]
pub struct DashboardState {
    pub started_at: Instant,
    pub db_path: PathBuf,
    pub allow_lan: bool,
}

impl DashboardState {
    pub fn new(db_path: PathBuf, allow_lan: bool) -> Self {
        Self {
            started_at: Instant::now(),
            db_path,
            allow_lan,
        }
    }

    pub fn try_new(db_path: PathBuf, allow_lan: bool) -> anyhow::Result<Self> {
        if let Some(parent) = db_path.parent() {
            std::fs::create_dir_all(parent).with_context(|| {
                format!("failed to create data directory at {}", parent.display())
            })?;
        }

        let db = Database::open(&db_path)
            .with_context(|| format!("failed to open database at {}", db_path.display()))?;
        db.migrate()
            .with_context(|| format!("failed to migrate database at {}", db_path.display()))?;

        Ok(Self::new(db_path, allow_lan))
    }

    pub fn open_db(&self) -> anyhow::Result<Database> {
        Database::open(&self.db_path)
            .with_context(|| format!("failed to open database at {}", self.db_path.display()))
    }
}
