//! Python bindings for `scripts/`: generated from the signatures in `port.rs` by rust-anything.
//! Regenerate with `rust-anything refresh` after changing them.

#![allow(clippy::too_many_arguments)]

use pyo3::prelude::*;

pub mod js;
pub mod port;
pub mod pyconv;
pub mod pynum;

#[allow(unused_imports)]
use pynum::Num;

fn error(message: String) -> PyErr {
    use pyo3::exceptions as e;
    /// `Err("Kind: text")` for a `Kind` the match below does not know: a built-in exception's name or
    /// `package.module.Class`, called with the text. None when it names no `Exception` subclass or the
    /// class cannot be made from the text alone (its constructor takes more arguments).
    fn named_error(kind: &str, text: &str) -> Option<PyErr> {
        Python::attach(|py| {
            // Each dotted part must be a Python identifier, by Python's own rules (`str.isidentifier`).
            let identifier = |part: &str| {
                pyo3::types::PyString::new(py, part)
                    .call_method0("isidentifier")
                    .and_then(|ok| ok.extract::<bool>())
                    .unwrap_or(false)
            };
            if !kind.split('.').all(identifier) {
                return None;
            }
            let (module, name) = kind.rsplit_once('.').unwrap_or(("builtins", kind));
            let class = py.import(module).ok()?.getattr(name).ok()?;
            let class = class.cast_into::<pyo3::types::PyType>().ok()?;
            if !class
                .is_subclass_of::<pyo3::exceptions::PyException>()
                .ok()?
            {
                return None;
            }
            let value = class.call1((text,)).ok()?;
            if !value.is_instance(&class).ok()? {
                return None;
            }
            Some(PyErr::from_value(value))
        })
    }
    let (kind, text) = message.split_once(": ").unwrap_or(("", message.as_str()));
    let text = text.to_string();
    match kind {
        "TypeError" => e::PyTypeError::new_err(text),
        "KeyError" => e::PyKeyError::new_err(text),
        "IndexError" => e::PyIndexError::new_err(text),
        "OverflowError" => e::PyOverflowError::new_err(text),
        "ZeroDivisionError" => e::PyZeroDivisionError::new_err(text),
        "AttributeError" => e::PyAttributeError::new_err(text),
        "RuntimeError" => e::PyRuntimeError::new_err(text),
        "NotImplementedError" => e::PyNotImplementedError::new_err(text),
        "LookupError" => e::PyLookupError::new_err(text),
        "ArithmeticError" => e::PyArithmeticError::new_err(text),
        "UnicodeError" => e::PyUnicodeError::new_err(text),
        "ValueError" => e::PyValueError::new_err(text),
        _ => named_error(kind, &text).unwrap_or_else(|| e::PyValueError::new_err(message)),
    }
}

fn is_canada_location_inner(loc_str: Option<String>) -> Result<bool, String> {
    let out = port::is_canada_location(loc_str)?;
    Ok(out)
}

/// `is_canada_location`.
#[pyfunction]
#[pyo3(name = "is_canada_location", signature = (loc_str))]
fn is_canada_location(loc_str: Option<String>) -> PyResult<bool> {
    is_canada_location_inner(loc_str).map_err(error)
}

fn clean_html_text_inner(raw_html: String) -> Result<String, String> {
    let out = port::clean_html_text(raw_html)?;
    Ok(out)
}

/// `clean_html_text`.
#[pyfunction]
#[pyo3(name = "clean_html_text", signature = (raw_html))]
fn clean_html_text(raw_html: String) -> PyResult<String> {
    clean_html_text_inner(raw_html).map_err(error)
}

fn parse_age_days_inner(age_str: Option<String>) -> Result<i64, String> {
    let out = port::parse_age_days(age_str)?;
    Ok(out)
}

/// `parse_age_days`.
#[pyfunction]
#[pyo3(name = "parse_age_days", signature = (age_str))]
fn parse_age_days(age_str: Option<String>) -> PyResult<i64> {
    parse_age_days_inner(age_str).map_err(error)
}

fn extract_tags_inner(role: String, track: String, company: String) -> Result<Vec<String>, String> {
    let out = port::extract_tags(role, track, company)?;
    Ok(out)
}

/// `extract_tags`.
#[pyfunction]
#[pyo3(name = "extract_tags", signature = (role, track, company))]
fn extract_tags(role: String, track: String, company: String) -> PyResult<Vec<String>> {
    extract_tags_inner(role, track, company).map_err(error)
}

fn estimate_compensation_inner(
    country: String,
    track: String,
    company: Option<String>,
    role: String,
) -> Result<String, String> {
    let out = port::estimate_compensation(country, track, company, role)?;
    Ok(out)
}

/// `estimate_compensation`.
#[pyfunction]
#[pyo3(name = "estimate_compensation", signature = (country, track, company, role))]
fn estimate_compensation(
    country: String,
    track: String,
    company: Option<String>,
    role: String,
) -> PyResult<String> {
    estimate_compensation_inner(country, track, company, role).map_err(error)
}

fn parse_simplify_readme_inner(
    readme: String,
    base_date_str: String,
) -> Result<Vec<serde_json::Value>, String> {
    let out = port::parse_simplify_readme(readme, base_date_str)?;
    Ok(out)
}

/// `parse_simplify_readme`.
#[pyfunction]
#[pyo3(name = "parse_simplify_readme", signature = (readme, base_date_str))]
fn parse_simplify_readme(
    py: Python<'_>,
    readme: String,
    base_date_str: String,
) -> PyResult<Py<PyAny>> {
    parse_simplify_readme_inner(readme, base_date_str)
        .map_err(error)
        .and_then(|v| crate::pyconv::ToPy::to_py(&v, py))
}

#[pymodule]
#[pyo3(name = "_native")]
fn native_module(m: &Bound<'_, PyModule>) -> PyResult<()> {
    m.add_function(wrap_pyfunction!(is_canada_location, m)?)?;
    m.add_function(wrap_pyfunction!(clean_html_text, m)?)?;
    m.add_function(wrap_pyfunction!(parse_age_days, m)?)?;
    m.add_function(wrap_pyfunction!(extract_tags, m)?)?;
    m.add_function(wrap_pyfunction!(estimate_compensation, m)?)?;
    m.add_function(wrap_pyfunction!(parse_simplify_readme, m)?)?;
    Ok(())
}
