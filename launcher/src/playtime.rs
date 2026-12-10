/// Human-readable playtime, in the same compact style the reference launcher uses.
pub fn format(seconds: u64) -> String {
    if seconds == 0 {
        "0 min".to_owned()
    } else if seconds < 60 {
        "Under a minute".to_owned()
    } else if seconds < 3_600 {
        format!("{} min", seconds / 60)
    } else {
        let hours = seconds / 3_600;
        let minutes = (seconds % 3_600) / 60;
        if minutes == 0 {
            format!("{hours} h")
        } else {
            format!("{hours} h {minutes} min")
        }
    }
}

#[cfg(test)]
mod tests {
    use super::format;

    #[test]
    fn formats_minutes_and_hours() {
        assert_eq!(format(0), "0 min");
        assert_eq!(format(1), "Under a minute");
        assert_eq!(format(59), "Under a minute");
        assert_eq!(format(60), "1 min");
        assert_eq!(format(3_599), "59 min");
        assert_eq!(format(3_600), "1 h");
        assert_eq!(format(12_120), "3 h 22 min");
    }
}
