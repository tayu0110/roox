//! A file-driven interop test suite.
//!
//! Each Office file placed in `resources/interop/` is a fixture: a package
//! produced by a trusted implementation of Office Open XML (LibreOffice). The
//! drivers in this directory discover the fixtures by file extension and run
//! the interop checks against each one, so the suite grows by adding fixture
//! files rather than by editing test code.

mod docx;
mod helpers;
mod opc;
mod pptx;
mod xlsx;
