//! Synthetic image-to-sentence lookup only; excludes parsing and UI rendering.
use std::hint::black_box;
use std::time::Instant;

fn old_lookup(sentences: usize, images: &[(usize, usize)]) -> Vec<usize> {
    let mut result = Vec::new();
    for index in 0..sentences {
        result.extend(images.iter().filter(|(_, at)| *at == index).map(|(id, _)| *id));
    }
    result.extend(images.iter().filter(|(_, at)| *at >= sentences).map(|(id, _)| *id));
    result
}

fn sorted_lookup(sentences: usize, images: &[(usize, usize)]) -> Vec<usize> {
    let mut ordered: Vec<_> = images.iter().filter(|(_, at)| *at < sentences).collect();
    ordered.sort_by_key(|(_, at)| *at);
    let mut result: Vec<_> = ordered.into_iter().map(|(id, _)| *id).collect();
    result.extend(images.iter().filter(|(_, at)| *at >= sentences).map(|(id, _)| *id));
    result
}

fn main() {
    let sentences = 5_000;
    let images: Vec<_> = (0..2_500).map(|id| (id, (id * 337) % 5_010)).collect();
    assert_eq!(old_lookup(sentences, &images), sorted_lookup(sentences, &images));
    for round in 0..5 {
        let methods: [(&str, fn(usize, &[(usize, usize)]) -> Vec<usize>); 2] =
            if round % 2 == 0 { [("old", old_lookup), ("sorted", sorted_lookup)] }
            else { [("sorted", sorted_lookup), ("old", old_lookup)] };
        for (name, f) in methods {
            let start = Instant::now();
            let result = f(black_box(sentences), black_box(&images));
            black_box(result);
            println!("{round},{name},{}", start.elapsed().as_nanos());
        }
    }
}
