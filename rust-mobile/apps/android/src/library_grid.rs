//! Map the virtualized library rows to a bounded set of book covers.
pub const COVER_WINDOW: usize = 64;
const PREFETCH: usize = 16;

pub fn columns_at(width: f32) -> usize {
    if width >= 1024. {
        5
    } else if width >= 768. {
        4
    } else if width >= 640. {
        3
    } else {
        2
    }
}

pub fn book_row(book: usize, columns: usize) -> usize {
    book / columns + 1
}

fn first_book(row: usize, columns: usize) -> usize {
    row.saturating_sub(1).saturating_mul(columns)
}

pub fn resized_row(row: usize, old_columns: usize, columns: usize, books: usize) -> usize {
    if row == 0 {
        return 0;
    }
    let book = first_book(row, old_columns);
    if book >= books {
        books.div_ceil(columns) + 1
    } else {
        book_row(book, columns)
    }
}

pub fn cover_start(top_row: usize, columns: usize, books: usize) -> usize {
    let first_visible = first_book(top_row, columns).min(books);
    let desired = first_visible.saturating_sub(PREFETCH) / PREFETCH * PREFETCH;
    desired.min(books.saturating_sub(COVER_WINDOW))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn matches_the_original_responsive_breakpoints() {
        for (width, expected) in [
            (320., 2),
            (639., 2),
            (640., 3),
            (767., 3),
            (768., 4),
            (1023., 4),
            (1024., 5),
        ] {
            assert_eq!(columns_at(width), expected);
        }
    }

    #[test]
    fn keeps_the_top_book_in_the_first_row_after_resize() {
        assert_eq!(book_row(14, 5), 3);
        assert_eq!(resized_row(8, 2, 5, 23), 3);
        assert_eq!(resized_row(3, 5, 2, 23), 6);
        assert_eq!(resized_row(13, 2, 5, 23), 6); // footer
        assert_eq!(resized_row(0, 2, 5, 23), 0); // header
    }

    #[test]
    fn follows_scrolling_without_dropping_visible_covers() {
        assert_eq!(cover_start(0, 2, 200), 0);
        assert_eq!(cover_start(11, 2, 200), 0);
        assert_eq!(cover_start(41, 2, 200), 64);
        assert_eq!(cover_start(17, 5, 200), 64);
        assert_eq!(cover_start(41, 5, 200), 136);
        assert_eq!(cover_start(usize::MAX, 5, 200), 136);
        assert_eq!(cover_start(100, 5, 5), 0);
    }
}
