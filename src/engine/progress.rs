use std::time::Duration;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ProgressMode {
    Spinner { stages: &'static [&'static str] },
    Ffmpeg,
    MagickMonitor,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Tick {
    pub fraction: Option<f64>,
    pub message: String,
}

pub trait Progress {
    fn tick(&mut self, tick: Tick);
    fn finish(&mut self);
}

pub struct Silent;

impl Progress for Silent {
    fn tick(&mut self, _tick: Tick) {}
    fn finish(&mut self) {}
}

/// `out_time_ms` is misnamed and reports microseconds. Prefer `out_time_us`.
pub fn parse_ffmpeg_us(line: &str) -> Option<u128> {
    let line = line.trim();
    let raw = line
        .strip_prefix("out_time_us=")
        .or_else(|| line.strip_prefix("out_time_ms="))?;
    raw.trim().parse().ok()
}

pub fn parse_percent(line: &str) -> Option<u8> {
    let idx = line.rfind('%')?;
    let bytes = line.as_bytes();
    let mut start = idx;
    while start > 0 && bytes[start - 1].is_ascii_digit() {
        start -= 1;
    }
    if start == idx {
        return None;
    }
    let value: u16 = line[start..idx].parse().ok()?;
    u8::try_from(value).ok().filter(|value| *value <= 100)
}

pub fn clock(duration: Duration) -> String {
    let total = duration.as_secs();
    let hours = total / 3600;
    let minutes = (total % 3600) / 60;
    let seconds = total % 60;
    if hours > 0 {
        format!("{hours:02}:{minutes:02}:{seconds:02}")
    } else {
        format!("{minutes:02}:{seconds:02}")
    }
}

pub fn human_bytes(bytes: u64) -> String {
    const UNITS: [&str; 5] = ["B", "KB", "MB", "GB", "TB"];
    let mut value = bytes as f64;
    let mut unit = 0;
    while value >= 1024.0 && unit < UNITS.len() - 1 {
        value /= 1024.0;
        unit += 1;
    }
    if unit == 0 {
        format!("{bytes} B")
    } else if (value - value.round()).abs() < 0.05 {
        format!("{:.0} {}", value, UNITS[unit])
    } else {
        format!("{value:.1} {}", UNITS[unit])
    }
}

pub fn human_time(millis: u128) -> String {
    let seconds = millis as f64 / 1000.0;
    if seconds < 60.0 {
        format!("{seconds:.1}s")
    } else {
        clock(Duration::from_millis(
            millis.min(u128::from(u64::MAX)) as u64
        ))
    }
}

pub fn size_delta(before: u64, after: u64) -> Option<String> {
    if before == 0 {
        return None;
    }
    if after < before {
        let pct = ((before - after) as f64 / before as f64 * 100.0).round() as u64;
        Some(format!("{pct}% smaller"))
    } else if after > before {
        let pct = ((after - before) as f64 / before as f64 * 100.0).round() as u64;
        Some(format!("{pct}% larger"))
    } else {
        Some("same size".into())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ffmpeg_time_is_microseconds() {
        assert_eq!(parse_ffmpeg_us("out_time_us=41000000"), Some(41_000_000));
        assert_eq!(parse_ffmpeg_us("out_time_ms=41000000"), Some(41_000_000));
        assert_eq!(parse_ffmpeg_us("progress=continue"), None);
    }

    #[test]
    fn percent_uses_the_last_number() {
        assert_eq!(parse_percent("save image 45%"), Some(45));
        assert_eq!(parse_percent("nothing"), None);
        assert_eq!(parse_percent("120%"), None);
    }
}
