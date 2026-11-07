//! Errors that may occur when reading or writing an OPC package.
//!
//! # Reference
//! - ISO/IEC 29500-2:2021

use std::fmt;

use anyxml::{error::XMLError, uri::ParseRIError};
use zip::result::ZipError;

use crate::ooxml::OOXMLPartError;

/// Error returned when an OPC package operation fails to parse, validate, or
/// serialize.
#[derive(Debug)]
#[non_exhaustive]
pub enum PackageError {
    /// Underlying XML error from parsing, tree manipulation, or RELAX NG
    /// validation.
    XMLError(XMLError),
    /// Underlying ZIP error from reading or writing the package archive.
    ZipError(ZipError),
    /// Underlying I/O error.
    Io(std::io::Error),
    /// A part name, relationship target, or other URI value failed to parse.
    UriParse(ParseRIError),
    /// A part byte stream was not valid UTF-8 when XML parsing was required.
    Utf8(Box<dyn std::error::Error + Send + Sync>),
    /// The package base URI is not an absolute URI.
    BaseURINotAbsolute,
    /// A mandatory part required by the specification was not present.
    MissingRequiredPart(String),
    /// A part did not have a media type declared in the Media Types stream.
    MissingMediaType(String),
    /// A date, time, or datetime literal (for example the value of a
    /// `dcterms:created` property) could not be parsed.
    W3CDTF(String),
    /// An OOXML content part could not be parsed into its model (for example
    /// when reading a WordprocessingML main document out of a package).
    OOXMLPart(OOXMLPartError),
}

impl fmt::Display for PackageError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::XMLError(e) => write!(f, "XML error: {e}"),
            Self::ZipError(e) => write!(f, "ZIP error: {e}"),
            Self::Io(e) => write!(f, "I/O error: {e}"),
            Self::UriParse(e) => write!(f, "URI parse error: {e}"),
            Self::Utf8(e) => write!(f, "invalid UTF-8: {e}"),
            Self::BaseURINotAbsolute => write!(f, "base URI is not absolute"),
            Self::MissingRequiredPart(n) => write!(f, "missing required part: {n}"),
            Self::MissingMediaType(n) => write!(f, "part has no media type: {n}"),
            Self::W3CDTF(v) => write!(f, "invalid W3CDTF date/time value: {v}"),
            Self::OOXMLPart(e) => write!(f, "OOXML part error: {e}"),
        }
    }
}

impl std::error::Error for PackageError {}

impl From<XMLError> for PackageError {
    fn from(value: XMLError) -> Self {
        Self::XMLError(value)
    }
}

impl From<ZipError> for PackageError {
    fn from(value: ZipError) -> Self {
        Self::ZipError(value)
    }
}

impl From<std::io::Error> for PackageError {
    fn from(value: std::io::Error) -> Self {
        Self::Io(value)
    }
}

impl From<ParseRIError> for PackageError {
    fn from(value: ParseRIError) -> Self {
        Self::UriParse(value)
    }
}

impl From<OOXMLPartError> for PackageError {
    fn from(value: OOXMLPartError) -> Self {
        Self::OOXMLPart(value)
    }
}

impl From<std::string::FromUtf8Error> for PackageError {
    fn from(value: std::string::FromUtf8Error) -> Self {
        Self::Utf8(Box::new(value))
    }
}
