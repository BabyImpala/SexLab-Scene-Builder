//! Parallel file copying.

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::{fs, io, thread};

const MIN_THREADS: usize = 4;
const MAX_THREADS: usize = 16;

/// Destination folders must exist. Same destination (ignoring case) is copied in order.
pub(crate) fn copy_files(jobs: &[(PathBuf, PathBuf)]) -> io::Result<()> {
    let mut by_dest: HashMap<String, Vec<&(PathBuf, PathBuf)>> = HashMap::new();
    for job in jobs {
        by_dest
            .entry(job.1.to_string_lossy().to_lowercase())
            .or_default()
            .push(job);
    }
    let groups: Vec<_> = by_dest.into_values().collect();

    let threads = thread::available_parallelism()
        .map_or(MIN_THREADS, |n| n.get())
        .clamp(MIN_THREADS, MAX_THREADS)
        .min(groups.len());
    let next = AtomicUsize::new(0);
    let failed = AtomicBool::new(false);

    let worker = || -> io::Result<()> {
        while !failed.load(Ordering::Relaxed) {
            let Some(group) = groups.get(next.fetch_add(1, Ordering::Relaxed)) else {
                break;
            };
            for (source, dest) in group.iter().copied() {
                if let Err(e) = fs::copy(source, dest) {
                    failed.store(true, Ordering::Relaxed);
                    return Err(io::Error::new(
                        e.kind(),
                        format!("copy {} -> {}: {e}", source.display(), dest.display()),
                    ));
                }
            }
        }
        Ok(())
    };

    thread::scope(|scope| {
        let handles: Vec<_> = (0..threads).map(|_| scope.spawn(&worker)).collect();
        handles.into_iter().try_for_each(|handle| {
            handle.join().unwrap_or_else(|panic| std::panic::resume_unwind(panic))
        })
    })
}
