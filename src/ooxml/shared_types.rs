//! Shared common simple types (ECMA-376 Part 1, 18.18.7 ST_*).
//!
//! These types are the common simple types defined in
//! `resources/rnc/ooxml/{strict,transitional}/shared-commonSimpleTypes.rnc`.
//! They appear as element and attribute values throughout the WordprocessingML,
//! SpreadsheetML, PresentationML, and DrawingML parts.
//!
//! Each type preserves its validated literal so that serialization returns the
//! exact value that was parsed. This mirrors the OPC [`W3CDTF`](crate::W3CDTF) type.
//!
//! # Reference
//! - ISO/IEC 29500-1:2021, Part 1 (ECMA-376 Part 1, Clause 18.18.7)

// The simple types retain their specification names (ECMA-376 18.18.7 `ST_*`)
// rather than the conventional upper-camel-case Rust type names.
#![allow(non_camel_case_types)]

use crate::ooxml::error::OOXMLPartError;

macro_rules! literal_type {
    ($(#[$doc:meta])* $name:ident) => {
        $(#[$doc])*
        #[derive(Debug, Clone, PartialEq, Eq)]
        pub struct $name(Box<str>);

        impl $name {
            /// The literal form of this value.
            pub fn format(&self) -> &str {
                &self.0
            }
        }

        impl std::fmt::Display for $name {
            fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
                f.write_str(&self.0)
            }
        }

        impl From<$name> for String {
            fn from(v: $name) -> Self {
                v.0.into_string()
            }
        }

        impl From<String> for $name {
            fn from(v: String) -> Self {
                Self(v.into())
            }
        }
    };
}

macro_rules! err {
    ($s:expr) => {
        Err(OOXMLPartError::SimpleType($s.to_string()))
    };
}

/// A signed decimal integer (BPEL `xsd:long`), e.g. `450` or `-7`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct ST_DecimalNumber(i64);

impl ST_DecimalNumber {
    /// Parse an `ST_DecimalNumber` value.
    pub fn parse(s: &str) -> Result<Self, OOXMLPartError> {
        let s = s.trim();
        let neg = s.starts_with('-');
        let digits = s.trim_start_matches(['-', '+']);
        if digits.is_empty() || !digits.chars().all(|c| c.is_ascii_digit()) {
            return err!(s);
        }
        match digits.parse::<i64>() {
            Ok(n) => Ok(Self(if neg { -n } else { n })),
            Err(_) => err!(s),
        }
    }

    /// The numeric value.
    pub fn as_i64(&self) -> i64 {
        self.0
    }
}

impl std::fmt::Display for ST_DecimalNumber {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.0.to_string())
    }
}

impl From<ST_DecimalNumber> for String {
    fn from(v: ST_DecimalNumber) -> Self {
        v.0.to_string()
    }
}

impl From<i64> for ST_DecimalNumber {
    fn from(v: i64) -> Self {
        Self(v)
    }
}

/// An eight-digit hexadecimal revision save ID (ECMA-376 18.18.94
/// `w_ST_LongHexNumber`), e.g. `00A30B4E`.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct ST_LongHexNumber(Box<str>);

impl ST_LongHexNumber {
    /// Parse an `ST_LongHexNumber` value (exactly eight hexadecimal digits).
    pub fn parse(s: &str) -> Result<Self, OOXMLPartError> {
        let s = s.trim();
        if s.len() == 8 && s.chars().all(|c| c.is_ascii_hexdigit()) {
            Ok(Self(s.into()))
        } else {
            err!(s)
        }
    }
}

impl std::fmt::Display for ST_LongHexNumber {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}

impl From<ST_LongHexNumber> for String {
    fn from(v: ST_LongHexNumber) -> Self {
        v.0.into_string()
    }
}

/// An unsigned decimal integer (BPEL `xsd:unsignedLong`), e.g. `42`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct ST_UnsignedDecimalNumber(u64);

impl ST_UnsignedDecimalNumber {
    /// Parse an `ST_UnsignedDecimalNumber` value.
    pub fn parse(s: &str) -> Result<Self, OOXMLPartError> {
        let s = s.trim();
        if s.is_empty() || !s.chars().all(|c| c.is_ascii_digit()) {
            return err!(s);
        }
        match s.parse::<u64>() {
            Ok(n) => Ok(Self(n)),
            Err(_) => err!(s),
        }
    }

    /// The numeric value.
    pub fn as_u64(&self) -> u64 {
        self.0
    }
}

impl std::fmt::Display for ST_UnsignedDecimalNumber {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.0.to_string())
    }
}

impl From<ST_UnsignedDecimalNumber> for String {
    fn from(v: ST_UnsignedDecimalNumber) -> Self {
        v.0.to_string()
    }
}

impl From<u64> for ST_UnsignedDecimalNumber {
    fn from(v: u64) -> Self {
        Self(v)
    }
}

/// An on/off value (BPEL `xsd:boolean`), rendered as `1`/`0`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ST_OnOff(bool);

impl ST_OnOff {
    /// Parse an `ST_OnOff` value.
    pub fn parse(s: &str) -> Result<Self, OOXMLPartError> {
        match s.trim() {
            "1" | "true" | "on" => Ok(Self(true)),
            "0" | "false" | "off" => Ok(Self(false)),
            _ => err!(s),
        }
    }

    /// The boolean value.
    pub fn as_bool(&self) -> bool {
        self.0
    }

    /// The conventional OOXML literal: `1` or `0`.
    pub fn format(&self) -> &'static str {
        if self.0 { "1" } else { "0" }
    }
}

impl std::fmt::Display for ST_OnOff {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.format())
    }
}

impl From<ST_OnOff> for String {
    fn from(v: ST_OnOff) -> Self {
        v.format().to_string()
    }
}

impl From<bool> for ST_OnOff {
    fn from(v: bool) -> Self {
        Self(v)
    }
}
literal_type!(
    /// A generic XML string (BPEL `xsd:string`); see ECMA-376 18.18.7 s_ST_String.
    ST_String
);

impl ST_String {
    /// Create a `ST_String` value.
    pub fn new(s: impl Into<Box<str>>) -> Self {
        Self(s.into())
    }
}
literal_type!(
    /// An extended XML string (BPEL `xsd:string`); see ECMA-376 18.18.7 s_ST_Xstring.
    ST_Xstring
);

impl ST_Xstring {
    /// Create a `ST_Xstring` value.
    pub fn new(s: impl Into<Box<str>>) -> Self {
        Self(s.into())
    }
}
literal_type!(
    /// A language identifier (BPEL `xsd:string`); see ECMA-376 18.18.7 s_ST_Lang.
    ST_Lang
);

impl ST_Lang {
    /// Parse an `ST_Lang` value. Any non-empty string is accepted.
    pub fn parse(s: &str) -> Result<Self, OOXMLPartError> {
        let s = s.trim();
        if s.is_empty() {
            err!(s)
        } else {
            Ok(Self(s.into()))
        }
    }
}
literal_type!(
    /// A 24-bit colour value, three hex digits per channel (six hex digits).
    ST_HexColorRGB
);

impl ST_HexColorRGB {
    /// Parse an `ST_HexColorRGB` value (a six-digit hexadecimal colour).
    pub fn parse(s: &str) -> Result<Self, OOXMLPartError> {
        let s = s.trim();
        if s.len() == 6 && s.chars().all(|c| c.is_ascii_hexdigit()) {
            Ok(Self(s.into()))
        } else {
            err!(s)
        }
    }
}
literal_type!(
    /// A two-digit hexadecimal value (ECMA-376 18.18.140 ST_ShortHexNumber),
    /// e.g. the `w:char` of a `w:sym` symbol element.
    ST_ShortHexNumber
);

literal_type!(
    /// A relationship identifier `r:id` (ISO/IEC 29500-1 Part 1,
    /// shared-relationshipReference simple type `ST_RelationshipId`).
    ///
    /// The value in the part is a string (e.g. `rId1`); the referenced
    /// relationship is resolved against the part's relationship manifest.
    ST_RelationshipId
);

impl ST_RelationshipId {
    /// Create a relationship id (e.g. `rId1`).
    pub fn new(s: impl Into<Box<str>>) -> Self {
        Self(s.into())
    }

    /// Parse an `ST_RelationshipId` (any non-empty string).
    pub fn parse(s: &str) -> Result<Self, OOXMLPartError> {
        let s = s.trim();
        if s.is_empty() {
            err!(s)
        } else {
            Ok(Self(s.into()))
        }
    }
}

impl ST_ShortHexNumber {
    /// Parse an `ST_ShortHexNumber` value (exactly four hex digits — i.e. two bytes,
    /// as required by the `xsd:hexBinary` `length="2"` facet in the XSD/RNC schema).
    pub fn parse(s: &str) -> Result<Self, OOXMLPartError> {
        let s = s.trim();
        if s.len() == 4 && s.chars().all(|c| c.is_ascii_hexdigit()) {
            Ok(Self(s.into()))
        } else {
            err!(s)
        }
    }

    /// A code point up to 65535 (four hex digits).
    pub fn from_code(v: u16) -> Self {
        Self(format!("{v:04X}").into())
    }
}
/// A colour value: a six-digit hex RGB value or the special value `auto`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ST_HexColor {
    /// `auto` — the colour is determined by context.
    Auto,
    /// A six-digit hex RGB value.
    RGB(ST_HexColorRGB),
}

impl ST_HexColor {
    /// Parse an `ST_HexColor` value.
    pub fn parse(s: &str) -> Result<Self, OOXMLPartError> {
        let s = s.trim();
        if s == "auto" {
            Ok(Self::Auto)
        } else {
            Ok(Self::RGB(ST_HexColorRGB::parse(s)?))
        }
    }

    /// The literal form of the colour value (`auto` or a six-digit hex string).
    pub fn format(&self) -> &str {
        match self {
            Self::Auto => "auto",
            Self::RGB(c) => c.format(),
        }
    }

    /// The RGB colour, if not `auto`.
    pub fn as_rgb(&self) -> Option<&ST_HexColorRGB> {
        match self {
            Self::RGB(c) => Some(c),
            Self::Auto => None,
        }
    }
}

impl std::fmt::Display for ST_HexColor {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.format())
    }
}

impl From<ST_HexColor> for String {
    fn from(v: ST_HexColor) -> Self {
        v.format().to_string()
    }
}

impl From<ST_HexColorRGB> for ST_HexColor {
    fn from(c: ST_HexColorRGB) -> Self {
        Self::RGB(c)
    }
}

literal_type!(
    /// A border style name (ECMA-376 18.18.13 ST_Border).
    ///
    /// The specification defines a long, extensible set of named styles such as
    /// `none`, `single`, `dashed`, `thick`, and many decorative "picture"
    /// borders (`hearts`, `snowflakes`, ...). Like other open/extended sets, the
    /// value is stored verbatim so that serialization returns the exact literal
    /// that was parsed; the boundary (RELAX NG / XSD validation) enforces the
    /// conformance set. The crate exposes the most common presets as helpers on
    /// the `Border` type (e.g. `Border::single()`, `Border::thick()`).
    ST_Border
);

impl ST_Border {
    /// Create an `ST_Border` from a literal (e.g. `"single"`, `"dashed"`).
    pub fn new(s: impl Into<String>) -> Self {
        Self(s.into().into())
    }

    /// Parse an `ST_Border` value. Any non-empty name is accepted; the
    /// conformance set is enforced at the validation boundary.
    pub fn parse(s: &str) -> Result<Self, OOXMLPartError> {
        let s = s.trim();
        if s.is_empty() {
            err!(s)
        } else {
            Ok(Self(s.into()))
        }
    }
}

literal_type!(
    /// A shading style name (ECMA-376 18.18.128 ST_Shd).
    ///
    /// The specification defines a set of named shading styles such as `nil`,
    /// `clear`, `solid`, the stripe/cross patterns, and the `pct5`…`pct95`
    /// opacity steps. As with [`ST_Border`], the value is stored verbatim and
    /// the validation boundary enforces the conformance set.
    ST_Shd
);

impl ST_Shd {
    /// Create an `ST_Shd` from a literal (e.g. `"clear"`, `"solid"`).
    pub fn new(s: impl Into<String>) -> Self {
        Self(s.into().into())
    }

    /// Parse an `ST_Shd` value. Any non-empty name is accepted; the
    /// conformance set is enforced at the validation boundary.
    pub fn parse(s: &str) -> Result<Self, OOXMLPartError> {
        let s = s.trim();
        if s.is_empty() {
            err!(s)
        } else {
            Ok(Self(s.into()))
        }
    }
}

literal_type!(
    /// A positive measure (a non-negative decimal, or a universal measure with
    /// an explicit unit such as `3cm` or `10.5pt`).
    ///
    /// Used by `w_CT_TwipsMeasure` (the `w:val` of `w:spacing/@w:before`,
    /// `w:ind/@w:hangin` etc.) where the spec constrains the value to a
    /// non-negative number.
    ST_TwipsMeasure
);

impl ST_TwipsMeasure {
    /// Parse a `ST_TwipsMeasure` value.
    pub fn parse(s: &str) -> Result<Self, OOXMLPartError> {
        let s = s.trim();
        if ST_UnsignedDecimalNumber::parse(s).is_ok() {
            return Ok(Self(s.into()));
        }
        if ST_PositiveUniversalMeasure::parse(s).is_ok() {
            return Ok(Self(s.into()));
        }
        err!(s)
    }

    /// Convenience constructor for a plain number-of-twips literal.
    pub fn twips(v: u64) -> Self {
        Self(v.to_string().into())
    }
}

literal_type!(
    /// A signed measure (a possibly-negative decimal, or a universal measure
    /// with an explicit unit such as `3cm`, `-3cm`, or `10.5pt`).
    ///
    /// Used by `w_CT_SignedTwipsMeasure` (the `w:val` of `w:spacing/@w:line`,
    /// `w:ind/@w:start` etc.) where the spec allows a negative value.
    ST_SignedTwipsMeasure
);

impl ST_SignedTwipsMeasure {
    /// Parse a `ST_SignedTwipsMeasure` value.
    pub fn parse(s: &str) -> Result<Self, OOXMLPartError> {
        let s = s.trim();
        if ST_DecimalNumber::parse(s).is_ok() {
            return Ok(Self(s.into()));
        }
        if ST_UniversalMeasure::parse(s).is_ok() {
            return Ok(Self(s.into()));
        }
        err!(s)
    }

    /// Convenience constructor for a plain signed number-of-twips literal.
    pub fn twips(v: i64) -> Self {
        Self(v.to_string().into())
    }
}

literal_type!(
    /// A point (half-point) measure: a non-negative decimal number of half-points,
    /// or a universal measure with an explicit unit. Used by `w_CT_HpsMeasure`
    /// (e.g. the `w:val` of `w:sz`, `w:szCs`, `w:kern`).
    ST_HpsMeasure
);

impl ST_HpsMeasure {
    /// Parse an `ST_HpsMeasure` value.
    pub fn parse(s: &str) -> Result<Self, OOXMLPartError> {
        let s = s.trim();
        if ST_UnsignedDecimalNumber::parse(s).is_ok() {
            return Ok(Self(s.into()));
        }
        if ST_PositiveUniversalMeasure::parse(s).is_ok() {
            return Ok(Self(s.into()));
        }
        err!(s)
    }

    /// Convenience constructor for a plain number-of-half-points literal.
    pub fn hps(v: u64) -> Self {
        Self(v.to_string().into())
    }
}

literal_type!(
    /// A signed point (half-point) measure: a possibly-negative decimal number of
    /// half-points, or a universal measure with an explicit unit. Used by
    /// `w_CT_SignedHpsMeasure` (the `w:val` of `w:position`).
    ST_SignedHpsMeasure
);

impl ST_SignedHpsMeasure {
    /// Parse an `ST_SignedHpsMeasure` value.
    pub fn parse(s: &str) -> Result<Self, OOXMLPartError> {
        let s = s.trim();
        if ST_DecimalNumber::parse(s).is_ok() {
            return Ok(Self(s.into()));
        }
        if ST_UniversalMeasure::parse(s).is_ok() {
            return Ok(Self(s.into()));
        }
        err!(s)
    }

    /// Convenience constructor for a plain signed number-of-half-points literal.
    pub fn hps(v: i64) -> Self {
        Self(v.to_string().into())
    }
}

literal_type!(
    /// A measurement or percentage: a decimal number, a percentage such as `50%`,
    /// or a universal measure with an explicit unit such as `5cm`. This is the
    /// `w_ST_MeasurementOrPercent` alias for `w_ST_DecimalNumberOrPercent`;
    /// it is the value type used by `w_CT_TblWidth` (the `w:w` attribute of
    /// `w:tblW`, `w:tblInd`, `w:tblCellSpacing`, `w:tcW` etc.).
    ST_MeasurementOrPercent
);

impl ST_MeasurementOrPercent {
    /// Create an `ST_MeasurementOrPercent` value.
    pub fn new(s: impl Into<Box<str>>) -> Self {
        Self(s.into())
    }

    /// Parse an `ST_MeasurementOrPercent` value.
    pub fn parse(s: &str) -> Result<Self, OOXMLPartError> {
        let s = s.trim();
        if ST_Percentage::parse(s).is_ok() {
            return Ok(Self(s.into()));
        }
        if ST_UniversalMeasure::parse(s).is_ok() {
            return Ok(Self(s.into()));
        }
        // The transitional grammar defines `w_ST_DecimalNumberOrPercent` as
        // `w_ST_UnqualifiedPercentage | s_ST_Percentage`, i.e. a bare integer
        // is allowed; the strict grammar restricts it to a percentage. Accept
        // the bare integer so that documents produced by implementations that
        // emit it can be read.
        if ST_UnsignedDecimalNumber::parse(s).is_ok() {
            return Ok(Self(s.into()));
        }
        err!(s)
    }
}

/// A text scale percentage: `000%`…`600%` in integer steps, or the plain
/// decimal form `0`…`600`. Used by `w_CT_TextScale` (the `w:val` of `w:w`, the
/// character-width scale of a run).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ST_TextScale {
    percent: u16,
}

impl ST_TextScale {
    /// Parse an `ST_TextScale` value: `w_ST_TextScalePercent`
    /// (`0*(600|([0-5]?[0-9]?[0-9]))%`) or `w_ST_TextScaleDecimal`
    /// (`xsd:integer { minInclusive = "0" maxInclusive = "600" }`).
    pub fn parse(s: &str) -> Result<Self, OOXMLPartError> {
        let s = s.trim();
        let inner = match s.strip_suffix('%') {
            Some(inner) => inner,
            None => s,
        };
        if inner.is_empty() {
            return err!(s);
        }
        let digits = inner.trim_start_matches('0');
        if digits.is_empty() {
            return Ok(Self { percent: 0 });
        }
        if digits.len() > 3 {
            return err!(s);
        }
        let value: u16 = digits
            .parse()
            .map_err(|_| OOXMLPartError::SimpleType(s.to_string()))?;
        if value <= 600 {
            Ok(Self { percent: value })
        } else {
            err!(s)
        }
    }

    /// The scale as a whole percentage (0-600).
    pub fn as_percent(&self) -> u16 {
        self.percent
    }

    /// Convenience constructor from a whole percentage (0-600).
    pub fn percent(v: u16) -> Result<Self, OOXMLPartError> {
        if v <= 600 {
            Ok(Self { percent: v })
        } else {
            err!(v.to_string())
        }
    }

    /// The canonical literal form, e.g. `100%` or `600%`.
    pub fn format(&self) -> String {
        format!("{}%", self.percent)
    }
}

impl std::fmt::Display for ST_TextScale {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.format().as_str())
    }
}

impl From<ST_TextScale> for String {
    fn from(v: ST_TextScale) -> Self {
        v.format()
    }
}

/// A text effect name (ECMA-376 18.18.138 `w_ST_TextEffect`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ST_TextEffect {
    /// `blinkBackground`.
    BlinkBackground,
    /// `lights`.
    Lights,
    /// `antsBlack`.
    AntsBlack,
    /// `antsRed`.
    AntsRed,
    /// `shimmer`.
    Shimmer,
    /// `sparkle`.
    Sparkle,
    /// `none` — no effect.
    None,
}

impl ST_TextEffect {
    /// Parse an `ST_TextEffect` value.
    pub fn parse(s: &str) -> Result<Self, OOXMLPartError> {
        use ST_TextEffect::*;
        Ok(match s.trim() {
            "blinkBackground" => BlinkBackground,
            "lights" => Lights,
            "antsBlack" => AntsBlack,
            "antsRed" => AntsRed,
            "shimmer" => Shimmer,
            "sparkle" => Sparkle,
            "none" => None,
            other => return err!(other),
        })
    }

    /// The canonical literal form from the specification.
    pub const fn format(self) -> &'static str {
        match self {
            Self::BlinkBackground => "blinkBackground",
            Self::Lights => "lights",
            Self::AntsBlack => "antsBlack",
            Self::AntsRed => "antsRed",
            Self::Shimmer => "shimmer",
            Self::Sparkle => "sparkle",
            Self::None => "none",
        }
    }
}

impl std::fmt::Display for ST_TextEffect {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.format())
    }
}

impl From<ST_TextEffect> for String {
    fn from(v: ST_TextEffect) -> Self {
        v.format().to_string()
    }
}

/// An emphasis-mark style (ECMA-376 `w_ST_Em`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ST_Em {
    /// `none`.
    None,
    /// `dot`.
    Dot,
    /// `comma`.
    Comma,
    /// `circle`.
    Circle,
    /// `underDot`.
    UnderDot,
}

impl ST_Em {
    /// Parse an `ST_Em` value.
    pub fn parse(s: &str) -> Result<Self, OOXMLPartError> {
        use ST_Em::*;
        Ok(match s.trim() {
            "none" => None,
            "dot" => Dot,
            "comma" => Comma,
            "circle" => Circle,
            "underDot" => UnderDot,
            other => return err!(other),
        })
    }

    /// The canonical literal form.
    pub const fn format(self) -> &'static str {
        match self {
            Self::None => "none",
            Self::Dot => "dot",
            Self::Comma => "comma",
            Self::Circle => "circle",
            Self::UnderDot => "underDot",
        }
    }
}

impl std::fmt::Display for ST_Em {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.format())
    }
}

impl From<ST_Em> for String {
    fn from(v: ST_Em) -> Self {
        v.format().to_string()
    }
}

/// A font hint (ECMA-376 `w_ST_Hint`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ST_Hint {
    /// `default`.
    Default,
    /// `eastAsia`.
    EastAsia,
}

impl ST_Hint {
    /// Parse an `ST_Hint` value.
    pub fn parse(s: &str) -> Result<Self, OOXMLPartError> {
        use ST_Hint::*;
        Ok(match s.trim() {
            "default" => Default,
            "eastAsia" => EastAsia,
            other => return err!(other),
        })
    }

    /// The canonical literal form.
    pub const fn format(self) -> &'static str {
        match self {
            Self::Default => "default",
            Self::EastAsia => "eastAsia",
        }
    }
}

impl std::fmt::Display for ST_Hint {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.format())
    }
}

impl From<ST_Hint> for String {
    fn from(v: ST_Hint) -> Self {
        v.format().to_string()
    }
}

/// A font theme (ECMA-376 `w_ST_Theme`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ST_Theme {
    /// `majorEastAsia`.
    MajorEastAsia,
    /// `majorBidi`.
    MajorBidi,
    /// `majorAscii`.
    MajorAscii,
    /// `majorHAnsi`.
    MajorHAnsi,
    /// `minorEastAsia`.
    MinorEastAsia,
    /// `minorBidi`.
    MinorBidi,
    /// `minorAscii`.
    MinorAscii,
    /// `minorHAnsi`.
    MinorHAnsi,
}

impl ST_Theme {
    /// Parse an `ST_Theme` value.
    pub fn parse(s: &str) -> Result<Self, OOXMLPartError> {
        use ST_Theme::*;
        Ok(match s.trim() {
            "majorEastAsia" => MajorEastAsia,
            "majorBidi" => MajorBidi,
            "majorAscii" => MajorAscii,
            "majorHAnsi" => MajorHAnsi,
            "minorEastAsia" => MinorEastAsia,
            "minorBidi" => MinorBidi,
            "minorAscii" => MinorAscii,
            "minorHAnsi" => MinorHAnsi,
            other => return err!(other),
        })
    }

    /// The canonical literal form.
    pub const fn format(self) -> &'static str {
        match self {
            Self::MajorEastAsia => "majorEastAsia",
            Self::MajorBidi => "majorBidi",
            Self::MajorAscii => "majorAscii",
            Self::MajorHAnsi => "majorHAnsi",
            Self::MinorEastAsia => "minorEastAsia",
            Self::MinorBidi => "minorBidi",
            Self::MinorAscii => "minorAscii",
            Self::MinorHAnsi => "minorHAnsi",
        }
    }
}

impl std::fmt::Display for ST_Theme {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.format())
    }
}

impl From<ST_Theme> for String {
    fn from(v: ST_Theme) -> Self {
        v.format().to_string()
    }
}

/// A CJK combine-bracket style (ECMA-376 `w_ST_CombineBrackets`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ST_CombineBrackets {
    /// `none`.
    None,
    /// `round`.
    Round,
    /// `square`.
    Square,
    /// `angle`.
    Angle,
    /// `curly`.
    Curly,
}

impl ST_CombineBrackets {
    /// Parse an `ST_CombineBrackets` value.
    pub fn parse(s: &str) -> Result<Self, OOXMLPartError> {
        use ST_CombineBrackets::*;
        Ok(match s.trim() {
            "none" => None,
            "round" => Round,
            "square" => Square,
            "angle" => Angle,
            "curly" => Curly,
            other => return err!(other),
        })
    }

    /// The canonical literal form.
    pub const fn format(self) -> &'static str {
        match self {
            Self::None => "none",
            Self::Round => "round",
            Self::Square => "square",
            Self::Angle => "angle",
            Self::Curly => "curly",
        }
    }
}

impl std::fmt::Display for ST_CombineBrackets {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.format())
    }
}

impl From<ST_CombineBrackets> for String {
    fn from(v: ST_CombineBrackets) -> Self {
        v.format().to_string()
    }
}

/// The type of a table width value (ECMA-376 18.18.49 ST_TblWidth).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum ST_TblWidthType {
    /// `nil` — no width; the column width is determined by its content.
    Nil,
    /// `pct` — a percentage of the usable page width.
    Pct,
    /// `dxa` — a number of twentieths of a point (twips).
    Dxa,
    /// `auto` — autofit the column (default if the value is empty).
    Auto,
}

impl ST_TblWidthType {
    /// Parse an `ST_TblWidthType` value.
    pub fn parse(s: &str) -> Result<Self, OOXMLPartError> {
        use ST_TblWidthType::*;
        Ok(match s.trim() {
            "nil" => Nil,
            "pct" => Pct,
            "dxa" => Dxa,
            "auto" => Auto,
            other => return err!(other),
        })
    }

    /// The canonical literal form.
    pub const fn format(self) -> &'static str {
        match self {
            Self::Nil => "nil",
            Self::Pct => "pct",
            Self::Dxa => "dxa",
            Self::Auto => "auto",
        }
    }
}

impl std::fmt::Display for ST_TblWidthType {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.format())
    }
}

impl From<ST_TblWidthType> for String {
    fn from(v: ST_TblWidthType) -> Self {
        v.format().to_string()
    }
}

/// Table alignment (ECMA-376 18.18.41 ST_JcTable).
///
/// The transitional schema additionally allows the values `left` and `right`,
/// which are accepted by [`parse`](Self::parse) and preserved as-is via
/// [`format`](Self::format).
#[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum ST_JcTable {
    /// `start` — flush with the start edge of the table.
    Start,
    /// `center` — centred on the table.
    Center,
    /// `end` — flush with the end edge of the table.
    End,
    /// A transitional-only alignment value (`left` or `right`).
    Other(Box<str>),
}

impl ST_JcTable {
    /// Parse an `ST_JcTable` value.
    pub fn parse(s: &str) -> Result<Self, OOXMLPartError> {
        use ST_JcTable::*;
        let s = s.trim();
        Ok(match s {
            "start" => Start,
            "center" => Center,
            "end" => End,
            "left" | "right" => Other(s.into()),
            other => return err!(other),
        })
    }

    /// The canonical literal form.
    pub fn format(&self) -> &str {
        match self {
            Self::Start => "start",
            Self::Center => "center",
            Self::End => "end",
            Self::Other(s) => s,
        }
    }
}

impl std::fmt::Display for ST_JcTable {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.format())
    }
}

impl From<ST_JcTable> for String {
    fn from(v: ST_JcTable) -> Self {
        v.format().to_string()
    }
}

/// Table layout (ECMA-376 18.18.47 ST_TblLayoutType).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum ST_TblLayoutType {
    /// `fixed` — use the column widths specified in `w:tblGrid`.
    Fixed,
    /// `autofit` — let the table auto-fit its content (default).
    AutoFit,
}

impl ST_TblLayoutType {
    /// Parse an `ST_TblLayoutType` value.
    pub fn parse(s: &str) -> Result<Self, OOXMLPartError> {
        use ST_TblLayoutType::*;
        Ok(match s.trim() {
            "fixed" => Fixed,
            "autofit" => AutoFit,
            other => return err!(other),
        })
    }

    /// The canonical literal form.
    pub const fn format(self) -> &'static str {
        match self {
            Self::Fixed => "fixed",
            Self::AutoFit => "autofit",
        }
    }
}

impl std::fmt::Display for ST_TblLayoutType {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.format())
    }
}

impl From<ST_TblLayoutType> for String {
    fn from(v: ST_TblLayoutType) -> Self {
        v.format().to_string()
    }
}

/// Cell merge rule (ECMA-376 18.18.91 ST_Merge).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum ST_Merge {
    /// `restart` — the top or left cell of a vertically/horizontally merged
    /// region.
    Restart,
    /// `continue` — the next cell in a vertically/horizontally merged region.
    Continue,
}

impl ST_Merge {
    /// Parse an `ST_Merge` value.
    pub fn parse(s: &str) -> Result<Self, OOXMLPartError> {
        use ST_Merge::*;
        Ok(match s.trim() {
            "restart" => Restart,
            "continue" => Continue,
            other => return err!(other),
        })
    }

    /// The canonical literal form.
    pub const fn format(self) -> &'static str {
        match self {
            Self::Restart => "restart",
            Self::Continue => "continue",
        }
    }
}

impl std::fmt::Display for ST_Merge {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.format())
    }
}

impl From<ST_Merge> for String {
    fn from(v: ST_Merge) -> Self {
        v.format().to_string()
    }
}

/// Tab-stop justification (`w_ST_TabJc`).
#[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum ST_TabJc {
    /// `clear` — clear any tab stop at the position.
    Clear,
    /// `start` — a left-aligned (or first-line indent) tab.
    Start,
    /// `center` — a centred tab.
    Center,
    /// `end` — a right-aligned tab.
    End,
    /// `decimal` — a decimal-point-aligned tab.
    Decimal,
    /// `bar` — a bar tab.
    Bar,
    /// `num` — a numeric tab.
    Num,
    /// A transitional-only alignment value (`left` or `right`).
    Other(Box<str>),
}

impl ST_TabJc {
    /// Parse an `ST_TabJc` value.
    pub fn parse(s: &str) -> Result<Self, OOXMLPartError> {
        use ST_TabJc::*;
        let s = s.trim();
        Ok(match s {
            "clear" => Clear,
            "start" => Start,
            "center" => Center,
            "end" => End,
            "decimal" => Decimal,
            "bar" => Bar,
            "num" => Num,
            "left" | "right" => Other(s.into()),
            other => return err!(other),
        })
    }

    /// The canonical literal form.
    pub fn format(&self) -> &str {
        match self {
            Self::Clear => "clear",
            Self::Start => "start",
            Self::Center => "center",
            Self::End => "end",
            Self::Decimal => "decimal",
            Self::Bar => "bar",
            Self::Num => "num",
            Self::Other(s) => s,
        }
    }
}

impl std::fmt::Display for ST_TabJc {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.format())
    }
}

impl From<ST_TabJc> for String {
    fn from(v: ST_TabJc) -> Self {
        v.format().to_string()
    }
}

/// Tab-stop leader character (`w_ST_TabTlc`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum ST_TabTlc {
    /// `none` — no leader.
    None,
    /// `dot` — dots fill the space up to the tab.
    Dot,
    /// `hyphen` — hyphens fill the space up to the tab.
    Hyphen,
    /// `underscore` — underscores fill the space up to the tab.
    Underscore,
    /// `heavy` — heavy (thick) dots fill the space up to the tab.
    Heavy,
    /// `middleDot` — middle dots fill the space up to the tab.
    MiddleDot,
}

impl ST_TabTlc {
    /// Parse an `ST_TabTlc` value.
    pub fn parse(s: &str) -> Result<Self, OOXMLPartError> {
        use ST_TabTlc::*;
        Ok(match s.trim() {
            "none" => None,
            "dot" => Dot,
            "hyphen" => Hyphen,
            "underscore" => Underscore,
            "heavy" => Heavy,
            "middleDot" => MiddleDot,
            other => return err!(other),
        })
    }

    /// The canonical literal form.
    pub const fn format(self) -> &'static str {
        match self {
            Self::None => "none",
            Self::Dot => "dot",
            Self::Hyphen => "hyphen",
            Self::Underscore => "underscore",
            Self::Heavy => "heavy",
            Self::MiddleDot => "middleDot",
        }
    }
}

impl std::fmt::Display for ST_TabTlc {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.format())
    }
}

impl From<ST_TabTlc> for String {
    fn from(v: ST_TabTlc) -> Self {
        v.format().to_string()
    }
}

/// Text alignment of a paragraph within a text box (`w_ST_TextboxTightWrap`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum ST_TextboxTightWrap {
    /// `none` — no tight wrap.
    None,
    /// `allLines` — all lines wrap tightly around the text box.
    AllLines,
    /// `firstAndLastLine` — the first and last lines wrap tightly.
    FirstAndLastLine,
    /// `firstLineOnly` — only the first line wraps tightly.
    FirstLineOnly,
    /// `lastLineOnly` — only the last line wraps tightly.
    LastLineOnly,
}

impl ST_TextboxTightWrap {
    /// Parse an `ST_TextboxTightWrap` value.
    pub fn parse(s: &str) -> Result<Self, OOXMLPartError> {
        use ST_TextboxTightWrap::*;
        Ok(match s.trim() {
            "none" => None,
            "allLines" => AllLines,
            "firstAndLastLine" => FirstAndLastLine,
            "firstLineOnly" => FirstLineOnly,
            "lastLineOnly" => LastLineOnly,
            other => return err!(other),
        })
    }

    /// The canonical literal form.
    pub const fn format(self) -> &'static str {
        match self {
            Self::None => "none",
            Self::AllLines => "allLines",
            Self::FirstAndLastLine => "firstAndLastLine",
            Self::FirstLineOnly => "firstLineOnly",
            Self::LastLineOnly => "lastLineOnly",
        }
    }
}

impl std::fmt::Display for ST_TextboxTightWrap {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.format())
    }
}

impl From<ST_TextboxTightWrap> for String {
    fn from(v: ST_TextboxTightWrap) -> Self {
        v.format().to_string()
    }
}

/// Text alignment of a paragraph (`w_ST_TextAlignment`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum ST_TextAlignment {
    /// `top` — align to the top of the line.
    Top,
    /// `center` — centre on the line.
    Center,
    /// `baseline` — align to the baseline.
    Baseline,
    /// `bottom` — align to the bottom of the line.
    Bottom,
    /// `auto` — automatic alignment.
    Auto,
}

impl ST_TextAlignment {
    /// Parse an `ST_TextAlignment` value.
    pub fn parse(s: &str) -> Result<Self, OOXMLPartError> {
        use ST_TextAlignment::*;
        Ok(match s.trim() {
            "top" => Top,
            "center" => Center,
            "baseline" => Baseline,
            "bottom" => Bottom,
            "auto" => Auto,
            other => return err!(other),
        })
    }

    /// The canonical literal form.
    pub const fn format(self) -> &'static str {
        match self {
            Self::Top => "top",
            Self::Center => "center",
            Self::Baseline => "baseline",
            Self::Bottom => "bottom",
            Self::Auto => "auto",
        }
    }
}

impl std::fmt::Display for ST_TextAlignment {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.format())
    }
}

impl From<ST_TextAlignment> for String {
    fn from(v: ST_TextAlignment) -> Self {
        v.format().to_string()
    }
}

/// Text direction of a paragraph or table cell (ECMA-376 18.18.154 ST_TextDirection).
///
/// The vertical variants (`tbV`, `rlV`, `lrV`) rotate the text and are
/// typically used for vertical tables.
///
/// The transitional schema additionally allows the values `btLr`, `lrTb`,
/// `lrTbV`, `tbLrV`, `tbRl`, and `tbRlV`, which are accepted by
/// [`parse`](Self::parse) and preserved as-is via [`format`](Self::format).
#[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum ST_TextDirection {
    /// `tb` — top to bottom (the default, upright text).
    TopBottom,
    /// `rl` — right to left, top to bottom.
    RightToLeft,
    /// `lr` — left to right, top to bottom.
    LeftToRight,
    /// `tbV` — top to bottom, vertical text.
    TopBottomVertical,
    /// `rlV` — right to left, vertical text.
    RightToLeftVertical,
    /// `lrV` — left to right, vertical text.
    LeftToRightVertical,
    /// A transitional-only text direction value (`btLr`, `lrTb`, `lrTbV`,
    /// `tbLrV`, `tbRl`, or `tbRlV`).
    Other(Box<str>),
}

impl ST_TextDirection {
    /// Parse an `ST_TextDirection` value.
    pub fn parse(s: &str) -> Result<Self, OOXMLPartError> {
        use ST_TextDirection::*;
        let s = s.trim();
        Ok(match s {
            "tb" => TopBottom,
            "rl" => RightToLeft,
            "lr" => LeftToRight,
            "tbV" => TopBottomVertical,
            "rlV" => RightToLeftVertical,
            "lrV" => LeftToRightVertical,
            "btLr" | "lrTb" | "lrTbV" | "tbLrV" | "tbRl" | "tbRlV" => Other(s.into()),
            other => return err!(other),
        })
    }

    /// Canonical literal form.
    pub fn format(&self) -> &str {
        match self {
            Self::TopBottom => "tb",
            Self::RightToLeft => "rl",
            Self::LeftToRight => "lr",
            Self::TopBottomVertical => "tbV",
            Self::RightToLeftVertical => "rlV",
            Self::LeftToRightVertical => "lrV",
            Self::Other(s) => s,
        }
    }
}

impl std::fmt::Display for ST_TextDirection {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.format())
    }
}

impl From<ST_TextDirection> for String {
    fn from(v: ST_TextDirection) -> Self {
        v.format().to_string()
    }
}

/// Vertical cell alignment (ECMA-376 18.18.181 ST_VerticalJc).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum ST_VerticalJc {
    /// `top`.
    Top,
    /// `center`.
    Center,
    /// `both` — the text spans the full height of the cell (a.k.a. justified).
    Both,
    /// `bottom`.
    Bottom,
}

impl ST_VerticalJc {
    /// Parse an `ST_VerticalJc` value.
    pub fn parse(s: &str) -> Result<Self, OOXMLPartError> {
        use ST_VerticalJc::*;
        Ok(match s.trim() {
            "top" => Top,
            "center" => Center,
            "both" => Both,
            "bottom" => Bottom,
            other => return err!(other),
        })
    }

    /// The canonical literal form.
    pub const fn format(self) -> &'static str {
        match self {
            Self::Top => "top",
            Self::Center => "center",
            Self::Both => "both",
            Self::Bottom => "bottom",
        }
    }
}

impl std::fmt::Display for ST_VerticalJc {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.format())
    }
}

impl From<ST_VerticalJc> for String {
    fn from(v: ST_VerticalJc) -> Self {
        v.format().to_string()
    }
}

/// Header or footer reference type (ECMA-376 18.18.42 ST_HdrFtr).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum ST_HdrFtr {
    /// `even` — even pages.
    Even,
    /// `default` — the default header/footer.
    Default_,
    /// `first` — the first page.
    First,
}

impl ST_HdrFtr {
    /// Parse an `ST_HdrFtr` value.
    pub fn parse(s: &str) -> Result<Self, OOXMLPartError> {
        use ST_HdrFtr::*;
        Ok(match s.trim() {
            "even" => Even,
            "default" => Default_,
            "first" => First,
            other => return err!(other),
        })
    }

    /// The canonical literal form.
    pub const fn format(self) -> &'static str {
        match self {
            Self::Even => "even",
            Self::Default_ => "default",
            Self::First => "first",
        }
    }
}

impl std::fmt::Display for ST_HdrFtr {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.format())
    }
}

impl From<ST_HdrFtr> for String {
    fn from(v: ST_HdrFtr) -> Self {
        v.format().to_string()
    }
}

/// The vertical-merge annotation of a tracked cell merge
/// (ECMA-376 18.4.9 `w_ST_AnnotationVMerge`, used by `w:cellMerge`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum ST_AnnotationVMerge {
    /// `cont` — the cell continues a vertical merge.
    Cont,
    /// `rest` — the cell is the rest of a vertical merge.
    Rest,
}

impl ST_AnnotationVMerge {
    /// Parse an `ST_AnnotationVMerge` value.
    pub fn parse(s: &str) -> Result<Self, OOXMLPartError> {
        use ST_AnnotationVMerge::*;
        Ok(match s.trim() {
            "cont" => Cont,
            "rest" => Rest,
            other => return err!(other),
        })
    }

    /// The canonical literal form.
    pub const fn format(self) -> &'static str {
        match self {
            Self::Cont => "cont",
            Self::Rest => "rest",
        }
    }
}

impl std::fmt::Display for ST_AnnotationVMerge {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.format())
    }
}

impl From<ST_AnnotationVMerge> for String {
    fn from(v: ST_AnnotationVMerge) -> Self {
        v.format().to_string()
    }
}

/// How a range markup element is displaced by custom XML
/// (ECMA-376 18.4.55 `w_ST_DisplacedByCustomXml`, the `w:displacedByCustomXml`
/// attribute of `w_CT_TrackChangeRange` and `w_CT_MarkupRange`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum ST_DisplacedByCustomXml {
    /// `next` — displaced to the next element.
    Next,
    /// `prev` — displaced to the previous element.
    Prev,
}

impl ST_DisplacedByCustomXml {
    /// Parse an `ST_DisplacedByCustomXml` value.
    pub fn parse(s: &str) -> Result<Self, OOXMLPartError> {
        use ST_DisplacedByCustomXml::*;
        Ok(match s.trim() {
            "next" => Next,
            "prev" => Prev,
            other => return err!(other),
        })
    }

    /// The canonical literal form.
    pub const fn format(self) -> &'static str {
        match self {
            Self::Next => "next",
            Self::Prev => "prev",
        }
    }
}

impl std::fmt::Display for ST_DisplacedByCustomXml {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.format())
    }
}

impl From<ST_DisplacedByCustomXml> for String {
    fn from(v: ST_DisplacedByCustomXml) -> Self {
        v.format().to_string()
    }
}

/// The pitch of a font in the font table (ECMA-376 18.4.6 ST_Pitch).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum ST_Pitch {
    /// `fixed` — every character occupies the same width.
    Fixed,
    /// `variable` — characters may have different widths.
    Variable,
    /// `default` — the consumer decides.
    Default_,
}

impl ST_Pitch {
    /// Parse an `ST_Pitch` value.
    pub fn parse(s: &str) -> Result<Self, OOXMLPartError> {
        use ST_Pitch::*;
        Ok(match s.trim() {
            "fixed" => Fixed,
            "variable" => Variable,
            "default" => Default_,
            other => return err!(other),
        })
    }

    /// The canonical literal form.
    pub const fn format(self) -> &'static str {
        match self {
            Self::Fixed => "fixed",
            Self::Variable => "variable",
            Self::Default_ => "default",
        }
    }
}

impl std::fmt::Display for ST_Pitch {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.format())
    }
}

impl From<ST_Pitch> for String {
    fn from(v: ST_Pitch) -> Self {
        v.format().to_string()
    }
}

/// The family of a font in the font table (ECMA-376 18.4.9 ST_FontFamily).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum ST_FontFamily {
    /// `decorative` — decorative fonts.
    Decorative,
    /// `modern` — modern fonts (fixed pitch and square serifs).
    Modern,
    /// `roman` — Roman fonts (serifed).
    Roman,
    /// `script` — script fonts (cursive).
    Script,
    /// `swiss` — Swiss fonts (sans-serif).
    Swiss,
    /// `auto` — the consumer decides.
    Auto,
}

impl ST_FontFamily {
    /// Parse an `ST_FontFamily` value.
    pub fn parse(s: &str) -> Result<Self, OOXMLPartError> {
        use ST_FontFamily::*;
        Ok(match s.trim() {
            "decorative" => Decorative,
            "modern" => Modern,
            "roman" => Roman,
            "script" => Script,
            "swiss" => Swiss,
            "auto" => Auto,
            other => return err!(other),
        })
    }

    /// The canonical literal form.
    pub const fn format(self) -> &'static str {
        match self {
            Self::Decorative => "decorative",
            Self::Modern => "modern",
            Self::Roman => "roman",
            Self::Script => "script",
            Self::Swiss => "swiss",
            Self::Auto => "auto",
        }
    }
}

impl std::fmt::Display for ST_FontFamily {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.format())
    }
}

impl From<ST_FontFamily> for String {
    fn from(v: ST_FontFamily) -> Self {
        v.format().to_string()
    }
}

/// The scrollbar visibility of a frameset frame (ECMA-376 18.4.52
/// ST_FrameScrollbar).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum ST_FrameScrollbar {
    /// `on` — always show the scrollbar.
    On,
    /// `off` — never show the scrollbar.
    Off,
    /// `auto` — show the scrollbar when needed.
    Auto,
}

impl ST_FrameScrollbar {
    /// Parse an `ST_FrameScrollbar` value.
    pub fn parse(s: &str) -> Result<Self, OOXMLPartError> {
        use ST_FrameScrollbar::*;
        Ok(match s.trim() {
            "on" => On,
            "off" => Off,
            "auto" => Auto,
            other => return err!(other),
        })
    }

    /// The canonical literal form.
    pub const fn format(self) -> &'static str {
        match self {
            Self::On => "on",
            Self::Off => "off",
            Self::Auto => "auto",
        }
    }
}

impl std::fmt::Display for ST_FrameScrollbar {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.format())
    }
}

impl From<ST_FrameScrollbar> for String {
    fn from(v: ST_FrameScrollbar) -> Self {
        v.format().to_string()
    }
}

/// The text wrapping around a frame (`w_ST_Wrap`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum ST_Wrap {
    /// `auto` — automatic wrapping.
    Auto,
    /// `notBeside` — no wrapping beside the frame.
    NotBeside,
    /// `around` — text wraps around the frame.
    Around,
    /// `tight` — text wraps tightly around the frame.
    Tight,
    /// `through` — text wraps through the frame.
    Through,
    /// `none` — no wrapping.
    None,
}

impl ST_Wrap {
    /// Parse an `ST_Wrap` value.
    pub fn parse(s: &str) -> Result<Self, OOXMLPartError> {
        use ST_Wrap::*;
        Ok(match s.trim() {
            "auto" => Auto,
            "notBeside" => NotBeside,
            "around" => Around,
            "tight" => Tight,
            "through" => Through,
            "none" => None,
            other => return err!(other),
        })
    }

    /// The canonical literal form.
    pub const fn format(self) -> &'static str {
        match self {
            Self::Auto => "auto",
            Self::NotBeside => "notBeside",
            Self::Around => "around",
            Self::Tight => "tight",
            Self::Through => "through",
            Self::None => "none",
        }
    }
}

impl std::fmt::Display for ST_Wrap {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.format())
    }
}

impl From<ST_Wrap> for String {
    fn from(v: ST_Wrap) -> Self {
        v.format().to_string()
    }
}

/// The vertical anchor of a frame (`w_ST_VAnchor`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum ST_VAnchor {
    /// `text` — anchor to the text.
    Text,
    /// `margin` — anchor to the margin.
    Margin,
    /// `page` — anchor to the page.
    Page,
}

impl ST_VAnchor {
    /// Parse an `ST_VAnchor` value.
    pub fn parse(s: &str) -> Result<Self, OOXMLPartError> {
        use ST_VAnchor::*;
        Ok(match s.trim() {
            "text" => Text,
            "margin" => Margin,
            "page" => Page,
            other => return err!(other),
        })
    }

    /// The canonical literal form.
    pub const fn format(self) -> &'static str {
        match self {
            Self::Text => "text",
            Self::Margin => "margin",
            Self::Page => "page",
        }
    }
}

impl std::fmt::Display for ST_VAnchor {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.format())
    }
}

impl From<ST_VAnchor> for String {
    fn from(v: ST_VAnchor) -> Self {
        v.format().to_string()
    }
}

/// The horizontal anchor of a frame (`w_ST_HAnchor`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum ST_HAnchor {
    /// `text` — anchor to the text.
    Text,
    /// `margin` — anchor to the margin.
    Margin,
    /// `page` — anchor to the page.
    Page,
}

impl ST_HAnchor {
    /// Parse an `ST_HAnchor` value.
    pub fn parse(s: &str) -> Result<Self, OOXMLPartError> {
        use ST_HAnchor::*;
        Ok(match s.trim() {
            "text" => Text,
            "margin" => Margin,
            "page" => Page,
            other => return err!(other),
        })
    }

    /// The canonical literal form.
    pub const fn format(self) -> &'static str {
        match self {
            Self::Text => "text",
            Self::Margin => "margin",
            Self::Page => "page",
        }
    }
}

impl std::fmt::Display for ST_HAnchor {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.format())
    }
}

impl From<ST_HAnchor> for String {
    fn from(v: ST_HAnchor) -> Self {
        v.format().to_string()
    }
}

/// The drop-cap style of a frame (`w_ST_DropCap`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum ST_DropCap {
    /// `none` — no drop cap.
    None,
    /// `drop` — a dropped capital letter.
    Drop,
    /// `margin` — a capital letter in the margin.
    Margin,
}

impl ST_DropCap {
    /// Parse an `ST_DropCap` value.
    pub fn parse(s: &str) -> Result<Self, OOXMLPartError> {
        use ST_DropCap::*;
        Ok(match s.trim() {
            "none" => None,
            "drop" => Drop,
            "margin" => Margin,
            other => return err!(other),
        })
    }

    /// The canonical literal form.
    pub const fn format(self) -> &'static str {
        match self {
            Self::None => "none",
            Self::Drop => "drop",
            Self::Margin => "margin",
        }
    }
}

impl std::fmt::Display for ST_DropCap {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.format())
    }
}

impl From<ST_DropCap> for String {
    fn from(v: ST_DropCap) -> Self {
        v.format().to_string()
    }
}

/// The layout of a frameset's frames (ECMA-376 18.4.51 ST_FrameLayout).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum ST_FrameLayout {
    /// `rows` — the frames are laid out in rows.
    Rows,
    /// `cols` — the frames are laid out in columns.
    Cols,
    /// `none` — the frames have no particular layout.
    None,
}

impl ST_FrameLayout {
    /// Parse an `ST_FrameLayout` value.
    pub fn parse(s: &str) -> Result<Self, OOXMLPartError> {
        use ST_FrameLayout::*;
        Ok(match s.trim() {
            "rows" => Rows,
            "cols" => Cols,
            "none" => None,
            other => return err!(other),
        })
    }

    /// The canonical literal form.
    pub const fn format(self) -> &'static str {
        match self {
            Self::Rows => "rows",
            Self::Cols => "cols",
            Self::None => "none",
        }
    }
}

impl std::fmt::Display for ST_FrameLayout {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.format())
    }
}

impl From<ST_FrameLayout> for String {
    fn from(v: ST_FrameLayout) -> Self {
        v.format().to_string()
    }
}

/// A pixel measurement (ECMA-376 18.4.92 ST_PixelsMeasure): an unsigned
/// decimal number of pixels.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct ST_PixelsMeasure(u64);

impl ST_PixelsMeasure {
    /// Parse an `ST_PixelsMeasure` value.
    pub fn parse(s: &str) -> Result<Self, OOXMLPartError> {
        let s = s.trim();
        if s.is_empty() || !s.chars().all(|c| c.is_ascii_digit()) {
            return err!(s);
        }
        match s.parse::<u64>() {
            Ok(n) => Ok(Self(n)),
            Err(_) => err!(s),
        }
    }

    /// The numeric value.
    pub fn as_u64(&self) -> u64 {
        self.0
    }
}

impl std::fmt::Display for ST_PixelsMeasure {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.0.to_string())
    }
}

impl From<ST_PixelsMeasure> for String {
    fn from(v: ST_PixelsMeasure) -> Self {
        v.0.to_string()
    }
}

impl From<u64> for ST_PixelsMeasure {
    fn from(v: u64) -> Self {
        Self(v)
    }
}

/// The type of section break (ECMA-376 18.18.136 ST_SectionMark).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum ST_SectionMark {
    /// `nextPage` — start the section on the next page (default).
    NextPage,
    /// `nextColumn` — start the section on the next column.
    NextColumn,
    /// `continuous` — continue the section on the next line.
    Continuous,
    /// `evenPage` — start the section on the next even page.
    EvenPage,
    /// `oddPage` — start the section on the next odd page.
    OddPage,
}

impl ST_SectionMark {
    /// Parse an `ST_SectionMark` value.
    pub fn parse(s: &str) -> Result<Self, OOXMLPartError> {
        use ST_SectionMark::*;
        Ok(match s.trim() {
            "nextPage" => NextPage,
            "nextColumn" => NextColumn,
            "continuous" => Continuous,
            "evenPage" => EvenPage,
            "oddPage" => OddPage,
            other => return err!(other),
        })
    }

    /// The canonical literal form.
    pub const fn format(self) -> &'static str {
        match self {
            Self::NextPage => "nextPage",
            Self::NextColumn => "nextColumn",
            Self::Continuous => "continuous",
            Self::EvenPage => "evenPage",
            Self::OddPage => "oddPage",
        }
    }
}

impl std::fmt::Display for ST_SectionMark {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.format())
    }
}

impl From<ST_SectionMark> for String {
    fn from(v: ST_SectionMark) -> Self {
        v.format().to_string()
    }
}

/// Page orientation (ECMA-376 18.18.102 ST_PageOrientation).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum ST_PageOrientation {
    /// `portrait`.
    Portrait,
    /// `landscape`.
    Landscape,
}

impl ST_PageOrientation {
    /// Parse an `ST_PageOrientation` value.
    pub fn parse(s: &str) -> Result<Self, OOXMLPartError> {
        use ST_PageOrientation::*;
        Ok(match s.trim() {
            "portrait" => Portrait,
            "landscape" => Landscape,
            other => return err!(other),
        })
    }

    /// The canonical literal form.
    pub const fn format(self) -> &'static str {
        match self {
            Self::Portrait => "portrait",
            Self::Landscape => "landscape",
        }
    }
}

impl std::fmt::Display for ST_PageOrientation {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.format())
    }
}

impl From<ST_PageOrientation> for String {
    fn from(v: ST_PageOrientation) -> Self {
        v.format().to_string()
    }
}

/// Document content grid type (ECMA-376 18.18.32 ST_DocGrid).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum ST_DocGrid {
    /// `default` — no snap-to-grid.
    Default_,
    /// `lines` — snap paragraph lines to the grid.
    Lines,
    /// `linesAndChars` — snap lines and characters to the grid.
    LinesAndChars,
    /// `snapToChars` — snap the first line of text to the grid.
    SnapToChars,
}

impl ST_DocGrid {
    /// Parse an `ST_DocGrid` value.
    pub fn parse(s: &str) -> Result<Self, OOXMLPartError> {
        use ST_DocGrid::*;
        Ok(match s.trim() {
            "default" => Default_,
            "lines" => Lines,
            "linesAndChars" => LinesAndChars,
            "snapToChars" => SnapToChars,
            other => return err!(other),
        })
    }

    /// The canonical literal form.
    pub const fn format(self) -> &'static str {
        match self {
            Self::Default_ => "default",
            Self::Lines => "lines",
            Self::LinesAndChars => "linesAndChars",
            Self::SnapToChars => "snapToChars",
        }
    }
}

impl std::fmt::Display for ST_DocGrid {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.format())
    }
}

impl From<ST_DocGrid> for String {
    fn from(v: ST_DocGrid) -> Self {
        v.format().to_string()
    }
}

/// Where line numbering restarts (ECMA-376 18.18.65 ST_LineNumberRestart).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum ST_LineNumberRestart {
    /// `newPage` — restart on every new page (default).
    NewPage,
    /// `newSection` — restart on every new section.
    NewSection,
    /// `continuous` — line numbering is continuous throughout the document.
    Continuous,
}

impl ST_LineNumberRestart {
    /// Parse an `ST_LineNumberRestart` value.
    pub fn parse(s: &str) -> Result<Self, OOXMLPartError> {
        use ST_LineNumberRestart::*;
        Ok(match s.trim() {
            "newPage" => NewPage,
            "newSection" => NewSection,
            "continuous" => Continuous,
            other => return err!(other),
        })
    }

    /// The canonical literal form.
    pub const fn format(self) -> &'static str {
        match self {
            Self::NewPage => "newPage",
            Self::NewSection => "newSection",
            Self::Continuous => "continuous",
        }
    }
}

impl std::fmt::Display for ST_LineNumberRestart {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.format())
    }
}

impl From<ST_LineNumberRestart> for String {
    fn from(v: ST_LineNumberRestart) -> Self {
        v.format().to_string()
    }
}

/// Number format for page numbers (ECMA-376 18.18.101 ST_NumberFormat).
///
/// The specification defines an open (extensible) set of 40 well-known formats
/// plus an application-defined `custom` value. Because the set is open, the
/// value is stored verbatim so that serialization returns the exact literal
/// that was parsed; the boundary (RELAX NG / XSD validation) enforces the set.
/// The most common presets are exposed as associated constants.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct ST_NumberFormat(Box<str>);

impl ST_NumberFormat {
    /// `decimal` (e.g. `1`, `2`, ...), the default number format.
    pub const DECIMAL: &'static str = "decimal";
    /// `upperRoman` (e.g. `I`, `II`, ...).
    pub const UPPER_ROMAN: &'static str = "upperRoman";
    /// `lowerRoman` (e.g. `i`, `ii`, ...).
    pub const LOWER_ROMAN: &'static str = "lowerRoman";
    /// `upperLetter` (e.g. `A`, `B`, ...).
    pub const UPPER_LETTER: &'static str = "upperLetter";
    /// `lowerLetter` (e.g. `a`, `b`, ...).
    pub const LOWER_LETTER: &'static str = "lowerLetter";
    /// `ordinalText` (e.g. `first`, `second`, ...).
    pub const ORDINAL_TEXT: &'static str = "ordinalText";
    /// `cardinalText` (e.g. `one`, `two`, ...).
    pub const CARDINAL_TEXT: &'static str = "cardinalText";

    /// Create an `ST_NumberFormat` value.
    pub fn new(s: impl Into<Box<str>>) -> Self {
        Self(s.into())
    }

    /// Parse an `ST_NumberFormat` value, validating the literal against the
    /// enumerated values of ECMA-376 18.18.88 `w_ST_NumberFormat`.
    pub fn parse(s: &str) -> Result<Self, OOXMLPartError> {
        match s.trim() {
            Self::DECIMAL
            | Self::UPPER_ROMAN
            | Self::LOWER_ROMAN
            | Self::UPPER_LETTER
            | Self::LOWER_LETTER
            | Self::ORDINAL_TEXT
            | Self::CARDINAL_TEXT => Ok(Self(s.trim().into())),
            other => err!(other),
        }
    }

    /// The literal form of this value.
    pub fn format(&self) -> &str {
        &self.0
    }
}

impl std::fmt::Display for ST_NumberFormat {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}

impl From<ST_NumberFormat> for String {
    fn from(v: ST_NumberFormat) -> Self {
        v.0.into_string()
    }
}

impl From<&str> for ST_NumberFormat {
    fn from(v: &str) -> Self {
        Self(v.into())
    }
}

/// Chapter separator (ECMA-376 18.18.23 ST_ChapterSep).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum ST_ChapterSep {
    /// `hyphen` — a hyphen-minus (`-`), the default separator.
    Hyphen,
    /// `period` — a full stop (`.`).
    Period,
    /// `colon` — a colon (`:`).
    Colon,
    /// `emDash` — an em dash (`—`).
    EmDash,
    /// `enDash` — an en dash (`–`).
    EnDash,
}

impl ST_ChapterSep {
    /// Parse an `ST_ChapterSep` value.
    pub fn parse(s: &str) -> Result<Self, OOXMLPartError> {
        use ST_ChapterSep::*;
        Ok(match s.trim() {
            "hyphen" => Hyphen,
            "period" => Period,
            "colon" => Colon,
            "emDash" => EmDash,
            "enDash" => EnDash,
            other => return err!(other),
        })
    }

    /// The canonical literal form.
    pub const fn format(self) -> &'static str {
        match self {
            Self::Hyphen => "hyphen",
            Self::Period => "period",
            Self::Colon => "colon",
            Self::EmDash => "emDash",
            Self::EnDash => "enDash",
        }
    }
}

impl std::fmt::Display for ST_ChapterSep {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.format())
    }
}

impl From<ST_ChapterSep> for String {
    fn from(v: ST_ChapterSep) -> Self {
        v.format().to_string()
    }
}

/// Page-border z-order (ECMA-376 18.18.105 ST_PageBorderZOrder).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum ST_PageBorderZOrder {
    /// `front` — the border is drawn in front of the text (default).
    Front,
    /// `back` — the border is drawn behind the text.
    Back,
}

impl ST_PageBorderZOrder {
    /// Parse an `ST_PageBorderZOrder` value.
    pub fn parse(s: &str) -> Result<Self, OOXMLPartError> {
        use ST_PageBorderZOrder::*;
        Ok(match s.trim() {
            "front" => Front,
            "back" => Back,
            other => return err!(other),
        })
    }

    /// The canonical literal form.
    pub const fn format(self) -> &'static str {
        match self {
            Self::Front => "front",
            Self::Back => "back",
        }
    }
}

impl std::fmt::Display for ST_PageBorderZOrder {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.format())
    }
}

impl From<ST_PageBorderZOrder> for String {
    fn from(v: ST_PageBorderZOrder) -> Self {
        v.format().to_string()
    }
}

/// Pages on which a page border is drawn (ECMA-376 18.18.104 ST_PageBorderDisplay).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum ST_PageBorderDisplay {
    /// `allPages` — all pages of the section (default).
    AllPages,
    /// `firstPage` — only the first page of the section.
    FirstPage,
    /// `notFirstPage` — all pages except the first page of the section.
    NotFirstPage,
}

impl ST_PageBorderDisplay {
    /// Parse an `ST_PageBorderDisplay` value.
    pub fn parse(s: &str) -> Result<Self, OOXMLPartError> {
        use ST_PageBorderDisplay::*;
        Ok(match s.trim() {
            "allPages" => AllPages,
            "firstPage" => FirstPage,
            "notFirstPage" => NotFirstPage,
            other => return err!(other),
        })
    }

    /// The canonical literal form.
    pub const fn format(self) -> &'static str {
        match self {
            Self::AllPages => "allPages",
            Self::FirstPage => "firstPage",
            Self::NotFirstPage => "notFirstPage",
        }
    }
}

impl std::fmt::Display for ST_PageBorderDisplay {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.format())
    }
}

impl From<ST_PageBorderDisplay> for String {
    fn from(v: ST_PageBorderDisplay) -> Self {
        v.format().to_string()
    }
}

/// Reference frame for a page border (ECMA-376 18.18.106 ST_PageBorderOffset).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum ST_PageBorderOffset {
    /// `page` — measured from the edge of the page.
    Page,
    /// `text` — measured from the edge of the text (default).
    Text,
}

impl ST_PageBorderOffset {
    /// Parse an `ST_PageBorderOffset` value.
    pub fn parse(s: &str) -> Result<Self, OOXMLPartError> {
        use ST_PageBorderOffset::*;
        Ok(match s.trim() {
            "page" => Page,
            "text" => Text,
            other => return err!(other),
        })
    }

    /// The canonical literal form.
    pub const fn format(self) -> &'static str {
        match self {
            Self::Page => "page",
            Self::Text => "text",
        }
    }
}

impl std::fmt::Display for ST_PageBorderOffset {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.format())
    }
}

impl From<ST_PageBorderOffset> for String {
    fn from(v: ST_PageBorderOffset) -> Self {
        v.format().to_string()
    }
}

/// Rule interpreting a table-row height (ECMA-376 18.18.53 ST_HeightRule).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum ST_HeightRule {
    /// `auto` — the row grows to fit its contents (the default rule).
    Auto,
    /// `exact` — the row is exactly the given height.
    Exact,
    /// `atLeast` — the row is at least the given height and may grow.
    AtLeast,
}

impl ST_HeightRule {
    /// Parse an `ST_HeightRule` value.
    pub fn parse(s: &str) -> Result<Self, OOXMLPartError> {
        use ST_HeightRule::*;
        Ok(match s.trim() {
            "auto" => Auto,
            "exact" => Exact,
            "atLeast" => AtLeast,
            other => return err!(other),
        })
    }

    /// The canonical literal form.
    pub const fn format(self) -> &'static str {
        match self {
            Self::Auto => "auto",
            Self::Exact => "exact",
            Self::AtLeast => "atLeast",
        }
    }
}

impl std::fmt::Display for ST_HeightRule {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.format())
    }
}

impl From<ST_HeightRule> for String {
    fn from(v: ST_HeightRule) -> Self {
        v.format().to_string()
    }
}

/// Paragraph alignment (ECMA-376 18.18.40 ST_Jc, a.k.a. `ST_JC`).
///
/// The transitional schema additionally allows the values `left` and `right`,
/// which are accepted by [`parse`](Self::parse) and preserved as-is via
/// [`format`](Self::format).
#[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum ST_Jc {
    /// `start` — flush with the start edge of the line.
    Start,
    /// `center` — centred on the line.
    Center,
    /// `end` — flush with the end edge of the line.
    End,
    /// `both` — fully justified on both edges.
    Both,
    /// `mediumKashida` — justified by inserting medium Kashidas.
    MediumKashida,
    /// `distribute` — characters are spread across the line.
    Distribute,
    /// `numTab` — a numbered or tab-aligned paragraph.
    NumTab,
    /// `highKashida` — justified by inserting high Kashidas.
    HighKashida,
    /// `lowKashida` — justified by inserting low Kashidas.
    LowKashida,
    /// `thaiDistribute` — Thai justify mode.
    ThaiDistribute,
    /// A transitional-only alignment value (`left` or `right`).
    Other(Box<str>),
}

impl ST_Jc {
    /// Parse a `ST_Jc` value.
    pub fn parse(s: &str) -> Result<Self, OOXMLPartError> {
        use ST_Jc::*;
        let s = s.trim();
        Ok(match s {
            "start" => Start,
            "center" => Center,
            "end" => End,
            "both" => Both,
            "mediumKashida" => MediumKashida,
            "distribute" => Distribute,
            "numTab" => NumTab,
            "highKashida" => HighKashida,
            "lowKashida" => LowKashida,
            "thaiDistribute" => ThaiDistribute,
            "left" | "right" => Other(s.into()),
            other => return err!(other),
        })
    }

    /// The canonical literal form.
    pub fn format(&self) -> &str {
        match self {
            Self::Start => "start",
            Self::Center => "center",
            Self::End => "end",
            Self::Both => "both",
            Self::MediumKashida => "mediumKashida",
            Self::Distribute => "distribute",
            Self::NumTab => "numTab",
            Self::HighKashida => "highKashida",
            Self::LowKashida => "lowKashida",
            Self::ThaiDistribute => "thaiDistribute",
            Self::Other(s) => s,
        }
    }
}

impl std::fmt::Display for ST_Jc {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.format())
    }
}

impl From<ST_Jc> for String {
    fn from(v: ST_Jc) -> Self {
        v.format().to_string()
    }
}

/// The line-spacing rule (ECMA-376 18.18.44 ST_LineSpacingRule).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum ST_LineSpacingRule {
    /// `auto` — line-height is determined from paragraph content (default).
    Auto,
    /// `exact` — use the `w:line` attribute as an exact height.
    Exact,
    /// `atLeast` — use the `w:line` attribute as a minimum height.
    AtLeast,
}

impl ST_LineSpacingRule {
    /// Parse a `ST_LineSpacingRule` value.
    pub fn parse(s: &str) -> Result<Self, OOXMLPartError> {
        use ST_LineSpacingRule::*;
        Ok(match s.trim() {
            "auto" => Auto,
            "exact" => Exact,
            "atLeast" => AtLeast,
            other => return err!(other),
        })
    }

    /// The canonical literal form.
    pub const fn format(self) -> &'static str {
        match self {
            Self::Auto => "auto",
            Self::Exact => "exact",
            Self::AtLeast => "atLeast",
        }
    }
}

impl std::fmt::Display for ST_LineSpacingRule {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.format())
    }
}

impl From<ST_LineSpacingRule> for String {
    fn from(v: ST_LineSpacingRule) -> Self {
        v.format().to_string()
    }
}

literal_type!(
    /// A Panose font identifier: `xsd:hexBinary { length = "10" }`, i.e. ten
    /// octets written as twenty hexadecimal digits.
    ST_Panose
);

impl ST_Panose {
    /// Parse an `ST_Panose` value (`xsd:hexBinary { length = "10" }`: ten
    /// octets, written as twenty hexadecimal digits).
    pub fn parse(s: &str) -> Result<Self, OOXMLPartError> {
        let s = s.trim();
        if s.len() == 20 && s.chars().all(|c| c.is_ascii_hexdigit()) {
            Ok(Self(s.into()))
        } else {
            err!(s)
        }
    }
}
literal_type!(
    /// An XML name (BPEL `xsd:NCName`, 1..=255 characters).
    ST_XmlName
);

impl ST_XmlName {
    /// Parse an `ST_XmlName` value.
    pub fn parse(s: &str) -> Result<Self, OOXMLPartError> {
        let s = s.trim();
        if is_ncname(s) {
            Ok(Self(s.into()))
        } else {
            err!(s)
        }
    }
}

fn is_ncname(s: &str) -> bool {
    if !(1..=255).contains(&s.len()) {
        return false;
    }
    let mut chars = s.chars();
    match chars.next() {
        Some(c) if c == '_' || c == '-' || c.is_alphabetic() => {}
        _ => return false,
    }
    chars.all(|c| c.is_alphanumeric() || c == '_' || c == '-' || c == '.' || c == ':')
}

literal_type!(
    /// A signed length or measure such as `25.4mm` or `-3in`.
    ST_UniversalMeasure
);

impl ST_UniversalMeasure {
    /// Parse an `ST_UniversalMeasure` value.
    pub fn parse(s: &str) -> Result<Self, OOXMLPartError> {
        let s = s.trim();
        if is_measure(s, true) {
            Ok(Self(s.into()))
        } else {
            err!(s)
        }
    }
}
literal_type!(
    /// A non-negative length or measure such as `3cm` or `12pt`.
    ST_PositiveUniversalMeasure
);

impl ST_PositiveUniversalMeasure {
    /// Parse an `ST_PositiveUniversalMeasure` value.
    pub fn parse(s: &str) -> Result<Self, OOXMLPartError> {
        let s = s.trim();
        if is_measure(s, false) {
            Ok(Self(s.into()))
        } else {
            err!(s)
        }
    }
}
literal_type!(
    /// A percentage such as `25%` or `10.5%`.
    ST_Percentage
);

impl ST_Percentage {
    /// Parse an `ST_Percentage` value.
    pub fn parse(s: &str) -> Result<Self, OOXMLPartError> {
        let s = s.trim();
        let Some(rest) = s.strip_suffix('%') else {
            return err!(s);
        };
        if is_number(rest, true) {
            Ok(Self(s.into()))
        } else {
            err!(s)
        }
    }
}
literal_type!(
    /// A percentage with a fixed-value constraint such as `50%` or `100%`.
    ST_FixedPercentage
);

impl ST_FixedPercentage {
    /// Parse an `ST_FixedPercentage` value.
    pub fn parse(s: &str) -> Result<Self, OOXMLPartError> {
        let s = s.trim();
        let Some(rest) = s.strip_suffix('%') else {
            return err!(s);
        };
        if is_number(rest, true) {
            Ok(Self(s.into()))
        } else {
            err!(s)
        }
    }
}
literal_type!(
    /// A non-negative percentage such as `5%` or `10.5%`.
    ST_PositivePercentage
);

impl ST_PositivePercentage {
    /// Parse an `ST_PositivePercentage` value.
    pub fn parse(s: &str) -> Result<Self, OOXMLPartError> {
        let s = s.trim();
        let Some(rest) = s.strip_suffix('%') else {
            return err!(s);
        };
        if is_number(rest, false) {
            Ok(Self(s.into()))
        } else {
            err!(s)
        }
    }
}
literal_type!(
    /// A non-negative percentage with a fixed-value constraint such as `50%`.
    ST_PositiveFixedPercentage
);

impl ST_PositiveFixedPercentage {
    /// Parse an `ST_PositiveFixedPercentage` value.
    pub fn parse(s: &str) -> Result<Self, OOXMLPartError> {
        let s = s.trim();
        let Some(rest) = s.strip_suffix('%') else {
            return err!(s);
        };
        if is_number(rest, false) {
            Ok(Self(s.into()))
        } else {
            err!(s)
        }
    }
}
/// An underline style (ECMA-376 18.18.82 ST_Underline).
///
/// Each variant holds the canonical (lower-case) literal from the specification.
/// `None` in [`RunProperties::underline`](crate::ooxml::wordprocessingml::RunProperties)
/// means "no underline element at all"; a `w:u` element
/// with no `w:val` means `None` val, which renders as a single underline.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ST_Underline {
    /// `single`.
    Single,
    /// `words`.
    Words,
    /// `double`.
    Double,
    /// `thick`.
    Thick,
    /// `dotted`.
    Dotted,
    /// `dottedHeavy`.
    DottedHeavy,
    /// `dash`.
    Dash,
    /// `dashedHeavy`.
    DashedHeavy,
    /// `dashLong`.
    DashLong,
    /// `dashLongHeavy`.
    DashLongHeavy,
    /// `dotDash`.
    DotDash,
    /// `dashDotHeavy`.
    DashDotHeavy,
    /// `dotDotDash`.
    DotDotDash,
    /// `dashDotDotHeavy`.
    DashDotDotHeavy,
    /// `wave`.
    Wave,
    /// `wavyHeavy`.
    WavyHeavy,
    /// `wavyDouble`.
    WavyDouble,
    /// `none` (visually equivalent to no underline).
    NoUnderline,
}

impl ST_Underline {
    /// Parse an `ST_Underline` value.
    pub fn parse(s: &str) -> Result<Self, OOXMLPartError> {
        use ST_Underline::*;
        Ok(match s.trim() {
            "single" => Single,
            "words" => Words,
            "double" => Double,
            "thick" => Thick,
            "dotted" => Dotted,
            "dottedHeavy" => DottedHeavy,
            "dash" => Dash,
            "dashedHeavy" => DashedHeavy,
            "dashLong" => DashLong,
            "dashLongHeavy" => DashLongHeavy,
            "dotDash" => DotDash,
            "dashDotHeavy" => DashDotHeavy,
            "dotDotDash" => DotDotDash,
            "dashDotDotHeavy" => DashDotDotHeavy,
            "wave" => Wave,
            "wavyHeavy" => WavyHeavy,
            "wavyDouble" => WavyDouble,
            "none" => NoUnderline,
            other => return err!(other),
        })
    }

    /// The canonical literal form from the specification.
    pub const fn format(self) -> &'static str {
        match self {
            Self::Single => "single",
            Self::Words => "words",
            Self::Double => "double",
            Self::Thick => "thick",
            Self::Dotted => "dotted",
            Self::DottedHeavy => "dottedHeavy",
            Self::Dash => "dash",
            Self::DashedHeavy => "dashedHeavy",
            Self::DashLong => "dashLong",
            Self::DashLongHeavy => "dashLongHeavy",
            Self::DotDash => "dotDash",
            Self::DashDotHeavy => "dashDotHeavy",
            Self::DotDotDash => "dotDotDash",
            Self::DashDotDotHeavy => "dashDotDotHeavy",
            Self::Wave => "wave",
            Self::WavyHeavy => "wavyHeavy",
            Self::WavyDouble => "wavyDouble",
            Self::NoUnderline => "none",
        }
    }
}

impl std::fmt::Display for ST_Underline {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.format())
    }
}

impl From<ST_Underline> for String {
    fn from(v: ST_Underline) -> Self {
        v.format().to_string()
    }
}

literal_type!(
    /// Vertical alignment of a run: `baseline`, `superscript`, or `subscript`.
    ST_VerticalAlignRun
);

impl ST_VerticalAlignRun {
    /// Parse an `ST_VerticalAlignRun` value.
    pub fn parse(s: &str) -> Result<Self, OOXMLPartError> {
        match s.trim() {
            "baseline" | "superscript" | "subscript" => Ok(Self(s.trim().into())),
            _ => err!(s),
        }
    }
}

/// A run highlight colour (ECMA-376 18.18.28 `ST_HighlightColor`, a.k.a. the
/// `w_ST_HighlightColor` used by `w:highlight`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ST_Highlight {
    /// `black`.
    Black,
    /// `blue`.
    Blue,
    /// `cyan`.
    Cyan,
    /// `green`.
    Green,
    /// `magenta`.
    Magenta,
    /// `red`.
    Red,
    /// `yellow`.
    Yellow,
    /// `white`.
    White,
    /// `darkBlue`.
    DarkBlue,
    /// `darkCyan`.
    DarkCyan,
    /// `darkGreen`.
    DarkGreen,
    /// `darkMagenta`.
    DarkMagenta,
    /// `darkRed`.
    DarkRed,
    /// `darkYellow`.
    DarkYellow,
    /// `darkGray`.
    DarkGray,
    /// `lightGray`.
    LightGray,
    /// `none` (no highlight).
    None,
}

impl ST_Highlight {
    /// Parse an `ST_Highlight` value.
    pub fn parse(s: &str) -> Result<Self, OOXMLPartError> {
        use ST_Highlight::*;
        Ok(match s.trim() {
            "black" => Black,
            "blue" => Blue,
            "cyan" => Cyan,
            "green" => Green,
            "magenta" => Magenta,
            "red" => Red,
            "yellow" => Yellow,
            "white" => White,
            "darkBlue" => DarkBlue,
            "darkCyan" => DarkCyan,
            "darkGreen" => DarkGreen,
            "darkMagenta" => DarkMagenta,
            "darkRed" => DarkRed,
            "darkYellow" => DarkYellow,
            "darkGray" => DarkGray,
            "lightGray" => LightGray,
            "none" => None,
            other => return err!(other),
        })
    }

    /// The canonical literal form from the specification.
    pub const fn format(self) -> &'static str {
        match self {
            Self::Black => "black",
            Self::Blue => "blue",
            Self::Cyan => "cyan",
            Self::Green => "green",
            Self::Magenta => "magenta",
            Self::Red => "red",
            Self::Yellow => "yellow",
            Self::White => "white",
            Self::DarkBlue => "darkBlue",
            Self::DarkCyan => "darkCyan",
            Self::DarkGreen => "darkGreen",
            Self::DarkMagenta => "darkMagenta",
            Self::DarkRed => "darkRed",
            Self::DarkYellow => "darkYellow",
            Self::DarkGray => "darkGray",
            Self::LightGray => "lightGray",
            Self::None => "none",
        }
    }
}

impl std::fmt::Display for ST_Highlight {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.format())
    }
}

impl From<ST_Highlight> for String {
    fn from(v: ST_Highlight) -> Self {
        v.format().to_string()
    }
}

/// The type of a style (ECMA-376 18.18.107 `ST_StyleType`, used by
/// `w:style@w:type`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum ST_StyleType {
    /// `paragraph` — a paragraph style (`w:pStyle`).
    Paragraph,
    /// `character` — a character style (`w:rStyle`).
    Character,
    /// `table` — a table style (`w:tblStyle`).
    Table,
    /// `numbering` — a numbering definition style.
    Numbering,
}

impl ST_StyleType {
    /// Parse an `ST_StyleType` value.
    pub fn parse(s: &str) -> Result<Self, OOXMLPartError> {
        use ST_StyleType::*;
        Ok(match s.trim() {
            "paragraph" => Paragraph,
            "character" => Character,
            "table" => Table,
            "numbering" => Numbering,
            other => return err!(other),
        })
    }

    /// The canonical literal form.
    pub const fn format(self) -> &'static str {
        match self {
            Self::Paragraph => "paragraph",
            Self::Character => "character",
            Self::Table => "table",
            Self::Numbering => "numbering",
        }
    }
}

impl std::fmt::Display for ST_StyleType {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.format())
    }
}

impl From<ST_StyleType> for String {
    fn from(v: ST_StyleType) -> Self {
        v.format().to_string()
    }
}

/// The kind of table style override (ECMA-376 18.18.108
/// `ST_TblStyleOverrideType`, used by `w:tblStylePr@w:type`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum ST_TblStyleOverrideType {
    /// `wholeTable` — applies to the entire table.
    WholeTable,
    /// `firstRow` — applies to the first row.
    FirstRow,
    /// `lastRow` — applies to the last row.
    LastRow,
    /// `firstCol` — applies to the first column.
    FirstCol,
    /// `lastCol` — applies to the last column.
    LastCol,
    /// `band1Vert` — applies to odd vertical bands.
    Band1Vert,
    /// `band2Vert` — applies to even vertical bands.
    Band2Vert,
    /// `band1Horz` — applies to odd horizontal bands.
    Band1Horz,
    /// `band2Horz` — applies to even horizontal bands.
    Band2Horz,
    /// `neCell` — applies to the north-east cell.
    NeCell,
    /// `nwCell` — applies to the north-west cell.
    NwCell,
    /// `seCell` — applies to the south-east cell.
    SeCell,
    /// `swCell` — applies to the south-west cell.
    SwCell,
}

impl ST_TblStyleOverrideType {
    /// Parse an `ST_TblStyleOverrideType` value.
    pub fn parse(s: &str) -> Result<Self, OOXMLPartError> {
        use ST_TblStyleOverrideType::*;
        Ok(match s.trim() {
            "wholeTable" => WholeTable,
            "firstRow" => FirstRow,
            "lastRow" => LastRow,
            "firstCol" => FirstCol,
            "lastCol" => LastCol,
            "band1Vert" => Band1Vert,
            "band2Vert" => Band2Vert,
            "band1Horz" => Band1Horz,
            "band2Horz" => Band2Horz,
            "neCell" => NeCell,
            "nwCell" => NwCell,
            "seCell" => SeCell,
            "swCell" => SwCell,
            other => return err!(other),
        })
    }

    /// The canonical literal form.
    pub const fn format(self) -> &'static str {
        match self {
            Self::WholeTable => "wholeTable",
            Self::FirstRow => "firstRow",
            Self::LastRow => "lastRow",
            Self::FirstCol => "firstCol",
            Self::LastCol => "lastCol",
            Self::Band1Vert => "band1Vert",
            Self::Band2Vert => "band2Vert",
            Self::Band1Horz => "band1Horz",
            Self::Band2Horz => "band2Horz",
            Self::NeCell => "neCell",
            Self::NwCell => "nwCell",
            Self::SeCell => "seCell",
            Self::SwCell => "swCell",
        }
    }
}

impl std::fmt::Display for ST_TblStyleOverrideType {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.format())
    }
}

impl From<ST_TblStyleOverrideType> for String {
    fn from(v: ST_TblStyleOverrideType) -> Self {
        v.format().to_string()
    }
}

/// The multi-level type of an abstract numbering definition (ECMA-376
/// 18.18.96 `w_ST_MultiLevelType`, used by `w:multiLevelType`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum ST_MultiLevelType {
    /// `singleLevel` — a single-level list.
    SingleLevel,
    /// `multilevel` — a multi-level list.
    MultiLevel,
    /// `hybridMultilevel` — a hybrid multi-level list.
    HybridMultiLevel,
}

impl ST_MultiLevelType {
    /// Parse an `ST_MultiLevelType` value.
    pub fn parse(s: &str) -> Result<Self, OOXMLPartError> {
        use ST_MultiLevelType::*;
        Ok(match s.trim() {
            "singleLevel" => SingleLevel,
            "multilevel" => MultiLevel,
            "hybridMultilevel" => HybridMultiLevel,
            other => return err!(other),
        })
    }

    /// The canonical literal form.
    pub const fn format(self) -> &'static str {
        match self {
            Self::SingleLevel => "singleLevel",
            Self::MultiLevel => "multilevel",
            Self::HybridMultiLevel => "hybridMultilevel",
        }
    }
}

impl std::fmt::Display for ST_MultiLevelType {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.format())
    }
}

impl From<ST_MultiLevelType> for String {
    fn from(v: ST_MultiLevelType) -> Self {
        v.format().to_string()
    }
}

/// The suffix that follows the number in a numbering level
/// (ECMA-376 18.18.104 `w_ST_LevelSuffix`, used by `w:suff`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum ST_LevelSuffix {
    /// `tab` — a tab character.
    Tab,
    /// `space` — a space character.
    Space,
    /// `nothing` — no character.
    Nothing,
}

impl ST_LevelSuffix {
    /// Parse an `ST_LevelSuffix` value.
    pub fn parse(s: &str) -> Result<Self, OOXMLPartError> {
        use ST_LevelSuffix::*;
        Ok(match s.trim() {
            "tab" => Tab,
            "space" => Space,
            "nothing" => Nothing,
            other => return err!(other),
        })
    }

    /// The canonical literal form.
    pub const fn format(self) -> &'static str {
        match self {
            Self::Tab => "tab",
            Self::Space => "space",
            Self::Nothing => "nothing",
        }
    }
}

impl std::fmt::Display for ST_LevelSuffix {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.format())
    }
}

impl From<ST_LevelSuffix> for String {
    fn from(v: ST_LevelSuffix) -> Self {
        v.format().to_string()
    }
}

/// The position of a footnote (`w_ST_FtnPos`, used by the `w:val` attribute of
/// the `w:pos` child of footnote properties).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum ST_FtnPos {
    /// `pageBottom` — the note is at the bottom of the page.
    PageBottom,
    /// `beneathText` — the note is beneath the text that references it.
    BeneathText,
    /// `sectEnd` — the note is at the end of the section.
    SectEnd,
    /// `docEnd` — the note is at the end of the document.
    DocEnd,
}

impl ST_FtnPos {
    /// Parse an `ST_FtnPos` value.
    pub fn parse(s: &str) -> Result<Self, OOXMLPartError> {
        use ST_FtnPos::*;
        Ok(match s.trim() {
            "pageBottom" => PageBottom,
            "beneathText" => BeneathText,
            "sectEnd" => SectEnd,
            "docEnd" => DocEnd,
            other => return err!(other),
        })
    }

    /// The canonical literal form.
    pub const fn format(self) -> &'static str {
        match self {
            Self::PageBottom => "pageBottom",
            Self::BeneathText => "beneathText",
            Self::SectEnd => "sectEnd",
            Self::DocEnd => "docEnd",
        }
    }
}

impl std::fmt::Display for ST_FtnPos {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.format())
    }
}

impl From<ST_FtnPos> for String {
    fn from(v: ST_FtnPos) -> Self {
        v.format().to_string()
    }
}

/// The position of an endnote (`w_ST_EdnPos`, used by the `w:val` attribute of
/// the `w:pos` child of endnote properties).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum ST_EdnPos {
    /// `sectEnd` — the note is at the end of the section.
    SectEnd,
    /// `docEnd` — the note is at the end of the document.
    DocEnd,
}

impl ST_EdnPos {
    /// Parse an `ST_EdnPos` value.
    pub fn parse(s: &str) -> Result<Self, OOXMLPartError> {
        use ST_EdnPos::*;
        Ok(match s.trim() {
            "sectEnd" => SectEnd,
            "docEnd" => DocEnd,
            other => return err!(other),
        })
    }

    /// The canonical literal form.
    pub const fn format(self) -> &'static str {
        match self {
            Self::SectEnd => "sectEnd",
            Self::DocEnd => "docEnd",
        }
    }
}

impl std::fmt::Display for ST_EdnPos {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.format())
    }
}

impl From<ST_EdnPos> for String {
    fn from(v: ST_EdnPos) -> Self {
        v.format().to_string()
    }
}

/// The restart behavior of a footnote/endnote numbering sequence
/// (`w_ST_RestartNumber`, used by the `w:val` attribute of the `w:numRestart`
/// child of note properties).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum ST_RestartNumber {
    /// `continuous` — the numbering is continuous across sections/pages.
    Continuous,
    /// `eachSect` — the numbering restarts at each section.
    EachSect,
    /// `eachPage` — the numbering restarts at each page.
    EachPage,
}

impl ST_RestartNumber {
    /// Parse an `ST_RestartNumber` value.
    pub fn parse(s: &str) -> Result<Self, OOXMLPartError> {
        use ST_RestartNumber::*;
        Ok(match s.trim() {
            "continuous" => Continuous,
            "eachSect" => EachSect,
            "eachPage" => EachPage,
            other => return err!(other),
        })
    }

    /// The canonical literal form.
    pub const fn format(self) -> &'static str {
        match self {
            Self::Continuous => "continuous",
            Self::EachSect => "eachSect",
            Self::EachPage => "eachPage",
        }
    }
}

impl std::fmt::Display for ST_RestartNumber {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.format())
    }
}

impl From<ST_RestartNumber> for String {
    fn from(v: ST_RestartNumber) -> Self {
        v.format().to_string()
    }
}

/// The type of a footnote or endnote (`w_ST_FtnEdn`, used by the `w:type`
/// attribute of `w:footnote` and `w:endnote`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum ST_FtnEdn {
    /// `normal` — a regular (user-supplied) note.
    Normal,
    /// `separator` — the separator note between the body and the notes.
    Separator,
    /// `continuationSeparator` — the continuation separator between note
    /// continuations.
    ContinuationSeparator,
    /// `continuationNotice` — the notice that the note content continues onto
    /// the next page.
    ContinuationNotice,
}

impl ST_FtnEdn {
    /// Parse an `ST_FtnEdn` value.
    pub fn parse(s: &str) -> Result<Self, OOXMLPartError> {
        use ST_FtnEdn::*;
        Ok(match s.trim() {
            "normal" => Normal,
            "separator" => Separator,
            "continuationSeparator" => ContinuationSeparator,
            "continuationNotice" => ContinuationNotice,
            other => return err!(other),
        })
    }

    /// The canonical literal form.
    pub const fn format(self) -> &'static str {
        match self {
            Self::Normal => "normal",
            Self::Separator => "separator",
            Self::ContinuationSeparator => "continuationSeparator",
            Self::ContinuationNotice => "continuationNotice",
        }
    }
}

impl std::fmt::Display for ST_FtnEdn {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.format())
    }
}

impl From<ST_FtnEdn> for String {
    fn from(v: ST_FtnEdn) -> Self {
        v.format().to_string()
    }
}

/// The view mode of a document (`w_ST_View`, used by the `w:val` attribute of
/// the `w:view` child of document settings).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum ST_View {
    /// `none` — hide the document content.
    None,
    /// `print` — show page-printing layout.
    Print,
    /// `outline` — show the outline view.
    Outline,
    /// `masterPages` — show master pages (deprecated).
    MasterPages,
    /// `normal` — show the normal (draft) view.
    Normal,
    /// `web` — show the web layout view.
    Web,
}

impl ST_View {
    /// Parse an `ST_View` value.
    pub fn parse(s: &str) -> Result<Self, OOXMLPartError> {
        use ST_View::*;
        Ok(match s.trim() {
            "none" => None,
            "print" => Print,
            "outline" => Outline,
            "masterPages" => MasterPages,
            "normal" => Normal,
            "web" => Web,
            other => return err!(other),
        })
    }

    /// The canonical literal form.
    pub const fn format(self) -> &'static str {
        match self {
            Self::None => "none",
            Self::Print => "print",
            Self::Outline => "outline",
            Self::MasterPages => "masterPages",
            Self::Normal => "normal",
            Self::Web => "web",
        }
    }
}

impl std::fmt::Display for ST_View {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.format())
    }
}

impl From<ST_View> for String {
    fn from(v: ST_View) -> Self {
        v.format().to_string()
    }
}

/// The zoom behavior of a document view (`w_ST_Zoom`, used by the `w:val`
/// attribute of the `w:zoom` child of document settings).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum ST_Zoom {
    /// `none` — no zoom adjustment.
    None,
    /// `fullPage` — display a full page.
    FullPage,
    /// `bestFit` — fit the page width to the window.
    BestFit,
    /// `textFit` — fit the text to the window width.
    TextFit,
}

impl ST_Zoom {
    /// Parse an `ST_Zoom` value.
    pub fn parse(s: &str) -> Result<Self, OOXMLPartError> {
        use ST_Zoom::*;
        Ok(match s.trim() {
            "none" => None,
            "fullPage" => FullPage,
            "bestFit" => BestFit,
            "textFit" => TextFit,
            other => return err!(other),
        })
    }

    /// The canonical literal form.
    pub const fn format(self) -> &'static str {
        match self {
            Self::None => "none",
            Self::FullPage => "fullPage",
            Self::BestFit => "bestFit",
            Self::TextFit => "textFit",
        }
    }
}

impl std::fmt::Display for ST_Zoom {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.format())
    }
}

impl From<ST_Zoom> for String {
    fn from(v: ST_Zoom) -> Self {
        v.format().to_string()
    }
}

/// The proofreading state of a region (`w_ST_Proof`, used by the `w:spelling`
/// and `w:grammar` attributes of the `w:proofState` child of document settings).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum ST_Proof {
    /// `clean` — the region is free of errors.
    Clean,
    /// `dirty` — the region contains errors.
    Dirty,
}

impl ST_Proof {
    /// Parse an `ST_Proof` value.
    pub fn parse(s: &str) -> Result<Self, OOXMLPartError> {
        use ST_Proof::*;
        Ok(match s.trim() {
            "clean" => Clean,
            "dirty" => Dirty,
            other => return err!(other),
        })
    }

    /// The canonical literal form.
    pub const fn format(self) -> &'static str {
        match self {
            Self::Clean => "clean",
            Self::Dirty => "dirty",
        }
    }
}

impl std::fmt::Display for ST_Proof {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.format())
    }
}

impl From<ST_Proof> for String {
    fn from(v: ST_Proof) -> Self {
        v.format().to_string()
    }
}

/// The type of protection applied to a document (`w_ST_DocProtect`, used by the
/// `w:edit` attribute of the `w:documentProtection` child of document settings).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum ST_DocProtect {
    /// `none` — no protection.
    None,
    /// `readOnly` — read-only protection.
    ReadOnly,
    /// `comments` — only comments are allowed.
    Comments,
    /// `trackedChanges` — only tracked changes are allowed.
    TrackedChanges,
    /// `forms` — form fields protection.
    Forms,
}

impl ST_DocProtect {
    /// Parse an `ST_DocProtect` value.
    pub fn parse(s: &str) -> Result<Self, OOXMLPartError> {
        use ST_DocProtect::*;
        Ok(match s.trim() {
            "none" => None,
            "readOnly" => ReadOnly,
            "comments" => Comments,
            "trackedChanges" => TrackedChanges,
            "forms" => Forms,
            other => return err!(other),
        })
    }

    /// The canonical literal form.
    pub const fn format(self) -> &'static str {
        match self {
            Self::None => "none",
            Self::ReadOnly => "readOnly",
            Self::Comments => "comments",
            Self::TrackedChanges => "trackedChanges",
            Self::Forms => "forms",
        }
    }
}

impl std::fmt::Display for ST_DocProtect {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.format())
    }
}

impl From<ST_DocProtect> for String {
    fn from(v: ST_DocProtect) -> Self {
        v.format().to_string()
    }
}

/// The mail merge document type (`w_ST_MailMergeDocType`, used by the `w:val`
/// attribute of the `w:doctype` child of mail merge settings).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum ST_MailMergeDocType {
    /// `catalog` — a catalog document.
    Catalog,
    /// `envelopes` — an envelopes document.
    Envelopes,
    /// `mailingLabels` — a mailing labels document.
    MailingLabels,
    /// `formLetters` — a form letters document.
    FormLetters,
    /// `email` — an email document.
    Email,
    /// `fax` — a fax document.
    Fax,
}

impl ST_MailMergeDocType {
    /// Parse an `ST_MailMergeDocType` value.
    pub fn parse(s: &str) -> Result<Self, OOXMLPartError> {
        use ST_MailMergeDocType::*;
        Ok(match s.trim() {
            "catalog" => Catalog,
            "envelopes" => Envelopes,
            "mailingLabels" => MailingLabels,
            "formLetters" => FormLetters,
            "email" => Email,
            "fax" => Fax,
            other => return err!(other),
        })
    }

    /// The canonical literal form.
    pub const fn format(self) -> &'static str {
        match self {
            Self::Catalog => "catalog",
            Self::Envelopes => "envelopes",
            Self::MailingLabels => "mailingLabels",
            Self::FormLetters => "formLetters",
            Self::Email => "email",
            Self::Fax => "fax",
        }
    }
}

impl std::fmt::Display for ST_MailMergeDocType {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.format())
    }
}

impl From<ST_MailMergeDocType> for String {
    fn from(v: ST_MailMergeDocType) -> Self {
        v.format().to_string()
    }
}

/// The mail merge destination (`w_ST_MailMergeDest`, used by the `w:val`
/// attribute of the `w:dest` child of mail merge settings).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum ST_MailMergeDest {
    /// `newDocument` — merge into a new document.
    NewDocument,
    /// `printer` — merge to a printer.
    Printer,
    /// `email` — merge to email addresses.
    Email,
    /// `fax` — merge to fax numbers.
    Fax,
}

impl ST_MailMergeDest {
    /// Parse an `ST_MailMergeDest` value.
    pub fn parse(s: &str) -> Result<Self, OOXMLPartError> {
        use ST_MailMergeDest::*;
        Ok(match s.trim() {
            "newDocument" => NewDocument,
            "printer" => Printer,
            "email" => Email,
            "fax" => Fax,
            other => return err!(other),
        })
    }

    /// The canonical literal form.
    pub const fn format(self) -> &'static str {
        match self {
            Self::NewDocument => "newDocument",
            Self::Printer => "printer",
            Self::Email => "email",
            Self::Fax => "fax",
        }
    }
}

impl std::fmt::Display for ST_MailMergeDest {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.format())
    }
}

impl From<ST_MailMergeDest> for String {
    fn from(v: ST_MailMergeDest) -> Self {
        v.format().to_string()
    }
}

/// The field type of an ODSO mail merge field (`w_ST_MailMergeOdsoFMDFieldType`,
/// used by the `w:val` attribute of the `w:fieldData` child of an ODSO field
/// mapping).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum ST_MailMergeOdsoFMDFieldType {
    /// `null` — the field is empty.
    Null,
    /// `dbColumn` — the field maps to a database column.
    DbColumn,
}

impl ST_MailMergeOdsoFMDFieldType {
    /// Parse an `ST_MailMergeOdsoFMDFieldType` value.
    pub fn parse(s: &str) -> Result<Self, OOXMLPartError> {
        use ST_MailMergeOdsoFMDFieldType::*;
        Ok(match s.trim() {
            "null" => Null,
            "dbColumn" => DbColumn,
            other => return err!(other),
        })
    }

    /// The canonical literal form.
    pub const fn format(self) -> &'static str {
        match self {
            Self::Null => "null",
            Self::DbColumn => "dbColumn",
        }
    }
}

impl std::fmt::Display for ST_MailMergeOdsoFMDFieldType {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.format())
    }
}

impl From<ST_MailMergeOdsoFMDFieldType> for String {
    fn from(v: ST_MailMergeOdsoFMDFieldType) -> Self {
        v.format().to_string()
    }
}

/// The mail merge data source type (`w_ST_MailMergeSourceType`, used by the
/// `w:val` attribute of the `w:sourceType` child of mail merge settings).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum ST_MailMergeSourceType {
    /// `database` — a database data source.
    Database,
    /// `addressBook` — an address book data source.
    AddressBook,
    /// `document1` — a first document data source.
    Document1,
    /// `document2` — a second document data source.
    Document2,
    /// `text` — a plain text data source.
    Text,
    /// `email` — an email data source.
    Email,
    /// `native` — a native data source.
    Native,
    /// `legacy` — a legacy data source.
    Legacy,
    /// `master` — a master data source.
    Master,
}

impl ST_MailMergeSourceType {
    /// Parse an `ST_MailMergeSourceType` value.
    pub fn parse(s: &str) -> Result<Self, OOXMLPartError> {
        use ST_MailMergeSourceType::*;
        Ok(match s.trim() {
            "database" => Database,
            "addressBook" => AddressBook,
            "document1" => Document1,
            "document2" => Document2,
            "text" => Text,
            "email" => Email,
            "native" => Native,
            "legacy" => Legacy,
            "master" => Master,
            other => return err!(other),
        })
    }

    /// The canonical literal form.
    pub const fn format(self) -> &'static str {
        match self {
            Self::Database => "database",
            Self::AddressBook => "addressBook",
            Self::Document1 => "document1",
            Self::Document2 => "document2",
            Self::Text => "text",
            Self::Email => "email",
            Self::Native => "native",
            Self::Legacy => "legacy",
            Self::Master => "master",
        }
    }
}

impl std::fmt::Display for ST_MailMergeSourceType {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.format())
    }
}

impl From<ST_MailMergeSourceType> for String {
    fn from(v: ST_MailMergeSourceType) -> Self {
        v.format().to_string()
    }
}

/// A target screen size for mail merge (`w_ST_TargetScreenSz`, used by the
/// `w:val` attribute of the `w:targetScreenSz` child of mail merge settings).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum ST_TargetScreenSz {
    /// `544x376`.
    Size544x376,
    /// `640x480`.
    Size640x480,
    /// `720x512`.
    Size720x512,
    /// `800x600`.
    Size800x600,
    /// `1024x768`.
    Size1024x768,
    /// `1152x882`.
    Size1152x882,
    /// `1152x900`.
    Size1152x900,
    /// `1280x1024`.
    Size1280x1024,
    /// `1600x1200`.
    Size1600x1200,
    /// `1800x1440`.
    Size1800x1440,
    /// `1920x1200`.
    Size1920x1200,
}

impl ST_TargetScreenSz {
    /// Parse an `ST_TargetScreenSz` value.
    pub fn parse(s: &str) -> Result<Self, OOXMLPartError> {
        use ST_TargetScreenSz::*;
        Ok(match s.trim() {
            "544x376" => Size544x376,
            "640x480" => Size640x480,
            "720x512" => Size720x512,
            "800x600" => Size800x600,
            "1024x768" => Size1024x768,
            "1152x882" => Size1152x882,
            "1152x900" => Size1152x900,
            "1280x1024" => Size1280x1024,
            "1600x1200" => Size1600x1200,
            "1800x1440" => Size1800x1440,
            "1920x1200" => Size1920x1200,
            other => return err!(other),
        })
    }

    /// The canonical literal form.
    pub const fn format(self) -> &'static str {
        match self {
            Self::Size544x376 => "544x376",
            Self::Size640x480 => "640x480",
            Self::Size720x512 => "720x512",
            Self::Size800x600 => "800x600",
            Self::Size1024x768 => "1024x768",
            Self::Size1152x882 => "1152x882",
            Self::Size1152x900 => "1152x900",
            Self::Size1280x1024 => "1280x1024",
            Self::Size1600x1200 => "1600x1200",
            Self::Size1800x1440 => "1800x1440",
            Self::Size1920x1200 => "1920x1200",
        }
    }
}

impl std::fmt::Display for ST_TargetScreenSz {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.format())
    }
}

impl From<ST_TargetScreenSz> for String {
    fn from(v: ST_TargetScreenSz) -> Self {
        v.format().to_string()
    }
}

/// The character spacing compression mode (`w_ST_CharacterSpacing`, used by the
/// `w:val` attribute of the `w:characterSpacingControl` child of document
/// settings).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum ST_CharacterSpacing {
    /// `doNotCompress` — do not compress punctuation.
    DoNotCompress,
    /// `compressPunctuation` — compress punctuation.
    CompressPunctuation,
    /// `compressPunctuationAndJapaneseKana` — compress punctuation and
    /// Japanese kana.
    CompressPunctuationAndJapaneseKana,
}

impl ST_CharacterSpacing {
    /// Parse an `ST_CharacterSpacing` value.
    pub fn parse(s: &str) -> Result<Self, OOXMLPartError> {
        use ST_CharacterSpacing::*;
        Ok(match s.trim() {
            "doNotCompress" => DoNotCompress,
            "compressPunctuation" => CompressPunctuation,
            "compressPunctuationAndJapaneseKana" => CompressPunctuationAndJapaneseKana,
            other => return err!(other),
        })
    }

    /// The canonical literal form.
    pub const fn format(self) -> &'static str {
        match self {
            Self::DoNotCompress => "doNotCompress",
            Self::CompressPunctuation => "compressPunctuation",
            Self::CompressPunctuationAndJapaneseKana => "compressPunctuationAndJapaneseKana",
        }
    }
}

impl std::fmt::Display for ST_CharacterSpacing {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.format())
    }
}

impl From<ST_CharacterSpacing> for String {
    fn from(v: ST_CharacterSpacing) -> Self {
        v.format().to_string()
    }
}

/// An index into the document color scheme (`w_ST_WmlColorSchemeIndex`, used by
/// the attributes of the `w:clrSchemeMapping` child of document settings).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum ST_WmlColorSchemeIndex {
    /// `dark1`.
    Dark1,
    /// `light1`.
    Light1,
    /// `dark2`.
    Dark2,
    /// `light2`.
    Light2,
    /// `accent1`.
    Accent1,
    /// `accent2`.
    Accent2,
    /// `accent3`.
    Accent3,
    /// `accent4`.
    Accent4,
    /// `accent5`.
    Accent5,
    /// `accent6`.
    Accent6,
    /// `hyperlink`.
    Hyperlink,
    /// `followedHyperlink`.
    FollowedHyperlink,
}

impl ST_WmlColorSchemeIndex {
    /// Parse an `ST_WmlColorSchemeIndex` value.
    pub fn parse(s: &str) -> Result<Self, OOXMLPartError> {
        use ST_WmlColorSchemeIndex::*;
        Ok(match s.trim() {
            "dark1" => Dark1,
            "light1" => Light1,
            "dark2" => Dark2,
            "light2" => Light2,
            "accent1" => Accent1,
            "accent2" => Accent2,
            "accent3" => Accent3,
            "accent4" => Accent4,
            "accent5" => Accent5,
            "accent6" => Accent6,
            "hyperlink" => Hyperlink,
            "followedHyperlink" => FollowedHyperlink,
            other => return err!(other),
        })
    }

    /// The canonical literal form.
    pub const fn format(self) -> &'static str {
        match self {
            Self::Dark1 => "dark1",
            Self::Light1 => "light1",
            Self::Dark2 => "dark2",
            Self::Light2 => "light2",
            Self::Accent1 => "accent1",
            Self::Accent2 => "accent2",
            Self::Accent3 => "accent3",
            Self::Accent4 => "accent4",
            Self::Accent5 => "accent5",
            Self::Accent6 => "accent6",
            Self::Hyperlink => "hyperlink",
            Self::FollowedHyperlink => "followedHyperlink",
        }
    }
}

impl std::fmt::Display for ST_WmlColorSchemeIndex {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.format())
    }
}

impl From<ST_WmlColorSchemeIndex> for String {
    fn from(v: ST_WmlColorSchemeIndex) -> Self {
        v.format().to_string()
    }
}

/// The sort order of styles in the style pane (`w_ST_StyleSort`, used by the
/// `w:val` attribute of the `w:stylePaneSortMethod` child of document settings).
///
/// The transitional schema additionally allows the values `0000`–`0005`, which
/// are accepted by [`parse`](Self::parse) and preserved as-is via
/// [`format`](Self::format).
#[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum ST_StyleSort {
    /// `name`.
    Name,
    /// `priority`.
    Priority,
    /// `default`.
    Default,
    /// `font`.
    Font,
    /// `basedOn`.
    BasedOn,
    /// `type`.
    Type,
    /// A transitional-only numeric sort key (`0000`–`0005`).
    Other(Box<str>),
}

impl ST_StyleSort {
    /// Parse an `ST_StyleSort` value.
    pub fn parse(s: &str) -> Result<Self, OOXMLPartError> {
        use ST_StyleSort::*;
        let s = s.trim();
        Ok(match s {
            "name" => Name,
            "priority" => Priority,
            "default" => Default,
            "font" => Font,
            "basedOn" => BasedOn,
            "type" => Type,
            "0000" | "0001" | "0002" | "0003" | "0004" | "0005" => Other(s.into()),
            other => return err!(other),
        })
    }

    /// The literal form of this value.
    pub fn format(&self) -> &str {
        match self {
            Self::Name => "name",
            Self::Priority => "priority",
            Self::Default => "default",
            Self::Font => "font",
            Self::BasedOn => "basedOn",
            Self::Type => "type",
            Self::Other(s) => s,
        }
    }
}

impl std::fmt::Display for ST_StyleSort {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.format())
    }
}

impl From<ST_StyleSort> for String {
    fn from(v: ST_StyleSort) -> Self {
        v.format().to_string()
    }
}

literal_type!(
    /// The mail merge data type (`w_ST_MailMergeDataType`, used by the `w:val`
    /// attribute of the `w:dataType` child of mail merge settings).
    ///
    /// The specification defines this as `xsd:string`, so the value is stored
    /// verbatim; the boundary (RELAX NG / XSD validation) enforces the set.
    ST_MailMergeDataType
);

impl ST_MailMergeDataType {
    /// Parse an `ST_MailMergeDataType` value (any string — the schema is
    /// `xsd:string`).
    pub fn parse(s: &str) -> Result<Self, OOXMLPartError> {
        Ok(Self(s.trim().into()))
    }
}

literal_type!(
    /// The caption position (`w_ST_CaptionPos`, used by the `w:pos` attribute
    /// of the `w:caption` child of the caption settings).
    ST_CaptionPos
);

impl ST_CaptionPos {
    /// Parse an `ST_CaptionPos` value.
    pub fn parse(s: &str) -> Result<Self, OOXMLPartError> {
        match s.trim() {
            "above" | "below" | "left" | "right" => Ok(Self(s.trim().into())),
            other => err!(other),
        }
    }
}

literal_type!(
    /// Horizontal alignment: `left`, `center`, `right`, `inside`, or `outside`.
    ST_XAlign
);

impl ST_XAlign {
    /// Parse an `ST_XAlign` value.
    pub fn parse(s: &str) -> Result<Self, OOXMLPartError> {
        match s.trim() {
            "left" | "center" | "right" | "inside" | "outside" => Ok(Self(s.trim().into())),
            _ => err!(s),
        }
    }
}
literal_type!(
    /// Vertical alignment: `inline`, `top`, `center`, `bottom`, `inside`, `outside`.
    ST_YAlign
);

impl ST_YAlign {
    /// Parse an `ST_YAlign` value.
    pub fn parse(s: &str) -> Result<Self, OOXMLPartError> {
        match s.trim() {
            "inline" | "top" | "center" | "bottom" | "inside" | "outside" => {
                Ok(Self(s.trim().into()))
            }
            _ => err!(s),
        }
    }
}
literal_type!(
    /// A calendar type such as `gregorian`, `hijri`, `korea`, or `none`.
    ST_CalendarType
);

impl ST_CalendarType {
    /// Parse an `ST_CalendarType` value.
    pub fn parse(s: &str) -> Result<Self, OOXMLPartError> {
        match s.trim() {
            "gregorian"
            | "gregorianUs"
            | "gregorianMeFrench"
            | "gregorianArabic"
            | "hijri"
            | "hebrew"
            | "taiwan"
            | "japan"
            | "thai"
            | "korea"
            | "saka"
            | "gregorianXlitEnglish"
            | "gregorianXlitFrench"
            | "none" => Ok(Self(s.trim().into())),
            _ => err!(s),
        }
    }
}
literal_type!(
    /// A conformance class: `strict` or `transitional`.
    ST_ConformanceClass
);

impl ST_ConformanceClass {
    /// Parse an `ST_ConformanceClass` value.
    pub fn parse(s: &str) -> Result<Self, OOXMLPartError> {
        match s.trim() {
            "strict" | "transitional" => Ok(Self(s.trim().into())),
            _ => err!(s),
        }
    }
}
literal_type!(
    /// A GUID in the form `{8-4-4-4-12 hex}`.
    ST_Guid
);

impl ST_Guid {
    /// Parse an `ST_Guid` value.
    pub fn parse(s: &str) -> Result<Self, OOXMLPartError> {
        let s = s.trim();
        if is_guid(s) {
            Ok(Self(s.into()))
        } else {
            err!(s)
        }
    }
}

fn is_guid(s: &str) -> bool {
    let Some(inner) = s.strip_prefix('{').and_then(|x| x.strip_suffix('}')) else {
        return false;
    };
    let segs: Vec<&str> = inner.split('-').collect();
    if segs.len() != 5 {
        return false;
    }
    const LENGTHS: [usize; 5] = [8, 4, 4, 4, 12];
    segs.iter()
        .zip(LENGTHS.iter())
        .all(|(seg, len)| seg.len() == *len && seg.chars().all(|c| c.is_ascii_hexdigit()))
}

/// `true` if `s` is one or more digits with at most one `.`, optionally preceded
/// by `-` or `+` when `allow_sign` is true.
fn is_number(s: &str, allow_sign: bool) -> bool {
    let rest = if allow_sign && (s.starts_with('-') || s.starts_with('+')) {
        &s[1..]
    } else if s.starts_with('-') || s.starts_with('+') {
        return false;
    } else {
        s
    };
    let mut seen_digit = false;
    let mut seen_dot = false;
    for c in rest.chars() {
        if c.is_ascii_digit() {
            seen_digit = true;
        } else if c == '.' && !seen_dot {
            seen_dot = true;
        } else {
            return false;
        }
    }
    seen_digit
}

fn is_measure(s: &str, allow_sign: bool) -> bool {
    for unit in ["mm", "cm", "in", "pt", "pc", "pi"] {
        if let Some(base) = s.strip_suffix(unit) {
            return is_number(base, allow_sign);
        }
    }
    false
}

#[cfg(test)]
mod tests {
    use super::*;

    macro_rules! check {
        ($ty:ident, $val:expr, $ok:expr) => {
            let r = <$ty>::parse($val);
            assert_eq!(r.is_ok(), $ok, "{:?} should be ok={:?}", $val, $ok);
            if $ok {
                let p = r.unwrap();
                // Numeric values round-trip in canonical form: a leading '+'
                // is dropped and bare signed zero collapses to "0". Compare
                // against the canonical literal, not the raw input, so that
                // values like GUIDs are not altered.
                let trimmed = $val.trim();
                let mut canonical = trimmed.to_string();
                if let Some(stripped) = trimmed.strip_prefix('+') {
                    canonical = stripped.to_string();
                }
                if canonical == "-0" {
                    canonical = "0".to_string();
                }
                assert_eq!(p.to_string(), canonical, "{:?} round-trips", $val);
            }
        };
    }

    #[test]
    fn decimals() {
        check!(ST_DecimalNumber, "42", true);
        check!(ST_DecimalNumber, "-7", true);
        check!(ST_DecimalNumber, "0", true);
        check!(ST_DecimalNumber, "-0", true);
        check!(ST_DecimalNumber, "+3", true);
        check!(ST_DecimalNumber, "", false);
        check!(ST_DecimalNumber, "12abc", false);
        check!(ST_DecimalNumber, "1.5", false);
        assert_eq!(
            ST_DecimalNumber::parse("-7").map(|v| v.as_i64()).unwrap(),
            -7
        );
    }

    #[test]
    fn unsigned() {
        check!(ST_UnsignedDecimalNumber, "42", true);
        check!(ST_UnsignedDecimalNumber, "0", true);
        check!(ST_UnsignedDecimalNumber, "-1", false);
        check!(ST_UnsignedDecimalNumber, "1.5", false);
        check!(ST_UnsignedDecimalNumber, "", false);
        assert_eq!(
            ST_UnsignedDecimalNumber::parse("9")
                .map(|v| v.as_u64())
                .unwrap(),
            9
        );
    }

    #[test]
    fn onoff() {
        assert!(ST_OnOff::parse("1").unwrap().as_bool());
        assert!(!ST_OnOff::parse("0").unwrap().as_bool());
        assert!(ST_OnOff::parse("true").unwrap().as_bool());
        assert!(ST_OnOff::parse("off").is_ok());
        assert!(ST_OnOff::parse("yes").is_err());
        assert_eq!(ST_OnOff::parse("1").unwrap().format(), "1");
        assert_eq!(ST_OnOff::parse("0").unwrap().format(), "0");
    }

    #[test]
    fn hexcolor() {
        check!(ST_HexColorRGB, "FF00FF", true);
        check!(ST_HexColorRGB, "aabbcc", true);
        check!(ST_HexColorRGB, "FFF", false);
        check!(ST_HexColorRGB, "0000000", false);
        check!(ST_HexColorRGB, "ZZ0000", false);

        let auto = ST_HexColor::parse("auto").unwrap();
        assert!(matches!(auto, ST_HexColor::Auto));
        assert!(auto.as_rgb().is_none());
        assert_eq!(auto.format(), "auto");

        let rgb = ST_HexColor::parse("FF00FF").unwrap();
        assert!(matches!(rgb, ST_HexColor::RGB(_)));
        assert_eq!(rgb.as_rgb().unwrap().format(), "FF00FF");

        assert!(ST_HexColor::parse("xyz").is_err());
        assert!(ST_HexColor::parse("").is_err());
        let from_rgb = ST_HexColor::from(ST_HexColorRGB::parse("00AAFF").expect("valid rgb"));
        assert_eq!(from_rgb.as_rgb().unwrap().format(), "00AAFF");
    }

    #[test]
    fn underline() {
        let u = ST_Underline::parse("dotDash").unwrap();
        assert!(matches!(u, ST_Underline::DotDash));
        assert_eq!(u.format(), "dotDash");
        assert_eq!(format!("{}", u), "dotDash");
        assert_eq!(String::from(u), "dotDash");

        // Representative members of the enum; each round-trips to its literal.
        for (v, expect) in [
            ("single", ST_Underline::Single),
            ("double", ST_Underline::Double),
            ("dottedHeavy", ST_Underline::DottedHeavy),
            ("dashLong", ST_Underline::DashLong),
            ("wave", ST_Underline::Wave),
            ("wavyDouble", ST_Underline::WavyDouble),
            ("none", ST_Underline::NoUnderline),
        ] {
            let got = ST_Underline::parse(v).unwrap();
            assert_eq!(got, expect, "{v}");
            assert_eq!(got.format(), v);
        }

        assert!(ST_Underline::parse("invalid").is_err());
        assert!(ST_Underline::parse("").is_err());
    }

    #[test]
    fn twips_measure() {
        // Plain numbers (unsigned).
        for v in ["0", "240", "7200", "100000"] {
            let m = ST_TwipsMeasure::parse(v).unwrap();
            assert_eq!(m.format(), v, "{v} round-trips");
        }
        // Universal measures.
        for v in ["3cm", "10.5pt", "1in", "2pc", "5pi"] {
            let m = ST_TwipsMeasure::parse(v).unwrap();
            assert_eq!(m.format(), v, "{v} round-trips");
        }
        // Rejected: negative number (not non-negative), signed number with only
        // a sign, unitless non-numeric.
        assert!(ST_TwipsMeasure::parse("-3").is_err());
        assert!(ST_TwipsMeasure::parse("+3").is_err());
        assert!(ST_TwipsMeasure::parse("xyz").is_err());
        assert!(ST_TwipsMeasure::parse("").is_err());
        // `twips()` constructor.
        assert_eq!(ST_TwipsMeasure::twips(240).format(), "240");
        // Display.
        assert_eq!(format!("{}", ST_TwipsMeasure::parse("1in").unwrap()), "1in");
    }

    #[test]
    fn signed_twips_measure() {
        // Signed integers.
        for v in ["0", "240", "-240", "-7200", "100000"] {
            let m = ST_SignedTwipsMeasure::parse(v).unwrap();
            assert_eq!(m.format(), v, "{v} round-trips");
        }
        // Universal measures (signed or not).
        for v in ["3cm", "-3cm", "10.5pt", "-1in", "2pc"] {
            let m = ST_SignedTwipsMeasure::parse(v).unwrap();
            assert_eq!(m.format(), v, "{v} round-trips");
        }
        // Rejected.
        assert!(ST_SignedTwipsMeasure::parse("xyz").is_err());
        assert!(ST_SignedTwipsMeasure::parse("").is_err());
        // `twips()` constructor.
        assert_eq!(ST_SignedTwipsMeasure::twips(-720).format(), "-720");
        // Display.
        assert_eq!(
            format!("{}", ST_SignedTwipsMeasure::parse("-1in").unwrap()),
            "-1in"
        );
    }

    #[test]
    fn hps_measure() {
        // Integer half-points.
        for v in ["0", "5", "50", "100000"] {
            let m = ST_HpsMeasure::parse(v).unwrap();
            assert_eq!(m.format(), v, "{v} round-trips");
        }
        // Universal measures.
        for v in ["2pt", "3cm"] {
            let m = ST_HpsMeasure::parse(v).unwrap();
            assert_eq!(m.format(), v, "{v} round-trips");
        }
        // Rejected: signed number, decimal without unit, non-numeric, empty.
        assert!(ST_HpsMeasure::parse("-3").is_err());
        assert!(ST_HpsMeasure::parse("10.5").is_err());
        assert!(ST_HpsMeasure::parse("xyz").is_err());
        assert!(ST_HpsMeasure::parse("").is_err());
        assert_eq!(ST_HpsMeasure::hps(21).format(), "21");
        assert_eq!(format!("{}", ST_HpsMeasure::parse("2pt").unwrap()), "2pt");
    }

    #[test]
    fn signed_hps_measure() {
        for v in ["0", "5", "-5", "-20"] {
            let m = ST_SignedHpsMeasure::parse(v).unwrap();
            assert_eq!(m.format(), v, "{v} round-trips");
        }
        for v in ["2pt", "-2pt"] {
            let m = ST_SignedHpsMeasure::parse(v).unwrap();
            assert_eq!(m.format(), v, "{v} round-trips");
        }
        assert!(ST_SignedHpsMeasure::parse("xyz").is_err());
        assert!(ST_SignedHpsMeasure::parse("").is_err());
        assert_eq!(ST_SignedHpsMeasure::hps(-20).format(), "-20");
    }

    #[test]
    fn highlight() {
        for (v, expect) in [
            ("black", ST_Highlight::Black),
            ("blue", ST_Highlight::Blue),
            ("cyan", ST_Highlight::Cyan),
            ("green", ST_Highlight::Green),
            ("magenta", ST_Highlight::Magenta),
            ("red", ST_Highlight::Red),
            ("yellow", ST_Highlight::Yellow),
            ("white", ST_Highlight::White),
            ("darkBlue", ST_Highlight::DarkBlue),
            ("darkCyan", ST_Highlight::DarkCyan),
            ("darkGreen", ST_Highlight::DarkGreen),
            ("darkMagenta", ST_Highlight::DarkMagenta),
            ("darkRed", ST_Highlight::DarkRed),
            ("darkYellow", ST_Highlight::DarkYellow),
            ("darkGray", ST_Highlight::DarkGray),
            ("lightGray", ST_Highlight::LightGray),
            ("none", ST_Highlight::None),
        ] {
            let got = ST_Highlight::parse(v).unwrap();
            assert_eq!(got, expect, "{v}");
            assert_eq!(got.format(), v, "{v} formats back");
        }
        assert!(ST_Highlight::parse("purple").is_err());
        assert!(ST_Highlight::parse("").is_err());
    }

    #[test]
    fn measurement_or_percent() {
        // Percentages.
        for v in ["5%", "25%", "10.5%", "100%"] {
            let m = ST_MeasurementOrPercent::parse(v).unwrap();
            assert_eq!(m.format(), v, "{v} round-trips");
        }
        // Universal measures (signed or not, as `s_ST_UniversalMeasure`).
        for v in ["5cm", "-3cm", "2in", "10.5pt", "3pc", "1pi"] {
            let m = ST_MeasurementOrPercent::parse(v).unwrap();
            assert_eq!(m.format(), v, "{v} round-trips");
        }
        // A bare integer is accepted: the transitional grammar defines
        // `w_ST_DecimalNumberOrPercent` as `xsd:integer | s_ST_Percentage`.
        for v in ["123", "5000", "0"] {
            let m = ST_MeasurementOrPercent::parse(v).unwrap();
            assert_eq!(m.format(), v, "{v} round-trips");
        }
        // Rejected: negative bare number (not a percentage), non-numeric, empty.
        assert!(ST_MeasurementOrPercent::parse("-1").is_err());
        assert!(ST_MeasurementOrPercent::parse("xyz").is_err());
        assert!(ST_MeasurementOrPercent::parse("").is_err());
        // Display.
        assert_eq!(
            format!("{}", ST_MeasurementOrPercent::parse("10%").unwrap()),
            "10%"
        );
    }

    #[test]
    fn tbl_width_type() {
        for (v, expect) in [
            ("nil", ST_TblWidthType::Nil),
            ("pct", ST_TblWidthType::Pct),
            ("dxa", ST_TblWidthType::Dxa),
            ("auto", ST_TblWidthType::Auto),
        ] {
            let got = ST_TblWidthType::parse(v).unwrap();
            assert_eq!(got, expect, "{v}");
            assert_eq!(got.format(), v);
        }
        assert!(ST_TblWidthType::parse("left").is_err());
        assert!(ST_TblWidthType::parse("").is_err());
    }

    #[test]
    fn jc_table() {
        for (v, expect) in [
            ("start", ST_JcTable::Start),
            ("center", ST_JcTable::Center),
            ("end", ST_JcTable::End),
        ] {
            let got = ST_JcTable::parse(v).unwrap();
            assert_eq!(got, expect, "{v}");
            assert_eq!(got.format(), v);
        }
        // The transitional schema additionally allows `left` and `right`.
        for v in ["left", "right"] {
            let got = ST_JcTable::parse(v).unwrap();
            assert_eq!(got.format(), v);
        }
        assert!(ST_JcTable::parse("both").is_err());
        assert!(ST_JcTable::parse("").is_err());
    }

    #[test]
    fn tbl_layout_type() {
        for (v, expect) in [
            ("fixed", ST_TblLayoutType::Fixed),
            ("autofit", ST_TblLayoutType::AutoFit),
        ] {
            let got = ST_TblLayoutType::parse(v).unwrap();
            assert_eq!(got, expect, "{v}");
            assert_eq!(got.format(), v);
        }
        assert!(ST_TblLayoutType::parse("flow").is_err());
        assert!(ST_TblLayoutType::parse("").is_err());
    }

    #[test]
    fn merge() {
        for (v, expect) in [
            ("restart", ST_Merge::Restart),
            ("continue", ST_Merge::Continue),
        ] {
            let got = ST_Merge::parse(v).unwrap();
            assert_eq!(got, expect, "{v}");
            assert_eq!(got.format(), v);
        }
        assert!(ST_Merge::parse("both").is_err());
        assert!(ST_Merge::parse("").is_err());
    }

    #[test]
    fn vertical_jc() {
        for (v, expect) in [
            ("top", ST_VerticalJc::Top),
            ("center", ST_VerticalJc::Center),
            ("both", ST_VerticalJc::Both),
            ("bottom", ST_VerticalJc::Bottom),
        ] {
            let got = ST_VerticalJc::parse(v).unwrap();
            assert_eq!(got, expect, "{v}");
            assert_eq!(got.format(), v);
        }
        assert!(ST_VerticalJc::parse("left").is_err());
        assert!(ST_VerticalJc::parse("").is_err());
    }

    #[test]
    fn text_direction() {
        for (v, expect) in [
            ("tb", ST_TextDirection::TopBottom),
            ("rl", ST_TextDirection::RightToLeft),
            ("lr", ST_TextDirection::LeftToRight),
            ("tbV", ST_TextDirection::TopBottomVertical),
            ("rlV", ST_TextDirection::RightToLeftVertical),
            ("lrV", ST_TextDirection::LeftToRightVertical),
        ] {
            let got = ST_TextDirection::parse(v).unwrap();
            assert_eq!(got, expect, "{v}");
            assert_eq!(got.format(), v);
        }
        assert!(ST_TextDirection::parse("vertical").is_err());
        assert!(ST_TextDirection::parse("").is_err());
    }

    #[test]
    fn jc() {
        for (v, expect) in [
            ("start", ST_Jc::Start),
            ("center", ST_Jc::Center),
            ("end", ST_Jc::End),
            ("both", ST_Jc::Both),
            ("mediumKashida", ST_Jc::MediumKashida),
            ("distribute", ST_Jc::Distribute),
            ("numTab", ST_Jc::NumTab),
            ("highKashida", ST_Jc::HighKashida),
            ("lowKashida", ST_Jc::LowKashida),
            ("thaiDistribute", ST_Jc::ThaiDistribute),
        ] {
            let got = ST_Jc::parse(v).unwrap();
            assert_eq!(got, expect, "{v}");
            assert_eq!(got.format(), v);
        }
        assert!(ST_Jc::parse("up").is_err());
        assert!(ST_Jc::parse("").is_err());
    }

    #[test]
    fn line_spacing_rule() {
        for (v, expect) in [
            ("auto", ST_LineSpacingRule::Auto),
            ("exact", ST_LineSpacingRule::Exact),
            ("atLeast", ST_LineSpacingRule::AtLeast),
        ] {
            let got = ST_LineSpacingRule::parse(v).unwrap();
            assert_eq!(got, expect, "{v}");
            assert_eq!(got.format(), v);
        }
        assert!(ST_LineSpacingRule::parse("big").is_err());
    }

    #[test]
    fn height_rule() {
        for (v, expect) in [
            ("auto", ST_HeightRule::Auto),
            ("exact", ST_HeightRule::Exact),
            ("atLeast", ST_HeightRule::AtLeast),
        ] {
            let got = ST_HeightRule::parse(v).unwrap();
            assert_eq!(got, expect, "{v}");
            assert_eq!(got.format(), v);
            assert_eq!(String::from(got), v);
        }
        assert!(ST_HeightRule::parse("fixed").is_err());
        assert!(ST_HeightRule::parse("ATLEAST").is_err());
        assert!(ST_HeightRule::parse("").is_err());
        assert_eq!(
            format!("{}", ST_HeightRule::parse("atLeast").unwrap()),
            "atLeast"
        );
    }

    #[test]
    fn xmlname() {
        check!(ST_XmlName, "Calibri", true);
        check!(ST_XmlName, "Arial-2", true);
        check!(ST_XmlName, "_hidden", true);
        check!(ST_XmlName, "2nd", false);
        check!(ST_XmlName, "", false);
        check!(ST_XmlName, "a.b.c", true);
    }

    #[test]
    fn measure() {
        check!(ST_UniversalMeasure, "25.4mm", true);
        check!(ST_UniversalMeasure, "-3in", true);
        check!(ST_UniversalMeasure, "12pt", true);
        check!(ST_UniversalMeasure, "1pc", true);
        check!(ST_UniversalMeasure, "2px", false);
        check!(ST_UniversalMeasure, "3", false);
        check!(ST_UniversalMeasure, "mm", false);
        check!(ST_PositiveUniversalMeasure, "3cm", true);
        check!(ST_PositiveUniversalMeasure, "-3cm", false);
        check!(ST_PositiveUniversalMeasure, "0.5pt", true);
    }

    #[test]
    fn percentage() {
        check!(ST_Percentage, "25%", true);
        check!(ST_Percentage, "10.5%", true);
        check!(ST_Percentage, "-5%", true);
        check!(ST_Percentage, "25", false);
        check!(ST_PositivePercentage, "5%", true);
        check!(ST_PositivePercentage, "10.5%", true);
        check!(ST_PositivePercentage, "-5%", false);
    }

    #[test]
    fn fixed_percentage() {
        check!(ST_FixedPercentage, "50%", true);
        check!(ST_FixedPercentage, "100%", true);
        check!(ST_FixedPercentage, "12%", true);
        check!(ST_FixedPercentage, "25.5%", true);
        check!(ST_FixedPercentage, "50", false);
        check!(ST_PositiveFixedPercentage, "50%", true);
        check!(ST_PositiveFixedPercentage, "100%", true);
        check!(ST_PositiveFixedPercentage, "0%", true);
        check!(ST_PositiveFixedPercentage, "10%", true);
        check!(ST_PositiveFixedPercentage, "25.25%", true);
        check!(ST_PositiveFixedPercentage, "-5%", false);
    }

    #[test]
    fn enums() {
        check!(ST_XAlign, "left", true);
        check!(ST_XAlign, "right", true);
        check!(ST_XAlign, "up", false);
        check!(ST_YAlign, "inline", true);
        check!(ST_YAlign, "bottom", true);
        check!(ST_YAlign, "up", false);
        check!(ST_VerticalAlignRun, "baseline", true);
        check!(ST_VerticalAlignRun, "superscript", true);
        check!(ST_VerticalAlignRun, "middle", false);
        check!(ST_CalendarType, "gregorian", true);
        check!(ST_CalendarType, "japan", true);
        check!(ST_CalendarType, "none", true);
        check!(ST_CalendarType, "unix", false);
        check!(ST_ConformanceClass, "strict", true);
        check!(ST_ConformanceClass, "transitional", true);
        check!(ST_ConformanceClass, "loose", false);
    }

    #[test]
    fn guid() {
        check!(ST_Guid, "{11111111-2222-3333-4444-555555555555}", true);
        check!(ST_Guid, "{00000000-0000-0000-0000-000000000000}", true);
        check!(ST_Guid, "11111111-2222-3333-4444-555555555555", false);
        check!(ST_Guid, "{1111111-2222-3333-4444-555555555555}", false);
    }

    #[test]
    fn lang() {
        check!(ST_Lang, "en-US", true);
        check!(ST_Lang, "ja-JP", true);
        check!(ST_Lang, "", false);
        check!(ST_Border, "none", true);
        check!(ST_Border, "single", true);
        check!(ST_Border, "dashed", true);
        check!(ST_Border, "thick", true);
        check!(ST_Border, "hearts", true);
        check!(ST_Border, "", false);
        check!(ST_Shd, "clear", true);
        check!(ST_Shd, "solid", true);
        check!(ST_Shd, "diagStripe", true);
        check!(ST_Shd, "pct50", true);
        check!(ST_Shd, "", false);
        assert_eq!(ST_Border::new("single").format(), "single");
        assert_eq!(ST_Shd::new("solid").format(), "solid");
    }

    #[test]
    fn page_orientation() {
        check!(ST_PageOrientation, "portrait", true);
        check!(ST_PageOrientation, "landscape", true);
        check!(ST_PageOrientation, "Portrait", false);
        check!(ST_PageOrientation, "wide", false);
        check!(ST_PageOrientation, "", false);
    }

    #[test]
    fn section_mark() {
        for (v, expect) in [
            ("nextPage", ST_SectionMark::NextPage),
            ("nextColumn", ST_SectionMark::NextColumn),
            ("continuous", ST_SectionMark::Continuous),
            ("evenPage", ST_SectionMark::EvenPage),
            ("oddPage", ST_SectionMark::OddPage),
        ] {
            let got = ST_SectionMark::parse(v).unwrap();
            assert_eq!(got, expect, "{v}");
            assert_eq!(got.format(), v);
        }
        assert!(ST_SectionMark::parse("nextPageX").is_err());
        assert!(ST_SectionMark::parse("").is_err());
    }

    #[test]
    fn doc_grid() {
        for (v, expect) in [
            ("default", ST_DocGrid::Default_),
            ("lines", ST_DocGrid::Lines),
            ("linesAndChars", ST_DocGrid::LinesAndChars),
            ("snapToChars", ST_DocGrid::SnapToChars),
        ] {
            let got = ST_DocGrid::parse(v).unwrap();
            assert_eq!(got, expect, "{v}");
            assert_eq!(got.format(), v);
        }
        assert!(ST_DocGrid::parse("gridless").is_err());
        assert!(ST_DocGrid::parse("").is_err());
    }

    #[test]
    fn line_number_restart() {
        for (v, expect) in [
            ("newPage", ST_LineNumberRestart::NewPage),
            ("newSection", ST_LineNumberRestart::NewSection),
            ("continuous", ST_LineNumberRestart::Continuous),
        ] {
            let got = ST_LineNumberRestart::parse(v).unwrap();
            assert_eq!(got, expect, "{v}");
            assert_eq!(got.format(), v);
        }
        assert!(ST_LineNumberRestart::parse("newChapter").is_err());
        assert!(ST_LineNumberRestart::parse("").is_err());
    }

    #[test]
    fn chapter_sep() {
        for (v, expect) in [
            ("hyphen", ST_ChapterSep::Hyphen),
            ("period", ST_ChapterSep::Period),
            ("colon", ST_ChapterSep::Colon),
            ("emDash", ST_ChapterSep::EmDash),
            ("enDash", ST_ChapterSep::EnDash),
        ] {
            let got = ST_ChapterSep::parse(v).unwrap();
            assert_eq!(got, expect, "{v}");
            assert_eq!(got.format(), v);
        }
        assert!(ST_ChapterSep::parse("dash").is_err());
        assert!(ST_ChapterSep::parse("").is_err());
    }

    #[test]
    fn page_border_zorder_display_offset() {
        for (v, expect) in [
            ("front", ST_PageBorderZOrder::Front),
            ("back", ST_PageBorderZOrder::Back),
        ] {
            let got = ST_PageBorderZOrder::parse(v).unwrap();
            assert_eq!(got, expect, "{v}");
            assert_eq!(got.format(), v);
        }
        assert!(ST_PageBorderZOrder::parse("center").is_err());

        for (v, expect) in [
            ("allPages", ST_PageBorderDisplay::AllPages),
            ("firstPage", ST_PageBorderDisplay::FirstPage),
            ("notFirstPage", ST_PageBorderDisplay::NotFirstPage),
        ] {
            let got = ST_PageBorderDisplay::parse(v).unwrap();
            assert_eq!(got, expect, "{v}");
            assert_eq!(got.format(), v);
        }
        assert!(ST_PageBorderDisplay::parse("everyPage").is_err());

        for (v, expect) in [
            ("page", ST_PageBorderOffset::Page),
            ("text", ST_PageBorderOffset::Text),
        ] {
            let got = ST_PageBorderOffset::parse(v).unwrap();
            assert_eq!(got, expect, "{v}");
            assert_eq!(got.format(), v);
        }
        assert!(ST_PageBorderOffset::parse("margin").is_err());
    }

    #[test]
    fn hdr_ftr() {
        for (v, expect) in [
            ("even", ST_HdrFtr::Even),
            ("default", ST_HdrFtr::Default_),
            ("first", ST_HdrFtr::First),
        ] {
            let got = ST_HdrFtr::parse(v).unwrap();
            assert_eq!(got, expect, "{v}");
            assert_eq!(got.format(), v);
        }
        assert!(ST_HdrFtr::parse("both").is_err());
    }

    #[test]
    fn number_format() {
        // `ST_NumberFormat` is a verbatim string (open set), so any non-empty
        // string round-trips.
        let fmt = ST_NumberFormat::new("upperRoman");
        assert_eq!(fmt.format(), "upperRoman");
        let via_new = ST_NumberFormat::new(ST_NumberFormat::UPPER_ROMAN);
        assert_eq!(via_new.format(), "upperRoman");
        assert_eq!(fmt, via_new);
        assert_eq!(String::from(ST_NumberFormat::new("decimal")), "decimal");
    }

    #[test]
    fn text_scale() {
        for (v, p) in [
            ("0%", 0),
            ("000%", 0),
            ("1%", 1),
            ("99%", 99),
            ("100%", 100),
            ("500%", 500),
            ("599%", 599),
            ("600%", 600),
        ] {
            let got = ST_TextScale::parse(v).unwrap();
            assert_eq!(got.as_percent(), p, "{v}");
            assert_eq!(got.format(), format!("{p}%"), "{v} round-trips");
        }
        for bad in ["601", "700%", "-1", "abc", "%", ""] {
            assert!(
                ST_TextScale::parse(bad).is_err(),
                "{bad:?} should be rejected"
            );
        }
        assert_eq!(ST_TextScale::percent(100).unwrap().as_percent(), 100);
        assert!(ST_TextScale::percent(601).is_err());
    }

    #[test]
    fn text_effect() {
        assert_eq!(
            ST_TextEffect::parse("sparkle").unwrap(),
            ST_TextEffect::Sparkle
        );
        assert_eq!(
            ST_TextEffect::parse("shimmer").unwrap(),
            ST_TextEffect::Shimmer
        );
        assert_eq!(ST_TextEffect::parse("none").unwrap(), ST_TextEffect::None);
        assert_eq!(ST_TextEffect::Sparkle.format(), "sparkle");
        assert!(ST_TextEffect::parse("wavy").is_err());
    }

    #[test]
    fn em() {
        assert_eq!(ST_Em::parse("dot").unwrap(), ST_Em::Dot);
        assert_eq!(ST_Em::parse("underDot").unwrap(), ST_Em::UnderDot);
        assert_eq!(ST_Em::Dot.format(), "dot");
        assert!(ST_Em::parse("underline").is_err());
    }

    #[test]
    fn hint() {
        assert_eq!(ST_Hint::parse("default").unwrap(), ST_Hint::Default);
        assert_eq!(ST_Hint::parse("eastAsia").unwrap(), ST_Hint::EastAsia);
        assert_eq!(ST_Hint::EastAsia.format(), "eastAsia");
        assert!(ST_Hint::parse("latin").is_err());
    }

    #[test]
    fn theme() {
        assert_eq!(ST_Theme::parse("majorAscii").unwrap(), ST_Theme::MajorAscii);
        assert_eq!(ST_Theme::parse("minorHAnsi").unwrap(), ST_Theme::MinorHAnsi);
        assert_eq!(ST_Theme::MajorAscii.format(), "majorAscii");
        assert!(ST_Theme::parse("majorTheme").is_err());
    }

    #[test]
    fn combine_brackets() {
        assert_eq!(
            ST_CombineBrackets::parse("round").unwrap(),
            ST_CombineBrackets::Round
        );
        assert_eq!(
            ST_CombineBrackets::parse("curly").unwrap(),
            ST_CombineBrackets::Curly
        );
        assert_eq!(ST_CombineBrackets::Round.format(), "round");
        assert!(ST_CombineBrackets::parse("paren").is_err());
    }

    #[test]
    fn view() {
        for (v, expect) in [
            ("none", ST_View::None),
            ("print", ST_View::Print),
            ("outline", ST_View::Outline),
            ("masterPages", ST_View::MasterPages),
            ("normal", ST_View::Normal),
            ("web", ST_View::Web),
        ] {
            let got = ST_View::parse(v).unwrap();
            assert_eq!(got, expect, "{v}");
            assert_eq!(got.format(), v);
        }
        assert!(ST_View::parse("draft").is_err());
        assert!(ST_View::parse("").is_err());
    }

    #[test]
    fn zoom() {
        for (v, expect) in [
            ("none", ST_Zoom::None),
            ("fullPage", ST_Zoom::FullPage),
            ("bestFit", ST_Zoom::BestFit),
            ("textFit", ST_Zoom::TextFit),
        ] {
            let got = ST_Zoom::parse(v).unwrap();
            assert_eq!(got, expect, "{v}");
            assert_eq!(got.format(), v);
        }
        assert!(ST_Zoom::parse("fit").is_err());
        assert!(ST_Zoom::parse("").is_err());
    }

    #[test]
    fn proof() {
        for (v, expect) in [("clean", ST_Proof::Clean), ("dirty", ST_Proof::Dirty)] {
            let got = ST_Proof::parse(v).unwrap();
            assert_eq!(got, expect, "{v}");
            assert_eq!(got.format(), v);
        }
        assert!(ST_Proof::parse("cleanish").is_err());
    }

    #[test]
    fn doc_protect() {
        for (v, expect) in [
            ("none", ST_DocProtect::None),
            ("readOnly", ST_DocProtect::ReadOnly),
            ("comments", ST_DocProtect::Comments),
            ("trackedChanges", ST_DocProtect::TrackedChanges),
            ("forms", ST_DocProtect::Forms),
        ] {
            let got = ST_DocProtect::parse(v).unwrap();
            assert_eq!(got, expect, "{v}");
            assert_eq!(got.format(), v);
        }
        assert!(ST_DocProtect::parse("encrypted").is_err());
        assert!(ST_DocProtect::parse("").is_err());
    }

    #[test]
    fn mail_merge_types() {
        for (v, expect) in [
            ("catalog", ST_MailMergeDocType::Catalog),
            ("envelopes", ST_MailMergeDocType::Envelopes),
            ("mailingLabels", ST_MailMergeDocType::MailingLabels),
            ("formLetters", ST_MailMergeDocType::FormLetters),
            ("email", ST_MailMergeDocType::Email),
            ("fax", ST_MailMergeDocType::Fax),
        ] {
            let got = ST_MailMergeDocType::parse(v).unwrap();
            assert_eq!(got, expect, "{v}");
            assert_eq!(got.format(), v);
        }
        assert!(ST_MailMergeDocType::parse("letter").is_err());

        for (v, expect) in [
            ("newDocument", ST_MailMergeDest::NewDocument),
            ("printer", ST_MailMergeDest::Printer),
            ("email", ST_MailMergeDest::Email),
            ("fax", ST_MailMergeDest::Fax),
        ] {
            let got = ST_MailMergeDest::parse(v).unwrap();
            assert_eq!(got, expect, "{v}");
            assert_eq!(got.format(), v);
        }
        assert!(ST_MailMergeDest::parse("screen").is_err());

        for (v, expect) in [
            ("null", ST_MailMergeOdsoFMDFieldType::Null),
            ("dbColumn", ST_MailMergeOdsoFMDFieldType::DbColumn),
        ] {
            let got = ST_MailMergeOdsoFMDFieldType::parse(v).unwrap();
            assert_eq!(got, expect, "{v}");
            assert_eq!(got.format(), v);
        }
        assert!(ST_MailMergeOdsoFMDFieldType::parse("column").is_err());

        for (v, expect) in [
            ("database", ST_MailMergeSourceType::Database),
            ("addressBook", ST_MailMergeSourceType::AddressBook),
            ("document1", ST_MailMergeSourceType::Document1),
            ("document2", ST_MailMergeSourceType::Document2),
            ("text", ST_MailMergeSourceType::Text),
            ("email", ST_MailMergeSourceType::Email),
            ("native", ST_MailMergeSourceType::Native),
            ("legacy", ST_MailMergeSourceType::Legacy),
            ("master", ST_MailMergeSourceType::Master),
        ] {
            let got = ST_MailMergeSourceType::parse(v).unwrap();
            assert_eq!(got, expect, "{v}");
            assert_eq!(got.format(), v);
        }
        assert!(ST_MailMergeSourceType::parse("spreadsheet").is_err());
    }

    #[test]
    fn target_screen_sz() {
        for (v, expect) in [
            ("544x376", ST_TargetScreenSz::Size544x376),
            ("640x480", ST_TargetScreenSz::Size640x480),
            ("720x512", ST_TargetScreenSz::Size720x512),
            ("800x600", ST_TargetScreenSz::Size800x600),
            ("1024x768", ST_TargetScreenSz::Size1024x768),
            ("1152x882", ST_TargetScreenSz::Size1152x882),
            ("1152x900", ST_TargetScreenSz::Size1152x900),
            ("1280x1024", ST_TargetScreenSz::Size1280x1024),
            ("1600x1200", ST_TargetScreenSz::Size1600x1200),
            ("1800x1440", ST_TargetScreenSz::Size1800x1440),
            ("1920x1200", ST_TargetScreenSz::Size1920x1200),
        ] {
            let got = ST_TargetScreenSz::parse(v).unwrap();
            assert_eq!(got, expect, "{v}");
            assert_eq!(got.format(), v);
        }
        assert!(ST_TargetScreenSz::parse("3840x2160").is_err());
        assert!(ST_TargetScreenSz::parse("").is_err());
    }

    #[test]
    fn character_spacing() {
        for (v, expect) in [
            ("doNotCompress", ST_CharacterSpacing::DoNotCompress),
            (
                "compressPunctuation",
                ST_CharacterSpacing::CompressPunctuation,
            ),
            (
                "compressPunctuationAndJapaneseKana",
                ST_CharacterSpacing::CompressPunctuationAndJapaneseKana,
            ),
        ] {
            let got = ST_CharacterSpacing::parse(v).unwrap();
            assert_eq!(got, expect, "{v}");
            assert_eq!(got.format(), v);
        }
        assert!(ST_CharacterSpacing::parse("compress").is_err());
    }

    #[test]
    fn wml_color_scheme_index() {
        for (v, expect) in [
            ("dark1", ST_WmlColorSchemeIndex::Dark1),
            ("light1", ST_WmlColorSchemeIndex::Light1),
            ("dark2", ST_WmlColorSchemeIndex::Dark2),
            ("light2", ST_WmlColorSchemeIndex::Light2),
            ("accent1", ST_WmlColorSchemeIndex::Accent1),
            ("accent2", ST_WmlColorSchemeIndex::Accent2),
            ("accent3", ST_WmlColorSchemeIndex::Accent3),
            ("accent4", ST_WmlColorSchemeIndex::Accent4),
            ("accent5", ST_WmlColorSchemeIndex::Accent5),
            ("accent6", ST_WmlColorSchemeIndex::Accent6),
            ("hyperlink", ST_WmlColorSchemeIndex::Hyperlink),
            (
                "followedHyperlink",
                ST_WmlColorSchemeIndex::FollowedHyperlink,
            ),
        ] {
            let got = ST_WmlColorSchemeIndex::parse(v).unwrap();
            assert_eq!(got, expect, "{v}");
            assert_eq!(got.format(), v);
        }
        assert!(ST_WmlColorSchemeIndex::parse("accent7").is_err());
    }

    #[test]
    fn style_sort() {
        for (v, expect) in [
            ("name", ST_StyleSort::Name),
            ("priority", ST_StyleSort::Priority),
            ("default", ST_StyleSort::Default),
            ("font", ST_StyleSort::Font),
            ("basedOn", ST_StyleSort::BasedOn),
            ("type", ST_StyleSort::Type),
        ] {
            let got = ST_StyleSort::parse(v).unwrap();
            assert_eq!(got, expect, "{v}");
            assert_eq!(got.format(), v);
        }
        // The transitional schema additionally allows `0000`–`0005`, which are
        // preserved as-is.
        for v in ["0000", "0001", "0002", "0003", "0004", "0005"] {
            let got = ST_StyleSort::parse(v).unwrap();
            assert_eq!(got, ST_StyleSort::Other(v.into()), "{v}");
            assert_eq!(got.format(), v);
        }
        assert!(ST_StyleSort::parse("0006").is_err());
        assert!(ST_StyleSort::parse("").is_err());
    }

    #[test]
    fn mail_merge_data_type() {
        let got = ST_MailMergeDataType::parse("native").unwrap();
        assert_eq!(got.format(), "native");
        assert_eq!(got, ST_MailMergeDataType::from("native".to_string()));
        let _ = ST_MailMergeDataType::from("native".to_owned());
        assert_eq!(String::from(got), "native");
    }

    #[test]
    fn caption_pos() {
        for (v, expect) in [
            ("above", "above"),
            ("below", "below"),
            ("left", "left"),
            ("right", "right"),
        ] {
            let got = ST_CaptionPos::parse(v).unwrap();
            assert_eq!(got.format(), expect);
            assert_eq!(got.to_string(), expect);
        }
        assert!(ST_CaptionPos::parse("center").is_err());
    }
}
