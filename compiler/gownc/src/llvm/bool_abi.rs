//! C _Bool and Boolean callback arguments and results use i1. Gown locals and
//! computed booleans remain i64, including members of multiple results.
use super::*;
use std::collections::HashSet;

pub(super) struct BoolAbi<'a> {
    pub(super) result: &'static str,
    pub(super) param: &'static str,
    scalar_abi: HashSet<&'a str>,
    narrow: HashSet<&'a str>,
}

impl<'a> BoolAbi<'a> {
    pub(super) fn new(fs: &'a [Function], target: Target) -> Self {
        // A C import or export can also be passed to an ordinary Gown
        // callback parameter. All callbacks need one indirect convention.
        let mut addressed = HashSet::new();
        for inst in fs.iter().flat_map(|f| &f.code) {
            if let Action::Call(_, _, args) = &inst.op {
                for arg in args {
                    if let Argument::Function(name) = arg {
                        addressed.insert(name.as_str());
                    }
                }
            }
        }
        let scalar_abi: HashSet<_> = fs
            .iter()
            .filter(|f| f.linkage != Linkage::Internal || addressed.contains(f.name.as_str()))
            .map(|f| f.name.as_str())
            .collect();
        let narrow = fs
            .iter()
            .filter(|f| f.ret == [Ty::Bool] && scalar_abi.contains(f.name.as_str()))
            .map(|f| f.name.as_str())
            .collect();
        // Clang leaves extension unspecified on non-Apple AArch64.
        // The Thumb, x86-64 and Darwin ABIs request zero extension.
        let extend = target == Target::CortexM4
            || !cfg!(all(target_arch = "aarch64", not(target_vendor = "apple")));
        Self {
            result: if extend { "zeroext i1" } else { "i1" },
            param: if extend { "i1 zeroext" } else { "i1" },
            scalar_abi,
            narrow,
        }
    }

    pub(super) fn takes_i1(&self, name: &str) -> bool {
        self.scalar_abi.contains(name)
    }

    pub(super) fn argument(
        &self,
        code: &mut String,
        id: usize,
        index: usize,
        arg: &Operand,
    ) -> String {
        writeln!(code, "  %bool{id}.{index} = icmp ne i64 {}, 0", value(arg)).unwrap();
        format!("{} %bool{id}.{index}", self.param)
    }

    pub(super) fn returns_i1(&self, name: &str) -> bool {
        self.narrow.contains(name)
    }

    pub(super) fn call(&self, t: usize, target: &str) -> String {
        format!(
            "%flag{t} = call {} {target}\n  %t{t} = zext i1 %flag{t} to i64",
            self.result
        )
    }
}
