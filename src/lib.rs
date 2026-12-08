//! [`Package`]: crate::opc::Package
//! [`ContentTypes`]: crate::opc::ContentTypes
//! [`Relationships`]: crate::opc::Relationships
//! [`Part`]: crate::opc::Part
//! [`CoreProperties`]: crate::opc::CoreProperties
//! [`W3CDTF`]: crate::opc::W3CDTF
//! [`roox::ooxml::wordprocessingml`]: crate::ooxml::wordprocessingml
//! [`roox::ooxml::Document`]: crate::ooxml::wordprocessingml::Document
//! [`Drawing`]: crate::ooxml::drawingml::Drawing
//! [`roox::ooxml::drawingml::Fragment`]: crate::ooxml::drawingml::Fragment
#![doc = include_str!("../README.md")]

pub mod ooxml;
pub mod opc;

pub use opc::{
    ContentTypes, CoreProperties, Package, PackageError, Part, Relationship, RelationshipMode,
    Relationships, W3CDTF,
};
