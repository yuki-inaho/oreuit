//! Optional, bounded text descriptions of mesh and point-cloud interchange files.
//!
//! Readers never follow external asset references or launch an application. The
//! caller bounds input bytes; statistics visit all records while samples retain
//! at most the requested number of finite coordinates.

mod obj;
mod pcd;
mod ply;
mod scalar;
mod stl;
mod xyz;

use std::fmt::Write;
use std::path::Path;

/// Extensions considered by the optional 3D mode, including native formats for
/// which an explicit conversion notice is more useful than a binary placeholder.
pub const EXTENSIONS: &[&str] = &[
    ".obj", ".stl", ".ply", ".pcd", ".xyz", ".usda", ".usd", ".usdc", ".usdz", ".blend", ".urdf",
    ".xacro",
];

/// Whether the optional 3D reader handles or diagnoses this extension.
pub fn is_supported(path: &Path) -> bool {
    path.extension()
        .and_then(|value| value.to_str())
        .map(|extension| {
            EXTENSIONS
                .iter()
                .any(|known| extension.eq_ignore_ascii_case(&known[1..]))
        })
        .unwrap_or(false)
}

/// Describe already size-limited bytes without performing any filesystem access.
///
/// A malformed asset is represented by `Status: invalid` and an unsupported
/// encoding by `Status: unsupported`; neither aborts the surrounding report.
pub fn describe(path: &Path, bytes: &[u8], sample_limit: usize) -> String {
    let extension = path
        .extension()
        .and_then(|value| value.to_str())
        .unwrap_or("")
        .to_ascii_lowercase();
    let result = match extension.as_str() {
        "obj" => obj::parse(bytes, sample_limit),
        "stl" => stl::parse(bytes, sample_limit),
        "ply" => ply::parse(bytes, sample_limit),
        "pcd" => pcd::parse(bytes, sample_limit),
        "xyz" => xyz::parse(bytes, sample_limit),
        "urdf" | "xacro" => return describe_robot_source(bytes, &extension),
        "usda" | "usd" => return describe_usd(bytes),
        "blend" => Err(Error::unsupported(
            "Blender project data is not decoded. Export the selected geometry as OBJ, PLY, or STL.",
        )),
        "usdc" | "usdz" => Err(Error::unsupported(
            "Binary or packaged USD is not decoded. Export a USDA layer with OpenUSD usdcat or the authoring application.",
        )),
        _ => Err(Error::unsupported("unrecognized 3D file extension")),
    };
    match result {
        Ok(stats) => stats.render(bytes.len()),
        Err(error) => error.render(&extension.to_ascii_uppercase(), bytes.len()),
    }
}

fn describe_robot_source(bytes: &[u8], extension: &str) -> String {
    match text(bytes) {
        Ok(source) => format!(
            "[3D asset]\nFormat: {}\nEncoding: UTF-8\nStatus: source-only\nSource bytes: {}\nNote: Authored robot-description text only; XML validity, kinematics, mesh references, package paths, and Xacro expressions are not evaluated. No external files are loaded.\n--- Robot description source ---\n{}",
            extension.to_ascii_uppercase(), bytes.len(), source
        ),
        Err(error) => error.render(&extension.to_ascii_uppercase(), bytes.len()),
    }
}

fn describe_usd(bytes: &[u8]) -> String {
    if bytes.starts_with(b"PXR-USDC") {
        return Error::unsupported(
            "Binary USD crate data is not decoded. Export a USDA layer with OpenUSD usdcat or the authoring application.",
        )
        .render("USD", bytes.len());
    }
    match text(bytes) {
        Ok(source) if source.lines().next().map(str::trim) == Some("#usda 1.0") => {
            format!(
                "[3D asset]\nFormat: USDA\nEncoding: UTF-8\nStatus: source-only\nSource bytes: {}\nNote: Authored layer text only; scene composition, transforms, references, payloads, and geometry statistics are not evaluated.\n--- USDA source ---\n{}",
                bytes.len(), source
            )
        }
        Ok(_) => Error::invalid("missing #usda 1.0 header").render("USD", bytes.len()),
        Err(error) => error.render("USD", bytes.len()),
    }
}

type Result<T> = std::result::Result<T, Error>;

#[derive(Debug)]
struct Error {
    status: &'static str,
    reason: String,
}

impl Error {
    fn invalid(reason: impl Into<String>) -> Self {
        Self {
            status: "invalid",
            reason: reason.into(),
        }
    }

    fn unsupported(reason: impl Into<String>) -> Self {
        Self {
            status: "unsupported",
            reason: reason.into(),
        }
    }

    fn render(&self, format: &str, size: usize) -> String {
        format!(
            "[3D asset]\nFormat: {}\nStatus: {}\nSource bytes: {}\nReason: {}",
            format, self.status, size, self.reason
        )
    }
}

fn text(bytes: &[u8]) -> Result<&str> {
    if bytes.contains(&0) {
        return Err(Error::invalid("unexpected NUL byte in text geometry"));
    }
    std::str::from_utf8(bytes).map_err(|_| Error::invalid("geometry text must be UTF-8"))
}

/// Consume one newline-terminated text header without decoding the binary body.
fn header_line<'a>(bytes: &'a [u8], offset: &mut usize) -> Result<&'a str> {
    let rest = bytes
        .get(*offset..)
        .ok_or_else(|| Error::invalid("invalid header offset"))?;
    let end = rest
        .iter()
        .position(|value| *value == b'\n')
        .ok_or_else(|| Error::invalid("unterminated or missing header"))?;
    let line = text(&rest[..end])?.trim_end_matches('\r');
    *offset += end + 1;
    Ok(line)
}

#[derive(Debug)]
struct Stats {
    format: &'static str,
    encoding: &'static str,
    points: usize,
    finite: usize,
    faces: usize,
    bounds: Option<([f64; 3], [f64; 3])>,
    samples: Vec<[f64; 3]>,
    sample_limit: usize,
    notes: Vec<&'static str>,
}

impl Stats {
    fn new(format: &'static str, encoding: &'static str, sample_limit: usize) -> Self {
        Self {
            format,
            encoding,
            points: 0,
            finite: 0,
            faces: 0,
            bounds: None,
            samples: Vec::new(),
            sample_limit,
            notes: Vec::new(),
        }
    }

    fn point(&mut self, point: [f64; 3]) {
        self.points += 1;
        if !point.iter().all(|value| value.is_finite()) {
            return;
        }
        let point = point.map(|value| if value == 0.0 { 0.0 } else { value });
        self.finite += 1;
        if let Some((min, max)) = &mut self.bounds {
            for axis in 0..3 {
                min[axis] = min[axis].min(point[axis]);
                max[axis] = max[axis].max(point[axis]);
            }
        } else {
            self.bounds = Some((point, point));
        }
        if self.samples.len() < self.sample_limit {
            self.samples.push(point);
        }
    }

    fn note(&mut self, note: &'static str) {
        self.notes.push(note);
    }

    fn render(&self, size: usize) -> String {
        let mut result = format!(
            "[3D asset]\nFormat: {}\nEncoding: {}\nStatus: ok\nSource bytes: {}\nPoints: {}\nFaces: {}\nFinite points: {}\nNon-finite points: {}\n",
            self.format, self.encoding, size, self.points, self.faces, self.finite,
            self.points - self.finite
        );
        match self.bounds {
            Some((min, max)) => {
                writeln!(result, "Bounds min: [{}, {}, {}]", min[0], min[1], min[2]).unwrap();
                writeln!(result, "Bounds max: [{}, {}, {}]", max[0], max[1], max[2]).unwrap();
            }
            None => result.push_str("Bounds: unavailable (no finite points)\n"),
        }
        writeln!(
            result,
            "Sample points: {} of {} finite points",
            self.samples.len(),
            self.finite
        )
        .unwrap();
        for (index, point) in self.samples.iter().enumerate() {
            writeln!(
                result,
                "  {}: [{}, {}, {}]",
                index, point[0], point[1], point[2]
            )
            .unwrap();
        }
        for note in &self.notes {
            writeln!(result, "Note: {}", note).unwrap();
        }
        result.push_str("Note: Coordinates are in the authored local space and units; materials, colors, normals, and transforms are not reconstructed.");
        result
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn extension_matching_is_case_insensitive() {
        assert!(is_supported(Path::new("model.OBJ")));
        assert!(is_supported(Path::new("scene.blend")));
        assert!(!is_supported(Path::new("code.rs")));
        assert!(!is_supported(Path::new("model")));
    }

    #[test]
    fn non_finite_points_are_counted_but_not_sampled_or_bounded() {
        let output = describe(
            Path::new("points.xyz"),
            b"NaN 0 1\n-0 1 2\n3 inf 4\n2 3 4\n",
            1,
        );
        assert!(output.contains("Points: 4\n"));
        assert!(output.contains("Finite points: 2\nNon-finite points: 2"));
        assert!(output.contains("Bounds min: [0, 1, 2]\nBounds max: [2, 3, 4]"));
        assert!(output.contains("Sample points: 1 of 2 finite points\n  0: [0, 1, 2]"));
    }

    #[test]
    fn zero_samples_still_computes_global_bounds() {
        let output = describe(Path::new("points.xyz"), b"0 0 0\n20 -3 4\n", 0);
        assert!(output.contains("Bounds max: [20, 0, 4]"));
        assert!(output.contains("Sample points: 0 of 2 finite points"));
    }

    #[test]
    fn usd_preserves_source_without_claiming_evaluated_geometry() {
        let source = b"#usda 1.0\ndef Xform \"scene\" {}\n";
        let output = describe(Path::new("scene.usd"), source, 0);
        assert!(output.contains("Status: source-only"));
        assert!(output.ends_with(std::str::from_utf8(source).unwrap()));
        assert!(describe(Path::new("scene.usd"), b"PXR-USDC\0", 0).contains("Status: unsupported"));
    }

    #[test]
    fn native_assets_are_explicitly_unsupported() {
        for extension in ["blend", "usdc", "usdz"] {
            let output = describe(Path::new(&format!("asset.{extension}")), b"native bytes", 2);
            assert!(output.contains("Status: unsupported"));
            assert!(!output.contains("Status: ok"));
        }
    }

    #[test]
    fn robot_descriptions_preserve_links_joints_and_mesh_references() {
        let source = b"<?xml version=\"1.0\"?>\n<robot name=\"synthetic\"><link name=\"base\"><visual><geometry><mesh filename=\"package://synthetic/mesh.ply\"/></geometry></visual></link><link name=\"tip\"/><joint name=\"hinge\" type=\"revolute\"><parent link=\"base\"/><child link=\"tip\"/></joint></robot>\n";
        for extension in ["urdf", "xacro"] {
            let output = describe(Path::new(&format!("robot.{extension}")), source, 0);
            assert!(output.contains("Status: source-only"));
            assert!(output.contains("No external files are loaded"));
            assert!(output.ends_with(std::str::from_utf8(source).unwrap()));
        }
    }

    #[test]
    fn malformed_text_produces_invalid_status() {
        for bytes in [
            &b"1 2\n"[..],
            &b"1 2 x\n"[..],
            &b"1\0 2 3\n"[..],
            &b"\xff"[..],
        ] {
            assert!(describe(Path::new("points.xyz"), bytes, 3).contains("Status: invalid"));
        }
    }
}
