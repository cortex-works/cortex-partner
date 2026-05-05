use std::{path::PathBuf, time::Instant};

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
}
