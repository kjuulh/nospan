//! Short flags and the long names they stand for, so redacted capture can
//! hide `-p x` when `-p` means `--password`.

use clap::Arg;

/// `-s` and its short aliases, each with `long`.
pub(super) fn shorts(arg: &Arg) -> Vec<(char, String)> {
    let Some(long) = arg.get_long() else {
        return Vec::new();
    };
    let aliases = arg.get_all_short_aliases().unwrap_or_default();
    arg.get_short()
        .into_iter()
        .chain(aliases)
        .map(|short| (short, long.to_owned()))
        .collect()
}
