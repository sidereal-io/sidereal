//! The command line, parsed by hand: one command, its two flags, and
//! `--config` on either side of the command.
use std::path::PathBuf;

pub const USAGE: &str = "\
Usage: siderealctl [--config <path>] <command> [options]

Commands:
  reset-admin-password  Create the administrator, or set a new password
                        and end every session

Options:
  --username <name>     The administrator's username. Required with
                        --password-stdin before the instance is claimed
  --password-stdin      Read the password from the first line of stdin
                        instead of prompting
  --config <path>       Read settings from <path> instead of
                        /etc/sidereal/sidereal.toml. Accepted before or
                        after the command
  --help                Print this help
";

#[derive(Debug, PartialEq, Eq)]
pub enum Parsed {
    Help,
    ResetAdminPassword(Options),
}

#[derive(Debug, Default, PartialEq, Eq)]
pub struct Options {
    pub username: Option<String>,
    pub password_stdin: bool,
    /// The config file `--config` names, if any.
    pub config: Option<PathBuf>,
}

/// A command line `siderealctl` does not accept, with what is wrong with it.
#[derive(Debug, PartialEq, Eq)]
pub struct Usage(pub String);

/// Parse the arguments after the program name.
pub fn parse(args: impl IntoIterator<Item = String>) -> Result<Parsed, Usage> {
    let mut args = args.into_iter();
    let mut config = None;
    loop {
        match args.next().as_deref() {
            None => return Err(Usage("no command given".into())),
            Some("--help") => return Ok(Parsed::Help),
            Some("--config") => config_flag(&mut config, &mut args)?,
            Some("reset-admin-password") => return options(args, config),
            Some(flag) if flag.starts_with('-') => {
                return Err(Usage(format!("unknown option {flag}")))
            }
            Some(command) => return Err(Usage(format!("unknown command {command}"))),
        }
    }
}

/// Take `--config`'s value, which may be given only once.
fn config_flag(
    config: &mut Option<PathBuf>,
    args: &mut impl Iterator<Item = String>,
) -> Result<(), Usage> {
    // A flag in the value's place means the value is missing: a path that
    // starts with `--` can still be given as `./--name`.
    let value = args
        .next()
        .filter(|value| !value.starts_with("--"))
        .ok_or_else(|| Usage("--config needs a value".into()))?;
    if config.replace(PathBuf::from(value)).is_some() {
        return Err(Usage("--config given twice".into()));
    }
    Ok(())
}

fn options(
    mut args: impl Iterator<Item = String>,
    config: Option<PathBuf>,
) -> Result<Parsed, Usage> {
    let mut options = Options {
        config,
        ..Options::default()
    };
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--help" => return Ok(Parsed::Help),
            "--password-stdin" => options.password_stdin = true,
            "--config" => config_flag(&mut options.config, &mut args)?,
            "--username" => {
                let value = args
                    .next()
                    .ok_or_else(|| Usage("--username needs a value".into()))?;
                if options.username.replace(value).is_some() {
                    return Err(Usage("--username given twice".into()));
                }
            }
            _ => return Err(Usage(format!("unknown option {arg}"))),
        }
    }
    Ok(Parsed::ResetAdminPassword(options))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parse(args: &[&str]) -> Result<Parsed, Usage> {
        super::parse(args.iter().map(|arg| arg.to_string()))
    }

    fn usage(args: &[&str]) -> String {
        match parse(args) {
            Err(Usage(message)) => message,
            other => panic!("expected a usage error for {args:?}, got {other:?}"),
        }
    }

    #[test]
    fn help_before_a_command_is_help() {
        assert_eq!(parse(&["--help"]), Ok(Parsed::Help));
    }

    #[test]
    fn help_after_the_command_is_help() {
        assert_eq!(parse(&["reset-admin-password", "--help"]), Ok(Parsed::Help));
    }

    #[test]
    fn the_command_alone_prompts_for_everything() {
        assert_eq!(
            parse(&["reset-admin-password"]),
            Ok(Parsed::ResetAdminPassword(Options::default()))
        );
    }

    #[test]
    fn the_command_carries_its_flags() {
        assert_eq!(
            parse(&[
                "reset-admin-password",
                "--password-stdin",
                "--username",
                "sam"
            ]),
            Ok(Parsed::ResetAdminPassword(Options {
                username: Some("sam".into()),
                password_stdin: true,
                config: None,
            }))
        );
    }

    #[test]
    fn an_empty_username_parses_as_an_empty_string() {
        assert_eq!(
            parse(&["reset-admin-password", "--username", ""]),
            Ok(Parsed::ResetAdminPassword(Options {
                username: Some(String::new()),
                password_stdin: false,
                config: None,
            }))
        );
    }

    #[test]
    fn no_command_is_a_usage_error() {
        assert_eq!(usage(&[]), "no command given");
    }

    #[test]
    fn an_unknown_command_is_a_usage_error() {
        assert_eq!(usage(&["rotate-keys"]), "unknown command rotate-keys");
    }

    #[test]
    fn an_unknown_flag_is_a_usage_error() {
        assert_eq!(
            usage(&["reset-admin-password", "--force"]),
            "unknown option --force"
        );
    }

    #[test]
    fn a_flag_before_the_command_is_a_usage_error() {
        assert_eq!(
            usage(&["--password-stdin", "reset-admin-password"]),
            "unknown option --password-stdin"
        );
    }

    #[test]
    fn a_username_flag_without_a_value_is_a_usage_error() {
        assert_eq!(
            usage(&["reset-admin-password", "--username"]),
            "--username needs a value"
        );
    }

    #[test]
    fn a_username_given_twice_is_a_usage_error() {
        assert_eq!(
            usage(&[
                "reset-admin-password",
                "--username",
                "sam",
                "--username",
                "alex"
            ]),
            "--username given twice"
        );
    }

    #[test]
    fn config_is_accepted_on_either_side_of_the_command() {
        let expected = Ok(Parsed::ResetAdminPassword(Options {
            username: None,
            password_stdin: true,
            config: Some(PathBuf::from("/tmp/a/sidereal.toml")),
        }));
        assert_eq!(
            parse(&[
                "--config",
                "/tmp/a/sidereal.toml",
                "reset-admin-password",
                "--password-stdin"
            ]),
            expected
        );
        assert_eq!(
            parse(&[
                "reset-admin-password",
                "--password-stdin",
                "--config",
                "/tmp/a/sidereal.toml"
            ]),
            expected
        );
        assert_eq!(parse(&["--config", "/a", "--help"]), Ok(Parsed::Help));
    }

    #[test]
    fn config_without_a_value_or_twice_is_a_usage_error() {
        assert_eq!(usage(&["--config"]), "--config needs a value");
        assert_eq!(
            usage(&["reset-admin-password", "--config"]),
            "--config needs a value"
        );
        assert_eq!(
            usage(&["--config", "/a", "reset-admin-password", "--config", "/b"]),
            "--config given twice"
        );
        assert_eq!(usage(&["--config", "/a"]), "no command given");
        assert_eq!(
            usage(&["--config", "--help", "reset-admin-password"]),
            "--config needs a value"
        );
        assert_eq!(
            usage(&["reset-admin-password", "--config", "--password-stdin"]),
            "--config needs a value"
        );
    }

    #[test]
    fn the_usage_names_the_command_and_its_flags() {
        for name in [
            "reset-admin-password",
            "--username",
            "--password-stdin",
            "--config",
        ] {
            assert!(USAGE.contains(name), "{name}");
        }
    }
}
