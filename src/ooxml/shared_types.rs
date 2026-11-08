//! Shared common simple types (ECMA-376 Part 1, 18.18.7 ST_*).
//!
//! These types are the common simple types defined in
//! `resources/rnc/ooxml/{strict,transitional}/shared-commonSimpleTypes.rnc`.
//! They appear as element and attribute values throughout the WordprocessingML,
//! SpreadsheetML, PresentationML, and DrawingML parts.
//!
//! Each type preserves its validated literal so that serialization returns the
//! exact value that was parsed. This mirrors the OPC [`W3CDTF`] type.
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
    /// A 5-byte Panose font identifier (ten hex digits).
    ST_Panose
);

impl ST_Panose {
    /// Parse an `ST_Panose` value (ten hex digits).
    pub fn parse(s: &str) -> Result<Self, OOXMLPartError> {
        let s = s.trim();
        if s.len() == 10 && s.chars().all(|c| c.is_ascii_hexdigit()) {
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
/// Each variant holds the canonical (lower-case) literal from the
/// specification. `None` in [`RunProperties::underline`] (roox::
/// wordprocessingml) means "no underline element at all"; a `w:u` element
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
    }
}
