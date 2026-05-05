use std::{
    path::PathBuf,
    sync::{Arc, Mutex},
    time::{Duration, Instant},
};

use anyhow::Context;
use cortex_core::cache::MemoryCache;
use cortex_storage::db::Database;

#[derive(Clone)]
pub struct DashboardState {
    pub started_at: Instant,
    pub db_path: PathBuf,
    pub allow_lan: bool,
    pub cache: MemoryCache,
    pub last_cache_refresh_at: Arc<Mutex<Option<String>>>,
}

impl DashboardState {
    pub fn new(db_path: PathBuf, allow_lan: bool) -> Self {
        Self {
            started_at: Instant::now(),
            db_path,
            allow_lan,
            cache: MemoryCache::new(),
            last_cache_refresh_at: Arc::new(Mutex::new(None)),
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

    pub fn cache_get_json(&self, ns: &str, key: &str) -> Option<serde_json::Value> {
        self.cache
            .get(ns, key)
            .and_then(|s| serde_json::from_str(&s).ok())
    }

    pub fn cache_put_json(
        &self,
        ns: &str,
        key: &str,
        value: &serde_json::Value,
        ttl: Duration,
    ) {
        if let Ok(s) = serde_json::to_string(value) {
            self.cache.put(ns, key, s, Some(ttl));
        }
    }
}
