// Copyright 2023 The Go Authors. All rights reserved.
// Use of this source code is governed by a BSD-style
// license that can be found in the LICENSE file.
//
// Adapted from representableConst in Go 1.27.5 src/go/types/const.go.
// See llvm/scheduler/LICENSE and llvm/scheduler/PATENTS.
use crate::Ty;

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub(crate) enum Integer {
    Int,
    Int8,
    Int16,
    Int32,
    Uint8,
    Uint16,
    Uint32,
    Uint64,
}

impl Integer {
    pub(crate) fn named(s: &str) -> Option<Self> {
        Some(match s {
            "int" | "int64" => Self::Int,
            "int8" => Self::Int8,
            "int16" => Self::Int16,
            "int32" => Self::Int32,
            "byte" | "uint8" => Self::Uint8,
            "uint16" => Self::Uint16,
            "uint32" => Self::Uint32,
            "uint64" => Self::Uint64,
            _ => return None,
        })
    }

    pub(crate) fn name(self) -> &'static str {
        match self {
            Self::Int => "int",
            Self::Int8 => "int8",
            Self::Int16 => "int16",
            Self::Int32 => "int32",
            Self::Uint8 => "uint8",
            Self::Uint16 => "uint16",
            Self::Uint32 => "uint32",
            Self::Uint64 => "uint64",
        }
    }

    pub(crate) fn ty(self) -> Ty {
        Ty::Number(self)
    }
    pub(crate) fn signed(self) -> bool {
        matches!(self, Self::Int | Self::Int8 | Self::Int16 | Self::Int32)
    }
    pub(crate) fn bits(self) -> u32 {
        match self {
            Self::Int8 | Self::Uint8 => 8,
            Self::Int16 | Self::Uint16 => 16,
            Self::Int32 | Self::Uint32 => 32,
            Self::Int | Self::Uint64 => 64,
        }
    }

    // Use a common exact range for both signed and unsigned constants.
    pub(crate) fn min(self) -> i128 {
        if self.signed() {
            -1i128 << (self.bits() - 1)
        } else {
            0
        }
    }
    pub(crate) fn max(self) -> i128 {
        (1i128 << (self.bits() - u32::from(self.signed()))) - 1
    }
    pub(crate) fn fits(self, n: i128) -> bool {
        (self.min()..=self.max()).contains(&n)
    }

    // MIR stores 64 bits. Only uint64 can use its high bit for magnitude.
    pub(crate) fn number(self, bits: i64) -> i128 {
        if self == Self::Uint64 {
            (bits as u64) as i128
        } else {
            bits as i128
        }
    }
    pub(crate) fn wrap(self, n: i64) -> i64 {
        let high = 64 - self.bits();
        if self.signed() {
            (n << high) >> high
        } else {
            ((n as u64) << high >> high) as i64
        }
    }
}
