//! A map owns its keys and values. A lookup can copy a scalar or lend a
//! value from a slot. A take operation is the only way to extract an owner.
use super::{Float, Integer, OwnedItem, Scalar, Ty};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Key {
    Text,
    Word(Scalar),
    Real(Float),
}

impl Key {
    pub(crate) fn from_ty(ty: Ty) -> Option<Self> {
        Some(match ty {
            Ty::String => Self::Text,
            Ty::Bool => Self::Word(Scalar::Bool),
            Ty::Number(k) => Self::Word(Scalar::Integer(k)),
            Ty::Float(k) => Self::Real(k),
            _ => return None,
        })
    }
    pub(crate) fn ty(self) -> Ty {
        match self {
            Self::Text => Ty::String,
            Self::Word(k) => k.ty(),
            Self::Real(k) => Ty::Float(k),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Entry {
    Word(Scalar),
    Real(Float),
    Owner(OwnedItem),
    Collection(OwnedItem),
}

impl Entry {
    pub(crate) fn from_ty(ty: Ty) -> Option<Self> {
        Some(match ty {
            Ty::String => Self::Owner(OwnedItem::Text),
            Ty::Bool => Self::Word(Scalar::Bool),
            Ty::Number(k) => Self::Word(Scalar::Integer(k)),
            Ty::Float(k) => Self::Real(k),
            Ty::Buffer(e) => Self::Owner(OwnedItem::Buffer(e)),
            Ty::OwnedRecord(id, layout) if layout.files == 0 && !layout.custom_drop => {
                Self::Owner(OwnedItem::Record(id, layout))
            }
            Ty::Owners(k, None) => Self::Collection(k),
            _ => return None,
        })
    }
    pub(crate) fn ty(self) -> Ty {
        match self {
            Self::Word(k) => k.ty(),
            Self::Real(k) => Ty::Float(k),
            Self::Owner(k) => k.ty(),
            Self::Collection(k) => Ty::Owners(k, None),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Map {
    pub(crate) key: Key,
    pub(crate) item: Entry,
}

impl Map {
    pub(crate) const COUNTS: Self = Self {
        key: Key::Text,
        item: Entry::Word(Scalar::Integer(Integer::Int)),
    };
}
