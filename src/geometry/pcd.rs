//! PCD v0.7 ASCII and uncompressed little-endian binary point records.

use std::collections::HashSet;

use super::scalar::{BinaryCursor, Scalar};
use super::{header_line, text, Error, Result, Stats};

struct Field<'a> {
    name: &'a str,
    scalar: Scalar,
    count: usize,
}

struct Header<'a> {
    fields: Vec<Field<'a>>,
    points: usize,
    record_size: usize,
    record_values: usize,
    mode: &'a str,
    body: &'a [u8],
}

fn parse_count(value: &str) -> Result<usize> {
    value
        .parse()
        .map_err(|_| Error::invalid("invalid or overflowing PCD count"))
}

fn one_value<'a>(values: &[&'a str]) -> Result<&'a str> {
    if values.len() != 1 {
        return Err(Error::invalid(
            "PCD header field requires exactly one value",
        ));
    }
    Ok(values[0])
}

fn parse_header(bytes: &[u8]) -> Result<Header<'_>> {
    let mut offset = 0;
    let mut seen = HashSet::new();
    let mut names = None;
    let mut sizes = None;
    let mut types = None;
    let mut counts = None;
    let mut width = None;
    let mut height = None;
    let mut points = None;
    let mode;
    loop {
        let line = header_line(bytes, &mut offset)?;
        let line = line.split('#').next().unwrap_or("").trim();
        let mut tokens = line.split_whitespace();
        let Some(key) = tokens.next() else { continue };
        if !seen.insert(key) {
            return Err(Error::invalid("duplicate PCD header field"));
        }
        let values: Vec<&str> = tokens.collect();
        match key {
            "VERSION" => {
                if !matches!(one_value(&values)?, ".7" | "0.7") {
                    return Err(Error::unsupported("only PCD version 0.7 is supported"));
                }
            }
            "FIELDS" => names = Some(values),
            "SIZE" => {
                sizes = Some(
                    values
                        .into_iter()
                        .map(parse_count)
                        .collect::<Result<Vec<_>>>()?,
                )
            }
            "TYPE" => types = Some(values),
            "COUNT" => {
                counts = Some(
                    values
                        .into_iter()
                        .map(parse_count)
                        .collect::<Result<Vec<_>>>()?,
                )
            }
            "WIDTH" => width = Some(parse_count(one_value(&values)?)?),
            "HEIGHT" => height = Some(parse_count(one_value(&values)?)?),
            "POINTS" => points = Some(parse_count(one_value(&values)?)?),
            "VIEWPOINT" => {
                if values.len() != 7
                    || values.iter().any(|value| {
                        value
                            .parse::<f64>()
                            .map_or(true, |number| !number.is_finite())
                    })
                {
                    return Err(Error::invalid("PCD VIEWPOINT requires seven finite values"));
                }
            }
            "DATA" => {
                mode = one_value(&values)?;
                break;
            }
            _ => return Err(Error::invalid("unrecognized PCD header field")),
        }
    }
    if mode == "binary_compressed" {
        return Err(Error::unsupported(
            "PCD binary_compressed is not decoded; export DATA ascii or uncompressed DATA binary",
        ));
    }
    if !matches!(mode, "ascii" | "binary") {
        return Err(Error::unsupported("unsupported PCD DATA encoding"));
    }
    let names = names.ok_or_else(|| Error::invalid("PCD FIELDS is required"))?;
    let sizes = sizes.ok_or_else(|| Error::invalid("PCD SIZE is required"))?;
    let types = types.ok_or_else(|| Error::invalid("PCD TYPE is required"))?;
    let counts = counts.unwrap_or_else(|| vec![1; names.len()]);
    if names.is_empty()
        || sizes.len() != names.len()
        || types.len() != names.len()
        || counts.len() != names.len()
    {
        return Err(Error::invalid("PCD FIELDS/SIZE/TYPE/COUNT lengths differ"));
    }
    let width = width.ok_or_else(|| Error::invalid("PCD WIDTH is required"))?;
    let height = height.ok_or_else(|| Error::invalid("PCD HEIGHT is required"))?;
    if height == 0 {
        return Err(Error::invalid("PCD HEIGHT must be positive"));
    }
    let dimensions = width
        .checked_mul(height)
        .ok_or_else(|| Error::invalid("PCD dimensions overflow"))?;
    let points = points.unwrap_or(dimensions);
    if points != dimensions {
        return Err(Error::invalid(
            "PCD POINTS does not equal WIDTH times HEIGHT",
        ));
    }
    let mut fields = Vec::new();
    let mut unique_names = HashSet::new();
    let mut coordinates = [false; 3];
    let mut record_size = 0usize;
    let mut record_values = 0usize;
    for (((name, size), kind), count) in names.into_iter().zip(sizes).zip(types).zip(counts) {
        // Repeated '_' fields are permitted padding in PCL's packed records.
        if name != "_" && !unique_names.insert(name) {
            return Err(Error::invalid("duplicate PCD field name"));
        }
        if count == 0 {
            return Err(Error::invalid("PCD field COUNT must be positive"));
        }
        let scalar = Scalar::from_pcd(kind, size)?;
        record_size = scalar
            .size()
            .checked_mul(count)
            .and_then(|size| record_size.checked_add(size))
            .ok_or_else(|| Error::invalid("PCD record size overflow"))?;
        record_values = record_values
            .checked_add(count)
            .ok_or_else(|| Error::invalid("PCD record value count overflow"))?;
        if let Some(axis) = ["x", "y", "z"]
            .iter()
            .position(|coordinate| coordinate == &name)
        {
            if count != 1 {
                return Err(Error::invalid("PCD x, y, z fields must each have COUNT 1"));
            }
            coordinates[axis] = true;
        }
        fields.push(Field {
            name,
            scalar,
            count,
        });
    }
    if coordinates.iter().any(|found| !found) {
        return Err(Error::invalid("PCD requires x, y, z fields"));
    }
    Ok(Header {
        fields,
        points,
        record_size,
        record_values,
        mode,
        body: &bytes[offset..],
    })
}

pub(super) fn parse(bytes: &[u8], sample_limit: usize) -> Result<Stats> {
    let header = parse_header(bytes)?;
    let encoding = if header.mode == "ascii" {
        "ASCII"
    } else {
        "binary little-endian"
    };
    let mut stats = Stats::new("PCD", encoding, sample_limit);
    if header.mode == "ascii" {
        let body = text(header.body)?;
        let total = header
            .points
            .checked_mul(header.record_values)
            .ok_or_else(|| Error::invalid("PCD declared value count overflow"))?;
        if body.split_whitespace().count() != total {
            return Err(Error::invalid(
                "PCD ASCII value count does not match header",
            ));
        }
        let mut tokens = body.split_whitespace();
        read_points(&header, &mut stats, |field| {
            let token = tokens
                .next()
                .ok_or_else(|| Error::invalid("truncated PCD ASCII data"))?;
            field.scalar.parse(token).map(|value| value.number())
        })?;
    } else {
        let total = header
            .points
            .checked_mul(header.record_size)
            .ok_or_else(|| Error::invalid("PCD declared binary size overflow"))?;
        if total != header.body.len() {
            return Err(Error::invalid("PCD binary length does not match header"));
        }
        let mut cursor = BinaryCursor::new(header.body);
        read_points(&header, &mut stats, |field| {
            field
                .scalar
                .read(&mut cursor, true)
                .map(|value| value.number())
        })?;
    }
    stats.note("PCD VIEWPOINT is not applied; binary input is interpreted as little-endian. Additional fields are validated but not represented.");
    Ok(stats)
}

fn read_points(
    header: &Header<'_>,
    stats: &mut Stats,
    mut read: impl FnMut(&Field<'_>) -> Result<f64>,
) -> Result<()> {
    for _ in 0..header.points {
        let mut point = [0.0; 3];
        for field in &header.fields {
            for _ in 0..field.count {
                let value = read(field)?;
                match field.name {
                    "x" => point[0] = value,
                    "y" => point[1] = value,
                    "z" => point[2] = value,
                    _ => {}
                }
            }
        }
        stats.point(point);
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn header(mode: &str) -> String {
        format!("# synthetic\nVERSION .7\nFIELDS z x y intensity\nSIZE 4 4 4 2\nTYPE F F F U\nCOUNT 1 1 1 1\nWIDTH 2\nHEIGHT 1\nVIEWPOINT 0 0 0 1 0 0 0\nPOINTS 2\nDATA {mode}\n")
    }

    #[test]
    fn reordered_ascii_fields_and_intensity_are_supported() {
        let bytes = format!("{}3 1 2 25\n-3 -1 -2 50\n", header("ascii"));
        let stats = parse(bytes.as_bytes(), 1).unwrap();
        assert_eq!(stats.points, 2);
        assert_eq!(stats.samples, vec![[1.0, 2.0, 3.0]]);
        assert_eq!(stats.bounds, Some(([-1.0, -2.0, -3.0], [1.0, 2.0, 3.0])));
    }

    #[test]
    fn binary_fields_match_ascii_statistics() {
        let mut bytes = header("binary").into_bytes();
        for row in [[3f32, 1.0, 2.0], [-3.0, -1.0, -2.0]] {
            for value in row {
                bytes.extend_from_slice(&value.to_le_bytes());
            }
            bytes.extend_from_slice(&25u16.to_le_bytes());
        }
        let stats = parse(&bytes, 1).unwrap();
        assert_eq!(stats.points, 2);
        assert_eq!(stats.bounds, Some(([-1.0, -2.0, -3.0], [1.0, 2.0, 3.0])));
        bytes.pop();
        assert!(parse(&bytes, 1).is_err());
    }

    #[test]
    fn missing_count_defaults_to_one_and_non_finite_points_are_counted() {
        let bytes = format!(
            "{}NaN 1 2 0\n3 1 2 0\n",
            header("ascii").replace("COUNT 1 1 1 1\n", "")
        );
        let stats = parse(bytes.as_bytes(), 2).unwrap();
        assert_eq!(stats.points, 2);
        assert_eq!(stats.finite, 1);
    }

    #[test]
    fn compressed_pcd_is_explicitly_unsupported() {
        let error = parse(header("binary_compressed").as_bytes(), 0).unwrap_err();
        assert_eq!(error.status, "unsupported");
    }

    #[test]
    fn count_mismatches_and_oversized_declarations_fail_without_allocations() {
        let valid = format!("{}3 1 2 25\n-3 -1 -2 50\n", header("ascii"));
        for invalid in [
            valid.replace("POINTS 2", "POINTS 3"),
            valid.replace("COUNT 1 1 1 1", "COUNT 1 2 1 1"),
            valid.replace("FIELDS z x y intensity", "FIELDS z x x intensity"),
            valid.replace("COUNT 1 1 1 1", "COUNT 1 1 1 18446744073709551615"),
            valid
                .replace("WIDTH 2", "WIDTH 18446744073709551615")
                .replace("HEIGHT 1", "HEIGHT 2"),
        ] {
            assert!(parse(invalid.as_bytes(), 1).is_err());
        }
    }
}
