//! Streaming PLY 1.0 geometry extraction; header counts never size allocations.

use super::scalar::{BinaryCursor, Scalar, Value};
use super::{header_line, text, Error, Result, Stats};
use std::collections::HashSet;
use std::str::SplitWhitespace;

#[derive(Clone, Copy)]
enum Encoding {
    Ascii,
    Little,
    Big,
}

impl Encoding {
    fn label(self) -> &'static str {
        match self {
            Self::Ascii => "ascii",
            Self::Little => "binary_little_endian",
            Self::Big => "binary_big_endian",
        }
    }
}

struct Property {
    name: String,
    item: Scalar,
    count: Option<Scalar>,
}

struct Element {
    name: String,
    count: usize,
    properties: Vec<Property>,
    property_names: HashSet<String>,
}

struct Header {
    encoding: Encoding,
    elements: Vec<Element>,
    vertex_count: usize,
    body_offset: usize,
}

/// Decode every declared record to keep geometry statistics independent of sampling.
pub(super) fn parse(bytes: &[u8], sample_limit: usize) -> Result<Stats> {
    let header = parse_header(bytes)?;
    let mut reader = Reader::new(&bytes[header.body_offset..], header.encoding)?;
    let mut stats = Stats::new("PLY", header.encoding.label(), sample_limit);

    for element in &header.elements {
        reader.require_records(element)?;
        for _ in 0..element.count {
            let mut point = [0.0; 3];
            for property in &element.properties {
                match property.count {
                    None => {
                        let value = reader.read(property.item)?;
                        if element.name == "vertex" {
                            if let Some(axis) = coordinate_axis(&property.name) {
                                point[axis] = value.number();
                            }
                        }
                    }
                    Some(count_type) => {
                        let count = reader.read(count_type)?.index()?;
                        reader.require_values(count, property.item)?;
                        let indices = element.name == "face" && is_vertex_indices(&property.name);
                        if indices && count < 3 {
                            return Err(Error::invalid("PLY faces require at least three indices"));
                        }
                        for _ in 0..count {
                            let value = reader.read(property.item)?;
                            if indices && value.index()? >= header.vertex_count {
                                return Err(Error::invalid(
                                    "PLY face index is outside the vertex array",
                                ));
                            }
                        }
                    }
                }
            }
            if element.name == "vertex" {
                stats.point(point);
            } else if element.name == "face" {
                stats.faces += 1;
            }
        }
    }
    reader.finish()?;
    stats.note("Only vertex coordinates and face counts are summarized; other properties are validated and omitted.");
    Ok(stats)
}

fn coordinate_axis(name: &str) -> Option<usize> {
    match name {
        "x" => Some(0),
        "y" => Some(1),
        "z" => Some(2),
        _ => None,
    }
}

fn is_vertex_indices(name: &str) -> bool {
    matches!(name, "vertex_indices" | "vertex_index")
}

fn parse_header(bytes: &[u8]) -> Result<Header> {
    let mut offset = 0;
    if header_line(bytes, &mut offset)? != "ply" {
        return Err(Error::invalid("missing PLY magic"));
    }
    let mut encoding = None;
    let mut elements = Vec::<Element>::new();
    let mut names = HashSet::new();

    loop {
        let line = header_line(bytes, &mut offset)?;
        let tokens: Vec<_> = line.split_whitespace().collect();
        match tokens.as_slice() {
            [] | ["comment", ..] | ["obj_info", ..] => {}
            ["format", kind, "1.0"] if encoding.is_none() && elements.is_empty() => {
                encoding = Some(match *kind {
                    "ascii" => Encoding::Ascii,
                    "binary_little_endian" => Encoding::Little,
                    "binary_big_endian" => Encoding::Big,
                    _ => return Err(Error::unsupported("unsupported PLY encoding")),
                });
            }
            ["format", _, version] if *version != "1.0" => {
                return Err(Error::unsupported("only PLY version 1.0 is supported"));
            }
            ["element", name, count] if encoding.is_some() => {
                if !names.insert((*name).to_owned()) {
                    return Err(Error::invalid("duplicate PLY element name"));
                }
                elements.push(Element {
                    name: (*name).to_owned(),
                    count: count
                        .parse()
                        .map_err(|_| Error::invalid("invalid PLY element count"))?,
                    properties: Vec::new(),
                    property_names: HashSet::new(),
                });
            }
            ["property", kind, name] => {
                add_property(
                    &mut elements,
                    Property {
                        name: (*name).to_owned(),
                        item: Scalar::from_ply(kind)?,
                        count: None,
                    },
                )?;
            }
            ["property", "list", count, item, name] => {
                let count = Scalar::from_ply(count)?;
                if !count.is_integer() {
                    return Err(Error::invalid("PLY list counts must use an integer type"));
                }
                add_property(
                    &mut elements,
                    Property {
                        name: (*name).to_owned(),
                        item: Scalar::from_ply(item)?,
                        count: Some(count),
                    },
                )?;
            }
            ["end_header"] => break,
            _ => return Err(Error::invalid("invalid or misplaced PLY header directive")),
        }
    }
    let encoding = encoding.ok_or_else(|| Error::invalid("missing PLY format"))?;
    for element in &elements {
        if element.count > 0 && element.properties.is_empty() {
            return Err(Error::invalid("nonempty PLY element has no properties"));
        }
        if element.name == "vertex" {
            for name in ["x", "y", "z"] {
                if !element
                    .properties
                    .iter()
                    .any(|p| p.name == name && p.count.is_none())
                {
                    return Err(Error::invalid(
                        "PLY vertices require scalar x, y, and z properties",
                    ));
                }
            }
        }
        if element.name == "face" {
            let indices: Vec<_> = element
                .properties
                .iter()
                .filter(|p| is_vertex_indices(&p.name))
                .collect();
            if indices.len() > 1 {
                return Err(Error::invalid("ambiguous PLY face index properties"));
            }
            if let Some(property) = indices.first() {
                if property.count.is_none() || !property.item.is_integer() {
                    return Err(Error::invalid("PLY face indices require an integer list"));
                }
            } else if element.count > 0 {
                return Err(Error::unsupported(
                    "PLY faces require vertex_indices or vertex_index",
                ));
            }
        }
    }
    let vertex_count = elements
        .iter()
        .find(|e| e.name == "vertex")
        .ok_or_else(|| Error::invalid("PLY requires a vertex element"))?
        .count;
    Ok(Header {
        encoding,
        elements,
        vertex_count,
        body_offset: offset,
    })
}

fn add_property(elements: &mut [Element], property: Property) -> Result<()> {
    let element = elements
        .last_mut()
        .ok_or_else(|| Error::invalid("PLY property appears before its element"))?;
    if !element.property_names.insert(property.name.clone()) {
        return Err(Error::invalid("duplicate PLY property name"));
    }
    element.properties.push(property);
    Ok(())
}

enum Reader<'a> {
    Ascii {
        tokens: SplitWhitespace<'a>,
        remaining: usize,
    },
    Binary {
        cursor: BinaryCursor<'a>,
        little: bool,
    },
}

impl<'a> Reader<'a> {
    fn new(bytes: &'a [u8], encoding: Encoding) -> Result<Self> {
        match encoding {
            Encoding::Ascii => {
                let tokens = text(bytes)?.split_whitespace();
                let remaining = tokens.clone().count();
                Ok(Self::Ascii { tokens, remaining })
            }
            Encoding::Little | Encoding::Big => Ok(Self::Binary {
                cursor: BinaryCursor::new(bytes),
                little: matches!(encoding, Encoding::Little),
            }),
        }
    }

    fn read(&mut self, scalar: Scalar) -> Result<Value> {
        match self {
            Self::Ascii { tokens, remaining } => {
                let token = tokens
                    .next()
                    .ok_or_else(|| Error::invalid("truncated PLY ASCII data"))?;
                *remaining -= 1;
                scalar.parse(token)
            }
            Self::Binary { cursor, little } => scalar.read(cursor, *little),
        }
    }

    fn remaining(&self) -> usize {
        match self {
            Self::Ascii { remaining, .. } => *remaining,
            Self::Binary { cursor, .. } => cursor.remaining(),
        }
    }

    fn scalar_width(&self, scalar: Scalar) -> usize {
        match self {
            Self::Ascii { .. } => 1,
            Self::Binary { .. } => scalar.size(),
        }
    }

    fn require_values(&self, count: usize, scalar: Scalar) -> Result<()> {
        let minimum = count
            .checked_mul(self.scalar_width(scalar))
            .ok_or_else(|| Error::invalid("PLY list length overflow"))?;
        if minimum > self.remaining() {
            Err(Error::invalid("PLY list count exceeds remaining data"))
        } else {
            Ok(())
        }
    }

    /// Every record consumes at least its scalars and each list's count field.
    fn require_records(&self, element: &Element) -> Result<()> {
        let width = element
            .properties
            .iter()
            .try_fold(0usize, |total, property| {
                total
                    .checked_add(self.scalar_width(property.count.unwrap_or(property.item)))
                    .ok_or_else(|| Error::invalid("PLY record width overflow"))
            })?;
        let minimum = element
            .count
            .checked_mul(width)
            .ok_or_else(|| Error::invalid("PLY element size overflow"))?;
        if minimum > self.remaining() {
            Err(Error::invalid("PLY element count exceeds remaining data"))
        } else {
            Ok(())
        }
    }

    fn finish(self) -> Result<()> {
        if self.remaining() == 0 {
            Ok(())
        } else {
            Err(Error::invalid("extra data after declared PLY elements"))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn header(format: &str, vertices: usize) -> String {
        format!("ply\nformat {format} 1.0\nelement vertex {vertices}\nproperty float x\nproperty float y\nproperty float z\n")
    }

    #[test]
    fn ascii_mesh_accepts_reordered_coordinates_and_extra_properties() {
        let data = b"ply\nformat ascii 1.0\ncomment synthetic triangle\nelement vertex 3\nproperty uchar red\nproperty double z\nproperty float x\nproperty short y\nelement face 1\nproperty list uchar int vertex_indices\nelement edge 1\nproperty int vertex1\nproperty int vertex2\nend_header\n255 0 0 0\n0 0 2 0\n0 0 0 3\n3 0 1 2\n0 1\n";
        let stats = parse(data, 2).unwrap();
        assert_eq!(stats.faces, 1);
        let rendered = super::super::describe(std::path::Path::new("triangle.ply"), data, 2);
        assert!(rendered.contains("Points: 3"), "{rendered}");
        assert!(rendered.contains("[2, 3, 0]"), "{rendered}");
    }

    #[test]
    fn binary_mesh_accepts_both_endiannesses_and_vertex_index_alias() {
        for little in [true, false] {
            let format = if little {
                "binary_little_endian"
            } else {
                "binary_big_endian"
            };
            let mut data = (header(format, 3)
                + "element face 1\nproperty list uchar int vertex_index\nend_header\n")
                .into_bytes();
            for value in [0f32, 0., 0., 2., 0., 0., 0., 3., 0.] {
                data.extend_from_slice(&if little {
                    value.to_le_bytes()
                } else {
                    value.to_be_bytes()
                });
            }
            data.push(3);
            for index in [0i32, 1, 2] {
                data.extend_from_slice(&if little {
                    index.to_le_bytes()
                } else {
                    index.to_be_bytes()
                });
            }
            assert_eq!(parse(&data, 0).unwrap().faces, 1);
            data.pop();
            assert!(parse(&data, 0).is_err());
        }
    }

    #[test]
    fn empty_cloud_and_zero_samples_are_valid() {
        let data = header("ascii", 0) + "end_header\n";
        assert_eq!(parse(data.as_bytes(), 0).unwrap().faces, 0);
    }

    #[test]
    fn non_finite_coordinates_and_crlf_headers_preserve_counts() {
        let data =
            (header("ascii", 3) + "end_header\nNaN 0 0\n1 2 3\n0 inf 0\n").replace('\n', "\r\n");
        let stats = parse(data.as_bytes(), 1).unwrap();
        assert_eq!(stats.points, 3);
        assert_eq!(stats.finite, 1);
        assert_eq!(stats.bounds, Some(([1., 2., 3.], [1., 2., 3.])));
    }

    #[test]
    fn malformed_headers_and_coordinates_are_rejected() {
        for data in [
            "ply\nformat ascii 1.0\nelement vertex 1\nproperty float x\nproperty float y\nend_header\n0 0\n",
            "ply\nformat ascii 1.0\nelement vertex 0\nproperty float x\nproperty float x\nend_header\n",
            "ply\nformat ascii 1.0\nelement vertex 0\nelement vertex 0\nend_header\n",
            "ply\nformat ascii 1.0\nelement vertex 1\nproperty list float int x\nend_header\n",
            "ply\nformat ascii 1.0\nelement vertex 1\nend_header\n",
            "ply\nformat ascii 1.0\nelement vertex 1\nproperty float x\nproperty float y\nproperty float z\nend_header\nnot-a-number 0 0\n",
        ] {
            assert!(parse(data.as_bytes(), 1).is_err(), "{data}");
        }
    }

    #[test]
    fn face_indices_and_arity_are_validated() {
        for face in ["3 0 1 3", "3 0 1 -1", "2 0 1", "-1", "3 0 1"] {
            let data = header("ascii", 3)
                + "element face 1\nproperty list int int vertex_indices\nend_header\n0 0 0\n1 0 0\n0 1 0\n"
                + face;
            assert!(parse(data.as_bytes(), 1).is_err(), "{face}");
        }
    }

    #[test]
    fn huge_counts_truncation_and_extra_data_are_rejected() {
        let data = header("ascii", usize::MAX) + "end_header\n0 0 0\n";
        assert!(parse(data.as_bytes(), 0).is_err());
        let data = header("ascii", 1) + "end_header\n0 0";
        assert!(parse(data.as_bytes(), 0).is_err());
        let data = header("ascii", 1) + "end_header\n0 0 0\n1";
        assert!(parse(data.as_bytes(), 0).is_err());
        let data = header("ascii", 1)
            + "element face 1\nproperty list uint int vertex_indices\nend_header\n0 0 0\n4294967295\n";
        assert!(parse(data.as_bytes(), 0).is_err());
    }

    #[test]
    fn unknown_list_properties_are_consumed_without_allocating_from_counts() {
        let data = header("ascii", 1)
            + "property list uchar float confidence\nend_header\n1 2 3 2 0.5 0.9\n";
        assert!(parse(data.as_bytes(), 1).is_ok());
        let data = header("ascii", 1)
            + "property list uint float confidence\nend_header\n1 2 3 4294967295\n";
        assert!(parse(data.as_bytes(), 1).is_err());
    }
}
