//! Errors that may occur when reading, validating, or writing an OOXML part.

use std::fmt;

use anyxml::{error::XMLError, uri::ParseRIError};

/// Error returned when an OOXML part operation fails to load its schema,
/// parse, or validate its XML content.
#[derive(Debug)]
#[non_exhaustive]
pub enum OOXMLPartError {
    /// Underlying XML error from schema parsing, tree manipulation, or RELAX
    /// NG validation.
    XMLError(XMLError),
    /// Underlying I/O error while reading a part byte stream.
    Io(std::io::Error),
    /// The part name, or the URI of the schema to load, failed to parse.
    UriParse(ParseRIError),
    /// The part byte stream was not valid UTF-8 when XML parsing was required.
    Utf8(Box<dyn std::error::Error + Send + Sync>),
    /// The requested part could not be recognised by name and conformance.
    UnknownPart {
        /// The part name, as given.
        name: String,
    },
    /// A value of a shared simple type (for example a percentage or a measure)
    /// could not be parsed.
    SimpleType(String),
    /// The XML is well-formed and validates, but the specific content
    /// (element shape, property, or type) is not yet supported by the
    /// current version of the part model.
    UnsupportedContent(String),
}

impl fmt::Display for OOXMLPartError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::XMLError(e) => write!(f, "XML error: {e}"),
            Self::Io(e) => write!(f, "I/O error: {e}"),
            Self::UriParse(e) => write!(f, "URI parse error: {e}"),
            Self::Utf8(e) => write!(f, "invalid UTF-8: {e}"),
            Self::UnknownPart { name } => write!(f, "unknown part: {name}"),
            Self::SimpleType(v) => write!(f, "invalid shared simple type value: {v}"),
            Self::UnsupportedContent(what) => {
                write!(f, "content is not supported in this build (yet): {what}")
            }
        }
    }
}

impl std::error::Error for OOXMLPartError {}

impl From<XMLError> for OOXMLPartError {
    fn from(value: XMLError) -> Self {
        Self::XMLError(value)
    }
}

impl From<std::io::Error> for OOXMLPartError {
    fn from(value: std::io::Error) -> Self {
        Self::Io(value)
    }
}

impl From<ParseRIError> for OOXMLPartError {
    fn from(value: ParseRIError) -> Self {
        Self::UriParse(value)
    }
}

impl From<std::string::FromUtf8Error> for OOXMLPartError {
    fn from(value: std::string::FromUtf8Error) -> Self {
        Self::Utf8(Box::new(value))
    }
}
