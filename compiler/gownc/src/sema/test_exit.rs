//! Lower test termination through the same cleanup edges as an ordinary return.
use super::*;

impl Builder<'_> {
    pub(super) fn test_states(&self, args: &[Argument]) -> Vec<(Place, bool)> {
        let (Some(state),Some(interface))=(self.table.testing,self.table.testing_tb) else {
            return Vec::new()
        };
        // The harness must always get to read the result, even after FailNow.
        if !self.out.ret.is_empty() || self.table.test_driver && self.out.name == "main" {
            return Vec::new();
        }
        args.iter()
            .filter_map(|arg| {
                let Argument::Borrow(place,true,_) = arg else {return None};
                let ty = self.out.ty(*place);
                (ty == state || ty == interface).then_some((*place, ty == interface))
            })
            .collect()
    }

    pub(super) fn return_if_stopped(&mut self, state: Place, interface: bool, at: Span) {
        let flag = self.temp();
        let query = if interface {
            "internal.testStoppedTB"
        } else {
            "testing.testStopped"
        };
        self.emit(
            at,
            Action::Call(
                vec![(flag, Ty::Bool)],
                query.into(),
                vec![Argument::Borrow(state, false, at)],
            ),
        );
        let (done, keep) = (self.label(), self.label());
        self.emit(at, Action::Branch(Operand::Temp(flag), done, keep));
        self.emit(at, Action::Label(done));
        self.finish(at);
        self.emit(at, Action::Return(vec![]));
        self.emit(at, Action::Label(keep));
    }
}

// Propagate through recursive and imported helpers, in package dependency order.
// Never manufacture a return value or silently resume a caller after termination.
pub(super) fn validate(functions: &[Function], stops: &mut HashSet<String>) -> Result<()> {
    if stops.is_empty() {
        return Ok(());
    }
    let mut callers = HashMap::<&str, Vec<(&Function, Span)>>::new();
    let mut work = Vec::new();
    for f in functions {
        for inst in &f.code {
            let Action::Call(_,target,_) = &inst.op else {continue};
            if stops.contains(target) {
                work.push((f, inst.at));
            } else {
                callers.entry(target).or_default().push((f, inst.at));
            }
        }
    }
    while let Some((f, at)) = work.pop() {
        if !f.ret.is_empty() {
            return Err(at
                .error(
                    "E205",
                    "a test helper that can stop a test cannot return values",
                )
                .help("call the stopping method from a test or a helper without results"));
        }
        if stops.insert(f.name.clone()) {
            if let Some(sites) = callers.remove(f.name.as_str()) {
                work.extend(sites)
            }
        }
    }
    Ok(())
}
