// Copyright 2017 The Go Authors. All rights reserved.
// Use of this source code is governed by a BSD-style license.
// Adapted from go1.27.5 src/cmd/go/internal/help/help.go, src/cmd/go/main.go
// and src/cmd/go/internal/version/version.go. See src/slices/LICENSE and PATENTS.

use crate::{distribution::VERSION, output::Output};
use std::env::consts::{ARCH, OS};
use std::fmt::Write;

struct Command {
    name: &'static str,
    usage: &'static str,
    short: &'static str,
    long: &'static str,
}

const COMMANDS: &[Command] = &[
    Command {
        name: "build", usage: "build [-o output] [build flags] [package]",
        short: "compile packages and dependencies",
        long: "Build compiles a file or package and its dependencies into a native executable.\nUse -o to choose a fresh output path. The default is build/<name>.",
    },
    Command {
        name: "check", usage: "check [check flags] [package]",
        short: "check types and ownership",
        long: "Check validates source, imports, types and loans without producing an executable.",
    },
    Command {
        name: "doc", usage: "doc [check flags] [package]",
        short: "show documentation for a package",
        long: "Doc prints the public declarations of a checked Gown package.",
    },
    Command {
        name: "emit-header", usage: "emit-header [check flags] [package]",
        short: "print a C header",
        long: "Emit-header prints C declarations for the checked native interface.",
    },
    Command {
        name: "emit-llvm", usage: "emit-llvm [check flags] [-debug] [package]",
        short: "print checked LLVM IR",
        long: "Emit-llvm writes checked intermediate representation to standard output.",
    },
    Command {
        name: "fmt", usage: "fmt [-check] [package]",
        short: "reformat package sources",
        long: "Fmt formats source files and prints changed paths.\nThe -check flag lists changes without writing them.",
    },
    Command {
        name: "list", usage: "list std",
        short: "list standard packages",
        long: "List std prints one public standard import path per line in lexical order.",
    },
    Command {
        name: "run", usage: "run [build flags] package",
        short: "compile and run Gown program",
        long: "Run compiles a main package or file and runs the temporary executable.",
    },
    Command {
        name: "test", usage: "test [build/test flags] [package] [build/test flags]",
        short: "test packages",
        long: "Test compiles and runs the selected tests.\nUse -v for individual test results. See 'gown help testflag'.",
    },
    Command {
        name: "version", usage: "version",
        short: "print Gown version",
        long: "Version prints the Gown release and the host operating system and architecture.",
    },
];

const TOPICS: &[(&str, &str, &str)] = &[
    ("buildflags", "build and check flags",
     "The build and check flags are:\n\n\t-diagnostics text|json\n\t-tasks pool|native\n\t-package path=file\n\t-package-root dir\n\t-package-version path=vX.Y.Z\n\nUse -debug with build, run and emit-llvm.\nCheck, doc, emit-header and emit-llvm also accept -lib, -profile core|alloc|std,\n-target host|thumbv7em-none-eabi and -allocator system|external."),
    ("packages", "package files and directories",
     "A package argument names one .gown file or a directory. The default directory is .\nUse 'gown list std' for built-in imports. A local gown.mod names the module and\nexact dependencies. No packages are downloaded."),
    ("testflag", "testing flags",
     "The testing flags are:\n\n\t-run name\n\t\tRun the test with this exact name.\n\t-short\n\t\tTell tests to shorten their run time.\n\t-timeout duration\n\t\tSet the per-test time limit, for example 500ms or 30s.\n\t-v\n\t\tVerbose output: log all tests as they are run."),
];

fn summary() -> String {
    let mut out = String::from("Gown is a tool for managing Gown source code.\n\nUsage:\n\n\tgown <command> [arguments]\n\nThe commands are:\n\n");
    for cmd in COMMANDS {
        writeln!(out, "\t{:<11} {}", cmd.name, cmd.short).unwrap();
    }
    out.push_str("\nUse \"gown help <command>\" for more information about a command.\n\nAdditional help topics:\n\n");
    for (name, short, _) in TOPICS {
        writeln!(out, "\t{name:<15} {short}").unwrap();
    }
    out.push_str("\nUse \"gown help <topic>\" for more information about that topic.\n");
    out
}

fn usage(cmd: &Command) -> String {
    let extra = if cmd.name == "test" {
        " and 'gown help testflag'"
    } else {
        ""
    };
    format!(
        "usage: gown {}\nRun 'gown help {}'{extra} for details.",
        cmd.usage, cmd.name
    )
}

fn help(console: &mut Output, args: &[String]) -> Result<(), String> {
    if args.is_empty() {
        writeln!(console, "{}", summary());
        return Ok(());
    }
    if let [topic] = args {
        if let Some(cmd) = COMMANDS.iter().find(|c| c.name == topic) {
            writeln!(console, "usage: gown {}\n\n{}", cmd.usage, cmd.long);
            if cmd.usage.contains("flags") {
                writeln!(
                    console,
                    "\nFor more about build flags, see 'gown help buildflags'."
                );
            }
            return Ok(());
        }
        if let Some((_, _, description)) = TOPICS.iter().find(|t| t.0 == topic) {
            writeln!(console, "{description}");
            return Ok(());
        }
    }
    Err(format!(
        "gown help {}: unknown help topic. Run 'gown help'.",
        args.join(" ")
    ))
}

fn host() -> String {
    let os = if OS == "macos" { "darwin" } else { OS };
    let arch = match ARCH {
        "aarch64" => "arm64",
        "x86_64" => "amd64",
        "x86" => "386",
        other => other,
    };
    format!("{os}/{arch}")
}

fn invalid_flag(flag: &str) -> String {
    let name = flag.trim_start_matches('-').split('=').next().unwrap();
    format!("flag provided but not defined: -{name}")
}

pub(super) struct Invocation {
    pub args: Vec<String>,
    pub local_test: bool,
}

// Render informational commands before touching a project or its dependencies.
// Normalize flags to the driver form while retaining the original input path.
pub(super) fn arguments(
    console: &mut Output,
    args: Vec<String>,
) -> Result<Option<Invocation>, String> {
    let mut iter = args.into_iter();
    let Some(name)=iter.next() else { return Err(summary()) };
    if name == "help" {
        help(console, iter.as_slice())?;
        return Ok(None);
    }
    if matches!(name.as_str(), "-h" | "--help" | "-help") {
        return Err(summary());
    }
    if name.starts_with('-') {
        return Err(format!("{}\n{}", invalid_flag(&name), summary()));
    }
    let cmd = COMMANDS
        .iter()
        .find(|c| c.name == name)
        .ok_or_else(|| format!("gown {name}: unknown command\nRun 'gown help' for usage."))?;
    if iter
        .as_slice()
        .first()
        .map_or(false, |s| matches!(s.as_str(), "-h" | "-help" | "--help"))
    {
        return Err(usage(cmd));
    }
    if name == "version" {
        if iter.len() != 0 {
            return Err(usage(cmd));
        }
        writeln!(console, "gown version {VERSION} {}", host());
        return Ok(None);
    }
    if name == "list" {
        if iter.as_slice() != ["std"] {
            return Err(usage(cmd));
        }
        for pkg in gownc::standard_packages() {
            writeln!(console, "{pkg}");
        }
        return Ok(None);
    }
    let mut path = None;
    let mut flags = Vec::new();
    let mut options = true;
    while let Some(arg) = iter.next() {
        if options && arg == "--" {
            options = false;
            continue;
        }
        if !options || !arg.starts_with('-') || arg == "-" {
            if path.replace(arg).is_some() {
                return Err(usage(cmd));
            }
            continue;
        }
        let raw = arg.strip_prefix("--").unwrap_or(&arg[1..]);
        let (key, value) = raw
            .split_once('=')
            .map_or((raw, None), |(k, v)| (k, Some(v)));
        let inspect = matches!(cmd.name, "check" | "doc" | "emit-llvm" | "emit-header");
        let takes_value = match key {
            "h" | "help" => return Err(usage(cmd)),
            "check" if name == "fmt" => false,
            "v" | "short" if name == "test" => false,
            "lib" if inspect => false,
            "debug" if matches!(cmd.name, "build" | "run" | "emit-llvm") => false,
            "o" if name == "build" => true,
            "run" | "timeout" if name == "test" => true,
            "target" | "allocator" | "profile" if inspect => true,
            "diagnostics" | "tasks" | "package" | "package-root" | "package-version"
                if name != "fmt" =>
            {
                true
            }
            _ => return Err(format!("{}\n{}", invalid_flag(&arg), usage(cmd))),
        };
        let flag = if key == "o" {
            "-o".to_owned()
        } else {
            format!("--{key}")
        };
        if takes_value {
            let val = value
                .map(str::to_owned)
                .or_else(|| iter.next())
                .ok_or_else(|| format!("flag needs an argument: -{key}\n{}", usage(cmd)))?;
            flags.push(flag);
            flags.push(val);
        } else {
            match value {
                None | Some("true") => flags.push(flag),
                Some("false") if name == "test" => flags.push(format!("{flag}=false")),
                Some("false") => (),
                _ => return Err(format!("invalid boolean value for -{key}\n{}", usage(cmd))),
            }
        }
    }
    if name == "run" && path.is_none() {
        return Err(usage(cmd));
    }
    let local_test = name == "test" && path.is_none();
    let mut ordered = vec![name, path.unwrap_or_else(|| ".".into())];
    ordered.extend(flags);
    Ok(Some(Invocation {
        args: ordered,
        local_test,
    }))
}
