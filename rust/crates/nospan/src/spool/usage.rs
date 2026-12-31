//! Counts what a spool already holds, for the caps.

use std::{fs, path::Path};

/// Files and bytes under the spool.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Usage {
    pub files: u64,
    pub bytes: u64,
}

/// Deepest level counted: `failed/<signal>/<file>` is three below the root.
const MAX_DEPTH: usize = 3;

/// Every regular file under `root`, without following symlinks. A missing
/// or unreadable directory counts as empty.
pub(crate) fn measure(root: &Path) -> Usage {
    let mut usage = Usage::default();
    walk(root, MAX_DEPTH, &mut usage);
    usage
}

fn walk(dir: &Path, depth: usize, usage: &mut Usage) {
    let Ok(entries) = fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let Ok(meta) = entry.metadata() else {
            continue;
        };
        if meta.is_file() {
            usage.files += 1;
            usage.bytes += meta.len();
        } else if meta.is_dir() && depth > 1 {
            walk(&entry.path(), depth - 1, usage);
        }
    }
}
