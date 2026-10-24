//! Repeatable release-mode workloads for local motion latency.

use std::hint::black_box;
use std::time::Instant;

use vim_navigation::{CountSource, Cursor, Motion, MotionKind, Viewport, apply};

fn measure(name: &str, lines: &[&str], motion: Motion, iterations: u32) {
    let start = Instant::now();
    for _ in 0..iterations {
        let mut viewport = Viewport::new(0, 0, 23, 80, 0);
        black_box(apply(
            black_box(lines),
            Cursor::new(0, 0),
            &mut viewport,
            motion,
        ));
    }
    println!(
        "{name}: {:?}/motion ({iterations} iterations)",
        start.elapsed() / iterations
    );
}

fn main() {
    let lines = vec!["(alpha beta). Gamma. Delta."; 100_000];
    for (name, kind, count) in [
        ("w / 100,000 lines", MotionKind::WordForward, 1),
        ("% / 100,000 lines", MotionKind::MatchingPair, 1),
        ("100) / 100,000 lines", MotionKind::SentenceForward, 100),
    ] {
        measure(
            name,
            &lines,
            Motion::new(kind).counted(count, CountSource::Explicit),
            1_000,
        );
    }
    for length in [10_000, 20_000, 40_000] {
        let line = "a".repeat(length);
        measure(
            &format!("g<End> / {length} columns"),
            &[&line],
            Motion::new(MotionKind::ScreenLastNonBlank),
            1_000,
        );
    }
}
