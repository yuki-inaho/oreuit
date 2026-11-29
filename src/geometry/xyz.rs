//! The deliberately narrow XYZ variant: whitespace-separated x y z records.

use super::{text, Error, Result, Stats};

pub(super) fn parse(bytes: &[u8], sample_limit: usize) -> Result<Stats> {
    let mut stats = Stats::new("XYZ", "UTF-8", sample_limit);
    for (index, line) in text(bytes)?.lines().enumerate() {
        let line = line.split('#').next().unwrap_or("").trim();
        if line.is_empty() {
            continue;
        }
        let mut tokens = line.split_whitespace();
        let mut point = [0.0; 3];
        for coordinate in &mut point {
            *coordinate = tokens
                .next()
                .and_then(|token| token.parse::<f64>().ok())
                .ok_or_else(|| {
                    Error::invalid(format!("invalid XYZ coordinate on line {}", index + 1))
                })?;
        }
        // Optional extra numeric columns (colors, intensity, etc.) are accepted,
        // but not interpreted. A text header or comma-delimited dialect is not.
        for token in tokens {
            token.parse::<f64>().map_err(|_| {
                Error::invalid(format!("invalid XYZ numeric column on line {}", index + 1))
            })?;
        }
        stats.point(point);
    }
    stats.note("XYZ uses the first three whitespace-separated columns as x, y, z; additional numeric columns are not interpreted.");
    Ok(stats)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn comments_and_extra_numeric_columns_are_accepted() {
        let stats = parse(b"# synthetic cloud\n1 2 3 255 0 20\n-1 -2 -3 # extra\n", 1).unwrap();
        assert_eq!(stats.points, 2);
        assert_eq!(stats.bounds, Some(([-1.0, -2.0, -3.0], [1.0, 2.0, 3.0])));
        assert_eq!(stats.samples, vec![[1.0, 2.0, 3.0]]);
    }

    #[test]
    fn alternative_xyz_dialects_are_not_silently_guessed() {
        assert!(parse(b"2\ncomment\nH 0 0 0\nH 1 1 1\n", 2).is_err());
        assert!(parse(b"0,0,0\n", 2).is_err());
    }
}
