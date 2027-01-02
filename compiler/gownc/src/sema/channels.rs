//! Channel copies refer to one queue. Direction narrows at typed boundaries.
use super::*;
use crate::{Channel, Direction};

impl Builder<'_> {
    // The owner controls scheduling. Reading C retains only the receive handle.
    pub(super) fn timer_source(&self, path: &Path) -> Option<Slot> {
        if !matches!(&path.part, Part::Field(name) if name == "C") {
            return None;
        }
        let slot = *self.vars.get(&path.name)?;
        matches!(self.out.locals[slot].ty, Ty::Timer | Ty::Ticker).then_some(slot)
    }

    pub(super) fn timer_output(&mut self, slot: Slot, at: Span) -> (Operand, Ty) {
        let ty = Ty::Channel(Channel {
            message: crate::Message::Instant,
            direction: Direction::Receive,
        });
        let t = self.temp();
        self.emit(
            at,
            Action::Call(
                vec![(t, ty)],
                "time.timerOutput".into(),
                vec![Argument::Borrow(Place::local(slot), false, at)],
            ),
        );
        (Operand::Temp(t), ty)
    }

    pub(super) fn channel_operand(
        &mut self,
        expr: Expr,
        at: Span,
        sending: bool,
    ) -> Result<(Operand, Channel)> {
        let site = if let Value::Read(path) = &expr.kind {
            self.vars.get(&path.name).map(|&s| self.out.locals[s].at)
        } else {
            None
        };
        let (handle, ty) = self.value(expr)?;
        let Ty::Channel(channel) = ty else {
            return Err(at.error("E102", format!("expected a channel, got '{}'", self.type_name(ty))));
        };
        let error = match (sending, channel.direction) {
            (true, Direction::Receive) => "cannot send to or close a receive-only channel",
            (false, Direction::Send) => "cannot receive from a send-only channel",
            _ => return Ok((handle, channel)),
        };
        let mut diag = at.error("E102", error);
        if let Some(site) = site {
            diag = diag.note(
                site,
                format!(
                    "channel direction declared here as '{}'",
                    self.type_name(ty)
                ),
            );
        }
        Err(diag)
    }

    // Report the escaping view before ordinary place resolution asks for
    // a dereference. Dereferencing cannot give the caller ownership.
    pub(super) fn transfer_value(&mut self, expr: Expr, ty: Ty) -> Result<Operand> {
        if let Value::Read(Path {
            name,
            part: Part::Whole | Part::Deref,
        }) = &expr.kind
        {
            if let Some(&slot) = self.vars.get(name) {
                let local = &self.out.locals[slot];
                if local.mode != Mode::Value && local.ty == ty && ty.needs_release() {
                    return Err(expr.at.error("E205", format!("cannot transfer borrowed value '{name}' to another task or channel"))
                        .note(local.at, "this binding only borrows the value")
                        .help("finish using the borrow and transfer the owner instead"));
                }
            }
        }
        self.expected(expr, ty)
    }

    pub(super) fn send(&mut self, channel: Expr, arrow: Span, message: Expr) -> Result<()> {
        let (handle, channel) = self.channel_operand(channel, arrow, true)?;
        let ty = channel.message.ty();
        let x = self.transfer_value(message, ty)?;
        self.emit(arrow, Action::Send(handle, x, ty));
        Ok(())
    }

    pub(super) fn receive(&mut self, channel: Expr, at: Span) -> Result<(Temp, Temp, Ty)> {
        let (handle, channel) = self.channel_operand(channel, at, false)?;
        let ty = channel.message.ty();
        let (value, ok) = (self.temp(), self.temp());
        self.emit(at, Action::Receive(value, ok, handle, ty));
        Ok((value, ok, ty))
    }

    pub(super) fn channel_range(
        &mut self,
        at: Span,
        names: Vec<(Span, String)>,
        source: Expr,
        body: Vec<Stmt>,
    ) -> Result<()> {
        if names.len() > 1 {
            return Err(names[1]
                .0
                .error("E102", "a channel range yields only a value"));
        }
        let (handle, channel) = self.channel_operand(source, at, false)?;
        let ty = channel.message.ty();
        // Retain the original channel even if the source is reassigned in the body.
        let start = self.out.locals.len();
        let slot = self.declare(
            format!(".range{start}"),
            Ty::Channel(channel),
            Mode::Value,
            at,
        )?;
        self.emit(at, Action::Store(Place::local(slot), handle));
        let (test, run, end) = (self.label(), self.label(), self.label());
        self.emit(at, Action::Jump(test));
        self.emit(at, Action::Label(test));
        let input = self.load(Place::local(slot), at);
        let (value, ok) = (self.temp(), self.temp());
        self.emit(at, Action::Receive(value, ok, input, ty));
        self.emit(at, Action::Branch(Operand::Temp(ok), run, end));
        self.emit(at, Action::Label(run));
        let iteration = self.out.locals.len();
        self.push_control(Some(test), end);
        if let Some((pos, name)) = names.into_iter().next() {
            let dst = self.declare(name, ty, Mode::Value, pos)?;
            self.emit(pos, Action::Store(Place::local(dst), Operand::Temp(value)));
        } else if ty.needs_release() {
            self.emit(at, Action::Discard(value, ty));
        }
        if !self.block(body)? {
            self.release_from(iteration, at);
            self.emit(at, Action::Jump(test));
        }
        self.controls.pop();
        self.vars.retain(|_, s| *s < iteration);
        self.emit(at, Action::Label(end));
        self.release_from(start, at);
        self.vars.retain(|_, s| *s < start);
        Ok(())
    }
}
