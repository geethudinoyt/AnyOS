//! Small time helpers shared by every module that records timestamps.
//!
//! All user-visible IDs use local time (`YYYYMMDD-HHMMSS`) so filenames and
//! restore-point tags sort chronologically on the user's clock. Records store
//! UTC timestamps in RFC 3339 form.

use time::format_description::well_known::Rfc3339;
use time::macros::format_description;
use time::{OffsetDateTime, PrimitiveDateTime};

const STAMP: &[time::format_description::FormatItem<'_>] =
    format_description!("[year][month][day]-[hour][minute][second]");
const PRETTY_UTC: &[time::format_description::FormatItem<'_>] =
    format_description!("[year]-[month]-[day] [hour]:[minute]:[second] UTC");

/// Current UTC time as RFC 3339 (the format every JSON record uses).
pub fn utc_rfc3339() -> String {
    OffsetDateTime::now_utc()
        .format(&Rfc3339)
        .unwrap_or_else(|_| "1970-01-01T00:00:00Z".into())
}

/// Local clock in `YYYYMMDD-HHMMSS`, falling back to UTC when the platform
/// cannot determine the local offset.
pub fn local_stamp() -> String {
    OffsetDateTime::now_local()
        .unwrap_or_else(|_| OffsetDateTime::now_utc())
        .format(STAMP)
        .unwrap_or_default()
}

/// UTC clock in `YYYYMMDD-HHMMSS`, used for restore-point tags.
pub fn utc_stamp() -> String {
    OffsetDateTime::now_utc().format(STAMP).unwrap_or_default()
}

/// Parse a `YYYYMMDD-HHMMSS` UTC stamp into a friendly display string.
pub fn pretty_utc_stamp(stamp: &str) -> Option<String> {
    PrimitiveDateTime::parse(stamp, STAMP)
        .ok()
        .map(|dt| dt.assume_utc())
        .and_then(|dt| dt.format(PRETTY_UTC).ok())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stamps_have_expected_shape_and_parse_back() {
        let stamp = utc_stamp();
        assert_eq!(stamp.len(), 15, "unexpected stamp: {stamp}");
        assert_eq!(&stamp[8..9], "-");
        let pretty = pretty_utc_stamp(&stamp).expect("round trip");
        assert!(pretty.ends_with(" UTC"));
        assert_eq!(pretty.len(), "YYYY-MM-DD HH:MM:SS UTC".len());
        assert!(pretty_utc_stamp("not-a-stamp").is_none());
    }

    #[test]
    fn utc_rfc3339_is_parseable() {
        let now = utc_rfc3339();
        assert!(OffsetDateTime::parse(&now, &Rfc3339).is_ok(), "{now}");
    }
}
