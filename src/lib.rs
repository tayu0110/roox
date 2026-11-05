//! roox - Office Open XML implementation for Rust.
//!
//! This crate reads and writes Office Open XML (OOXML) conforming to
//! ISO/IEC 29500. It currently implements the Open Packaging Conventions
//! (Part 2) layer: an OPC package model that can be read from and written to
//! the ZIP-based archive format, with XML parts validated against RELAX NG
//! schemas.
//!
//! # Modules
//! - [`opc`]: Open Packaging Conventions (parts, relationships, Media Types
//!   stream, and the [`Package`](opc::Package) as a whole).
//!
//! # Example
//! ```
//! # use roox::opc::Package;
//! # fn example() -> Result<(), roox::opc::PackageError> {
//! #   let base = anyxml::uri::URIString::parse("file:///example.opc")?;
//! #   let pkg = Package::new(&base)?;
//! #   Ok(())
//! # }
//! ```

#![doc = include_str!("../README.md")]

pub mod ooxml;
pub mod opc;

pub use opc::{
    ContentTypes, CoreProperties, Package, PackageError, Part, Relationship, RelationshipMode,
    Relationships, W3CDTF,
};
