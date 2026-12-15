//! The helper's command line (ARCHITECTURE.md 4.2 step 3). Pure.

use crate::validate::is_uuid_v4;

/// The prefix of every helper pipe name; a lowercase UUID v4 follows.
pub const PIPE_PREFIX: &str = r"\\.\pipe\DriverManager-";

/// Run one job from the app.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RunArgs {
    pub pipe: String,
    /// 32 lowercase hex digits (128 bits).
    pub nonce: String,
    pub parent_pid: u32,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Mode {
    Run(RunArgs),
    /// The MSI's deferred custom action: create or repair `%ProgramData%\DriverManager`.
    PrepareDataDir,
}

/// `true` for a nonce of exactly 32 lowercase hex digits.
pub fn is_nonce(s: &str) -> bool {
    s.len() == 32
        && s.bytes()
            .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
}

/// Parses the arguments after the program name. Exactly one of the two forms, each
/// option once, nothing else.
pub fn parse(args: &[String]) -> Result<Mode, String> {
    if args.len() == 1 && args[0] == "--prepare-data-dir" {
        return Ok(Mode::PrepareDataDir);
    }
    if args.len() != 6 {
        return Err("expected --pipe <name> --nonce <hex> --parent-pid <pid>".into());
    }
    let (mut pipe, mut nonce, mut pid) = (None, None, None);
    for pair in args.chunks(2) {
        let slot = match pair[0].as_str() {
            "--pipe" => &mut pipe,
            "--nonce" => &mut nonce,
            "--parent-pid" => &mut pid,
            other => return Err(format!("unknown option {other}")),
        };
        if slot.replace(pair[1].clone()).is_some() {
            return Err(format!("{} given twice", pair[0]));
        }
    }
    let (Some(pipe), Some(nonce), Some(pid)) = (pipe, nonce, pid) else {
        return Err("--pipe, --nonce and --parent-pid are all required".into());
    };
    if !pipe.strip_prefix(PIPE_PREFIX).is_some_and(is_uuid_v4) {
        return Err("the pipe name is not a helper pipe".into());
    }
    if !is_nonce(&nonce) {
        return Err("the nonce is not 32 lowercase hex digits".into());
    }
    let parent_pid = pid
        .parse::<u32>()
        .ok()
        .filter(|p| *p != 0 && pid.bytes().all(|b| b.is_ascii_digit()))
        .ok_or("the parent PID is not a number")?;
    Ok(Mode::Run(RunArgs {
        pipe,
        nonce,
        parent_pid,
    }))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn args(list: &[&str]) -> Vec<String> {
        list.iter().map(|s| (*s).to_owned()).collect()
    }

    const PIPE: &str = r"\\.\pipe\DriverManager-0b0e7a8e-6c2f-4c39-8d1a-3f5e2b7c9d10";
    const NONCE: &str = "0123456789abcdef0123456789abcdef";

    #[test]
    fn both_forms_parse() {
        assert_eq!(
            parse(&args(&["--prepare-data-dir"])),
            Ok(Mode::PrepareDataDir)
        );
        let run = parse(&args(&[
            "--nonce",
            NONCE,
            "--parent-pid",
            "42",
            "--pipe",
            PIPE,
        ]))
        .expect("run");
        assert_eq!(
            run,
            Mode::Run(RunArgs {
                pipe: PIPE.into(),
                nonce: NONCE.into(),
                parent_pid: 42
            })
        );
    }

    #[test]
    fn anything_else_is_refused() {
        for bad in [
            args(&[]),
            args(&["--prepare-data-dir", "--pipe", PIPE]),
            args(&["--pipe", PIPE, "--nonce", NONCE, "--parent-pid", "x"]),
            args(&["--pipe", PIPE, "--nonce", NONCE, "--parent-pid", "0"]),
            args(&["--pipe", PIPE, "--nonce", NONCE, "--parent-pid", "+4"]),
            args(&[
                "--pipe",
                PIPE,
                "--nonce",
                &NONCE.to_uppercase(),
                "--parent-pid",
                "4",
            ]),
            args(&["--pipe", PIPE, "--nonce", &NONCE[1..], "--parent-pid", "4"]),
            args(&[
                "--pipe",
                r"\\.\pipe\other",
                "--nonce",
                NONCE,
                "--parent-pid",
                "4",
            ]),
            args(&["--pipe", PIPE, "--pipe", PIPE, "--parent-pid", "4"]),
            args(&["--pipe", PIPE, "--nonce", NONCE, "--extra", "4"]),
        ] {
            assert!(parse(&bad).is_err(), "{bad:?}");
        }
    }
}
