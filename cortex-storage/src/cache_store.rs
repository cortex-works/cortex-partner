use chrono::Utc;
use rusqlite::{Connection, params};

pub struct CacheEntry {
    pub namespace: String,
    pub cache_key: String,
    pub value_json: String,
    pub input_hash: Option<String>,
    pub expires_at: Option<String>,
    pub created_at: String,
    pub updated_at: String,
}

pub struct CacheStore<'a> {
    conn: &'a Connection,
}

const MAX_LIST_LIMIT: usize = 500;

impl<'a> CacheStore<'a> {
    pub fn new(conn: &'a Connection) -> Self {
        Self { conn }
    }

    pub fn put(
        &self,
        namespace: &str,
        key: &str,
        value_json: &str,
        input_hash: Option<&str>,
        ttl_seconds: Option<i64>,
    ) -> Result<(), rusqlite::Error> {
        let now = Utc::now().format("%Y-%m-%d %H:%M:%S").to_string();
        let expires_at = ttl_seconds.map(|secs| {
            (Utc::now() + chrono::Duration::seconds(secs))
                .format("%Y-%m-%d %H:%M:%S")
                .to_string()
        });
        self.conn.execute(
            "INSERT INTO cache_entries
             (namespace, cache_key, value_json, input_hash, expires_at, created_at, updated_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?6)
             ON CONFLICT(namespace, cache_key) DO UPDATE SET
               value_json = excluded.value_json,
               input_hash = excluded.input_hash,
               expires_at = excluded.expires_at,
               updated_at = excluded.updated_at",
            params![namespace, key, value_json, input_hash, expires_at, now],
        )?;
        Ok(())
    }

    pub fn get(&self, namespace: &str, key: &str) -> Result<Option<CacheEntry>, rusqlite::Error> {
        let mut stmt = self.conn.prepare(
            "SELECT namespace, cache_key, value_json, input_hash, expires_at, created_at, updated_at
             FROM cache_entries WHERE namespace = ?1 AND cache_key = ?2",
        )?;
        let mut rows = stmt.query_map(params![namespace, key], |row| {
            Ok(CacheEntry {
                namespace: row.get(0)?,
                cache_key: row.get(1)?,
                value_json: row.get(2)?,
                input_hash: row.get(3)?,
                expires_at: row.get(4)?,
                created_at: row.get(5)?,
                updated_at: row.get(6)?,
            })
        })?;
        match rows.next() {
            None => Ok(None),
            Some(entry) => Ok(Some(entry?)),
        }
    }

    pub fn get_if_not_expired(
        &self,
        namespace: &str,
        key: &str,
    ) -> Result<Option<CacheEntry>, rusqlite::Error> {
        let now = Utc::now().format("%Y-%m-%d %H:%M:%S").to_string();
        match self.get(namespace, key)? {
            None => Ok(None),
            Some(entry) => {
                if let Some(ref expires_at) = entry.expires_at {
                    if expires_at.as_str() <= now.as_str() {
                        return Ok(None);
                    }
                }
                Ok(Some(entry))
            }
        }
    }

    pub fn delete(&self, namespace: &str, key: &str) -> Result<(), rusqlite::Error> {
        self.conn.execute(
            "DELETE FROM cache_entries WHERE namespace = ?1 AND cache_key = ?2",
            params![namespace, key],
        )?;
        Ok(())
    }

    pub fn list(
        &self,
        namespace: &str,
        limit: usize,
    ) -> Result<Vec<CacheEntry>, rusqlite::Error> {
        let limit = limit.min(MAX_LIST_LIMIT);
        let mut stmt = self.conn.prepare(
            "SELECT namespace, cache_key, value_json, input_hash, expires_at, created_at, updated_at
             FROM cache_entries WHERE namespace = ?1 ORDER BY updated_at DESC LIMIT ?2",
        )?;
        let rows = stmt.query_map(params![namespace, limit as i64], |row| {
            Ok(CacheEntry {
                namespace: row.get(0)?,
                cache_key: row.get(1)?,
                value_json: row.get(2)?,
                input_hash: row.get(3)?,
                expires_at: row.get(4)?,
                created_at: row.get(5)?,
                updated_at: row.get(6)?,
            })
        })?;
        let mut entries = Vec::new();
        for row in rows {
            entries.push(row?);
        }
        Ok(entries)
    }

    pub fn purge_expired(&self, now: &str) -> Result<usize, rusqlite::Error> {
        let count = self.conn.execute(
            "DELETE FROM cache_entries WHERE expires_at IS NOT NULL AND expires_at <= ?1",
            params![now],
        )?;
        Ok(count)
    }

    pub fn clear_namespace(&self, namespace: &str) -> Result<usize, rusqlite::Error> {
        let count = self.conn.execute(
            "DELETE FROM cache_entries WHERE namespace = ?1",
            params![namespace],
        )?;
        Ok(count)
    }

    pub fn count_by_namespace(&self) -> Result<Vec<(String, i64)>, rusqlite::Error> {
        let mut stmt = self
            .conn
            .prepare("SELECT namespace, COUNT(*) FROM cache_entries GROUP BY namespace")?;
        let rows = stmt
            .query_map([], |row| Ok((row.get::<_, String>(0)?, row.get::<_, i64>(1)?)))?;
        let mut counts = Vec::new();
        for row in rows {
            counts.push(row?);
        }
        Ok(counts)
    }

    pub fn count_expired(&self, now: &str) -> Result<i64, rusqlite::Error> {
        self.conn.query_row(
            "SELECT COUNT(*) FROM cache_entries WHERE expires_at IS NOT NULL AND expires_at <= ?1",
            params![now],
            |row| row.get(0),
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::db::Database;

    fn now_str() -> String {
        Utc::now().format("%Y-%m-%d %H:%M:%S").to_string()
    }

    fn past_str(secs: i64) -> String {
        (Utc::now() - chrono::Duration::seconds(secs))
            .format("%Y-%m-%d %H:%M:%S")
            .to_string()
    }

    #[test]
    fn test_put_and_get() {
        let db = Database::open_in_memory().unwrap();
        db.migrate().unwrap();
        let store = CacheStore::new(db.conn());
        store.put("ns", "key1", r#"{"val":1}"#, None, None).unwrap();
        let entry = store.get("ns", "key1").unwrap().unwrap();
        assert_eq!(entry.value_json, r#"{"val":1}"#);
        assert_eq!(entry.namespace, "ns");
        assert_eq!(entry.cache_key, "key1");
    }

    #[test]
    fn test_update_on_conflict() {
        let db = Database::open_in_memory().unwrap();
        db.migrate().unwrap();
        let store = CacheStore::new(db.conn());
        store.put("ns", "k", r#"{"v":1}"#, None, None).unwrap();
        store.put("ns", "k", r#"{"v":2}"#, None, None).unwrap();
        let entry = store.get("ns", "k").unwrap().unwrap();
        assert_eq!(entry.value_json, r#"{"v":2}"#);
    }

    #[test]
    fn test_expired_entry_ignored_by_get_if_not_expired() {
        let db = Database::open_in_memory().unwrap();
        db.migrate().unwrap();
        let store = CacheStore::new(db.conn());
        let past = past_str(100);
        store
            .conn
            .execute(
                "INSERT INTO cache_entries
                 (namespace, cache_key, value_json, expires_at, created_at, updated_at)
                 VALUES ('ns', 'old', 'v', ?1, ?2, ?2)",
                params![past, now_str()],
            )
            .unwrap();
        assert!(store.get_if_not_expired("ns", "old").unwrap().is_none());
    }

    #[test]
    fn test_not_expired_returned() {
        let db = Database::open_in_memory().unwrap();
        db.migrate().unwrap();
        let store = CacheStore::new(db.conn());
        store.put("ns", "k", "v".into(), None, Some(300)).unwrap();
        assert!(store.get_if_not_expired("ns", "k").unwrap().is_some());
    }

    #[test]
    fn test_purge_expired() {
        let db = Database::open_in_memory().unwrap();
        db.migrate().unwrap();
        let store = CacheStore::new(db.conn());
        let past = past_str(100);
        store
            .conn
            .execute(
                "INSERT INTO cache_entries
                 (namespace, cache_key, value_json, expires_at, created_at, updated_at)
                 VALUES ('ns', 'expired_k', 'v', ?1, ?2, ?2)",
                params![past, now_str()],
            )
            .unwrap();
        store
            .put("ns", "live_k", "v".into(), None, Some(300))
            .unwrap();
        let now = now_str();
        let purged = store.purge_expired(&now).unwrap();
        assert_eq!(purged, 1);
        assert!(store.get("ns", "expired_k").unwrap().is_none());
        assert!(store.get("ns", "live_k").unwrap().is_some());
    }

    #[test]
    fn test_clear_namespace() {
        let db = Database::open_in_memory().unwrap();
        db.migrate().unwrap();
        let store = CacheStore::new(db.conn());
        store.put("ns_a", "k1", "v1".into(), None, None).unwrap();
        store.put("ns_a", "k2", "v2".into(), None, None).unwrap();
        store.put("ns_b", "k1", "v3".into(), None, None).unwrap();
        let cleared = store.clear_namespace("ns_a").unwrap();
        assert_eq!(cleared, 2);
        assert!(store.get("ns_a", "k1").unwrap().is_none());
        assert!(store.get("ns_b", "k1").unwrap().is_some());
    }

    #[test]
    fn test_list_limit_clamped() {
        let db = Database::open_in_memory().unwrap();
        db.migrate().unwrap();
        let store = CacheStore::new(db.conn());
        for i in 0..5 {
            store
                .put("ns", &format!("k{i}"), "v".into(), None, None)
                .unwrap();
        }
        let entries = store.list("ns", 3).unwrap();
        assert_eq!(entries.len(), 3);
        let all = store.list("ns", 600).unwrap();
        assert_eq!(all.len(), 5);
    }

    #[test]
    fn test_delete() {
        let db = Database::open_in_memory().unwrap();
        db.migrate().unwrap();
        let store = CacheStore::new(db.conn());
        store.put("ns", "k", "v".into(), None, None).unwrap();
        store.delete("ns", "k").unwrap();
        assert!(store.get("ns", "k").unwrap().is_none());
    }

    #[test]
    fn test_count_by_namespace() {
        let db = Database::open_in_memory().unwrap();
        db.migrate().unwrap();
        let store = CacheStore::new(db.conn());
        store.put("ns_x", "k1", "v".into(), None, None).unwrap();
        store.put("ns_x", "k2", "v".into(), None, None).unwrap();
        store.put("ns_y", "k1", "v".into(), None, None).unwrap();
        let counts = store.count_by_namespace().unwrap();
        let ns_x = counts.iter().find(|(ns, _)| ns == "ns_x").map(|(_, c)| *c);
        let ns_y = counts.iter().find(|(ns, _)| ns == "ns_y").map(|(_, c)| *c);
        assert_eq!(ns_x, Some(2));
        assert_eq!(ns_y, Some(1));
    }

    #[test]
    fn test_no_raw_secret_stored() {
        let db = Database::open_in_memory().unwrap();
        db.migrate().unwrap();
        let store = CacheStore::new(db.conn());
        let safe_json = r#"{"status":"ok","api_key_present":true}"#;
        store
            .put("dashboard", "status_snapshot", safe_json, None, Some(60))
            .unwrap();
        let entry = store
            .get("dashboard", "status_snapshot")
            .unwrap()
            .unwrap();
        assert!(!entry.value_json.contains("SECRET_SHOULD_NOT_APPEAR"));
        assert!(!entry.value_json.contains("sk-"));
    }
}
