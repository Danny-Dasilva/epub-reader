//! Bounded least-recently-used storage for complete generated sentences.
//! Keys decide when data becomes stale. The caller supplies an allocation cost
//! and must account for any temporary copies it creates outside this cache.
use std::collections::{BTreeSet, VecDeque};
use std::sync::{Arc, Weak};

/// Book allocation identity fences offsets; voice and input identity fence
/// model changes and frontend or alignment changes.
pub struct CacheKey<B, V, I> {
    pub book: Weak<B>,
    pub voice: Arc<V>,
    pub chapter: usize,
    pub sentence: usize,
    pub input: I,
}

impl<B, V, I: Clone> Clone for CacheKey<B, V, I> {
    fn clone(&self) -> Self {
        Self { book: self.book.clone(), voice: self.voice.clone(), chapter: self.chapter,
            sentence: self.sentence, input: self.input.clone() }
    }
}

impl<B, V: PartialEq, I: PartialEq> PartialEq for CacheKey<B, V, I> {
    fn eq(&self, other: &Self) -> bool {
        Weak::ptr_eq(&self.book, &other.book) && self.voice == other.voice
            && self.chapter == other.chapter && self.sentence == other.sentence && self.input == other.input
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RoomInsert { Inserted, Saved, Full, Oversized { frames: u64, rate: u32 }, Stale, Invalid }

/// Protect the selected sentence and nine successors, as in the web cache.
pub const PRELOAD_PROTECTED_SENTENCES: usize = 10;

/// The outer option distinguishes an unknown active mode from a known
/// unaligned one. A present but unusable aligner must not reuse cached audio.
pub fn matches_alignment_key<K: PartialEq>(active: Option<Option<&K>>, cached: Option<&K>) -> bool {
    active.is_some_and(|active| active == cached)
}

/// A missing model has a known unaligned mode; a present model that failed
/// to load has an unknown mode and must not silently reuse unaligned audio.
pub fn active_alignment_key<K>(precise: bool, model_missing: bool, loaded: Option<&K>) -> Option<Option<&K>> {
    if !precise { Some(None) }
    else if let Some(key) = loaded { Some(Some(key)) }
    else if model_missing { Some(None) }
    else { None }
}

pub struct SentenceCache<K, V> {
    limit: usize,
    used: usize,
    generation: u64,
    entries: VecDeque<(K, V, usize)>,
}

impl<K: PartialEq, V> SentenceCache<K, V> {
    pub const fn new(limit: usize) -> Self { Self { limit, used: 0, generation: 0, entries: VecDeque::new() } }

    /// In-flight synthesis from before a trim cannot repopulate the cache.
    pub fn clear(&mut self) { self.entries.clear(); self.used = 0; self.generation = self.generation.wrapping_add(1); }

    pub fn generation(&self) -> u64 { self.generation }

    /// Inspect retained keys without changing their LRU order.
    pub fn keys(&self) -> impl Iterator<Item = &K> {
        self.entries.iter().map(|(key, _, _)| key)
    }

    /// Return a key only if exactly one cached variant satisfies the caller's
    /// identity predicate. Inspection does not update LRU order.
    #[cfg(any(test, feature = "experimental-leokani-early-cache"))]
    pub fn unique_key(&self, mut matches: impl FnMut(&K) -> bool) -> Option<K> where K: Clone {
        let mut keys = self.keys().filter(|key| matches(key));
        let first = keys.next()?;
        if keys.next().is_some() { return None; }
        Some(first.clone())
    }

    pub fn insert_if_current(&mut self, generation: u64, key: K, value: V, cost: usize) -> bool {
        generation == self.generation && self.insert(key, value, cost)
    }

    /// Background preparation must not evict earlier prepared sentences to
    /// make room for later ones. Preserve playback's normal LRU behavior.
    pub fn insert_if_room(&mut self, generation: u64, key: K, value: V, cost: usize) -> RoomInsert {
        if generation != self.generation { return RoomInsert::Stale; }
        if cost == 0 || cost > self.limit { return RoomInsert::Invalid; }
        let old = self.entries.iter().find(|(candidate, _, _)| *candidate == key).map_or(0, |(_, _, cost)| *cost);
        if self.used.saturating_sub(old) > self.limit - cost { return RoomInsert::Full; }
        if self.insert(key, value, cost) { RoomInsert::Inserted } else { RoomInsert::Invalid }
    }

    pub fn retain(&mut self, mut keep: impl FnMut(&K) -> bool) {
        self.entries.retain(|(key, _, cost)| {
            if keep(key) { true } else { self.used -= *cost; false }
        });
    }

    pub fn get(&mut self, key: &K) -> Option<&V> {
        let index = self.entries.iter().position(|(candidate, _, _)| candidate == key)?;
        let entry = self.entries.remove(index)?;
        self.entries.push_back(entry);
        self.entries.back().map(|(_, value, _)| value)
    }

    /// Remove only the value that failed, never a replacement inserted while
    /// the caller was reading outside the cache lock.
    pub fn remove_if(&mut self, key: &K, predicate: impl FnOnce(&V) -> bool) -> bool {
        let Some(index) = self.entries.iter().position(|(candidate, _, _)| candidate == key) else { return false; };
        if !predicate(&self.entries[index].1) { return false; }
        if let Some((_, _, cost)) = self.entries.remove(index) { self.used -= cost; true } else { false }
    }

    pub fn insert(&mut self, key: K, value: V, cost: usize) -> bool {
        // Reject oversize or unaccounted entries without evicting useful data.
        if cost == 0 || cost > self.limit { return false; }
        if let Some(index) = self.entries.iter().position(|(candidate, _, _)| *candidate == key) {
            if let Some((_, _, old_cost)) = self.entries.remove(index) { self.used -= old_cost; }
        }
        while self.used > self.limit - cost {
            if let Some((_, _, old_cost)) = self.entries.pop_front() { self.used -= old_cost; }
            else { return false; }
        }
        self.used += cost;
        self.entries.push_back((key, value, cost));
        true
    }
}

/// Fill the near-term window first. Earlier sentences use spare space and
/// are the first candidates to evict for forward preparation.
pub fn insert_preload<B, Voice: PartialEq, Input: PartialEq, Value>(
    cache: &mut SentenceCache<CacheKey<B, Voice, Input>, Value>, generation: u64,
    key: CacheKey<B, Voice, Input>, value: Value, cost: usize, focus: usize,
) -> RoomInsert {
    if generation != cache.generation { return RoomInsert::Stale; }
    if key.sentence < focus { return cache.insert_if_room(generation, key, value, cost); }
    if cost == 0 || cost > cache.limit { return RoomInsert::Invalid; }
    let old = cache.entries.iter().find(|(candidate, _, _)| *candidate == key).map_or(0, |(_, _, cost)| *cost);
    let needed = cache.used.saturating_sub(old).saturating_add(cost).saturating_sub(cache.limit);
    if needed > 0 {
        let protected_end = focus.saturating_add(PRELOAD_PROTECTED_SENTENCES);
        let rolling = key.sentence >= protected_end;
        let mut candidates: Vec<_> = cache.entries.iter().enumerate().filter_map(|(i, (candidate, _, cost))| {
            let replaceable = candidate.sentence < focus || if rolling {
                candidate.sentence >= protected_end && *candidate != key
            } else { candidate.sentence > key.sentence };
            (candidate.book.ptr_eq(&key.book) && candidate.voice == key.voice
                && candidate.chapter == key.chapter && replaceable)
                .then_some((candidate.sentence, i, *cost))
        }).collect();
        candidates.sort_unstable_by_key(|(sentence, index, _)| {
            (*sentence >= focus, if rolling { *index } else { usize::MAX - *sentence })
        });
        let mut released = 0usize;
        let mut remove = Vec::new();
        for (_, index, bytes) in candidates {
            released = released.saturating_add(bytes);
            remove.push(index);
            if released >= needed { break; }
        }
        if released < needed { return RoomInsert::Full; }
        remove.sort_unstable_by(|a, b| b.cmp(a));
        for index in remove {
            if let Some((_, _, bytes)) = cache.entries.remove(index) { cache.used -= bytes; }
        }
    }
    cache.insert_if_room(generation, key, value, cost)
}

/// Give the selected chapter's preloader the existing bounded budget. Cache
/// entries from a dropped book or incompatible settings and other chapters of
/// this book cannot help this preparation plan. Keep other live books intact.
pub fn focus_preload<B, Voice: PartialEq, Input: PartialEq, Value>(
    cache: &mut SentenceCache<CacheKey<B, Voice, Input>, Value>, book: &Arc<B>, voice: &Arc<Voice>,
    chapter: usize, mut include_input: impl FnMut(&Input) -> bool,
) {
    let weak = Arc::downgrade(book);
    cache.retain(|key| {
        if key.book.strong_count() == 0 { return false; }
        if !key.book.ptr_eq(&weak) { return true; }
        key.voice == *voice && key.chapter == chapter && include_input(&key.input)
    });
}

/// Locations retained for the current book allocation and voice-file key.
/// Multiple input variants for a location are counted once. These entries
/// need not match a future frontend or alignment request.
pub fn retained_locations<B, Voice: PartialEq, Input: PartialEq, Value>(
    cache: &SentenceCache<CacheKey<B, Voice, Input>, Value>, book: &Arc<B>, voice: &Arc<Voice>,
    mut include_input: impl FnMut(&Input) -> bool,
) -> BTreeSet<(usize, usize)> {
    let weak_book = Arc::downgrade(book);
    cache.keys().filter(|key| key.voice == *voice && key.book.ptr_eq(&weak_book) && include_input(&key.input))
        .map(|key| (key.chapter, key.sentence)).collect()
}

/// Inspect cached values without touching LRU order. Locations with multiple
/// variants appear once, and the subset contains locations with at least one
/// qualifying retained variant.
pub fn retained_classified<B, Voice: PartialEq, Input: PartialEq, Value>(
    cache: &SentenceCache<CacheKey<B, Voice, Input>, Value>, book: &Arc<B>, voice: &Arc<Voice>,
    mut include_input: impl FnMut(&Input) -> bool, mut classify: impl FnMut(&Value) -> bool,
) -> (BTreeSet<(usize, usize)>, BTreeSet<(usize, usize)>) {
    let weak_book = Arc::downgrade(book);
    let mut all = BTreeSet::new();
    let mut selected = BTreeSet::new();
    for (key, value, _) in &cache.entries {
        if key.voice != *voice || !key.book.ptr_eq(&weak_book) || !include_input(&key.input) { continue; }
        let location = (key.chapter, key.sentence);
        all.insert(location);
        if classify(value) { selected.insert(location); }
    }
    (all, selected)
}

/// Classify the actual retained locations, preferring a timed variant if a
/// location has multiple eligible variants. This does not alter LRU order.
pub fn retained_timing_classified<B, Voice: PartialEq, Input: PartialEq, Value>(
    cache: &SentenceCache<CacheKey<B, Voice, Input>, Value>, book: &Arc<B>, voice: &Arc<Voice>,
    mut include_input: impl FnMut(&Input) -> bool, mut classify: impl FnMut((usize, usize), &Value) -> (bool, bool),
) -> (BTreeSet<(usize, usize)>, BTreeSet<(usize, usize)>, BTreeSet<(usize, usize)>) {
    let weak_book = Arc::downgrade(book);
    let mut all = BTreeSet::new();
    let mut aligned = BTreeSet::new();
    let mut timed = BTreeSet::new();
    for (key, value, _) in &cache.entries {
        if key.voice != *voice || !key.book.ptr_eq(&weak_book) || !include_input(&key.input) { continue; }
        let location = (key.chapter, key.sentence);
        let (has_timing, has_alignment) = classify(location, value);
        all.insert(location);
        if has_timing { timed.insert(location); }
        if has_timing && has_alignment { aligned.insert(location); }
    }
    let untimed = all.difference(&timed).copied().collect();
    (all, aligned, untimed)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn unique_key_rejects_ambiguous_variants_and_preserves_lru_order() {
        let book = Arc::new(String::from("book"));
        let other = Arc::new(String::from("other"));
        let key = |book: &Arc<String>, voice, sentence, input| CacheKey {
            book: Arc::downgrade(book), voice: Arc::new(voice), chapter: 0, sentence, input,
        };
        let mut cache = SentenceCache::new(4);
        assert!(cache.insert(key(&book, 1, 0, 10), 1, 1));
        assert!(cache.insert(key(&other, 1, 0, 10), 2, 1));
        assert!(cache.insert(key(&book, 2, 0, 10), 3, 1));
        let select = |candidate: &CacheKey<String, i32, i32>|
            candidate.book.ptr_eq(&Arc::downgrade(&book)) && *candidate.voice == 1 && candidate.sentence == 0;
        assert_eq!(cache.unique_key(select).unwrap().input, 10);
        assert!(cache.insert(key(&book, 1, 0, 11), 4, 1));
        assert!(cache.unique_key(select).is_none());
        assert!(cache.insert(key(&book, 1, 1, 12), 5, 1));
        assert!(cache.unique_key(select).is_some_and(|key| key.input == 11));
    }
    #[test]
    fn retained_timing_deduplicates_variants_and_fences_book_and_voice() {
        let book = Arc::new(String::from("book"));
        let other = Arc::new(String::from("other"));
        let voice = Arc::new(1);
        let key = |book: &Arc<String>, voice: i32, sentence, input| CacheKey {
            book: Arc::downgrade(book), voice: Arc::new(voice), chapter: 2, sentence, input,
        };
        let mut cache = SentenceCache::new(10);
        assert!(cache.insert(key(&book, 1, 0, 1), (false, false), 1));
        assert!(cache.insert(key(&book, 1, 0, 2), (true, true), 1));
        assert!(cache.insert(key(&book, 1, 1, 1), (false, false), 1));
        assert!(cache.insert(key(&book, 1, 2, 1), (true, false), 1));
        assert!(cache.insert(key(&other, 1, 3, 1), (false, false), 1));
        assert!(cache.insert(key(&book, 2, 4, 1), (false, false), 1));
        let (all, aligned, untimed) = retained_timing_classified(&cache, &book, &voice, |_| true, |_, v| *v);
        assert_eq!(all, BTreeSet::from([(2, 0), (2, 1), (2, 2)]));
        assert_eq!(aligned, BTreeSet::from([(2, 0)]));
        assert_eq!(untimed, BTreeSet::from([(2, 1)]));
        let (_, aligned, untimed) = retained_timing_classified(&cache, &book, &voice, |input| *input == 1, |_, v| *v);
        assert!(aligned.is_empty());
        assert_eq!(untimed, BTreeSet::from([(2, 0), (2, 1)]));
        cache.clear();
        assert!(retained_timing_classified(&cache, &book, &voice, |_| true, |_, v| *v).0.is_empty());
    }
    #[test]
    fn least_recently_used_entries_are_evicted_within_the_budget() {
        let mut cache = SentenceCache::new(10);
        assert!(cache.insert(1, "one", 4));
        assert!(cache.insert(2, "two", 4));
        assert_eq!(cache.get(&1), Some(&"one"));
        assert!(cache.insert(3, "three", 5));
        assert_eq!(cache.get(&2), None);
        assert_eq!(cache.get(&1), Some(&"one"));
        assert_eq!(cache.get(&3), Some(&"three"));
        assert!(!cache.insert(4, "large", 11));
        assert_eq!(cache.get(&3), Some(&"three"));
    }
    #[test]
    fn inspecting_keys_does_not_change_eviction_order_and_reflects_trim() {
        let mut cache = SentenceCache::new(2);
        assert!(cache.insert(1, (), 1));
        assert!(cache.insert(2, (), 1));
        assert_eq!(cache.keys().copied().collect::<Vec<_>>(), [1, 2]);
        assert!(cache.insert(3, (), 1));
        assert_eq!(cache.keys().copied().collect::<Vec<_>>(), [2, 3]);
        cache.clear();
        assert_eq!(cache.keys().count(), 0);
    }
    #[test]
    fn background_admission_preserves_earlier_entries_and_respects_trim() {
        let mut cache = SentenceCache::new(10);
        let generation = cache.generation();
        assert_eq!(cache.insert_if_room(generation, 1, "first", 6), RoomInsert::Inserted);
        assert_eq!(cache.insert_if_room(generation, 2, "later", 5), RoomInsert::Full);
        assert_eq!(cache.get(&1), Some(&"first"));
        assert_eq!(cache.insert_if_room(generation, 1, "replacement", 8), RoomInsert::Inserted);
        assert_eq!(cache.insert_if_room(generation, 3, "oversize", 11), RoomInsert::Invalid);
        cache.clear();
        assert_eq!(cache.insert_if_room(generation, 4, "stale", 1), RoomInsert::Stale);
    }
    #[test]
    fn replacement_and_invalidation_release_the_accounted_budget() {
        let mut cache = SentenceCache::new(6);
        assert!(cache.insert(1, 10, 4));
        assert!(cache.insert(1, 20, 2));
        assert!(cache.insert(2, 30, 4));
        cache.retain(|key| *key != 1);
        assert!(cache.insert(3, 40, 2));
        assert_eq!(cache.get(&1), None);
        assert_eq!(cache.get(&2), Some(&30));
        assert_eq!(cache.get(&3), Some(&40));
    }
    #[test]
    fn conditional_removal_preserves_a_newer_replacement_and_its_budget() {
        let mut cache = SentenceCache::new(3);
        assert!(cache.insert(1, "old", 2));
        assert!(cache.insert(1, "new", 2));
        assert!(!cache.remove_if(&1, |value| *value == "old"));
        assert_eq!(cache.get(&1), Some(&"new"));
        assert!(cache.remove_if(&1, |value| *value == "new"));
        assert!(!cache.remove_if(&1, |_| true));
        assert!(cache.insert(2, "full", 3));
    }
    #[test]
    fn memory_trim_fences_inflight_insertions() {
        let mut cache = SentenceCache::new(10);
        let old_job = cache.generation();
        assert!(cache.insert_if_current(old_job, 1, "first", 4));
        cache.clear();
        assert!(!cache.insert_if_current(old_job, 2, "late", 4));
        assert_eq!(cache.get(&1), None);
        assert_eq!(cache.get(&2), None);
        let new_job = cache.generation();
        assert!(cache.insert_if_current(new_job, 3, "fresh", 4));
        assert_eq!(cache.get(&3), Some(&"fresh"));
    }
    #[test]
    fn cache_key_rejects_other_books_models_positions_and_frontend_inputs() {
        let book = Arc::new(String::from("book"));
        let equal_but_distinct_book = Arc::new(String::from("book"));
        let key = |book: &Arc<String>, voice, chapter, sentence, input| CacheKey {
            book: Arc::downgrade(book), voice: Arc::new(voice), chapter, sentence, input,
        };
        let original = key(&book, 1, 2, 3, "mapping-a");
        assert!(original == key(&book, 1, 2, 3, "mapping-a"));
        assert!(original != key(&equal_but_distinct_book, 1, 2, 3, "mapping-a"));
        assert!(original != key(&book, 2, 2, 3, "mapping-a"));
        assert!(original != key(&book, 1, 4, 3, "mapping-a"));
        assert!(original != key(&book, 1, 2, 4, "mapping-a"));
        assert!(original != key(&book, 1, 2, 3, "mapping-b"));
        let mut cache = SentenceCache::new(10);
        assert!(cache.insert(original, "pcm", 1));
        drop(book);
        cache.retain(|k| k.book.strong_count() > 0);
        assert!(cache.get(&key(&equal_but_distinct_book, 1, 2, 3, "mapping-a")).is_none());
        assert!(cache.entries.is_empty());
    }
    #[test]
    fn earlier_admission_replaces_farthest_same_chapter_without_touching_others() {
        let book = Arc::new(String::from("book"));
        let other = Arc::new(String::from("book"));
        let key = |book: &Arc<String>, voice, chapter, sentence| CacheKey {
            book: Arc::downgrade(book), voice: Arc::new(voice), chapter, sentence, input: 0,
        };
        let mut cache = SentenceCache::new(5);
        assert!(cache.insert(key(&book, 1, 0, 5), (), 1));
        assert!(cache.insert(key(&book, 1, 0, 9), (), 1));
        assert!(cache.insert(key(&book, 1, 0, 12), (), 1));
        assert!(cache.insert(key(&other, 1, 0, 10), (), 1));
        assert!(cache.insert(key(&book, 2, 0, 10), (), 1));
        assert_eq!(insert_preload(&mut cache, 0, key(&book, 1, 0, 4), (), 2, 0), RoomInsert::Inserted);
        assert!(cache.get(&key(&book, 1, 0, 12)).is_none());
        assert!(cache.get(&key(&book, 1, 0, 9)).is_none());
        assert!(cache.get(&key(&book, 1, 0, 5)).is_some());
        assert!(cache.get(&key(&other, 1, 0, 10)).is_some());
        assert!(cache.get(&key(&book, 2, 0, 10)).is_some());
        assert_eq!(insert_preload(&mut cache, 0, key(&book, 1, 0, 3), (), 5, 0), RoomInsert::Full);
        assert!(cache.get(&key(&book, 1, 0, 4)).is_some());
        assert!(cache.get(&key(&book, 1, 0, 5)).is_some());
    }

    #[test]
    fn earlier_preparation_uses_spare_space_and_yields_to_forward_audio() {
        let book = Arc::new(String::from("book"));
        let other = Arc::new(String::from("book"));
        let key = |book: &Arc<String>, v, chapter, sentence| CacheKey {
            book: Arc::downgrade(book), voice: Arc::new(v), chapter, sentence, input: 0,
        };
        let mut cache = SentenceCache::new(4);
        assert!(cache.insert(key(&book, 1, 0, 5), (), 1));
        assert!(cache.insert(key(&book, 1, 0, 18), (), 1));
        assert!(cache.insert(key(&other, 1, 0, 1), (), 1));
        assert_eq!(insert_preload(&mut cache, 0, key(&book, 1, 0, 1), (), 1, 5), RoomInsert::Inserted);
        assert_eq!(insert_preload(&mut cache, 0, key(&book, 1, 0, 2), (), 1, 5), RoomInsert::Full);
        assert_eq!(insert_preload(&mut cache, 0, key(&book, 1, 0, 20), (), 1, 5), RoomInsert::Inserted);
        assert!(cache.get(&key(&book, 1, 0, 1)).is_none());
        for key in [key(&book, 1, 0, 5), key(&book, 1, 0, 18),
            key(&book, 1, 0, 20), key(&other, 1, 0, 1)] {
            assert!(cache.get(&key).is_some());
        }
    }
    #[test]
    fn preload_focus_reclaims_obsolete_entries_and_keeps_other_live_books() {
        let book = Arc::new(String::from("current"));
        let other = Arc::new(String::from("other"));
        let dropped = Arc::new(String::from("dropped"));
        let voice = Arc::new(1);
        let key = |book: &Arc<String>, v, chapter, sentence, input| CacheKey {
            book: Arc::downgrade(book), voice: Arc::new(v), chapter, sentence, input,
        };
        let mut cache = SentenceCache::new(8);
        for k in [key(&book, 1, 0, 4, 10), key(&book, 1, 1, 3, 10),
            key(&book, 1, 1, 4, 10), key(&book, 1, 1, 5, 11), key(&book, 2, 1, 6, 10),
            key(&other, 1, 0, 0, 10), key(&dropped, 1, 0, 0, 10)] {
            assert!(cache.insert(k, (), 1));
        }
        drop(dropped);
        focus_preload(&mut cache, &book, &voice, 1, |input| *input == 10);
        assert!(cache.get(&key(&book, 1, 1, 3, 10)).is_some());
        assert!(cache.get(&key(&book, 1, 1, 4, 10)).is_some());
        assert!(cache.get(&key(&other, 1, 0, 0, 10)).is_some());
        assert_eq!(cache.entries.len(), 3);
        assert_eq!(insert_preload(&mut cache, 0, key(&book, 1, 1, 5, 10), (), 6, 4), RoomInsert::Inserted);
    }
    #[test]
    fn inventory_fences_book_and_voice_deduplicates_and_tracks_eviction() {
        let book = Arc::new(String::from("book"));
        let other_book = Arc::new(String::from("book"));
        let voice = Arc::new(1);
        let key = |book: &Arc<String>, voice: i32, sentence, input| CacheKey {
            book: Arc::downgrade(book), voice: Arc::new(voice), chapter: 2, sentence, input,
        };
        let mut cache = SentenceCache::new(4);
        assert!(cache.insert(key(&book, 1, 3, 10), (), 1));
        assert!(cache.insert(key(&book, 1, 3, 11), (), 1));
        assert!(cache.insert(key(&book, 2, 4, 10), (), 1));
        assert!(cache.insert(key(&other_book, 1, 5, 10), (), 1));
        assert_eq!(retained_locations(&cache, &book, &voice, |_| true), BTreeSet::from([(2, 3)]));
        assert!(retained_locations(&cache, &book, &voice, |input| *input == 99).is_empty());
        assert!(cache.insert(key(&book, 1, 6, 10), (), 1));
        assert_eq!(retained_locations(&cache, &book, &voice, |_| true), BTreeSet::from([(2, 3), (2, 6)]));
        assert_eq!(retained_locations(&cache, &book, &voice, |input| *input == 10), BTreeSet::from([(2, 6)]));
        cache.clear();
        assert!(retained_locations(&cache, &book, &voice, |_| true).is_empty());
    }
    #[test]
    fn classified_inventory_uses_values_and_deduplicates_without_touching_lru() {
        let book = Arc::new(String::from("book"));
        let other = Arc::new(String::from("book"));
        let voice = Arc::new(1);
        let key = |book: &Arc<String>, voice: i32, sentence, input| CacheKey {
            book: Arc::downgrade(book), voice: Arc::new(voice), chapter: 0, sentence, input,
        };
        let mut cache = SentenceCache::new(5);
        assert!(cache.insert(key(&book, 1, 1, 10), false, 1));
        assert!(cache.insert(key(&book, 1, 1, 11), true, 1));
        assert!(cache.insert(key(&book, 1, 2, 10), false, 1));
        assert!(cache.insert(key(&book, 2, 3, 10), true, 1));
        assert!(cache.insert(key(&other, 1, 4, 10), true, 1));
        let (all, aligned) = retained_classified(&cache, &book, &voice, |_| true, |value| *value);
        assert_eq!(all, BTreeSet::from([(0, 1), (0, 2)]));
        assert_eq!(aligned, BTreeSet::from([(0, 1)]));
        let (_, aligned) = retained_classified(&cache, &book, &voice, |input| *input == 10, |value| *value);
        assert!(aligned.is_empty());
        assert!(cache.insert(key(&book, 1, 5, 10), true, 1)); // inspection did not promote key 1/10
        assert!(cache.get(&key(&book, 1, 1, 10)).is_none());
        cache.clear();
        assert_eq!(retained_classified(&cache, &book, &voice, |_| true, |value| *value), (BTreeSet::new(), BTreeSet::new()));
    }
    #[test]
    fn alignment_key_must_be_present_and_match_exactly() {
        assert!(matches_alignment_key(Some(Some(&7)), Some(&7)));
        assert!(!matches_alignment_key(Some(Some(&8)), Some(&7)));
        assert!(!matches_alignment_key(None, Some(&7)));
        assert!(!matches_alignment_key(None::<Option<&i32>>, None));
        assert!(matches_alignment_key(Some(None::<&i32>), None));
        assert!(!matches_alignment_key(Some(None::<&i32>), Some(&7)));
        assert!(!matches_alignment_key(Some(Some(&7)), None));
    }

    #[test]
    fn missing_alignment_reuses_only_unaligned_audio() {
        let loaded = 7;
        assert_eq!(active_alignment_key::<i32>(true, true, None), Some(None));
        assert_eq!(active_alignment_key::<i32>(true, false, None), None);
        assert_eq!(active_alignment_key(true, false, Some(&loaded)), Some(Some(&7)));
        assert_eq!(active_alignment_key(true, true, Some(&loaded)), Some(Some(&7)));
        assert_eq!(active_alignment_key(false, false, Some(&loaded)), Some(None));
        assert!(matches_alignment_key(active_alignment_key::<i32>(true, true, None), None));
        assert!(!matches_alignment_key(active_alignment_key::<i32>(true, true, None), Some(&7)));
        assert!(!matches_alignment_key(active_alignment_key(true, false, Some(&loaded)), None));
    }
}
