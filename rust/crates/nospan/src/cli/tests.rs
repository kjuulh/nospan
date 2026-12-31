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
