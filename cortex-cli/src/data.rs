use std::path::PathBuf;

use cortex_core::valve::hash_input;

fn data_dir() -> PathBuf {
    std::env::var("CORTEX_DATA_DIR")
        .map(PathBuf::from)
        .unwrap_or_else(|_| {
            let home = std::env::var("HOME")
                .or_else(|_| std::env::var("USERPROFILE"))
                .unwrap_or_else(|_| ".".into());
            PathBuf::from(home).join(".cortex")
        })
}

fn db_path() -> PathBuf {
    data_dir().join("cortex.db")
}

fn backup_dir() -> PathBuf {
    data_dir().join("backups")
}

fn open_db() -> anyhow::Result<cortex_storage::db::Database> {
    let path = db_path();
    if !path.exists() {
        anyhow::bail!(
            "No database found at {}. Start the dashboard first.",
            path.display()
        );
    }
    let db = cortex_storage::db::Database::open(&path)?;
    db.migrate()?;
    Ok(db)
}

pub fn run_data_status(json: bool) -> anyhow::Result<()> {
    let dir = data_dir();
    let dbp = db_path();
    let db_exists = dbp.exists();
    let db_size = if db_exists {
        std::fs::metadata(&dbp).map(|m| m.len()).unwrap_or(0)
    } else {
        0
    };
    let bdir = backup_dir();
    let backup_count = if bdir.exists() {
        std::fs::read_dir(&bdir).map(|rd| rd.count()).unwrap_or(0)
    } else {
        0
    };

    let mut probe_count = 0i64;
    let mut exec_count = 0i64;
    if db_exists
        && let Ok(db) = open_db()
    {
        probe_count = db.list_provider_probes(1).unwrap_or_default().len() as i64;
        exec_count = db.list_real_exec_requests(1).unwrap_or_default().len() as i64;
    }

    if json {
        let out = serde_json::json!({
            "data_dir": dir.to_string_lossy(),
            "db_path": dbp.to_string_lossy(),
            "db_exists": db_exists,
            "db_size_bytes": db_size,
            "backup_dir": bdir.to_string_lossy(),
            "backup_count": backup_count,
            "provider_probe_count": probe_count,
            "real_execution_count": exec_count,
        });
        println!("{}", serde_json::to_string_pretty(&out).unwrap_or_default());
    } else {
        println!("=== Local Data Status ===");
        println!("  data_dir: {}", dir.display());
        println!("  db_path: {}", dbp.display());
        println!("  db_exists: {}", db_exists);
        println!("  db_size: {} bytes", db_size);
        println!("  backups: {} ({})", backup_count, bdir.display());
        println!("  provider_probes: {}", probe_count);
        println!("  real_executions: {}", exec_count);
        if !db_exists {
            println!();
            println!("  No database found. Start the dashboard to create one.");
            println!("  Run: cortex dashboard serve");
        }
    }
    Ok(())
}

pub fn run_data_export(output: &str) -> anyhow::Result<()> {
    let out_path = PathBuf::from(output);
    let db = open_db()?;

    let status = serde_json::json!({
        "app": "cortex-partner",
        "version": "0.1.0-alpha",
        "exported_at": chrono::Utc::now().to_rfc3339(),
        "db_path": db_path().to_string_lossy(),
    });

    let probes: Vec<serde_json::Value> = db
        .list_provider_probes(100)
        .unwrap_or_default()
        .iter()
        .map(|r| {
            serde_json::json!({
                "provider_id": r.provider_id,
                "model_id": r.model_id,
                "status": r.status,
                "latency_ms": r.latency_ms,
                "created_at": r.created_at,
            })
        })
        .collect();

    let execs: Vec<serde_json::Value> = db
        .list_real_exec_requests(100)
        .unwrap_or_default()
        .iter()
        .map(|r| {
            serde_json::json!({
                "request_id": r.request_id,
                "status": r.status,
                "provider_id": r.provider_id,
                "model_id": r.model_id,
                "created_at": r.created_at,
            })
        })
        .collect();

    let report = serde_json::json!({
        "export_status": status,
        "provider_probes": probes,
        "real_executions": execs,
        "warning": "This export contains safe summaries only. No API keys, raw prompts, or raw outputs.",
    });

    let readme = format!(
        "# Cortex Partner v0.1 Local Alpha — Export\n\n\
         Exported: {}\n\
         DB path: {}\n\n\
         Safe summaries only. No API keys, raw prompts, or raw outputs.\n\
         For full backup: cortex data backup\n",
        chrono::Utc::now().to_rfc3339(),
        db_path().display(),
    );

    std::fs::create_dir_all(&out_path)?;
    std::fs::write(out_path.join("README_EXPORT.md"), readme)?;
    std::fs::write(
        out_path.join("report.json"),
        serde_json::to_string_pretty(&report)?,
    )?;
    println!("Export created: {}", out_path.display());
    Ok(())
}

pub fn run_data_backup(output: Option<&str>) -> anyhow::Result<()> {
    let dbp = db_path();
    if !dbp.exists() {
        anyhow::bail!("No database found at {}", dbp.display());
    }
    let bdir = backup_dir();
    std::fs::create_dir_all(&bdir)?;
    let timestamp = chrono::Utc::now().format("%Y%m%dT%H%M%S").to_string();
    let backup_file = match output {
        Some(p) => PathBuf::from(p),
        None => bdir.join(format!("cortex-backup-{}.db", timestamp)),
    };
    std::fs::copy(&dbp, &backup_file)?;
    let size = std::fs::metadata(&backup_file)
        .map(|m| m.len())
        .unwrap_or(0);
    let checksum = hash_input(&std::fs::read_to_string(&backup_file).unwrap_or_default());
    let meta = serde_json::json!({
        "backup_timestamp": chrono::Utc::now().to_rfc3339(),
        "app_version": "0.1.0-alpha",
        "db_size_bytes": size,
        "checksum": checksum,
        "source_db_path": dbp.to_string_lossy(),
    });
    std::fs::write(
        backup_file.with_extension("meta.json"),
        serde_json::to_string_pretty(&meta)?,
    )?;
    println!("Backup created: {} ({} bytes)", backup_file.display(), size);
    Ok(())
}

pub fn run_data_backups() -> anyhow::Result<()> {
    let bdir = backup_dir();
    if !bdir.exists() {
        println!("No backups found. Run: cortex data backup");
        return Ok(());
    }
    println!("=== Backups ===");
    if let Ok(entries) = std::fs::read_dir(&bdir) {
        for entry in entries.flatten() {
            let path = entry.path();
            if path.extension().map(|e| e == "db").unwrap_or(false) {
                let size = std::fs::metadata(&path).map(|m| m.len()).unwrap_or(0);
                println!(
                    "  {} ({} bytes)",
                    path.file_name().unwrap().to_string_lossy(),
                    size
                );
            }
        }
    }
    Ok(())
}

pub fn run_data_restore_dry_run(path: &str) -> anyhow::Result<()> {
    let restore_path = PathBuf::from(path);
    if !restore_path.exists() {
        anyhow::bail!("Backup file not found: {}", path);
    }
    let size = std::fs::metadata(&restore_path)
        .map(|m| m.len())
        .unwrap_or(0);
    println!("=== Restore Dry Run ===");
    println!("  source: {}", restore_path.display());
    println!("  size: {} bytes", size);
    println!("  target: {}", db_path().display());
    println!("  WARNING: This would overwrite the current database.");
    println!("  Always create a backup first: cortex data backup");
    Ok(())
}

pub fn run_data_reset_demo() -> anyhow::Result<()> {
    let dbp = db_path();
    if !dbp.exists() {
        println!("No database found. Nothing to reset.");
        return Ok(());
    }
    let db = open_db()?;
    let store = cortex_storage::db::PartnerStore::new(db.conn());
    let _ = store.delete_scorecard_by_source_and_partner("", "synthetic_dev");
    println!("Demo data reset: synthetic entries removed.");
    Ok(())
}

pub fn run_data_reset_all(dry_run: bool, confirm: Option<&str>) -> anyhow::Result<()> {
    let dbp = db_path();
    if !dbp.exists() {
        println!("No database found. Nothing to reset.");
        return Ok(());
    }
    let size = std::fs::metadata(&dbp).map(|m| m.len()).unwrap_or(0);
    if dry_run {
        println!("=== Reset All — Dry Run ===");
        println!("  Would delete: {}", dbp.display());
        println!("  Size: {} bytes", size);
        println!("  .env and config files are NOT affected.");
        println!("  Run with --confirm delete-local-alpha-data to proceed.");
        return Ok(());
    }
    if confirm != Some("delete-local-alpha-data") {
        anyhow::bail!(
            "Run with --confirm delete-local-alpha-data to proceed, or --dry-run to preview."
        );
    }
    let bdir = backup_dir();
    std::fs::create_dir_all(&bdir)?;
    let timestamp = chrono::Utc::now().format("%Y%m%dT%H%M%S").to_string();
    let backup_file = bdir.join(format!("cortex-pre-reset-{}.db", timestamp));
    std::fs::copy(&dbp, &backup_file)?;
    println!("Pre-reset backup: {}", backup_file.display());
    std::fs::remove_file(&dbp)?;
    let _ = std::fs::remove_file(dbp.with_extension("db-wal"));
    let _ = std::fs::remove_file(dbp.with_extension("db-shm"));
    println!("All local data deleted. DB will be recreated on next dashboard start.");
    Ok(())
}
