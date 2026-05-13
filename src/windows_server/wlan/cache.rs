use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use super::scan::NetworkInfo;

#[derive(Debug, Clone)]
pub struct WlanCache {
    networks: Vec<NetworkInfo>,
    last_update: Option<Instant>,
    max_age: Duration,
}

impl WlanCache {
    pub fn new(max_age: Duration) -> Self {
        Self {
            networks: Vec::new(),
            last_update: None,
            max_age,
        }
    }

    pub fn update(&mut self, networks: Vec<NetworkInfo>) {
        self.networks = networks;
        self.last_update = Some(Instant::now());
    }

    pub fn is_valid(&self) -> bool {
        if let Some(last_update) = self.last_update {
            if last_update.elapsed() < self.max_age && !self.networks.is_empty() {
                return true;
            }
        }
        false
    }

    pub fn get_networks(&self) -> &[NetworkInfo] {
        &self.networks
    }

    pub fn clear(&mut self) {
        self.networks.clear();
        self.last_update = None;
    }

    pub fn age(&self) -> Option<Duration> {
        self.last_update.map(|t| t.elapsed())
    }
}

pub struct WlanCacheManager {
    cache: Arc<Mutex<WlanCache>>,
}

impl WlanCacheManager {
    pub fn new(max_age: Duration) -> Self {
        Self {
            cache: Arc::new(Mutex::new(WlanCache::new(max_age))),
        }
    }

    pub fn get_cache(&self) -> Arc<Mutex<WlanCache>> {
        Arc::clone(&self.cache)
    }

    pub fn update(&self, networks: Vec<NetworkInfo>) {
        let mut cache = self.cache.lock().unwrap();
        cache.update(networks);
    }

    pub fn is_valid(&self) -> bool {
        let cache = self.cache.lock().unwrap();
        cache.is_valid()
    }

    pub fn get_networks(&self) -> Option<Vec<NetworkInfo>> {
        let cache = self.cache.lock().unwrap();
        if cache.is_valid() {
            Some(cache.networks.clone())
        } else {
            None
        }
    }

    pub fn clear(&self) {
        let mut cache = self.cache.lock().unwrap();
        cache.clear();
    }
}

impl Default for WlanCacheManager {
    fn default() -> Self {
        Self::new(Duration::from_secs(30))
    }
}
