//! Attaching a suffix to names of every kind. The libraries the other
//! benchmarks compare with do not do this, so the numbers stand on their own.
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::arithmetic_side_effects
)]

use std::hint::black_box;

use abece::suffix::{Suffix, attach};
use criterion::{BenchmarkId, Criterion, criterion_group, criterion_main};

/// A short name and a long one, one that ends in a possessive, an
/// abbreviation, a number and a unit.
const WORDS: [(&str, &str); 6] = [
    ("name", "Ayşe"),
    ("full-name", "Mustafa Kemal Atatürk"),
    ("court", "Ankara 3. Asliye Hukuk Mahkemesi"),
    ("abbreviation", "TBMM"),
    ("number", "2026"),
    ("unit", "5 kg"),
];

fn attach_dative(c: &mut Criterion) {
    let mut group = c.benchmark_group("attach");
    for (name, word) in WORDS {
        group.bench_with_input(BenchmarkId::new("abece", name), word, |b, word| {
            b.iter(|| attach(black_box(word), Suffix::Dative));
        });
    }
    group.finish();
}

criterion_group!(benches, attach_dative);
criterion_main!(benches);
