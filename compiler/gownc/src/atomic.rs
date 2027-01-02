// Copyright 2022 The Go Authors. All rights reserved.
// Adapted from go1.27.5 src/sync/atomic/type.go and doc.go.
// See llvm/scheduler/LICENSE and PATENTS.
use crate::{Integer, Ty};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Atomic {
    Bool,
    Int32,
    Int64,
    Uint32,
    Uint64,
    Uintptr,
    Value,
    Pointer,
}

impl Atomic {
    pub(crate) const SCALARS: [Self; 6] = [
        Self::Bool,
        Self::Int32,
        Self::Int64,
        Self::Uint32,
        Self::Uint64,
        Self::Uintptr,
    ];

    pub(crate) fn name(self) -> &'static str {
        match self {
            Self::Bool => "atomic.Bool",
            Self::Int32 => "atomic.Int32",
            Self::Int64 => "atomic.Int64",
            Self::Uint32 => "atomic.Uint32",
            Self::Uint64 => "atomic.Uint64",
            Self::Uintptr => "atomic.Uintptr",
            Self::Value => "atomic.Value",
            Self::Pointer => "atomic.Pointer",
        }
    }

    pub(crate) fn scalar(self) -> Ty {
        match self {
            Self::Bool => Ty::Bool,
            Self::Int32 => Integer::Int32.ty(),
            Self::Int64 => Ty::INT,
            Self::Value | Self::Pointer => unreachable!("only scalar operations use this table"),
            Self::Uint32 => Ty::UINT32,
            // The supported desktop hosts all have 64-bit addresses.
            Self::Uint64 | Self::Uintptr => Integer::Uint64.ty(),
        }
    }

    pub(crate) fn operations(self, mut emit: impl FnMut(String, &'static str, bool)) {
        for op in [
            "Load",
            "Store",
            "Swap",
            "CompareAndSwap",
            "Add",
            "And",
            "Or",
        ] {
            if self == Self::Bool && matches!(op, "Add" | "And" | "Or") {
                continue;
            }
            emit(format!("{}.{op}", self.name()), op, true);
            if self != Self::Bool {
                let suffix = &self.name()["atomic.".len()..];
                emit(format!("atomic.{op}{suffix}"), op, false);
            }
        }
    }
}
