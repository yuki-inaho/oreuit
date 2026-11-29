//! ASCII and little-endian binary STL, counting triangle corners explicitly.

use super::scalar::{BinaryCursor, Scalar};
use super::{text, Error, Result, Stats};

pub(super) fn parse(bytes: &[u8], sample_limit: usize) -> Result<Stats> {
    // A binary STL may begin with "solid". Its exact 84 + 50*n layout wins over
    // the textual prefix so such files are never mistaken for ASCII.
    if bytes.len() >= 84 {
        let declared = u32::from_le_bytes(bytes[80..84].try_into().unwrap()) as usize;
        if declared
            .checked_mul(50)
            .and_then(|size| size.checked_add(84))
            == Some(bytes.len())
        {
            return parse_binary(bytes, sample_limit);
        }
    }
    if bytes.starts_with(b"solid") && std::str::from_utf8(bytes).is_ok() && !bytes.contains(&0) {
        parse_ascii(bytes, sample_limit)
    } else {
        parse_binary(bytes, sample_limit)
    }
}

fn parse_binary(bytes: &[u8], sample_limit: usize) -> Result<Stats> {
    let mut cursor = BinaryCursor::new(bytes);
    cursor.take(80)?;
    let count = Scalar::U32.read(&mut cursor, true)?.index()?;
    let body_size = count
        .checked_mul(50)
        .ok_or_else(|| Error::invalid("STL triangle count overflow"))?;
    if cursor.remaining() != body_size {
        return Err(Error::invalid(
            "STL triangle count does not match binary length",
        ));
    }
    let mut stats = Stats::new("STL", "binary little-endian", sample_limit);
    for _ in 0..count {
        cursor.take(12)?; // normal
        for _ in 0..3 {
            let point = [
                Scalar::F32.read(&mut cursor, true)?.number(),
                Scalar::F32.read(&mut cursor, true)?.number(),
                Scalar::F32.read(&mut cursor, true)?.number(),
            ];
            stats.point(point);
        }
        cursor.take(2)?; // attribute/color field is not interpreted
        stats.faces += 1;
    }
    stats.note("STL points are triangle corners; shared vertices are not deduplicated.");
    Ok(stats)
}

#[derive(Clone, Copy)]
enum State {
    Outside,
    Solid,
    OuterLoop,
    Vertex(u8),
    EndLoop,
    EndFacet,
}

fn parse_ascii(bytes: &[u8], sample_limit: usize) -> Result<Stats> {
    let mut stats = Stats::new("STL", "ASCII", sample_limit);
    let mut state = State::Outside;
    let mut solids = 0;
    for (line_number, line) in text(bytes)?.lines().enumerate() {
        let tokens: Vec<&str> = line.split_whitespace().collect();
        if tokens.is_empty() {
            continue;
        }
        let invalid = || {
            Error::invalid(format!(
                "invalid ASCII STL structure on line {}",
                line_number + 1
            ))
        };
        state = match state {
            State::Outside if tokens[0] == "solid" => {
                solids += 1;
                State::Solid
            }
            State::Solid if tokens[0] == "endsolid" => State::Outside,
            State::Solid if tokens.len() == 5 && tokens[0] == "facet" && tokens[1] == "normal" => {
                for value in &tokens[2..] {
                    value.parse::<f64>().map_err(|_| invalid())?;
                }
                State::OuterLoop
            }
            State::OuterLoop if tokens == ["outer", "loop"] => State::Vertex(0),
            State::Vertex(index) if tokens.len() == 4 && tokens[0] == "vertex" => {
                let mut point = [0.0; 3];
                for (coordinate, token) in point.iter_mut().zip(&tokens[1..]) {
                    *coordinate = token.parse::<f64>().map_err(|_| invalid())?;
                }
                stats.point(point);
                if index == 2 {
                    State::EndLoop
                } else {
                    State::Vertex(index + 1)
                }
            }
            State::EndLoop if tokens == ["endloop"] => State::EndFacet,
            State::EndFacet if tokens == ["endfacet"] => {
                stats.faces += 1;
                State::Solid
            }
            _ => return Err(invalid()),
        };
    }
    if !matches!(state, State::Outside) || solids == 0 {
        return Err(Error::invalid("incomplete ASCII STL solid"));
    }
    stats.note("STL points are triangle corners; shared vertices are not deduplicated.");
    Ok(stats)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn binary_triangle() -> Vec<u8> {
        let mut bytes = vec![0; 80];
        bytes[..5].copy_from_slice(b"solid");
        bytes.extend_from_slice(&1u32.to_le_bytes());
        for value in [0f32, 0.0, 1.0, 0.0, 0.0, 0.0, 2.0, 0.0, 0.0, 0.0, 3.0, 0.0] {
            bytes.extend_from_slice(&value.to_le_bytes());
        }
        bytes.extend_from_slice(&0u16.to_le_bytes());
        bytes
    }

    #[test]
    fn binary_header_starting_with_solid_is_not_ascii() {
        let stats = parse(&binary_triangle(), 2).unwrap();
        assert_eq!(stats.encoding, "binary little-endian");
        assert_eq!(stats.points, 3);
        assert_eq!(stats.faces, 1);
        assert_eq!(stats.bounds, Some(([0.0, 0.0, 0.0], [2.0, 3.0, 0.0])));
    }

    #[test]
    fn ascii_triangle_matches_binary_geometry() {
        let bytes = b"solid synthetic\nfacet normal 0 0 1\nouter loop\nvertex 0 0 0\nvertex 2 0 0\nvertex 0 3 0\nendloop\nendfacet\nendsolid synthetic\n";
        let ascii = parse(bytes, 3).unwrap();
        let binary = parse(&binary_triangle(), 3).unwrap();
        assert_eq!(ascii.bounds, binary.bounds);
        assert_eq!(ascii.samples, binary.samples);
        assert_eq!(ascii.faces, binary.faces);
    }

    #[test]
    fn truncated_binary_and_huge_count_are_rejected() {
        let mut bytes = binary_triangle();
        bytes.pop();
        assert!(parse(&bytes, 1).is_err());
        bytes[80..84].copy_from_slice(&u32::MAX.to_le_bytes());
        assert!(parse(&bytes, 1).is_err());
    }

    #[test]
    fn ascii_requires_balanced_solid_and_triangle_records() {
        assert!(parse(b"solid x\nfacet normal 0 0 1\nouter loop\nvertex 0 0 0\nendloop\nendfacet\nendsolid x\n", 1).is_err());
        assert!(parse(b"solid x\n", 1).is_err());
        assert_eq!(parse(b"solid x\nendsolid x\n", 1).unwrap().points, 0);
    }
}
