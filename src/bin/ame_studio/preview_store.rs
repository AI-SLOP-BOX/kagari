//! Viewport images for one edit revision, ordered by timeline frame.
use std::collections::BTreeMap;
use vello::peniko::ImageData;

type Key = (u64, u32, u32, u32, u64);
type Entry = (Key, ImageData);

#[derive(Default)]
pub(super) struct PreviewStore {
    revision: u64,
    generation: u64,
    frames: BTreeMap<u32, Vec<Entry>>,
    certified: std::collections::HashSet<Key>,
    entries: usize,
    bytes: u64,
}

impl PreviewStore {
    pub(super) fn clear(&mut self) {
        *self = Self {
            generation: self.generation.wrapping_add(1),
            ..Self::default()
        };
    }

    pub(super) fn generation(&self) -> u64 {
        self.generation
    }

    pub(super) fn mark_final(&mut self, key: Key) {
        if self.contains_key(&key) {
            self.certified.insert(key);
        }
    }

    pub(super) fn final_frames(
        &self,
        revision: u64,
        width: u32,
        height: u32,
    ) -> std::collections::HashMap<u32, ImageData> {
        self.certified
            .iter()
            .filter(|key| key.0 == revision && key.1 == width && key.2 == height)
            .filter_map(|key| self.get(key).map(|image| (key.3, image.clone())))
            .collect()
    }

    pub(super) fn len(&self) -> usize {
        self.entries
    }
    pub(super) fn bytes(&self) -> u64 {
        self.bytes
    }
    #[cfg(test)]
    pub(super) fn is_empty(&self) -> bool {
        self.entries == 0
    }

    pub(super) fn frames(&self, revision: u64) -> impl Iterator<Item = u32> + '_ {
        self.frames
            .keys()
            .copied()
            .take_while(move |_| revision == self.revision)
    }

    pub(super) fn frame_count(&self, revision: u64) -> usize {
        if self.revision == revision {
            self.frames.len()
        } else {
            0
        }
    }

    pub(super) fn nearest(&self, frame: u32) -> Option<&ImageData> {
        let (_, items) = self
            .frames
            .range(..frame)
            .next_back()
            .into_iter()
            .chain(self.frames.range(frame..).next())
            .min_by_key(|(f, _)| f.abs_diff(frame))?;
        items
            .iter()
            .max_by_key(|(key, _)| u64::from(key.1) * u64::from(key.2))
            .map(|(_, image)| image)
    }

    pub(super) fn first_gap(
        &self,
        revision: u64,
        range: std::ops::Range<u32>,
        size: (u32, u32),
        failed: Option<u32>,
    ) -> Option<u32> {
        if range.is_empty() {
            return None;
        }
        let mut cached = self.frames.range(range.clone()).peekable();
        for frame in range {
            let hit =
                if self.revision == revision && cached.peek().is_some_and(|(f, _)| **f == frame) {
                    cached
                        .next()?
                        .1
                        .iter()
                        .any(|(key, _)| (key.1, key.2) == size)
                } else {
                    false
                };
            if !hit && Some(frame) != failed {
                return Some(frame);
            }
        }
        None
    }

    pub(super) fn get(&self, key: &Key) -> Option<&ImageData> {
        self.frames
            .get(&key.3)?
            .iter()
            .find(|(k, _)| k == key)
            .map(|(_, img)| img)
    }

    pub(super) fn contains_key(&self, key: &Key) -> bool {
        self.get(key).is_some()
    }

    pub(super) fn insert(&mut self, key: Key, image: ImageData) {
        if self.revision != key.0 {
            self.clear();
            self.revision = key.0;
        }
        self.generation = self.generation.wrapping_add(1);
        let items = self.frames.entry(key.3).or_default();
        if let Some(slot) = items.iter_mut().find(|(k, _)| k.1 == key.1 && k.2 == key.2) {
            self.certified.remove(&slot.0);
            *slot = (key, image);
            return;
        }
        self.entries += 1;
        self.bytes += u64::from(key.1) * u64::from(key.2) * 4;
        items.push((key, image));
    }

    pub(super) fn evict_farthest(&mut self, frame: u32) -> bool {
        let Some((&first, _)) = self.frames.first_key_value() else {
            return false;
        };
        let last = *self.frames.last_key_value().unwrap().0;
        let victim = if first.abs_diff(frame) > last.abs_diff(frame) {
            first
        } else {
            last
        };
        let items = self.frames.get_mut(&victim).unwrap();
        let (key, _) = items.pop().unwrap();
        self.bytes -= u64::from(key.1) * u64::from(key.2) * 4;
        self.generation = self.generation.wrapping_add(1);
        self.certified.remove(&key);
        self.entries -= 1;
        if items.is_empty() {
            self.frames.remove(&victim);
        }
        true
    }

    pub(super) fn fallback(
        &self,
        requested: super::ViewportPreviewKey,
        playing: bool,
        media_at: impl Fn(u32) -> u64,
    ) -> Option<&ImageData> {
        if self.revision != requested.revision {
            return None;
        }
        let frame = requested.frame;
        let mut before = self.frames.range(..frame).rev().peekable();
        let mut after = self.frames.range(frame..).peekable();
        // Visit nearest frames first. Only query the media revision for a plausible candidate.
        loop {
            let (_, items) = match (before.peek(), after.peek()) {
                (Some((a, _)), Some((b, _))) if a.abs_diff(frame) < b.abs_diff(frame) => {
                    before.next()?
                }
                (_, Some(_)) => after.next()?,
                (Some(_), None) => before.next()?,
                _ => return None,
            };
            let candidate = items
                .iter()
                .filter(|(k, _)| {
                    if k.3 == frame {
                        k.4 == requested.media_revision
                    } else {
                        playing
                            || (k.1 == requested.width
                                && k.2 == requested.height
                                && k.4 == requested.media_revision)
                    }
                })
                .max_by_key(|(k, _)| u64::from(k.1) * u64::from(k.2));
            if let Some((key, img)) = candidate {
                if key.4 == media_at(key.3) {
                    return Some(img);
                }
                return None;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn image(width: u32) -> ImageData {
        ImageData {
            data: vello::peniko::Blob::new(std::sync::Arc::new(vec![0u8; width as usize * 4])),
            format: vello::peniko::ImageFormat::Rgba8,
            alpha_type: vello::peniko::ImageAlphaType::Alpha,
            width,
            height: 1,
        }
    }

    #[test]
    fn replacing_pixels_invalidates_canvas_without_changing_count() {
        let mut store = PreviewStore::default();
        store.insert((1, 1, 1, 7, 1), image(1));
        let before = store.generation();
        store.insert((1, 1, 1, 7, 2), image(1));
        assert_ne!(store.generation(), before);
        assert_eq!(store.len(), 1);
        store.insert((1, 2, 1, 7, 2), image(2));
        store.insert((1, 1, 1, 12, 2), image(1));
        assert_eq!(store.bytes(), 16);
        assert_eq!(store.frame_count(1), 2);
        assert_eq!(store.nearest(8).unwrap().width, 2);
        assert_eq!(store.nearest(11).unwrap().width, 1);
        assert_eq!(store.first_gap(1, 7..10, (2, 1), Some(8)), Some(9));
        assert_eq!(store.first_gap(2, 7..10, (2, 1), None), Some(7));
    }

    #[test]
    #[ignore = "paired scheduler microbenchmark with 1800 cached frames"]
    fn preview_store_timing() {
        use std::{
            collections::{HashMap, HashSet},
            hint::black_box,
            time::Instant,
        };
        let mut store = PreviewStore::default();
        let mut previous = HashMap::new();
        let pixel = image(1);
        for frame in 0..1800u32 {
            let k = (1u64, 1u32, 1u32, frame, 0u64);
            previous.insert(k, pixel.clone());
            store.insert(k, pixel.clone());
        }
        for start in [1, 1799] {
            let old = || {
                let cached: HashSet<_> = previous
                    .keys()
                    .filter_map(|k| (k.0 == 1).then_some(k.3))
                    .collect();
                (start..2000).find(|frame| !cached.contains(frame))
            };
            let new = || store.first_gap(1, start..2000, (1, 1), None);
            assert_eq!(old(), new());
            for (name, query) in [("old", &old as &dyn Fn() -> Option<u32>), ("indexed", &new)] {
                let mut samples = Vec::new();
                for _ in 0..11 {
                    let now = Instant::now();
                    for _ in 0..100 {
                        black_box(black_box(query)());
                    }
                    samples.push(now.elapsed() / 100);
                }
                samples.sort();
                println!("scheduler start={start} {name} median={:?}", samples[5]);
            }
        }
    }
}
