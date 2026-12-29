//! The sort key and the comparator: abece against ICU4X's collator with
//! the Turkish locale, on texts that differ late, on the neighbours of a
//! sorted list, and on sorting a list of titles.
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::arithmetic_side_effects,
    clippy::indexing_slicing
)]

mod inputs;

use std::hint::black_box;

use criterion::{BenchmarkId, Criterion, Throughput, criterion_group, criterion_main};
use icu_collator::options::CollatorOptions;
use icu_collator::{Collator, CollatorPreferences};
use icu_locale_core::locale;

fn collator() -> icu_collator::CollatorBorrowed<'static> {
    let prefs = CollatorPreferences::from(locale!("tr"));
    Collator::try_new(prefs, CollatorOptions::default()).expect("the Turkish collation")
}

fn sort_key(c: &mut Criterion) {
    let mut group = c.benchmark_group("sort_key");
    for (name, text) in inputs::all() {
        group.throughput(Throughput::Bytes(text.len() as u64));
        group.bench_with_input(BenchmarkId::new("abece", name), &text, |b, text| {
            b.iter(|| abece::sort_key(black_box(text)));
        });
    }
    group.finish();
}

fn compare(c: &mut Criterion) {
    let collator = collator();
    let mut group = c.benchmark_group("compare");
    for (name, text) in inputs::all() {
        // Two texts that differ only in their last character, so every
        // character before it is compared.
        let mut other = text.clone();
        other.pop();
        other.push('z');
        group.throughput(Throughput::Bytes(text.len() as u64));
        group.bench_with_input(
            BenchmarkId::new("abece", name),
            &(&text, &other),
            |b, (a, o)| {
                b.iter(|| abece::compare(black_box(a), black_box(o)));
            },
        );
        group.bench_with_input(
            BenchmarkId::new("icu_collator", name),
            &(&text, &other),
            |b, (a, o)| {
                b.iter(|| collator.compare(black_box(a), black_box(o)));
            },
        );
        group.bench_with_input(
            BenchmarkId::new("str-cmp", name),
            &(&text, &other),
            |b, (a, o)| {
                b.iter(|| black_box(a).cmp(black_box(o)));
            },
        );
    }
    // What a sort compares most: titles that share a word or two at most.
    let mut titles = titles();
    titles.sort_by(|a, b| abece::compare(a, b));
    let pairs: Vec<(&str, &str)> = titles
        .windows(2)
        .map(|pair| (pair[0].as_str(), pair[1].as_str()))
        .collect();
    group.throughput(Throughput::Elements(1));
    let name = "neighbours";
    group.bench_function(BenchmarkId::new("abece", name), |b| {
        let mut pairs = pairs.iter().cycle();
        b.iter(|| {
            pairs
                .next()
                .map(|&(a, o)| abece::compare(black_box(a), black_box(o)))
        });
    });
    group.bench_function(BenchmarkId::new("icu_collator", name), |b| {
        let mut pairs = pairs.iter().cycle();
        b.iter(|| {
            pairs
                .next()
                .map(|&(a, o)| collator.compare(black_box(a), black_box(o)))
        });
    });
    group.bench_function(BenchmarkId::new("str-cmp", name), |b| {
        let mut pairs = pairs.iter().cycle();
        b.iter(|| pairs.next().map(|&(a, o)| black_box(a).cmp(black_box(o))));
    });
    group.finish();
}

/// A thousand different titles of three to eight words, taken from the
/// Turkish sample.
fn titles() -> Vec<String> {
    let text = inputs::turkish_long();
    let words: Vec<&str> = text.split_whitespace().collect();
    let starts = words.len() - 8;
    let titles: Vec<String> = (0..1000)
        .map(|i| {
            let start = (i * 37) % starts;
            let len = 3 + (i + i / starts) % 6;
            words[start..start + len].join(" ")
        })
        .collect();
    let different: std::collections::HashSet<&String> = titles.iter().collect();
    assert_eq!(different.len(), titles.len());
    titles
}

fn sort_titles(c: &mut Criterion) {
    let collator = collator();
    let titles = titles();
    let mut group = c.benchmark_group("sort-1000-titles");
    group.bench_function("abece-compare", |b| {
        b.iter_batched(
            || titles.clone(),
            |mut titles| titles.sort_by(|a, b| abece::compare(a, b)),
            criterion::BatchSize::SmallInput,
        );
    });
    group.bench_function("abece-sort_key-cached", |b| {
        b.iter_batched(
            || titles.clone(),
            |mut titles| titles.sort_by_cached_key(|t| abece::sort_key(t)),
            criterion::BatchSize::SmallInput,
        );
    });
    group.bench_function("icu_collator", |b| {
        b.iter_batched(
            || titles.clone(),
            |mut titles| titles.sort_by(|a, b| collator.compare(a, b)),
            criterion::BatchSize::SmallInput,
        );
    });
    group.finish();
}

criterion_group!(benches, sort_key, compare, sort_titles);
criterion_main!(benches);
