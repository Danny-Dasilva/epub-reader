//! Bounded settings chapter rows without changing source chapter indexes.
use std::ops::Range;

pub const PAGE_SIZE: usize = 50;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Page {
    pub index: usize,
    pub count: usize,
    pub chapters: Range<usize>,
}

pub fn page(total: usize, requested: usize) -> Page {
    let count = total / PAGE_SIZE + usize::from(total % PAGE_SIZE != 0);
    let index = requested.min(count.saturating_sub(1));
    let start = index.saturating_mul(PAGE_SIZE).min(total);
    Page { index, count, chapters: start..start.saturating_add(PAGE_SIZE).min(total) }
}

pub fn for_chapter(total: usize, chapter: usize) -> Page {
    page(total, chapter.min(total.saturating_sub(1)) / PAGE_SIZE)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn bounds_and_clamps_pages_without_losing_chapters() {
        assert_eq!(page(0, 99), Page { index: 0, count: 0, chapters: 0..0 });
        assert_eq!(page(50, 1).chapters, 0..50);
        assert_eq!(page(51, 1).chapters, 50..51);
        assert_eq!(page(123, 1).chapters, 50..100);
        assert_eq!(page(123, usize::MAX), Page { index: 2, count: 3, chapters: 100..123 });
        assert_eq!(for_chapter(123, 115).chapters, 100..123);
        assert_eq!(for_chapter(123, usize::MAX).chapters, 100..123);
        assert_eq!(page(usize::MAX, usize::MAX).chapters.end, usize::MAX);
    }
    #[test]
    fn every_chapter_is_reachable_once_and_current_page_contains_it() {
        for total in 1..=503 {
            let count = page(total, 0).count;
            let all: Vec<_> = (0..count).flat_map(|index| page(total, index).chapters).collect();
            assert_eq!(all, (0..total).collect::<Vec<_>>());
            for chapter in 0..total {
                assert!(for_chapter(total, chapter).chapters.contains(&chapter));
            }
        }
    }
}
