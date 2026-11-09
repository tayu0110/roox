#![doc = include_str!("../README.md")]

pub mod ooxml;
pub mod opc;

pub use opc::{
    ContentTypes, CoreProperties, Package, PackageError, Part, Relationship, RelationshipMode,
    Relationships, W3CDTF,
};
