//! Mostra a cada segundo o que a Steam está baixando.
use infinity::steam::{downloads::Tracker, local};
use std::time::{Duration, Instant};

fn main() {
    let Some(root) = local::root() else { return println!("a Steam não está instalada") };
    let mut tracker = Tracker::default();
    for _ in 0..15 {
        for (appid, download) in tracker.poll(&root, Instant::now()) {
            println!(
                "{appid}: {:.2}% {:?} {} Mbps, faltam {:?}",
                download.fraction * 100.,
                download.phase,
                download.speed * 8 / 1_000_000,
                download.remaining()
            );
        }
        std::thread::sleep(Duration::from_secs(1));
    }
}
