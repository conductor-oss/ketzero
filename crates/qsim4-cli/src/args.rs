//! argparse-compatible argument parsing (mirrors `build_parser()` of the Python CLI, plus `machine`).
use qsim4_core::{py_str_repr, PyRandom};

#[derive(Debug, Clone, PartialEq)]
pub struct RunOpts {
    pub shots: Option<String>,
    pub seed: Option<String>,
    pub state: bool,
    pub json: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Command {
    Run { file: String, opts: RunOpts },
    Repl { seed: Option<String> },
    ExamplesList,
    ExamplesRun { name: String, opts: RunOpts },
    ExamplesCheck,
    Machine,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Parsed {
    Command(Command),
    /// Help text for stdout, exit 0.
    Help(String),
    /// Usage error text for stderr, exit 2.
    Usage(String),
}

#[derive(Clone, Copy, PartialEq)]
enum Lv {
    Top,
    Run,
    Repl,
    Examples,
    ExList,
    ExRun,
    ExCheck,
    Machine,
}

const RUN_USAGE: &str = "[-h] [--shots SHOTS] [--seed SEED] [--state] [--json]";

/// Program name shown in usage/help/errors: `ketzero` or `qsim4` (set once by `main`).
pub static PROG: std::sync::OnceLock<&'static str> = std::sync::OnceLock::new();

pub fn prog_name() -> &'static str {
    PROG.get().copied().unwrap_or("qsim4")
}

/// Program name from argv[0]'s file stem: `ketzero` -> "ketzero", anything else -> "qsim4".
pub fn prog_from_arg0(arg0: &str) -> &'static str {
    let stem = std::path::Path::new(arg0).file_stem().and_then(|s| s.to_str()).unwrap_or("");
    if stem == "ketzero" {
        "ketzero"
    } else {
        "qsim4"
    }
}

impl Lv {
    fn prog(self) -> String {
        self.prog_base().replacen("qsim4", prog_name(), 1)
    }
    fn usage(self) -> String {
        self.usage_base().replacen("qsim4", prog_name(), 1)
    }
    fn prog_base(self) -> &'static str {
        match self {
            Lv::Top => "qsim4",
            Lv::Run => "qsim4 run",
            Lv::Repl => "qsim4 repl",
            Lv::Examples => "qsim4 examples",
            Lv::ExList => "qsim4 examples list",
            Lv::ExRun => "qsim4 examples run",
            Lv::ExCheck => "qsim4 examples check",
            Lv::Machine => "qsim4 machine",
        }
    }
    fn usage_base(self) -> String {
        match self {
            Lv::Top => "usage: qsim4 [-h] {run,repl,examples,machine} ...".to_string(),
            Lv::Run => format!("usage: qsim4 run {} file", RUN_USAGE),
            Lv::Repl => "usage: qsim4 repl [-h] [--seed SEED]".to_string(),
            Lv::Examples => "usage: qsim4 examples [-h] {list,run,check} ...".to_string(),
            Lv::ExList => "usage: qsim4 examples list [-h]".to_string(),
            Lv::ExRun => format!("usage: qsim4 examples run {} name", RUN_USAGE),
            Lv::ExCheck => "usage: qsim4 examples check [-h]".to_string(),
            Lv::Machine => "usage: qsim4 machine [-h]".to_string(),
        }
    }
    fn help(self) -> String {
        let usage = self.usage();
        let opts_run = "  --shots SHOTS\n  --seed SEED\n  --state\n  --json\n";
        let body = match self {
            Lv::Top => "\n4-qubit quantum computer simulator\n\npositional arguments:\n  {run,repl,examples,machine}\n    run                run a .q4 program\n    repl               interactive session\n    examples           built-in example programs\n    machine            JSON-lines machine protocol on stdin/stdout\n\noptions:\n  -h, --help           show this help message and exit\n".to_string(),
            Lv::Run => format!("\npositional arguments:\n  file\n\noptions:\n  -h, --help     show this help message and exit\n{}", opts_run),
            Lv::ExRun => format!("\npositional arguments:\n  name\n\noptions:\n  -h, --help     show this help message and exit\n{}", opts_run),
            Lv::Repl => "\noptions:\n  -h, --help     show this help message and exit\n  --seed SEED\n".to_string(),
            Lv::Examples => "\npositional arguments:\n  {list,run,check}\n\noptions:\n  -h, --help       show this help message and exit\n".to_string(),
            _ => "\noptions:\n  -h, --help  show this help message and exit\n".to_string(),
        };
        format!("{}\n{}", usage, body)
    }
    /// Long options of this level (besides --help): (name, takes_value).
    fn opts(self) -> &'static [(&'static str, bool)] {
        match self {
            Lv::Run | Lv::ExRun => &[("--shots", true), ("--seed", true), ("--state", false), ("--json", false)],
            Lv::Repl => &[("--seed", true)],
            _ => &[],
        }
    }
    fn positional(self) -> Option<&'static str> {
        match self {
            Lv::Run => Some("file"),
            Lv::ExRun => Some("name"),
            _ => None,
        }
    }
    fn subs(self) -> &'static [&'static str] {
        match self {
            Lv::Top => &["run", "repl", "examples", "machine"],
            Lv::Examples => &["list", "run", "check"],
            _ => &[],
        }
    }
    fn dest(self) -> &'static str {
        if self == Lv::Top {
            "cmd"
        } else {
            "ex_cmd"
        }
    }
    fn sub_lv(self, name: &str) -> Lv {
        match (self, name) {
            (Lv::Top, "run") => Lv::Run,
            (Lv::Top, "repl") => Lv::Repl,
            (Lv::Top, "examples") => Lv::Examples,
            (Lv::Top, _) => Lv::Machine,
            (_, "list") => Lv::ExList,
            (_, "run") => Lv::ExRun,
            _ => Lv::ExCheck,
        }
    }
}

enum Stop {
    Help(String),
    Usage(String),
}

fn err(lv: Lv, msg: &str) -> Stop {
    Stop::Usage(format!("{}\n{}: error: {}\n", lv.usage(), lv.prog(), msg))
}

/// `^-\d+$|^-\d*\.\d+$`
fn is_negative_number(a: &str) -> bool {
    let rest = match a.strip_prefix('-') {
        Some(r) if !r.is_empty() => r,
        _ => return false,
    };
    let nd = |c: char| crate::pyint::digit_value(c).is_some();
    if rest.chars().all(nd) {
        return true;
    }
    match rest.split_once('.') {
        Some((i, f)) => i.chars().all(nd) && !f.is_empty() && f.chars().all(nd),
        None => false,
    }
}

/// Long option names of the level, with --help first.
fn long_names(lv: Lv) -> Vec<&'static str> {
    let mut v = vec!["--help"];
    v.extend(lv.opts().iter().map(|o| o.0));
    v
}

enum Resolved {
    Help,
    Opt(&'static str, bool, Option<String>),
    Unknown,
    Positional,
    Ambiguous(Vec<&'static str>),
}

fn resolve(lv: Lv, a: &str) -> Resolved {
    if !a.starts_with('-') || a.len() == 1 {
        return Resolved::Positional;
    }
    if a == "-h" {
        return Resolved::Help;
    }
    if a.starts_with("--") {
        let (name, inline) = match a.split_once('=') {
            Some((n, v)) => (n, Some(v.to_string())),
            None => (a, None),
        };
        let names = long_names(lv);
        if let Some(n) = names.iter().find(|n| **n == name) {
            return found(lv, n, inline);
        }
        let cands: Vec<&'static str> = names.iter().copied().filter(|n| n.starts_with(name)).collect();
        if cands.len() == 1 {
            return found(lv, cands[0], inline);
        }
        if cands.len() > 1 {
            return Resolved::Ambiguous(cands);
        }
    }
    if is_negative_number(a) || a.contains(' ') {
        return Resolved::Positional;
    }
    Resolved::Unknown
}

fn found(lv: Lv, name: &'static str, inline: Option<String>) -> Resolved {
    if name == "--help" {
        if inline.is_some() {
            return Resolved::Opt("--help", false, inline);
        }
        return Resolved::Help;
    }
    let takes = lv.opts().iter().find(|o| o.0 == name).map(|o| o.1).unwrap_or(false);
    Resolved::Opt(name, takes, inline)
}

fn parse_level(lv: Lv, args: &[String], extras: &mut Vec<String>) -> Result<Command, Stop> {
    let mut opts = RunOpts { shots: None, seed: None, state: false, json: false };
    let mut pos: Option<String> = None;
    let mut dd = false;
    let mut i = 0;
    while i < args.len() {
        let a = args[i].as_str();
        i += 1;
        if !dd && a == "--" {
            if lv.positional().is_none() && lv.subs().is_empty() {
                // argparse: nothing here can consume `--`; it and the rest are unrecognized
                extras.push("--".to_string());
                extras.extend(args[i..].iter().cloned());
                break;
            }
            dd = true;
            continue;
        }
        let r = if dd { Resolved::Positional } else { resolve(lv, a) };
        match r {
            Resolved::Help => return Err(Stop::Help(lv.help())),
            Resolved::Ambiguous(c) => {
                return Err(err(lv, &format!("ambiguous option: {} could match {}", a, c.join(", "))));
            }
            Resolved::Unknown => extras.push(a.to_string()),
            Resolved::Opt(name, takes, inline) => {
                if !takes {
                    if let Some(v) = inline {
                        return Err(err(lv, &format!("argument {}: ignored explicit argument {}", if name == "--help" { "-h/--help" } else { name }, py_str_repr(&v))));
                    }
                    if name == "--state" {
                        opts.state = true;
                    } else {
                        opts.json = true;
                    }
                    continue;
                }
                let value = match inline {
                    Some(v) => v,
                    None => {
                        let ok = i < args.len() && args[i] != "--" && matches!(resolve(lv, &args[i]), Resolved::Positional);
                        if !ok {
                            return Err(err(lv, &format!("argument {}: expected one argument", name)));
                        }
                        i += 1;
                        args[i - 1].clone()
                    }
                };
                if name == "--seed" {
                    if crate::pyint::normalize_int(&value)
                        .filter(|n| n.chars().filter(|c| c.is_ascii_digit()).count() <= 4300) // CPython int() digit limit
                        .and_then(|n| PyRandom::from_seed_text(&n))
                        .is_none()
                    {
                        return Err(err(lv, &format!("argument --seed: invalid int value: {}", py_str_repr(&value))));
                    }
                    opts.seed = Some(value);
                } else {
                    opts.shots = Some(value);
                }
            }
            Resolved::Positional => {
                if !lv.subs().is_empty() {
                    if !lv.subs().contains(&a) {
                        let choices: Vec<String> = lv.subs().iter().map(|s| py_str_repr(s)).collect();
                        return Err(err(
                            lv,
                            &format!("argument {}: invalid choice: {} (choose from {})", lv.dest(), py_str_repr(a), choices.join(", ")),
                        ));
                    }
                    return parse_level(lv.sub_lv(a), &args[i..], extras);
                }
                if lv.positional().is_some() && pos.is_none() {
                    pos = Some(a.to_string());
                } else {
                    extras.push(a.to_string());
                }
            }
        }
    }
    if !lv.subs().is_empty() {
        return Err(err(lv, &format!("the following arguments are required: {}", lv.dest())));
    }
    if let Some(p) = lv.positional() {
        if pos.is_none() {
            return Err(err(lv, &format!("the following arguments are required: {}", p)));
        }
    }
    Ok(match lv {
        Lv::Run => Command::Run { file: pos.unwrap(), opts },
        Lv::ExRun => Command::ExamplesRun { name: pos.unwrap(), opts },
        Lv::Repl => Command::Repl { seed: opts.seed },
        Lv::ExList => Command::ExamplesList,
        Lv::ExCheck => Command::ExamplesCheck,
        _ => Command::Machine,
    })
}

pub fn parse_args(argv: &[String]) -> Parsed {
    // negative numbers (-1, -1.5) are values per `resolve`, so they reach E_SHOTS without rewriting
    let mut extras = Vec::new();
    match parse_level(Lv::Top, argv, &mut extras) {
        Err(Stop::Help(h)) => Parsed::Help(h),
        Err(Stop::Usage(u)) => Parsed::Usage(u),
        Ok(cmd) => {
            if extras.is_empty() {
                Parsed::Command(cmd)
            } else {
                match err(Lv::Top, &format!("unrecognized arguments: {}", extras.join(" "))) {
                    Stop::Usage(u) => Parsed::Usage(u),
                    Stop::Help(h) => Parsed::Help(h),
                }
            }
        }
    }
}
