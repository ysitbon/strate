//! A tileable blue noise pattern, made with the void-and-cluster method.
//!
//! Neighboring thresholds differ strongly, so a partly dissolved surface shows an even grain
//! instead of clumps. The pattern is computed once and never changes between frames.

/// Side of the square tile, in cells.
pub const SIDE: usize = 64;
const CELLS: usize = SIDE * SIDE;
/// Width of the filter that measures crowding, in cells.
const SIGMA: f32 = 1.5;
const RADIUS: i32 = 6;

struct Pattern {
    on: Vec<bool>,
    crowding: Vec<f32>,
    kernel: Vec<(i32, i32, f32)>,
}

impl Pattern {
    fn set(&mut self, cell: usize, on: bool) {
        self.on[cell] = on;
        let sign = if on { 1.0 } else { -1.0 };
        let side = SIDE as i32;
        let (x, y) = ((cell % SIDE) as i32, (cell / SIDE) as i32);
        for &(dx, dy, weight) in &self.kernel {
            let (x, y) = ((x + dx).rem_euclid(side), (y + dy).rem_euclid(side));
            self.crowding[(y * side + x) as usize] += sign * weight;
        }
    }

    fn cells(&self, on: bool) -> impl Iterator<Item = usize> + '_ {
        (0..CELLS).filter(move |&i| self.on[i] == on)
    }

    fn tightest_cluster(&self) -> usize {
        let crowded = self.cells(true);
        crowded.max_by(|&a, &b| self.crowding[a].total_cmp(&self.crowding[b])).expect("not empty")
    }

    fn largest_void(&self) -> usize {
        let empty = self.cells(false);
        empty.min_by(|&a, &b| self.crowding[a].total_cmp(&self.crowding[b])).expect("not full")
    }
}

/// Thresholds in `0.0..1.0`, row by row. Each value appears once.
pub fn blue_noise() -> Vec<f32> {
    let kernel = (-RADIUS..=RADIUS)
        .flat_map(|y| (-RADIUS..=RADIUS).map(move |x| (x, y)))
        .map(|(x, y)| (x, y, (-((x * x + y * y) as f32) / (2.0 * SIGMA * SIGMA)).exp()))
        .collect();
    let mut pattern = Pattern { on: vec![false; CELLS], crowding: vec![0.0; CELLS], kernel };
    // Any scattered start converges. A fixed generator keeps the tile identical everywhere.
    let (mut seed, mut placed) = (0x2545_f491_u32, 0);
    while placed < CELLS / 10 {
        seed ^= seed << 13;
        seed ^= seed >> 17;
        seed ^= seed << 5;
        let cell = seed as usize % CELLS;
        if !pattern.on[cell] {
            pattern.set(cell, true);
            placed += 1;
        }
    }
    // Spread the first points until moving one no longer helps.
    for _ in 0..CELLS {
        let cluster = pattern.tightest_cluster();
        pattern.set(cluster, false);
        let void = pattern.largest_void();
        pattern.set(void, true);
        if void == cluster {
            break;
        }
    }
    let mut ranks = vec![0; CELLS];
    let start = pattern.on.clone();
    for rank in (0..placed).rev() {
        let cluster = pattern.tightest_cluster();
        pattern.set(cluster, false);
        ranks[cluster] = rank;
    }
    for (cell, _) in start.iter().enumerate().filter(|(_, on)| **on) {
        pattern.set(cell, true);
    }
    for rank in placed..CELLS {
        let void = pattern.largest_void();
        pattern.set(void, true);
        ranks[void] = rank;
    }
    ranks.into_iter().map(|rank| (rank as f32 + 0.5) / CELLS as f32).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_coverage_is_spread_evenly() {
        let noise = blue_noise();
        let mut sorted = noise.clone();
        sorted.sort_by(f32::total_cmp);
        assert!(
            sorted.windows(2).all(|w| w[1] > w[0]) && sorted[0] > 0.0 && sorted[CELLS - 1] < 1.0
        );
        for coverage in [0.1, 0.25, 0.5, 0.75, 0.9] {
            // Open cells in each 8 x 8 block. White noise would deviate by up to 4.
            let block = |b: usize| {
                let (x, y) = (b % 8 * 8, b / 8 * 8);
                let cells = (0..64).map(|i| noise[(y + i / 8) * SIDE + x + i % 8]);
                cells.filter(|n| *n < coverage).count() as f32
            };
            let spread: f32 = (0..64).map(|b| (block(b) - 64.0 * coverage).powi(2)).sum();
            let deviation = (spread / 64.0).sqrt();
            assert!(deviation < 1.7, "{coverage}: {deviation}");
        }
    }
}
