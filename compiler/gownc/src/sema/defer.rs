//! Capture arguments where the call is written. At each return, replay
//! only the calls and discard their results, preserving cleanup order.
use super::*;
mod queue;

pub(super) enum CallSite {
    Direct,
    Go(Span),
    Defer,
}

#[derive(Clone)]
pub(super) enum Deferred {
    Release(Slot),
    Call(String, Vec<Argument>, Vec<Ty>),
    Close(Operand, Ty),
    Print(Operand, Ty),
    Error(Operand),
    Text(String),
    String(Place),
}

impl Deferred {
    pub(super) fn reserves(&self, slot: Slot) -> bool {
        matches!(self, Self::Release(s) if *s == slot)
    }
}

impl Builder<'_> {
    pub(super) fn defer(&mut self, expr: Expr, at: Span) -> Result<()> {
        // Designated cleanup reserves the original owner. Ordinary calls
        // evaluate and transfer their arguments immediately.
        if let Value::Call(Some(Receiver::Name(owner)), method, _) = &expr.kind {
            if let Some(&s) = self.vars.get(owner) {
                let ty = self.out.locals[s].ty;
                if ty == Ty::File
                    || (method == "Close"
                        && !matches!(
                            ty,
                            Ty::TarWriter
                                | Ty::ZipWriter
                                | Ty::LzwReader
                                | Ty::LzwWriter
                                | Ty::FlateReader(_)
                                | Ty::FlateWriter(_)
                        ))
                    || ty.record_id().is_some()
                        && self
                            .table
                            .cleanup_methods
                            .contains_key(&self.table.method(ty, method, at)?)
                {
                    return self.reserve(expr, at);
                }
            }
        }
        let Value::Call(recv,name,mut args) = expr.kind else {
            return Err(at.error("E206", "defer requires a function or method call"));
        };
        let operation = if recv.is_none()
            && name == "close"
            && !self.vars.contains_key("close")
            && !self.table.functions.contains_key("close")
        {
            if args.len() != 1 {
                return Err(at.error("E102", "close requires one channel"));
            }
            let (handle, channel) = self.channel_operand(args.pop().unwrap(), at, true)?;
            Deferred::Close(handle, Ty::Channel(channel))
        } else if recv.is_none() && name == "println" {
            if self.table.options.profile != Profile::Std {
                return Err(at.error("E302", "println requires the std profile"));
            }
            if args.len() != 1 {
                return Err(at.error("E102", "println takes one argument"));
            }
            let arg = self.table.resolve_text(args.pop().unwrap());
            if let Value::Text(t) = arg.kind {
                Deferred::Text(t)
            } else if let Some(p) = self.string_place(&arg) {
                Deferred::String(self.defer_borrow(p, false, arg.at)?)
            } else {
                let pos = arg.at;
                let (x, ty) = self.value(arg)?;
                match ty {
                    Ty::Error => Deferred::Error(x),
                    Ty::String => Deferred::String(self.defer_local(x, ty, pos)?),
                    _ => {
                        let (v, kind) = self.printable(x, ty, pos)?;
                        Deferred::Print(v, kind)
                    }
                }
            }
        } else {
            self.lower_call(recv, name, args, at, CallSite::Defer)?;
            return Ok(());
        };
        self.deferred.push((operation, at));
        Ok(())
    }

    pub(super) fn defer_local(&mut self, value: Operand, ty: Ty, at: Span) -> Result<Place> {
        let name = format!("$defer{}", self.out.locals.len());
        let slot = self.declare(name, ty, Mode::Value, at)?;
        let place = Place::local(slot);
        self.emit(at, Action::Store(place, value));
        Ok(place)
    }

    pub(super) fn defer_once_function(
        &mut self,
        slot: Slot,
        results: Vec<Ty>,
        at: Span,
    ) -> Result<CallResult> {
        // Retain the current wrapper even if its local is reassigned later.
        let ty = self.out.locals[slot].ty;
        let value = self.load(Place::local(slot), at);
        let holder = self.defer_local(value, ty, at)?;
        self.deferred.push((
            Deferred::Call(
                "sync.onceRun".into(),
                vec![Argument::Borrow(holder, false, at)],
                results,
            ),
            at,
        ));
        Ok(CallResult::Void)
    }

    pub(super) fn defer_cancel(
        &mut self,
        slot: Slot,
        action: &str,
        mut args: Vec<Argument>,
        at: Span,
    ) -> Result<()> {
        let value = self.load(Place::local(slot), at);
        let holder = self.defer_local(value, self.out.locals[slot].ty, at)?;
        args[0] = Argument::Borrow(holder, false, at);
        self.deferred
            .push((Deferred::Call(action.into(), args, vec![]), at));
        Ok(())
    }

    fn defer_borrow(&mut self, p: Place, write: bool, at: Span) -> Result<Place> {
        let ty = self.out.ty(p);
        if matches!(
            ty,
            Ty::BufferedReader
                | Ty::BytesReader
                | Ty::StringReader
                | Ty::CodecReader(_)
                | Ty::TarReader
                | Ty::Bzip2Reader
                | Ty::FlateReader(_)
                | Ty::StreamReader
                | Ty::NopReader(_)
                | Ty::SectionReader
                | Ty::OffsetWriter
                | Ty::MultiReader
                | Ty::MultiWriter
        ) {
            return Err(at.error("E206", "finish reader operations before deferred cleanup"));
        }
        if matches!(ty, Ty::CodecWriter(_) | Ty::FlateWriter(_)) {
            return Err(at.error("E206", "finish encoding before deferred writer cleanup"));
        }
        if ty == Ty::ZipEntry {
            return Err(at.error(
                "E206",
                "finish writing the ZIP entry before deferred cleanup",
            ));
        }
        if ty == Ty::ZipWriter {
            return Err(at.error(
                "E206",
                "only Flush or Close can be deferred on a ZIP writer",
            ));
        }
        if ty == Ty::TarWriter {
            return Err(at.error(
                "E206",
                "only Flush or Close can be deferred on a tar writer",
            ));
        }
        if matches!(ty, Ty::LzwReader | Ty::LzwWriter) {
            return Err(at.error("E206", "only Close can be deferred on an LZW stream"));
        }
        if ty == Ty::HexDumper {
            return Err(at.error(
                "E206",
                "close the hex dumper before deferring writer cleanup",
            ));
        }
        if ty == Ty::Scanner {
            return Err(at.error("E206", "finish scanner operations before deferred cleanup"));
        }
        if ty == Ty::CsvReader {
            return Err(at.error("E206", "finish reading CSV records before deferred cleanup"));
        }
        if matches!(ty, Ty::BufferedWriter | Ty::CsvWriter | Ty::TabWriter) {
            return Err(at.error("E206", "flush the buffered writer before deferred cleanup"));
        }
        if ty == Ty::Logger {
            return Err(at.error("E206", "finish logging before deferred writer cleanup"));
        }
        let mode = if write { Mode::Unique } else { Mode::Shared };
        let slot = self.inline_view(p, ty, None, mode, at);
        Ok(Place::local(slot))
    }

    pub(super) fn defer_call(
        &mut self,
        name: String,
        mut args: Vec<Argument>,
        results: &[Ty],
        at: Span,
    ) -> Result<()> {
        // A deferred flush, stream close or timer stop uses the original slot
        // at exit. Reads and operations on that owner remain available.
        // Nested registrations still pass through the queued-call checks.
        if !matches!(
            name.as_str(),
            "sync.WaitGroup.Done"
                | "sync.Mutex.Unlock"
                | "sync.RWMutex.Unlock"
                | "sync.RWMutex.RUnlock"
                | "sync.rlocker.Unlock"
                | "sync.condLocker.Unlock"
                | "time.Timer.Stop"
                | "time.Ticker.Stop"
                | "bufio.Writer.Flush"
                | "csv.Writer.Flush"
                | "tabwriter.Writer.Flush"
                | "tar.Writer.Close"
                | "tar.Writer.Flush"
                | "zip.Writer.Close"
                | "zip.Writer.Flush"
                | "gzip.Writer.Close"
                | "gzip.Writer.Flush"
                | "gzip.Reader.Close"
                | "zlib.Writer.Close"
                | "zlib.Writer.Flush"
                | "zlib.reader.Close"
                | "flate.Writer.Close"
                | "flate.Writer.Flush"
                | "flate.decompressor.Close"
                | "lzw.Reader.Close"
                | "lzw.Writer.Close"
        ) {
            for arg in &mut args {
                if let Argument::Borrow(place, write, pos) = arg {
                    *place = self.defer_borrow(*place, *write, *pos)?;
                }
            }
        }
        self.deferred
            .push((Deferred::Call(name, args, results.to_vec()), at));
        Ok(())
    }

    pub(super) fn run_deferred(&mut self, exit: Span) {
        self.emit(exit, Action::DrainDefers(self.deferred.len()));
        for i in (0..self.deferred.len()).rev() {
            let (op, at) = self.deferred[i].clone();
            match op {
                Deferred::Release(slot) => self.emit(at, Action::Release(Place::local(slot))),
                Deferred::Close(x, _) => self.emit(at, Action::CloseChannel(x)),
                Deferred::Print(x, u) => self.emit(at, Action::Print(x, u)),
                Deferred::Error(x) => self.emit(at, Action::PrintError(x)),
                Deferred::Text(t) => self.emit(at, Action::Text(t)),
                Deferred::String(p) => self.emit(at, Action::PrintString(p)),
                Deferred::Call(name, args, results) => {
                    let dest = results
                        .into_iter()
                        .map(|ty| (self.temp(), ty))
                        .collect::<Vec<_>>();
                    self.emit(at, Action::Call(dest.clone(), name, args));
                    for (t, ty) in dest.into_iter().rev() {
                        if ty.needs_release() {
                            self.emit(at, Action::Discard(t, ty));
                        }
                    }
                }
            }
            self.emit(exit, Action::DrainDefers(i));
        }
    }
}
