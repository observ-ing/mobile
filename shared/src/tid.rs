//! Record keys in the AT Protocol's TID format, made by the core so a new
//! occurrence is created under the same key however many times its upload
//! is tried.

/// The base32-sortable alphabet TIDs are written in.
const ALPHABET: &[u8; 32] = b"234567abcdefghijklmnopqrstuvwxyz";

/// A TID for a record made at `now`, an ISO 8601 time with an offset as the
/// shells send it, that differs for each `seed`. `now` is only to the second,
/// so the microseconds within it and the clock id come from a hash of `seed`:
/// records made in the same second still get different keys. `None` if `now`
/// can't be read.
pub fn tid(now: &str, seed: &str) -> Option<String> {
    let seconds = u64::try_from(epoch_seconds(now)?).ok()?;
    let hash = fnv1a(seed);
    let micros = seconds * 1_000_000 + hash % 1_000_000;
    let clock_id = (hash >> 32) & 0x3ff;
    // 53 bits of microseconds, then 10 of clock id; the top bit stays 0.
    let value = (micros << 10 | clock_id) & (u64::MAX >> 1);
    let tid = (0..13)
        .rev()
        .map(|i| ALPHABET[(value >> (i * 5)) as usize & 31] as char)
        .collect();
    Some(tid)
}

/// Seconds since the Unix epoch of `YYYY-MM-DDTHH:MM:SS`, with or without a
/// fraction of a second, followed by `Z` or an offset such as `-08:00`.
fn epoch_seconds(iso: &str) -> Option<i64> {
    let number = |range: std::ops::Range<usize>| iso.get(range)?.parse::<i64>().ok();
    let separators = [(4, b'-'), (7, b'-'), (10, b'T'), (13, b':'), (16, b':')];
    if !separators
        .iter()
        .all(|&(i, c)| iso.as_bytes().get(i) == Some(&c))
    {
        return None;
    }
    let (year, month, day) = (number(0..4)?, number(5..7)?, number(8..10)?);
    let (hour, minute, second) = (number(11..13)?, number(14..16)?, number(17..19)?);
    let zone = iso
        .get(19..)?
        .trim_start_matches(|c: char| c == '.' || c.is_ascii_digit());
    let offset = match zone {
        "Z" => 0,
        _ if zone.len() == 6 && zone.as_bytes()[3] == b':' => {
            let minutes = zone[1..3].parse::<i64>().ok()? * 60 + zone[4..6].parse::<i64>().ok()?;
            match zone.as_bytes()[0] {
                b'+' => minutes * 60,
                b'-' => -minutes * 60,
                _ => return None,
            }
        }
        _ => return None,
    };
    let days = days_from_civil(year, month, day);
    Some(days * 86_400 + hour * 3_600 + minute * 60 + second - offset)
}

/// Days since 1970-01-01 of a date in the proleptic Gregorian calendar, by
/// Howard Hinnant's `days_from_civil`.
fn days_from_civil(year: i64, month: i64, day: i64) -> i64 {
    let year = if month <= 2 { year - 1 } else { year };
    let era = year.div_euclid(400);
    let year_of_era = year - era * 400;
    // Months counted from March, so February's leap day comes last.
    let month_index = (month + 9) % 12;
    let day_of_year = (153 * month_index + 2) / 5 + day - 1;
    let day_of_era = year_of_era * 365 + year_of_era / 4 - year_of_era / 100 + day_of_year;
    era * 146_097 + day_of_era - 719_468
}

/// 64-bit FNV-1a, which unlike the standard library's hasher is the same
/// from one Rust release to the next.
fn fnv1a(text: &str) -> u64 {
    text.bytes().fold(0xcbf2_9ce4_8422_2325, |hash, byte| {
        (hash ^ u64::from(byte)).wrapping_mul(0x0100_0000_01b3)
    })
}
