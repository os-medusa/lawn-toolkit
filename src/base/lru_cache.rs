// SPDX-FileCopyrightText: 2026 Reion Wong <reionwong@gmail.com>
// SPDX-License-Identifier: BSD-3-Clause

use linked_hash_map::LinkedHashMap;
use std::hash::Hash;
/// Cost-limited LRU. Lookup promotes; a contains query does not.
pub struct LruCache<K: Hash + Eq, V> {
    entries: LinkedHashMap<K, (V, usize)>,
    max_cost: usize,
    total_cost: usize,
}
impl<K: Hash + Eq, V> Default for LruCache<K, V> {
    fn default() -> Self {
        Self::new(100)
    }
}
impl<K: Hash + Eq, V> LruCache<K, V> {
    pub fn new(max_cost: usize) -> Self {
        Self {
            entries: LinkedHashMap::new(),
            max_cost,
            total_cost: 0,
        }
    }
    pub fn insert(&mut self, key: K, value: V, cost: usize) -> bool {
        self.remove(&key);
        if cost > self.max_cost {
            return false;
        }
        self.trim(self.max_cost - cost);
        self.entries.insert(key, (value, cost));
        self.total_cost += cost;
        true
    }
    pub fn find(&mut self, key: &K) -> Option<&mut V> {
        self.entries.get_refresh(key).map(|(v, _)| v)
    }
    pub fn contains(&self, key: &K) -> bool {
        self.entries.contains_key(key)
    }
    pub fn remove(&mut self, key: &K) -> bool {
        if let Some((_, cost)) = self.entries.remove(key) {
            self.total_cost -= cost;
            true
        } else {
            false
        }
    }
    pub fn clear(&mut self) {
        self.entries.clear();
        self.total_cost = 0
    }
    pub fn size(&self) -> usize {
        self.entries.len()
    }
    pub fn total_cost(&self) -> usize {
        self.total_cost
    }
    pub fn max_cost(&self) -> usize {
        self.max_cost
    }
    pub fn set_max_cost(&mut self, cost: usize) {
        self.max_cost = cost;
        self.trim(cost)
    }
    fn trim(&mut self, limit: usize) {
        while self.total_cost > limit {
            let (_, (_, cost)) = self.entries.pop_front().unwrap();
            self.total_cost -= cost
        }
    }
}
