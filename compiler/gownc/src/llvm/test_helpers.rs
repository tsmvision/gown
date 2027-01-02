//! Track user calls that lend a test state. The checked implementation
//! in testing/helper.gown owns the stack and the set of marked functions.
use super::*;
use std::collections::HashMap;

struct Callee {
    id: usize,
    // Parameter index and whether the receiver is a borrowed TB.
    states: Vec<(usize, bool)>,
}

#[derive(Default)]
pub(super) struct Calls<'a> {
    targets: HashMap<&'a str, Callee>,
}

impl<'a> Calls<'a> {
    pub(super) fn new(program: &'a Program) -> Self {
        let mut calls = Self::default();
        let Some(test)=&program.test_helpers else { return calls; };
        // Keep the synthetic test entry out of the trace. A marked top-level
        // test still reports its own assertion, never the generated main.
        for f in &program.functions {
            if f.standard.is_some() || f.linkage != Linkage::Internal || f.name == test.entry {
                continue;
            }
            let states = f.locals[..f.params]
                .iter()
                .enumerate()
                .filter_map(|(i, p)| {
                    (p.mode == Mode::Unique && (p.ty == test.state || p.ty == test.interface))
                        .then_some((i, p.ty == test.interface))
                })
                .collect::<Vec<_>>();
            if !states.is_empty() {
                let id = calls.targets.len();
                calls.targets.insert(&f.name, Callee { id, states });
            }
        }
        calls
    }

    pub(super) fn wrap(
        &self,
        inst: &Instruction,
        index: usize,
        line: String,
        mut address: impl FnMut(Place) -> String,
    ) -> String {
        let Action::Call(_,name,args)=&inst.op else {return line};
        let Some(target)=self.targets.get(name.as_str()) else {return line};
        let mut code = String::new();
        let mut states = Vec::new();
        for &(i, interface) in &target.states {
            let Argument::Borrow(place,..)=&args[i] else {continue};
            let mut state = address(*place);
            if interface {
                // The first slot of a TB contains the only permitted concrete
                // receiver, checked by sema before the interface is bound.
                let object = format!("%test.state.{index}.{i}");
                writeln!(code, "{object} = load ptr, ptr {state}, align 8").unwrap();
                state = object;
            }
            writeln!(
                code,
                "call void @gown.testing.enterFrame(ptr {state}, i64 {}, i64 {}, i64 {})",
                target.id, inst.at.line, inst.at.column
            )
            .unwrap();
            states.push(state);
        }
        code.push_str(&line);
        for state in states.into_iter().rev() {
            write!(code, "\n  call void @gown.testing.leaveFrame(ptr {state})").unwrap();
        }
        code
    }
}
