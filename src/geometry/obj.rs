//! Polygonal Wavefront OBJ geometry; referenced materials are never opened.

use super::{text, Error, Result, Stats};

pub(super) fn parse(bytes: &[u8], sample_limit: usize) -> Result<Stats> {
    let mut stats = Stats::new("OBJ", "UTF-8", sample_limit);
    let mut texture_count = 0usize;
    let mut normal_count = 0usize;
    let mut positive_max = [0usize; 3];
    for (line_number, line) in text(bytes)?.lines().enumerate() {
        let line = line.split('#').next().unwrap_or("").trim();
        let mut tokens = line.split_whitespace();
        let Some(keyword) = tokens.next() else {
            continue;
        };
        let invalid = || Error::invalid(format!("invalid OBJ record on line {}", line_number + 1));
        match keyword {
            "v" => {
                let mut point = [0.0; 3];
                for coordinate in &mut point {
                    *coordinate = tokens
                        .next()
                        .and_then(|value| value.parse::<f64>().ok())
                        .ok_or_else(invalid)?;
                }
                let extra: Vec<f64> = tokens
                    .map(|value| value.parse::<f64>().map_err(|_| invalid()))
                    .collect::<Result<_>>()?;
                // Keep the authored x/y/z positions. Optional rational-curve
                // weights and RGB(A) extensions are metadata, not transforms.
                match extra.len() {
                    0 | 3 | 4 => {}
                    1 => {
                        let w = extra[0];
                        if !w.is_finite() {
                            return Err(Error::invalid("OBJ vertex weight must be finite"));
                        }
                    }
                    _ => return Err(invalid()),
                }
                stats.point(point);
            }
            "vt" | "vn" => {
                let mut count = 0;
                for token in tokens {
                    token.parse::<f64>().map_err(|_| invalid())?;
                    count += 1;
                }
                if (keyword == "vn" && count != 3) || (keyword == "vt" && !(1..=3).contains(&count))
                {
                    return Err(invalid());
                }
                if keyword == "vt" {
                    texture_count += 1;
                } else {
                    normal_count += 1;
                }
            }
            "f" => {
                let mut corners = 0;
                for token in tokens {
                    if token.ends_with('/') {
                        return Err(invalid());
                    }
                    let mut indices = token.split('/');
                    let counts = [stats.points, texture_count, normal_count];
                    for axis in 0..3 {
                        match indices.next() {
                            Some("") if axis == 1 => {} // v//vn
                            Some(value) => {
                                let index = value.parse::<i64>().map_err(|_| invalid())?;
                                if index == 0 {
                                    return Err(Error::invalid(
                                        "OBJ indices are one-based and cannot be zero",
                                    ));
                                }
                                if index < 0 {
                                    let distance = index.unsigned_abs();
                                    if distance > counts[axis] as u64 {
                                        return Err(Error::invalid(
                                            "OBJ negative index is out of range",
                                        ));
                                    }
                                } else {
                                    let index = usize::try_from(index).map_err(|_| invalid())?;
                                    positive_max[axis] = positive_max[axis].max(index);
                                }
                            }
                            None if axis > 0 => break,
                            None => return Err(invalid()),
                        }
                    }
                    if indices.next().is_some() {
                        return Err(invalid());
                    }
                    corners += 1;
                }
                if corners < 3 {
                    return Err(Error::invalid("OBJ polygon needs at least three vertices"));
                }
                stats.faces += 1;
            }
            "o" | "g" | "s" | "mtllib" | "usemtl" => {}
            "l" | "p" => {
                return Err(Error::unsupported("OBJ line and point primitives are not interpreted; export polygonal geometry or vertex-only point data"));
            }
            _ => {
                return Err(Error::unsupported(format!(
                    "unsupported OBJ record on line {}",
                    line_number + 1
                )))
            }
        }
    }
    for (maximum, count) in
        positive_max
            .into_iter()
            .zip([stats.points, texture_count, normal_count])
    {
        if maximum > count {
            return Err(Error::invalid("OBJ positive index is out of range"));
        }
    }
    stats.note(
        "Faces count authored polygons without triangulation; referenced materials are not loaded.",
    );
    stats.note("OBJ x/y/z are authored vertex positions; optional vertex weights are not applied.");
    Ok(stats)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn triangle_and_negative_indices_have_expected_statistics() {
        let stats = parse(b"# synthetic\nv 0 0 0\nv 2 0 0\nv 0 3 0\nf -3 -2 -1\n", 2).unwrap();
        assert_eq!(stats.points, 3);
        assert_eq!(stats.faces, 1);
        assert_eq!(stats.samples.len(), 2);
        assert_eq!(stats.bounds, Some(([0.0, 0.0, 0.0], [2.0, 3.0, 0.0])));
    }

    #[test]
    fn texture_normal_and_vertex_weights_preserve_authored_coordinates() {
        let stats = parse(
            b"v 2 4 6 2\nv 0 0 0\nv 1 0 0\nvt 0 0\nvn 0 0 1\nf 1/1/1 2/1/1 3/1/1\n",
            1,
        )
        .unwrap();
        assert_eq!(stats.samples, vec![[2.0, 4.0, 6.0]]);
        assert_eq!(stats.faces, 1);
    }

    #[test]
    fn malformed_and_out_of_range_faces_are_rejected() {
        let prefix = "v 0 0 0\nv 1 0 0\nv 0 1 0\n";
        for face in [
            "f 0 1 2",
            "f 1 2 4",
            "f -4 -2 -1",
            "f 1 2",
            "f 1//x 2 3",
            "f 1///1 2 3",
            "f 1/ 2 3",
            "f 1// 2 3",
        ] {
            assert!(
                parse(format!("{prefix}{face}\n").as_bytes(), 1).is_err(),
                "{face}"
            );
        }
    }
}
