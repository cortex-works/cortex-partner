use std::{
    collections::HashMap,
    sync::{Arc, Mutex},
    time::{Duration, Instant},
};

struct Entry {
    value: String,
    expires_at: Option<Instant>,
}

impl Entry {
    fn is_expired(&self) -> bool {
        self.expires_at.map_or(false, |t| Instant::now() >= t)
    }
}

#[derive(Debug, Default, Clone)]
pub struct CacheStats {
    pub entries: usize,
    pub hits: u64,
    pub misses: u64,
    pub expired: u64,
    pub puts: u64,
}

struct Inner {
    data: HashMap<(String, String), Entry>,
    hits: u64,
    misses: u64,
    expired: u64,
    puts: u64,
}

impl Inner {
    fn new() -> Self {
        Self {
            data: HashMap::new(),
            hits: 0,
            misses: 0,
            expired: 0,
            puts: 0,
        }
    }
}

#[derive(Clone)]
pub struct MemoryCache {
    inner: Arc<Mutex<Inner>>,
}

impl MemoryCache {
    pub fn new() -> Self {
        Self {
            inner: Arc::new(Mutex::new(Inner::new())),
        }
    }

    pub fn get(&self, namespace: &str, key: &str) -> Option<String> {
        let mut inner = self.inner.lock().unwrap_or_else(|p| p.into_inner());
        let cache_key = (namespace.to_string(), key.to_string());
        let outcome = match inner.data.get(&cache_key) {
            None => 0i8,
            Some(entry) if entry.is_expired() => -1i8,
            Some(_) => 1i8,
        };
        match outcome {
            1 => {
                inner.hits += 1;
                inner.data.get(&cache_key).map(|e| e.value.clone())
            }
            -1 => {
                inner.expired += 1;
                inner.misses += 1;
                inner.data.remove(&cache_key);
                None
            }
            _ => {
                inner.misses += 1;
                None
            }
        }
    }

    pub fn put(&self, namespace: &str, key: &str, value: String, ttl: Option<Duration>) {
        let mut inner = self.inner.lock().unwrap_or_else(|p| p.into_inner());
        let expires_at = ttl.map(|d| Instant::now() + d);
        inner.data.insert(
            (namespace.to_string(), key.to_string()),
            Entry { value, expires_at },
        );
        inner.puts += 1;
    }

    pub fn invalidate(&self, namespace: &str, key: &str) {
        let mut inner = self.inner.lock().unwrap_or_else(|p| p.into_inner());
        inner.data.remove(&(namespace.to_string(), key.to_string()));
    }

    pub fn clear_namespace(&self, namespace: &str) {
        let mut inner = self.inner.lock().unwrap_or_else(|p| p.into_inner());
        inner.data.retain(|(ns, _), _| ns != namespace);
    }

    pub fn stats(&self) -> CacheStats {
        let inner = self.inner.lock().unwrap_or_else(|p| p.into_inner());
        CacheStats {
            entries: inner.data.len(),
            hits: inner.hits,
            misses: inner.misses,
            expired: inner.expired,
            puts: inner.puts,
        }
    }
}

impl Default for MemoryCache {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::thread;

    #[test]
    fn test_put_and_get_hit() {
        let cache = MemoryCache::new();
        cache.put("ns", "k1", "value1".into(), None);
        assert_eq!(cache.get("ns", "k1"), Some("value1".to_string()));
        let stats = cache.stats();
        assert_eq!(stats.hits, 1);
        assert_eq!(stats.misses, 0);
        assert_eq!(stats.puts, 1);
    }

    #[test]
    fn test_miss() {
        let cache = MemoryCache::new();
        assert_eq!(cache.get("ns", "missing"), None);
        let stats = cache.stats();
        assert_eq!(stats.misses, 1);
        assert_eq!(stats.hits, 0);
    }

    #[test]
    fn test_ttl_expiry() {
        let cache = MemoryCache::new();
        cache.put("ns", "k1", "v".into(), Some(Duration::from_millis(1)));
        thread::sleep(Duration::from_millis(20));
        assert_eq!(cache.get("ns", "k1"), None);
        let stats = cache.stats();
        assert_eq!(stats.expired, 1);
    }

    #[test]
    fn test_no_ttl_durable() {
        let cache = MemoryCache::new();
        cache.put("ns", "k1", "v".into(), None);
        thread::sleep(Duration::from_millis(10));
        assert_eq!(cache.get("ns", "k1"), Some("v".to_string()));
    }

    #[test]
    fn test_clear_namespace() {
        let cache = MemoryCache::new();
        cache.put("ns_a", "k1", "v1".into(), None);
        cache.put("ns_a", "k2", "v2".into(), None);
        cache.put("ns_b", "k1", "v3".into(), None);
        cache.clear_namespace("ns_a");
        assert_eq!(cache.get("ns_a", "k1"), None);
        assert_eq!(cache.get("ns_a", "k2"), None);
        assert_eq!(cache.get("ns_b", "k1"), Some("v3".to_string()));
    }

    #[test]
    fn test_stats_update() {
        let cache = MemoryCache::new();
        cache.put("ns", "k", "v".into(), None);
        cache.put("ns", "k2", "v2".into(), None);
        cache.get("ns", "k");
        cache.get("ns", "k");
        cache.get("ns", "missing");
        let stats = cache.stats();
        assert_eq!(stats.puts, 2);
        assert_eq!(stats.hits, 2);
        assert_eq!(stats.misses, 1);
        assert_eq!(stats.entries, 2);
    }

    #[test]
    fn test_invalidate() {
        let cache = MemoryCache::new();
        cache.put("ns", "k", "v".into(), None);
        cache.invalidate("ns", "k");
        assert_eq!(cache.get("ns", "k"), None);
    }
}
