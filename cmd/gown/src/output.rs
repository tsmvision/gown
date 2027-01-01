//! Keep the first output error and let normal scope exit release scratch
//! files. Printing through Rust's default macros can panic on a closed pipe.
use std::{fmt, io, io::Write};

pub(super) struct Output<W = io::Stdout> {
    writer: W,
    result: io::Result<()>,
}

impl<W: Write> Output<W> {
    pub(super) fn new(writer: W) -> Self {
        Self {
            writer,
            result: Ok(()),
        }
    }

    pub(super) fn write_fmt(&mut self, args: fmt::Arguments<'_>) {
        if self.result.is_ok() {
            self.result = self.writer.write_fmt(args);
        }
    }

    pub(super) fn finish(mut self, status: u8) -> Result<u8, String> {
        match self.result.and_then(|_| self.writer.flush()) {
            Ok(()) => Ok(status),
            // Match the shell-visible status of Go's SIGPIPE on Unix.
            Err(e) if e.kind() == io::ErrorKind::BrokenPipe => Ok(if cfg!(unix) { 141 } else { 1 }),
            Err(e) => Err(format!("gown: writing standard output: {e}")),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Fault {
        writes: usize,
        on_flush: bool,
    }

    impl Write for Fault {
        fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
            self.writes += 1;
            if self.on_flush {
                Ok(bytes.len())
            } else {
                Err(io::ErrorKind::BrokenPipe.into())
            }
        }

        fn flush(&mut self) -> io::Result<()> {
            Err(io::ErrorKind::PermissionDenied.into())
        }
    }

    #[test]
    fn successful_output_preserves_status() {
        let mut bytes = Vec::new();
        let mut out = Output::new(&mut bytes);
        writeln!(out, "ok");
        assert_eq!(out.finish(2), Ok(2));
        assert_eq!(bytes, b"ok\n");
    }

    #[test]
    fn first_error_stops_writes_and_survives_flush() {
        let mut sink = Fault {
            writes: 0,
            on_flush: false,
        };
        let mut out = Output::new(&mut sink);
        writeln!(out, "one");
        writeln!(out, "two");
        assert_eq!(out.finish(0), Ok(if cfg!(unix) { 141 } else { 1 }));
        assert_eq!(sink.writes, 1);
    }

    #[test]
    fn flush_error_fails_the_command() {
        let mut out = Output::new(Fault {
            writes: 0,
            on_flush: true,
        });
        writeln!(out, "one");
        let error = out.finish(0).unwrap_err();
        assert!(error.starts_with("gown: writing standard output: "));
    }
}
