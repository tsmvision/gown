// Copyright 2009, 2011 The Go Authors. All rights reserved.
// Adapt the output modes from go1.27.5 src/cmd/go/internal/test/test.go
// and src/testing/testing.go. See src/slices/LICENSE and PATENTS.
//! Separate native processes keep timeouts and traps local to one case.
use super::*;
use std::time::{Duration, Instant};

pub(super) fn duration(s: &str) -> Result<Duration, String> {
    let ms = s
        .strip_suffix("ms")
        .and_then(|n| n.parse::<u64>().ok())
        .or_else(|| s.strip_suffix('s')?.parse::<u64>().ok()?.checked_mul(1000));
    match ms {
        Some(n @ 1..=3_600_000) => Ok(Duration::from_millis(n)),
        _ => Err("expected --timeout between 1ms and 3600s".into()),
    }
}

pub(super) fn package_name(path: &Path, root: Option<&PackageRoot>) -> String {
    if !path.is_dir() {
        return "command-line-arguments".into();
    }
    if let Some(module) = root.and_then(PackageRoot::module) {
        return module.to_owned();
    }
    path.canonicalize()
        .ok()
        .as_ref()
        .and_then(|p| p.file_name())
        .map_or_else(|| ".".into(), |p| p.to_string_lossy().into_owned())
}

pub(super) struct Report {
    local: bool,
    verbose: bool,
    elapsed: Duration,
    ran: bool,
    failed: bool,
}

impl Report {
    pub(super) fn new(local: bool, verbose: bool) -> Self {
        Self {
            local,
            verbose,
            elapsed: Duration::ZERO,
            ran: false,
            failed: false,
        }
    }

    pub(super) fn is_empty(&self) -> bool {
        !self.ran
    }

    pub(super) fn run(
        &mut self,
        console: &mut Output,
        files: &Sources,
        case: &gownc::TestCase,
        ir: &str,
        limit: Duration,
    ) -> Result<(), String> {
        let err = |e: io::Error| format!("{}: {e}", case.name);
        let temp = Scratch::new().map_err(err)?;
        let exe = link(&temp, ir)?;
        let log = temp.0.join("output");
        if self.verbose {
            writeln!(console, "=== RUN   {}", case.name);
        }
        self.ran = true;
        let start = Instant::now();
        let mut child = Command::new(exe)
            .stdout(fs::File::create(&log).map_err(err)?)
            .spawn()
            .map_err(err)?;
        let status = loop {
            if let Some(status) = child.try_wait().map_err(err)? {
                break Some(status);
            }
            if start.elapsed() >= limit {
                let _ = child.kill();
                child.wait().map_err(err)?;
                break None;
            }
            std::thread::sleep(Duration::from_millis(5));
        };
        let elapsed = start.elapsed();
        self.elapsed += elapsed;
        let text = fs::read_to_string(log).map_err(err)?.replace("\r\n", "\n");
        let (messages, result) = text.rsplit_once("\nGOWN-RESULT\n").unwrap_or((&text, ""));
        let mut skipped = false;
        let failure = match status {
            None => Some((case.at, format!("timed out after {}ms", limit.as_millis()))),
            Some(status) if !status.success() => Some((case.at, status.to_string())),
            Some(_) => {
                let mut lines = result.lines().map(str::parse::<usize>);
                let (Some(Ok(line)),Some(Ok(column)),Some(Ok(skip @ 0..=1)),None)=(lines.next(),lines.next(),lines.next(),lines.next())else{
                    return Err(format!("{}: missing test result",case.name));
                };
                skipped = skip != 0;
                (line != 0).then(|| (gownc::Span { line, column }, "assertion failed".to_owned()))
            }
        };
        if self.local || self.verbose || failure.is_some() {
            write!(console, "{messages}");
        }
        let seconds = elapsed.as_secs_f64();
        if let Some((position, reason)) = failure {
            let (file, _, at) = files.location(position);
            let diagnostic = format!("    {file}:{}:{}: {reason}", at.line, at.column);
            if self.verbose {
                writeln!(console, "{diagnostic}");
            }
            writeln!(console, "--- FAIL: {} ({seconds:.2}s)", case.name);
            if !self.verbose {
                writeln!(console, "{diagnostic}");
            }
            self.failed = true;
        } else if self.verbose {
            let outcome = if skipped { "SKIP" } else { "PASS" };
            writeln!(console, "--- {outcome}: {} ({seconds:.2}s)", case.name);
        }
        Ok(())
    }

    pub(super) fn finish(self, console: &mut Output, package: &str) -> u8 {
        let seconds = self.elapsed.as_secs_f64();
        if self.failed {
            writeln!(console, "FAIL");
            if self.local {
                writeln!(console, "exit status 1");
            }
            writeln!(console, "FAIL\t{package}\t{seconds:.3}s");
            if !self.local {
                writeln!(console, "FAIL");
            }
            return 1;
        }
        if self.local || self.verbose {
            if !self.ran {
                writeln!(console, "testing: warning: no tests to run");
            }
            writeln!(console, "PASS");
        }
        let suffix = if !self.ran && !self.local {
            " [no tests to run]"
        } else {
            ""
        };
        writeln!(console, "ok  \t{package}\t{seconds:.3}s{suffix}");
        0
    }
}
