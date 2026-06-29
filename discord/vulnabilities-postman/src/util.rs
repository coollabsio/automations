use time::{
    Date, OffsetDateTime, Time,
    format_description::{FormatItem, well_known::Rfc3339},
    macros::format_description,
};
use xxhash_rust::xxh3::xxh3_64;

pub fn now_unix() -> i64 {
    OffsetDateTime::now_utc().unix_timestamp()
}

pub fn stable_token(value: &str) -> String {
    format!("{:012x}", xxh3_64(value.as_bytes()))[..12].to_string()
}

pub fn parse_time(value: &str) -> Option<i64> {
    OffsetDateTime::parse(value, &Rfc3339)
        .or_else(|_| {
            let with_z = format!("{value}Z");
            OffsetDateTime::parse(&with_z, &Rfc3339)
        })
        .or_else(|_| OffsetDateTime::parse(value, &time::format_description::well_known::Rfc2822))
        .or_else(|_| parse_ymd(value, format_description!("[year]-[month]-[day]")))
        .map(|dt| dt.unix_timestamp())
        .ok()
}

fn parse_ymd(value: &str, format: &[FormatItem<'_>]) -> Result<OffsetDateTime, time::Error> {
    let date = Date::parse(value, format)?;
    Ok(date.with_time(Time::MIDNIGHT).assume_utc())
}
