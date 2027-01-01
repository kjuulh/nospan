use clap::{Arg, ArgAction, Command};

use super::invocation::invocation;

#[test]
fn shorts_name_their_long_flag_at_every_level() {
    let mut root = Command::new("tool")
        .arg(
            Arg::new("verbose")
                .short('v')
                .long("verbose")
                .action(ArgAction::SetTrue),
        )
        .arg(Arg::new("x").short('x'))
        .subcommand(
            Command::new("login").arg(
                Arg::new("password")
                    .short('p')
                    .short_alias('P')
                    .long("password"),
            ),
        );
    let matches = root
        .try_get_matches_from_mut(["tool", "login", "-p", "x"])
        .unwrap();
    let found = invocation(&root, &matches, &|_| false);
    let shorts: Vec<(char, &str)> = found.shorts.iter().map(|(c, l)| (*c, l.as_str())).collect();
    assert!(shorts.contains(&('v', "verbose")));
    assert!(shorts.contains(&('p', "password")));
    assert!(shorts.contains(&('P', "password")));
    assert!(!shorts.iter().any(|(c, _)| *c == 'x'), "no long name");
}

fn global_flags() -> Command {
    let json = Arg::new("json")
        .long("json")
        .global(true)
        .action(ArgAction::SetTrue);
    let server = Arg::new("server").long("server").global(true);
    Command::new("tool").arg(server).subcommand(
        Command::new("operator")
            .subcommand(Command::new("init"))
            .subcommand(Command::new("list").arg(json)),
    )
}

#[test]
fn global_flags_are_recorded_once() {
    let mut root = global_flags();
    let argv = ["tool", "operator", "init", "--server", "x"];
    let matches = root.try_get_matches_from_mut(argv).unwrap();
    let found = invocation(&root, &matches, &|_| true);
    assert_eq!(found.path, ["tool", "operator", "init"]);
    assert_eq!(found.flags, ["--server"]);
    assert_eq!(found.values.len(), 1);
}

#[test]
fn a_subcommands_global_flag_is_not_looked_up_in_its_parents() {
    let mut root = global_flags();
    let argv = ["tool", "operator", "list", "--json"];
    let matches = root.try_get_matches_from_mut(argv).unwrap();
    let found = invocation(&root, &matches, &|_| false);
    assert_eq!(found.flags, ["--json"]);
}
