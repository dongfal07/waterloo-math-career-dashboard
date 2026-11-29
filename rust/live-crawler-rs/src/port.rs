//! The Rust port of `scripts/` hot functions from `scripts/live_crawler.py`.

#![forbid(unsafe_code)]

use std::borrow::Cow;
use std::collections::HashSet;
use std::sync::LazyLock;

use regex::{Regex, RegexSet};
use serde_json::{Map, Value};

fn compile_regex(pat: &str) -> Regex {
    // INFALLIBLE: compile-time constant regex literal verified by unit tests.
    Regex::new(pat).expect("valid static regex")
}

fn compile_regex_set(pats: &[&str]) -> RegexSet {
    // INFALLIBLE: compile-time constant regex literals verified by unit tests.
    RegexSet::new(pats).expect("valid static regex set")
}

const CANADA_CITY_ASCII_PAT: &str = r"(?i-u)\b(?:Canada|Quebec|British Columbia|Alberta|Manitoba|Nova Scotia|Saskatchewan|Waterloo|Toronto|Ottawa|Montreal|Calgary|Edmonton|Markham|Mississauga|Kitchener|Oakville|Winnipeg|Halifax|Burnaby)\b";
const CANADA_CITY_UNICODE_PAT: &str = r"(?i)\b(?:Canada|Quebec|Québec|British Columbia|Alberta|Manitoba|Nova Scotia|Saskatchewan|Waterloo|Toronto|Ottawa|Montreal|Montréal|Calgary|Edmonton|Markham|Mississauga|Kitchener|Oakville|Winnipeg|Halifax|Burnaby)\b";
const CANADA_PROV_BODY: &str = r",[\s\x1c-\x1f]*(?:ON|BC|QC|AB|MB|NS|SK|NB|NL)\b(?:[\s\x1c-\x1f]*,[\s\x1c-\x1f]*Canada|[\s\x1c-\x1f]*\z|[\s\x1c-\x1f]*[;/|),])";
const NON_NA_BODY: &str = r"\b(?:UK|United Kingdom|London, UK|England|Germany|France|Singapore|Hong Kong|Tokyo|Japan|Australia|Sydney|Amsterdam|Netherlands|Dublin|Ireland|India|Zurich|Switzerland|Poland|Spain)\b";
const ACTUARY_BODY: &str = r"\b(?:Actuar\w*|Underwrit\w*|Insurance|Pension|Annuity|Risk Analytics|Risk Model\w*|Credit Risk|Market Risk|Enterprise Risk)\b";

static CANADA_CITY_ASCII_RE: LazyLock<Regex> =
    LazyLock::new(|| compile_regex(CANADA_CITY_ASCII_PAT));
static CANADA_CITY_UNI_RE: LazyLock<Regex> =
    LazyLock::new(|| compile_regex(CANADA_CITY_UNICODE_PAT));

static CANADA_PROV_ASCII_RE: LazyLock<Regex> =
    LazyLock::new(|| compile_regex(&format!("(?-u){CANADA_PROV_BODY}")));
static CANADA_PROV_UNI_RE: LazyLock<Regex> = LazyLock::new(|| compile_regex(CANADA_PROV_BODY));

static AMBIG_HEAD_ASCII_RE: LazyLock<Regex> =
    LazyLock::new(|| compile_regex(r"(?i-u)\b(?:Ontario|Vancouver)\b"));
static AMBIG_HEAD_UNI_RE: LazyLock<Regex> =
    LazyLock::new(|| compile_regex(r"(?i)\b(?:Ontario|Vancouver)\b"));

static AMBIG_SUFFIX_ASCII_RE: LazyLock<Regex> = LazyLock::new(|| {
    compile_regex(r"(?-u)\A[\s\x1c-\x1f]*,[\s\x1c-\x1f]*(?i-u:CA|WA|OR|OH|NY|ID)\b")
});
static AMBIG_SUFFIX_UNI_RE: LazyLock<Regex> =
    LazyLock::new(|| compile_regex(r"\A[\s\x1c-\x1f]*,[\s\x1c-\x1f]*(?i:CA|WA|OR|OH|NY|ID)\b"));

static NON_NA_ASCII_RE: LazyLock<Regex> =
    LazyLock::new(|| compile_regex(&format!("(?i-u){NON_NA_BODY}")));
static NON_NA_UNI_RE: LazyLock<Regex> =
    LazyLock::new(|| compile_regex(&format!("(?i){NON_NA_BODY}")));

static ACTUARY_ASCII_RE: LazyLock<Regex> =
    LazyLock::new(|| compile_regex(&format!("(?i-u){ACTUARY_BODY}")));
static ACTUARY_UNI_RE: LazyLock<Regex> =
    LazyLock::new(|| compile_regex(&format!("(?i){ACTUARY_BODY}")));

static BR_RE: LazyLock<Regex> = LazyLock::new(|| compile_regex(r"<br[\s\x1c-\x1f]*/?>"));
static SUMMARY_RE: LazyLock<Regex> = LazyLock::new(|| compile_regex(r"(?s)<summary>.*?</summary>"));
static UTM_RE: LazyLock<Regex> =
    LazyLock::new(|| compile_regex(r"[?&](?:utm_source|utm_medium|ref)=Simplify[^&]*"));

const TAG_LABELS: [&str; 14] = [
    "Quantitative Modeling",
    "Algorithmic Trading",
    "Risk Analytics",
    "Actuarial Science",
    "Machine Learning",
    "AI / LLM",
    "Data Science",
    "Statistical Analysis",
    "Python",
    "C++",
    "Backend Systems",
    "Full-Stack",
    "Cloud Infra",
    "Waterloo Co-op",
];

const TAG_BODIES: [&str; 14] = [
    r"\bquant\w*\b",
    r"\btrading\b",
    r"\brisk\b",
    r"\bactuar\w*\b",
    r"\b(?:machine learning|deep learning|ml)\b",
    r"\b(?:ai|llm|genai|agentic)\b",
    r"\bdata\b",
    r"\banalytics\b",
    r"\bpython\b",
    r"c\+\+",
    r"\bbackend\b",
    r"\bfull[- ]?stack\b",
    r"\bcloud\b",
    r"\bco-?op\b",
];

static TAG_SET_UNI: LazyLock<RegexSet> = LazyLock::new(|| {
    let pats: Vec<String> = TAG_BODIES.iter().map(|p| format!("(?i){p}")).collect();
    let refs: Vec<&str> = pats.iter().map(String::as_str).collect();
    compile_regex_set(&refs)
});

fn extract_tags_ascii_mask(text: &str) -> u16 {
    let bytes = text.as_bytes();
    let mut mask: u16 = 0;
    // Pattern 9: c++ (no word boundaries)
    if bytes
        .windows(3)
        .any(|w| (w[0] == b'c' || w[0] == b'C') && w[1] == b'+' && w[2] == b'+')
    {
        mask |= 1 << 9;
    }
    let mut i = 0usize;
    let mut prev_word: &[u8] = &[];
    let mut prev_end = 0usize;
    while i < bytes.len() {
        while i < bytes.len() && !(bytes[i].is_ascii_alphanumeric() || bytes[i] == b'_') {
            i += 1;
        }
        if i >= bytes.len() {
            break;
        }
        let start = i;
        while i < bytes.len() && (bytes[i].is_ascii_alphanumeric() || bytes[i] == b'_') {
            i += 1;
        }
        let word = &bytes[start..i];
        let sep = if prev_word.is_empty() {
            &[][..]
        } else {
            &bytes[prev_end..start]
        };

        if word.len() >= 5 && word[..5].eq_ignore_ascii_case(b"quant") {
            mask |= 1 << 0;
        } else if word.eq_ignore_ascii_case(b"trading") {
            mask |= 1 << 1;
        } else if word.eq_ignore_ascii_case(b"risk") {
            mask |= 1 << 2;
        } else if word.len() >= 6 && word[..6].eq_ignore_ascii_case(b"actuar") {
            mask |= 1 << 3;
        } else if word.eq_ignore_ascii_case(b"ml") {
            mask |= 1 << 4;
        } else if word.eq_ignore_ascii_case(b"ai")
            || word.eq_ignore_ascii_case(b"llm")
            || word.eq_ignore_ascii_case(b"genai")
            || word.eq_ignore_ascii_case(b"agentic")
        {
            mask |= 1 << 5;
        } else if word.eq_ignore_ascii_case(b"data") {
            mask |= 1 << 6;
        } else if word.eq_ignore_ascii_case(b"analytics") {
            mask |= 1 << 7;
        } else if word.eq_ignore_ascii_case(b"python") {
            mask |= 1 << 8;
        } else if word.eq_ignore_ascii_case(b"backend") {
            mask |= 1 << 10;
        } else if word.eq_ignore_ascii_case(b"fullstack") {
            mask |= 1 << 11;
        } else if word.eq_ignore_ascii_case(b"cloud") {
            mask |= 1 << 12;
        } else if word.eq_ignore_ascii_case(b"coop") {
            mask |= 1 << 13;
        }

        if sep == b" "
            && word.eq_ignore_ascii_case(b"learning")
            && (prev_word.eq_ignore_ascii_case(b"machine")
                || prev_word.eq_ignore_ascii_case(b"deep"))
        {
            mask |= 1 << 4;
        } else if (sep == b"-" || sep == b" ")
            && word.eq_ignore_ascii_case(b"stack")
            && prev_word.eq_ignore_ascii_case(b"full")
        {
            mask |= 1 << 11;
        } else if sep == b"-"
            && word.eq_ignore_ascii_case(b"op")
            && prev_word.eq_ignore_ascii_case(b"co")
        {
            mask |= 1 << 13;
        }

        prev_word = word;
        prev_end = i;
    }
    mask
}

const TIER1_QUANT: &[&str] = &[
    "citadel",
    "jane street",
    "two sigma",
    "hrt",
    "hudson river",
    "jump trading",
    "five rings",
    "de shaw",
    "d. e. shaw",
];

const TIER2_QUANT: &[&str] = &[
    "schonfeld",
    "balyasny",
    "point72",
    "millennium",
    "sig",
    "susquehanna",
    "optiver",
    "imc",
    "akuna",
    "arrowstreet",
    "tower research",
];

const BIG_TECH: &[&str] = &[
    "amazon",
    "google",
    "meta",
    "apple",
    "microsoft",
    "nvidia",
    "stripe",
    "databricks",
    "openai",
    "anthropic",
    "roku",
    "roblox",
    "shopify",
];

const ND_ZEROS: [u32; 68] = [
    0x30, 0x660, 0x6F0, 0x7C0, 0x966, 0x9E6, 0xA66, 0xAE6, 0xB66, 0xBE6, 0xC66, 0xCE6, 0xD66,
    0xDE6, 0xE50, 0xED0, 0xF20, 0x1040, 0x1090, 0x17E0, 0x1810, 0x1946, 0x19D0, 0x1A80, 0x1A90,
    0x1B50, 0x1BB0, 0x1C40, 0x1C50, 0xA620, 0xA8D0, 0xA900, 0xA9D0, 0xA9F0, 0xAA50, 0xABF0, 0xFF10,
    0x104A0, 0x10D30, 0x11066, 0x110F0, 0x11136, 0x111D0, 0x112F0, 0x11450, 0x114D0, 0x11650,
    0x116C0, 0x11730, 0x118E0, 0x11950, 0x11C50, 0x11D50, 0x11DA0, 0x11F50, 0x16A60, 0x16AC0,
    0x16B50, 0x1D7CE, 0x1D7D8, 0x1D7E2, 0x1D7EC, 0x1D7F6, 0x1E140, 0x1E2F0, 0x1E4F0, 0x1E950,
    0x1FBF0,
];

#[inline]
fn is_py_space(c: char) -> bool {
    c.is_whitespace() || matches!(c, '\u{001c}'..='\u{001f}')
}

#[inline]
fn py_strip(s: &str) -> &str {
    s.trim_matches(is_py_space)
}

#[inline]
fn unicode_nd_digit(c: char) -> Option<u32> {
    if c.is_ascii_digit() {
        return Some(c as u32 - '0' as u32);
    }
    let cp = c as u32;
    if cp < 0x660 {
        return None;
    }
    let idx = ND_ZEROS.partition_point(|&z| z <= cp);
    if idx == 0 {
        return None;
    }
    let base = ND_ZEROS[idx - 1];
    (cp < base + 10).then_some(cp - base)
}

fn strip_html_tags(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut rest = s;
    while let Some(lt) = rest.find('<') {
        out.push_str(&rest[..lt]);
        let after_lt = &rest[lt + 1..];
        match after_lt.find('>') {
            Some(0) => {
                out.push_str("<>");
                rest = &after_lt[1..];
            }
            Some(gt) => rest = &after_lt[gt + 1..],
            None => {
                out.push_str(&rest[lt..]);
                return out;
            }
        }
    }
    out.push_str(rest);
    out
}

fn collapse_py_whitespace(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut in_space = false;
    for c in s.chars() {
        if is_py_space(c) {
            if !out.is_empty() {
                in_space = true;
            }
        } else {
            if in_space {
                out.push(' ');
                in_space = false;
            }
            out.push(c);
        }
    }
    out
}

fn is_canada_location_ref(loc_str: Option<&str>) -> bool {
    let s = py_strip(loc_str.unwrap_or(""));
    if s.is_empty() {
        return false;
    }
    if s.is_ascii() {
        if CANADA_CITY_ASCII_RE.is_match(s) || CANADA_PROV_ASCII_RE.is_match(s) {
            return true;
        }
        return AMBIG_HEAD_ASCII_RE
            .find_iter(s)
            .any(|m| !AMBIG_SUFFIX_ASCII_RE.is_match(&s[m.end()..]));
    }
    if CANADA_CITY_UNI_RE.is_match(s) || CANADA_PROV_UNI_RE.is_match(s) {
        return true;
    }
    AMBIG_HEAD_UNI_RE
        .find_iter(s)
        .any(|m| !AMBIG_SUFFIX_UNI_RE.is_match(&s[m.end()..]))
}

fn clean_html_text_ref(raw_html: &str) -> String {
    let stripped: Cow<'_, str> = if raw_html.contains('<') {
        let s1 = if raw_html.contains("<br") {
            BR_RE.replace_all(raw_html, ", ")
        } else {
            Cow::Borrowed(raw_html)
        };
        let s2: Cow<'_, str> = if s1.contains("<summary>") {
            Cow::Owned(SUMMARY_RE.replace_all(&s1, "").into_owned())
        } else {
            s1
        };
        if s2.contains('<') {
            Cow::Owned(strip_html_tags(&s2))
        } else {
            s2
        }
    } else {
        Cow::Borrowed(raw_html)
    };
    let unescaped = if stripped.contains('&') {
        html_escape::decode_html_entities(&stripped)
    } else {
        stripped
    };
    collapse_py_whitespace(&unescaped)
}

fn parse_nd_i64(digits: &str) -> Result<i64, String> {
    let mut acc: i64 = 0;
    for c in digits.chars() {
        let d = i64::from(
            unicode_nd_digit(c).ok_or_else(|| "ValueError: invalid decimal digit".to_string())?,
        );
        acc = acc
            .checked_mul(10)
            .and_then(|v| v.checked_add(d))
            .ok_or_else(|| "OverflowError: integer overflow".to_string())?;
    }
    Ok(acc)
}

fn parse_age_days_ref(age_str: Option<&str>) -> Result<i64, String> {
    let stripped = py_strip(age_str.unwrap_or(""));
    let lower = if stripped.is_ascii() {
        stripped.to_ascii_lowercase()
    } else {
        stripped.to_lowercase()
    };
    let mut chars = lower.char_indices().peekable();
    let mut digit_end = 0usize;
    let mut has_digit = false;
    while let Some(&(idx, c)) = chars.peek() {
        if unicode_nd_digit(c).is_some() {
            has_digit = true;
            digit_end = idx + c.len_utf8();
            chars.next();
        } else {
            break;
        }
    }
    if !has_digit {
        return Ok(999);
    }
    let digits_str = &lower[..digit_end];
    let mut rem_start = digit_end;
    while let Some(&(idx, c)) = chars.peek() {
        if is_py_space(c) {
            rem_start = idx + c.len_utf8();
            chars.next();
        } else {
            break;
        }
    }
    let rem = &lower[rem_start..];
    if rem == "d" {
        parse_nd_i64(digits_str)
    } else if rem.starts_with('h') {
        Ok(0)
    } else if rem.starts_with("mo") {
        let n = parse_nd_i64(digits_str)?;
        n.checked_mul(30)
            .ok_or_else(|| "OverflowError: integer overflow in parse_age_days".to_string())
    } else {
        Ok(999)
    }
}

fn extract_tags_ref(role: &str, track: &str, company: &str) -> Vec<String> {
    let mut text = String::with_capacity(role.len() + 1 + company.len());
    text.push_str(role);
    text.push(' ');
    text.push_str(company);

    let mut tags: Vec<String> = Vec::with_capacity(4);
    if text.is_ascii() {
        let mask = extract_tags_ascii_mask(&text);
        for (idx, &label) in TAG_LABELS.iter().enumerate() {
            if (mask & (1u16 << idx)) != 0 {
                tags.push(label.to_string());
                if tags.len() >= 4 {
                    break;
                }
            }
        }
    } else {
        for idx in TAG_SET_UNI.matches(&text) {
            tags.push(TAG_LABELS[idx].to_string());
            if tags.len() >= 4 {
                break;
            }
        }
    }

    let defaults: &[&str] = match track {
        "quant" => &[
            "Python",
            "Probability & Stats",
            "Stochastic Modeling",
            "C++",
        ],
        "data_ai" => &["Python", "SQL", "Machine Learning", "Statistics"],
        "software" => &["Algorithms", "Python / C++", "Distributed Systems", "Git"],
        "actuary" => &[
            "SOA Exam P/FM",
            "Risk Modeling",
            "Excel / R",
            "Financial Math",
        ],
        _ => &["Mathematics", "Problem Solving"],
    };

    for &d in defaults {
        if tags.len() >= 4 {
            break;
        }
        if !tags.iter().any(|t| t == d) {
            tags.push(d.to_string());
        }
    }
    tags.truncate(4);
    tags
}

fn estimate_compensation_ref(country: &str, track: &str, company: Option<&str>) -> &'static str {
    let raw = company.unwrap_or("");
    let comp_lower = if raw.is_ascii() {
        raw.to_ascii_lowercase()
    } else {
        raw.to_lowercase()
    };
    if TIER1_QUANT.iter().any(|k| comp_lower.contains(k)) {
        return "$85 ~ $110 / hr USD";
    }
    if TIER2_QUANT.iter().any(|k| comp_lower.contains(k)) {
        return "$70 ~ $95 / hr USD";
    }
    if BIG_TECH.iter().any(|k| comp_lower.contains(k)) {
        return if country == "CA" {
            "$45 ~ $65 / hr CAD"
        } else {
            "$50 ~ $68 / hr USD"
        };
    }
    if country == "CA" {
        match track {
            "quant" => "$30 ~ $45 / hr CAD (Co-op)",
            "data_ai" => "$27 ~ $38 / hr CAD (Co-op)",
            "actuary" => "$25 ~ $34 / hr CAD (Co-op)",
            _ => "$28 ~ $42 / hr CAD (Co-op)",
        }
    } else {
        match track {
            "quant" => "$55 ~ $85 / hr USD",
            "data_ai" => "$38 ~ $55 / hr USD",
            "actuary" => "$30 ~ $45 / hr USD",
            _ => "$40 ~ $60 / hr USD",
        }
    }
}

#[inline]
fn next_td(s: &str) -> Option<(&str, &str)> {
    let start = s.find("<td")?;
    let after_td = &s[start + 3..];
    let gt = after_td.find('>')?;
    let content = &after_td[gt + 1..];
    let close = content.find("</td>")?;
    Some((&content[..close], &content[close + 5..]))
}

#[inline]
fn find_href(mut s: &str) -> Option<&str> {
    while let Some(pos) = s.find("href=\"") {
        let after = &s[pos + 6..];
        let end = after.find('"')?;
        if end > 0 {
            return Some(&after[..end]);
        }
        s = &after[1..];
    }
    None
}

fn is_leap_year(year: i32) -> bool {
    (year % 4 == 0 && year % 100 != 0) || (year % 400 == 0)
}

fn days_in_month(year: i32, month: u32) -> u32 {
    match month {
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
        4 | 6 | 9 | 11 => 30,
        2 if is_leap_year(year) => 29,
        2 => 28,
        _ => 0,
    }
}

fn days_from_civil(y: i32, m: u32, d: u32) -> i64 {
    let y = i64::from(y) - i64::from(m <= 2);
    let era = y.div_euclid(400);
    let yoe = y.rem_euclid(400);
    let m = i64::from(m);
    let doy = (153 * (m + if m > 2 { -3 } else { 9 }) + 2) / 5 + i64::from(d) - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146_097 + doe - 719_468
}

fn civil_from_days(z: i64) -> Result<(i32, u32, u32), String> {
    let z = z + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146_096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = mp + if mp < 10 { 3 } else { -9 };
    let y = y + i64::from(m <= 2);
    if !(1..=9999).contains(&y) {
        return Err("OverflowError: date value out of range".to_string());
    }
    Ok((y as i32, m as u32, d as u32))
}

fn format_iso_date(days: i64) -> Result<String, String> {
    let (y, m, d) = civil_from_days(days)?;
    Ok(format!("{y:04}-{m:02}-{d:02}"))
}

fn parse_py_ymd(s: &str) -> Result<i64, String> {
    let err = || format!("ValueError: time data '{s}' does not match format '%Y-%m-%d'");
    let mut parts = s.split('-');
    let (Some(ys), Some(ms), Some(ds), None) =
        (parts.next(), parts.next(), parts.next(), parts.next())
    else {
        return Err(err());
    };
    let parse_part = |part: &str, min_len: usize, max_len: usize| -> Option<u32> {
        let mut count = 0usize;
        let mut val = 0u32;
        for c in part.chars() {
            count += 1;
            if count > max_len {
                return None;
            }
            val = val * 10 + unicode_nd_digit(c)?;
        }
        (count >= min_len).then_some(val)
    };
    let year = parse_part(ys, 4, 4).ok_or_else(err)? as i32;
    let month = parse_part(ms, 1, 2).ok_or_else(err)?;
    let day = parse_part(ds, 1, 2).ok_or_else(err)?;
    if !(1..=9999).contains(&year)
        || !(1..=12).contains(&month)
        || day == 0
        || day > days_in_month(year, month)
    {
        return Err(err());
    }
    Ok(days_from_civil(year, month, day))
}

/// Port of `is_canada_location` (`scripts/live_crawler.py:68`).
pub fn is_canada_location(loc_str: Option<String>) -> Result<bool, String> {
    Ok(is_canada_location_ref(loc_str.as_deref()))
}

/// Port of `clean_html_text` (`scripts/live_crawler.py:82`).
pub fn clean_html_text(raw_html: String) -> Result<String, String> {
    Ok(clean_html_text_ref(&raw_html))
}

/// Port of `parse_age_days` (`scripts/live_crawler.py:91`).
pub fn parse_age_days(age_str: Option<String>) -> Result<i64, String> {
    parse_age_days_ref(age_str.as_deref())
}

/// Port of `extract_tags` (`scripts/live_crawler.py:106`).
pub fn extract_tags(role: String, track: String, company: String) -> Result<Vec<String>, String> {
    Ok(extract_tags_ref(&role, &track, &company))
}

/// Port of `estimate_compensation` (`scripts/live_crawler.py:144`).
pub fn estimate_compensation(
    country: String,
    track: String,
    company: Option<String>,
    role: String,
) -> Result<String, String> {
    let _ = &role;
    Ok(estimate_compensation_ref(&country, &track, company.as_deref()).to_string())
}

/// Port of `parse_simplify_readme` (`scripts/live_crawler.py:216`).
pub fn parse_simplify_readme(readme: String, base_date_str: String) -> Result<Vec<Value>, String> {
    let base_days = parse_py_ymd(&base_date_str)?;

    const SECTIONS: [(&str, &str); 3] = [
        ("quant", "Quantitative Finance Internship Roles"),
        (
            "data_ai",
            "Data Science, AI & Machine Learning Internship Roles",
        ),
        ("software", "Software Engineering Internship Roles"),
    ];

    let mut collected: Vec<Value> = Vec::new();
    let mut seen_keys: HashSet<(String, String, &'static str)> = HashSet::new();

    for (base_track, header) in SECTIONS {
        let Some(start) = readme.find(header) else {
            continue;
        };
        let after_header = start + header.len();
        let chunk = match readme[after_header..].find("\n## ") {
            Some(rel_end) => &readme[start..after_header + rel_end],
            None => &readme[start..],
        };

        let mut last_company = String::new();
        let mut pos = 0usize;
        while let Some(rel_open) = chunk[pos..].find("<tr>") {
            let row_start = pos + rel_open + 4;
            let Some(rel_close) = chunk[row_start..].find("</tr>") else {
                break;
            };
            let row = &chunk[row_start..row_start + rel_close];
            pos = row_start + rel_close + 5;

            let Some((comp_raw, r1)) = next_td(row) else {
                continue;
            };
            let Some((role_raw, r2)) = next_td(r1) else {
                continue;
            };
            let Some((loc_raw, r3)) = next_td(r2) else {
                continue;
            };
            let Some((link_raw, r4)) = next_td(r3) else {
                continue;
            };
            let Some((age_raw, _)) = next_td(r4) else {
                continue;
            };

            if link_raw.contains('\u{1F512}')
                || role_raw.contains('\u{1F6C2}')
                || role_raw.contains("\u{1F1FA}\u{1F1F8}")
                || role_raw.contains('\u{1F393}')
            {
                continue;
            }

            let comp_clean = clean_html_text_ref(comp_raw);
            let comp_no_fire = if comp_clean.contains('\u{1F525}') {
                Cow::Owned(comp_clean.replace('\u{1F525}', ""))
            } else {
                Cow::Borrowed(comp_clean.as_str())
            };
            let comp_trimmed = py_strip(&comp_no_fire);
            let comp = if (comp_trimmed == "\u{21B3}" || comp_trimmed.is_empty())
                && !last_company.is_empty()
            {
                last_company.clone()
            } else {
                last_company = comp_trimmed.to_string();
                last_company.clone()
            };

            let role_clean = clean_html_text_ref(role_raw);
            let role = if role_clean.contains('\u{1F525}') {
                py_strip(&role_clean.replace('\u{1F525}', "")).to_string()
            } else {
                py_strip(&role_clean).to_string()
            };
            let loc = clean_html_text_ref(loc_raw);
            let age_str = clean_html_text_ref(age_raw);
            let age_days = parse_age_days_ref(Some(&age_str))?;

            let non_na = if loc.is_ascii() {
                NON_NA_ASCII_RE.is_match(&loc)
            } else {
                NON_NA_UNI_RE.is_match(&loc)
            };
            if non_na || age_days > 45 {
                continue;
            }

            let Some(raw_url) = find_href(link_raw) else {
                continue;
            };
            let unescaped_url = if raw_url.contains('&') {
                html_escape::decode_html_entities(raw_url)
            } else {
                Cow::Borrowed(raw_url)
            };
            let url = if unescaped_url.contains("=Simplify") {
                UTM_RE.replace_all(&unescaped_url, "").into_owned()
            } else {
                unescaped_url.into_owned()
            };

            let country: &'static str = if is_canada_location_ref(Some(&loc)) {
                "CA"
            } else {
                "US"
            };
            let is_actuary = if role.is_ascii() {
                ACTUARY_ASCII_RE.is_match(&role)
            } else {
                ACTUARY_UNI_RE.is_match(&role)
            };
            let track: &'static str = if is_actuary { "actuary" } else { base_track };

            let dedup_key = (
                if comp.is_ascii() {
                    comp.to_ascii_lowercase()
                } else {
                    comp.to_lowercase()
                },
                if role.is_ascii() {
                    role.to_ascii_lowercase()
                } else {
                    role.to_lowercase()
                },
                country,
            );
            if !seen_keys.insert(dedup_key) {
                continue;
            }

            let posted_days = base_days - age_days.min(45);
            let deadline_days = (base_days + 7).max(posted_days + 35);
            let posted_iso = format_iso_date(posted_days)?;
            let deadline_iso = format_iso_date(deadline_days)?;

            let loc_display = if loc.chars().count() <= 48 {
                loc
            } else {
                let prefix: String = loc.chars().take(45).collect();
                format!("{} 외", prefix.trim_end_matches([',', ' ']))
            };

            let visa_label = if country == "CA" {
                "Co-op Work Permit 지원 가능"
            } else {
                "J-1 / F-1 비자 스폰서십 가능"
            };
            let track_kor = match track {
                "quant" => "퀀트 금융·트레이딩·리스크",
                "data_ai" => "데이터 사이언스·AI·머신러닝",
                "software" => "소프트웨어 엔지니어링",
                "actuary" => "보험계리·리스크 모델링",
                _ => "수학/테크 인턴십",
            };
            let summary = format!(
                "[실시간 수집 · {age_str} 전 등록] {comp}의 {track_kor} 학부 인턴십/코옵 포지션 ({loc_display})."
            );
            let hourly_rate = estimate_compensation_ref(country, track, Some(&comp));
            let tags: Vec<Value> = extract_tags_ref(&role, track, &comp)
                .into_iter()
                .map(Value::String)
                .collect();

            let mut obj = Map::with_capacity(16);
            obj.insert("company".into(), Value::String(comp));
            obj.insert("title".into(), Value::String(role));
            obj.insert("location".into(), Value::String(loc_display));
            obj.insert("country".into(), Value::String(country.into()));
            obj.insert("track".into(), Value::String(track.into()));
            obj.insert(
                "target_level".into(),
                Value::String("Undergrad (Co-op / Summer Intern)".into()),
            );
            obj.insert("hourly_rate".into(), Value::String(hourly_rate.into()));
            obj.insert("visa_sponsorship".into(), Value::String(visa_label.into()));
            obj.insert(
                "source".into(),
                Value::String(format!("SimplifyJobs Live ({age_str} ago)")),
            );
            obj.insert("url".into(), Value::String(url));
            obj.insert("posted_date".into(), Value::String(posted_iso));
            obj.insert("age_days".into(), Value::from(age_days));
            obj.insert("age_label".into(), Value::String(age_str));
            obj.insert("deadline".into(), Value::String(deadline_iso));
            obj.insert("tags".into(), Value::Array(tags));
            obj.insert("summary".into(), Value::String(summary));
            collected.push(Value::Object(obj));
        }
    }

    Ok(collected)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn canada_location_disambiguation() {
        assert_eq!(
            is_canada_location(Some("Toronto, ON, Canada".into())),
            Ok(true)
        );
        assert_eq!(is_canada_location(Some("Markham, ON".into())), Ok(true));
        assert_eq!(is_canada_location(Some("Vancouver, BC".into())), Ok(true));
        assert_eq!(is_canada_location(Some("Montréal".into())), Ok(true));
        assert_eq!(is_canada_location(Some("Ontario, CA".into())), Ok(false));
        assert_eq!(is_canada_location(Some("Vancouver, WA".into())), Ok(false));
        assert_eq!(is_canada_location(Some("on-site".into())), Ok(false));
        assert_eq!(is_canada_location(None), Ok(false));
    }

    #[test]
    fn clean_html_entities_and_tags() {
        assert_eq!(
            clean_html_text(
                "<details><summary>2 locations</summary>Toronto, ON<br/>NYC &amp; SF</details>"
                    .into()
            ),
            Ok("Toronto, ON, NYC & SF".into())
        );
        assert_eq!(
            clean_html_text("a <> <b<c> <unclosed".into()),
            Ok("a <> <unclosed".into())
        );
    }

    #[test]
    fn parse_age_variants() {
        assert_eq!(parse_age_days(Some("0d".into())), Ok(0));
        assert_eq!(parse_age_days(Some("14 d".into())), Ok(14));
        assert_eq!(parse_age_days(Some("5h".into())), Ok(0));
        assert_eq!(parse_age_days(Some("2mo".into())), Ok(60));
        assert_eq!(parse_age_days(Some("١d".into())), Ok(1));
        assert_eq!(parse_age_days(Some("new".into())), Ok(999));
        assert_eq!(parse_age_days(None), Ok(999));
    }

    #[test]
    fn extract_tags_word_boundaries() {
        let tags = extract_tags(
            "GCAN Field Operations Analyst Intern".into(),
            "data_ai".into(),
            "W.W. Grainger".into(),
        )
        .unwrap();
        assert_eq!(
            tags,
            vec!["Python", "SQL", "Machine Learning", "Statistics"]
        );

        let quant = extract_tags(
            "AI Quant Summer Analyst Intern".into(),
            "quant".into(),
            "StepStone Group".into(),
        )
        .unwrap();
        assert_eq!(
            quant,
            vec![
                "Quantitative Modeling",
                "AI / LLM",
                "Python",
                "Probability & Stats"
            ]
        );
    }

    #[test]
    fn parse_readme_end_to_end() {
        let md = "## Quantitative Finance Internship Roles\n\
            <tr><td>🔥 Citadel</td><td>Quant Intern</td><td>Toronto, ON</td>\
            <td><a href=\"https://a.com?x=1&amp;utm_source=Simplify\">Go</a></td><td>2d</td></tr>\n\
            <tr><td>↳</td><td>Actuary Risk Intern</td><td>NYC</td>\
            <td><a href=\"https://b.com?ref=Simplify\">Go</a></td><td>1mo</td></tr>";
        let out = parse_simplify_readme(md.into(), "2026-11-29".into()).unwrap();
        assert_eq!(out.len(), 2);
        assert_eq!(out[0]["company"], "Citadel");
        assert_eq!(out[0]["country"], "CA");
        assert_eq!(out[0]["url"], "https://a.com?x=1");
        assert_eq!(out[0]["hourly_rate"], "$85 ~ $110 / hr USD");
        assert_eq!(out[1]["company"], "Citadel");
        assert_eq!(out[1]["track"], "actuary");
        assert_eq!(out[1]["posted_date"], "2026-10-30");
        assert_eq!(out[1]["deadline"], "2026-12-06");
        assert!(parse_simplify_readme(md.into(), "2025-02-29".into()).is_err());
    }
}
