//! Reads what the command line set from clap's matches.

use clap::{Arg, ArgMatches, Command, parser::ValueSource};

use super::shorts::shorts;

/// What the command line set, as far as it may be recorded.
#[derive(Default)]
pub(super) struct Invocation {
    pub path: Vec<String>,
    pub flags: Vec<String>,
    pub values: Vec<(String, Vec<String>)>,
    /// Every short flag (and short alias) with its long name, at each level.
    pub shorts: Vec<(char, String)>,
}

/// The subcommand path and the flags set on the command line at each level.
/// Values are read only for flags `wants` accepts.
pub(super) fn invocation(
    root: &Command,
    matches: &ArgMatches,
    wants: &dyn Fn(&str) -> bool,
) -> Invocation {
    let mut out = Invocation {
        path: vec![root.get_name().to_owned()],
        ..Invocation::default()
    };
    let (mut cmd, mut matches) = (root, matches);
    loop {
        collect_flags(cmd, matches, wants, &mut out);
        let Some((name, sub_matches)) = matches.subcommand() else {
            break;
        };
        let Some(sub) = cmd.find_subcommand(name) else {
            break;
        };
        out.path.push(name.to_owned());
        (cmd, matches) = (sub, sub_matches);
    }
    out
}

fn collect_flags(
    cmd: &Command,
    matches: &ArgMatches,
    wants: &dyn Fn(&str) -> bool,
    out: &mut Invocation,
) {
    out.shorts.extend(cmd.get_arguments().flat_map(shorts));
    for id in matches.ids() {
        // Look the arg up first: clap lists a subcommand's `global` ids in
        // its parents' matches too, and `value_source` asserts (in debug
        // builds) that the id belongs to the level it is asked about.
        let Some(name) = cmd
            .get_arguments()
            .find(|arg| arg.get_id() == id)
            .and_then(flag_name)
        else {
            continue;
        };
        // A `global` flag shows up again in every subcommand's matches.
        let set = matches.value_source(id.as_str()) == Some(ValueSource::CommandLine);
        if !set || out.flags.contains(&name) {
            continue;
        }
        if wants(name.trim_start_matches('-')) {
            out.values
                .push((name.clone(), raw_values(matches, id.as_str())));
        }
        out.flags.push(name);
    }
}

/// `--long`, else `-s`; positional arguments have neither.
fn flag_name(arg: &Arg) -> Option<String> {
    match (arg.get_long(), arg.get_short()) {
        (Some(long), _) => Some(format!("--{long}")),
        (None, Some(short)) => Some(format!("-{short}")),
        (None, None) => None,
    }
}

fn raw_values(matches: &ArgMatches, id: &str) -> Vec<String> {
    matches
        .get_raw(id)
        .map(|values| values.map(|v| v.to_string_lossy().into_owned()).collect())
        .unwrap_or_default()
}
