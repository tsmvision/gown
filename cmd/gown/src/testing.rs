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

pub(super) fn run(
    files: &Sources,
    case: &gownc::TestCase,
    ir: &str,
    limit: Duration,
) -> Result<bool, String> {
    let err = |e: io::Error| format!("{}: {e}", case.name);
    let temp = Scratch::new().map_err(err)?;
    let exe = link(&temp, ir)?;
    let log = temp.0.join("output");
    let mut child = Command::new(exe)
        .stdout(fs::File::create(&log).map_err(err)?)
        .spawn()
        .map_err(err)?;
    let start = Instant::now();
    let (file, _, at) = files.location(case.at);
    let status = loop {
        if let Some(status) = child.try_wait().map_err(err)? {
            break status;
        }
        if start.elapsed() >= limit {
            let _ = child.kill();
            child.wait().map_err(err)?;
            eprintln!(
                "FAIL {} {file}:{}:{}: timed out after {}ms",
                case.name,
                at.line,
                at.column,
                limit.as_millis()
            );
            return Ok(false);
        }
        std::thread::sleep(Duration::from_millis(5));
    };
    let text = fs::read_to_string(log).map_err(err)?.replace("\r\n", "\n");
    let (messages, result) = text.rsplit_once("\nGOWN-RESULT\n").unwrap_or((&text, ""));
    if !messages.is_empty() {
        print!("{messages}")
    }
    if !status.success() {
        eprintln!(
            "FAIL {} {file}:{}:{}: {status}",
            case.name, at.line, at.column
        );
        return Ok(false);
    }
    let mut lines = result.lines().map(str::parse::<usize>);
    let (Some(Ok(line)),Some(Ok(column)),None)=(lines.next(),lines.next(),lines.next())else{
        return Err(format!("FAIL {} {file}:{}:{}: missing test result",case.name,at.line,at.column));
    };
    if line != 0 {
        let (file, _, at) = files.location(gownc::Span { line, column });
        eprintln!(
            "FAIL {} {file}:{}:{}: assertion failed",
            case.name, at.line, at.column
        );
        Ok(false)
    } else {
        println!("PASS {}", case.name);
        Ok(true)
    }
}
