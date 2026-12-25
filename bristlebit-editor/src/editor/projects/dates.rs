// editor/projects/dates.rs — a moment in words, as on the start screen: `today,
// 14:20`, `yesterday`, `12 December`, and with the year if it is another one.

use std::time::SystemTime;

use chrono::{DateTime, Datelike, Local, NaiveDateTime, Timelike};

const MONTHS: [&str; 12] = [
    "January",
    "February",
    "March",
    "April",
    "May",
    "June",
    "July",
    "August",
    "September",
    "October",
    "November",
    "December",
];

pub fn in_words(at: SystemTime) -> String {
    let local = |t: SystemTime| DateTime::<Local>::from(t).naive_local();
    words(local(at), local(SystemTime::now()))
}

fn words(at: NaiveDateTime, now: NaiveDateTime) -> String {
    match (now.date() - at.date()).num_days() {
        0 => format!("today, {}:{:02}", at.hour(), at.minute()),
        1 => "yesterday".to_string(),
        _ => {
            let day = format!("{} {}", at.day(), MONTHS[at.month0() as usize]);
            if at.year() == now.year() {
                day
            } else {
                format!("{day} {}", at.year())
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::NaiveDate;

    #[test]
    fn a_moment_is_said_as_people_say_it() {
        let at = |y, m, d, h, min| {
            NaiveDate::from_ymd_opt(y, m, d).unwrap().and_hms_opt(h, min, 0).unwrap()
        };
        let now = at(2026, 12, 24, 0, 5);
        for (then, said) in [
            (at(2026, 12, 24, 0, 1), "today, 0:01"),
            (at(2026, 12, 24, 14, 20), "today, 14:20"),
            // Six minutes ago, and still another day.
            (at(2026, 12, 23, 23, 59), "yesterday"),
            (at(2026, 12, 12, 9, 0), "12 December"),
            (at(2025, 12, 24, 9, 0), "24 December 2025"),
            // A clock that was wrong.
            (at(2027, 1, 2, 9, 0), "2 January 2027"),
        ] {
            assert_eq!(words(then, now), said);
        }
    }
}
