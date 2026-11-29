mod common;

use common::{body, includes, TestDir};

const TRIANGLE_OBJ: &str = "# synthetic triangle\nv 0 0 0\nv 2 0 0\nv 0 3 0\nf 1 2 3\n";
const ROBOT: &str = r#"<?xml version="1.0"?>
<robot name="synthetic_robot">
  <link name="base"/>
  <link name="tool">
    <visual><geometry><mesh filename="package://synthetic_robot/meshes/tool.stl" scale="1 1 1"/></geometry></visual>
  </link>
  <joint name="tool_joint" type="fixed"><parent link="base"/><child link="tool"/></joint>
</robot>
"#;

#[test]
fn geometry_is_opt_in_and_regular_source_text_is_unchanged() {
    let directory = TestDir::new();
    directory.write("input/mesh.OBJ", TRIANGLE_OBJ);
    directory.write("input/points.xyz", "-1 2 3\n4 5 6\n");
    directory.write("input/main.rs", "fn main() {}\n");
    let default = directory.report(&["-d", "input"]);
    assert!(!includes(&default, "mesh.OBJ"));
    assert!(!includes(&default, "points.xyz"));
    let report = directory.report(&["-d", "input", "--include-3d"]);
    assert_eq!(body(&default, "main.rs"), body(&report, "main.rs"));
    let mesh = body(&report, "mesh.OBJ");
    assert!(mesh.contains("Format: OBJ\n"));
    assert!(mesh.contains("Status: ok\n"));
    assert!(mesh.contains("Points: 3\nFaces: 1\n"));
    assert!(mesh.contains("Bounds max: [2, 3, 0]\n"));
    assert!(body(&report, "points.xyz").contains("Points: 2\n"));
}

#[test]
fn sample_limit_changes_only_samples_not_global_statistics() {
    let directory = TestDir::new();
    directory.write("input/points.xyz", "-2 0 1\n10 5 7\n0 -3 2\n");
    let one = directory.report(&["-d", "input", "--include-3d", "--3d-samples", "1"]);
    let zero = directory.report(&["-d", "input", "--include-3d", "--3d-samples", "0"]);
    for report in [&one, &zero] {
        let points = body(report, "points.xyz");
        assert!(points.contains("Points: 3\n"));
        assert!(points.contains("Bounds min: [-2, -3, 1]\nBounds max: [10, 5, 7]\n"));
    }
    assert!(one.contains("Sample points: 1 of 3 finite points\n  0: [-2, 0, 1]\n"));
    assert!(!one.contains("  1: ["));
    assert!(zero.contains("Sample points: 0 of 3 finite points\n"));
    assert!(!zero.contains("  0: ["));
}

#[test]
fn explicit_cli_exclusions_still_apply_to_optional_geometry() {
    let directory = TestDir::new();
    directory.write("input/mesh.obj", TRIANGLE_OBJ);
    directory.write("input/points.xyz", "0 0 0\n");
    let excluded = directory.report(&["-d", "input", "--include-3d", "-i", ".obj"]);
    assert!(!includes(&excluded, "mesh.obj"));
    assert!(includes(&excluded, "points.xyz"));
    let included = directory.report(&[
        "-d",
        "input",
        "--include-3d",
        "-i",
        ".obj",
        "--ignore-files",
        "mesh.obj",
        "--whitelist-filenames",
        "mesh.obj",
    ]);
    assert!(body(&included, "mesh.obj").contains("Status: ok\n"));
    let filename_excluded = directory.report(&[
        "-d",
        "input",
        "--include-3d",
        "--ignore-files",
        "points.xyz",
    ]);
    assert!(!includes(&filename_excluded, "points.xyz"));
}

#[test]
fn config_blacklists_survive_3d_mode_and_empty_allowlist_is_not_narrowed() {
    let directory = TestDir::new();
    directory.write("rules.toml", "[whitelist]\nextensions=[]\nfiles=['forced.obj']\n[blacklist]\nextensions=['obj']\nfiles=['forced.obj']\ndirectories=['hidden']\n");
    directory.write("input/mesh.obj", TRIANGLE_OBJ);
    directory.write("input/forced.obj", TRIANGLE_OBJ);
    directory.write("input/points.xyz", "0 0 0\n");
    directory.write("input/custom.unknown", "still unrestricted\n");
    directory.write("input/extensionless", "also unrestricted\n");
    directory.write("input/hidden/points.xyz", "9 9 9\n");
    let report = directory.report(&["-d", "input", "--config", "rules.toml", "--include-3d"]);
    assert!(!includes(&report, "mesh.obj"));
    assert!(body(&report, "forced.obj").contains("Status: ok\n"));
    assert!(includes(&report, "points.xyz"));
    assert!(includes(&report, "custom.unknown"));
    assert!(includes(&report, "extensionless"));
    assert!(!includes(&report, "hidden/points.xyz"));
}

#[test]
fn binary_geometry_is_decoded_before_the_generic_nul_probe() {
    let directory = TestDir::new();
    directory.write("input/triangle.stl", binary_stl());
    directory.write("input/little.ply", binary_ply(true));
    directory.write("input/big.ply", binary_ply(false));
    directory.write("input/cloud.pcd", binary_pcd());
    let report = directory.report(&["-d", "input", "--include-3d", "--3d-samples", "1"]);
    assert!(!report.contains("[Binary file skipped]"));
    for filename in ["triangle.stl", "little.ply", "big.ply"] {
        let mesh = body(&report, filename);
        assert!(mesh.contains("Status: ok\n"), "{filename}: {mesh}");
        assert!(mesh.contains("Points: 3\nFaces: 1\n"), "{filename}: {mesh}");
        assert!(mesh.contains("Bounds min: [0, 0, 0]\nBounds max: [2, 3, 0]\n"));
    }
    let cloud = body(&report, "cloud.pcd");
    assert!(cloud.contains("Status: ok\n"));
    assert!(cloud.contains("Points: 2\nFaces: 0\n"));
    assert!(cloud.contains("Bounds min: [-1, 2, 3]\nBounds max: [4, 5, 6]\n"));
}

#[test]
fn urdf_remains_complete_in_default_and_optional_3d_reports() {
    let directory = TestDir::new();
    directory.write("input/robot.urdf", ROBOT);
    let default = directory.report(&["-d", "input"]);
    assert_eq!(body(&default, "robot.urdf"), ROBOT);
    let report = directory.report(&["-d", "input", "--include-3d"]);
    let robot = body(&report, "robot.urdf");
    assert!(robot.contains("Format: URDF\n"));
    assert!(robot.contains("Status: source-only\n"));
    assert!(robot.ends_with(ROBOT));
    assert!(robot.contains("No external files are loaded."));
}

#[test]
fn usd_and_xacro_source_is_retained_without_resolving_external_content() {
    let directory = TestDir::new();
    let usd = "#usda 1.0\ndef Xform \"Root\" (references = @../outside/source.usda@) {}\n";
    let xacro = "<robot xmlns:xacro=\"http://www.ros.org/wiki/xacro\"><xacro:include filename=\"../outside/robot.xacro\"/><link name=\"${link_name}\"/></robot>\n";
    directory.write("input/scene.usda", usd);
    directory.write("input/scene.usd", usd);
    directory.write("input/robot.xacro", xacro);
    directory.write("outside/source.usda", "synthetic external source marker\n");
    directory.write("outside/robot.xacro", "synthetic external robot marker\n");
    let report = directory.report(&["-d", "input", "--include-3d"]);
    for name in ["scene.usda", "scene.usd"] {
        let layer = body(&report, name);
        assert!(layer.contains("Status: source-only\n"));
        assert!(layer.ends_with(usd));
    }
    let robot = body(&report, "robot.xacro");
    assert!(robot.contains("Format: XACRO\n"));
    assert!(robot.ends_with(xacro));
    assert!(!report.contains("synthetic external source marker"));
    assert!(!report.contains("synthetic external robot marker"));
}

#[test]
fn invalid_and_unsupported_assets_do_not_abort_other_files() {
    let directory = TestDir::new();
    directory.write("input/bad.obj", "v 0 0 0\nf 1 2 999\n");
    directory.write("input/native.blend", b"BLENDER-v300\0synthetic");
    directory.write("input/native.usdc", b"PXR-USDC\0synthetic");
    directory.write("input/native.usd", b"PXR-USDC\0synthetic");
    directory.write("input/package.usdz", b"PK\x03\x04synthetic");
    directory.write(
        "input/compressed.pcd",
        "VERSION .7\nDATA binary_compressed\n",
    );
    directory.write("input/healthy.rs", "fn healthy() {}\n");
    let report = directory.report(&["-d", "input", "--include-3d"]);
    assert!(body(&report, "bad.obj").contains("Status: invalid\n"));
    for filename in [
        "native.blend",
        "native.usdc",
        "native.usd",
        "package.usdz",
        "compressed.pcd",
    ] {
        assert!(
            body(&report, filename).contains("Status: unsupported\n"),
            "{filename}"
        );
    }
    assert_eq!(body(&report, "healthy.rs"), "fn healthy() {}\n");
}

#[test]
fn size_limit_is_applied_before_geometry_parsing() {
    let directory = TestDir::new();
    directory.write("input/mesh.obj", TRIANGLE_OBJ);
    let report = directory.report(&["-d", "input", "--include-3d", "--max-size", "1"]);
    assert_eq!(
        body(&report, "mesh.obj"),
        "[File size exceeds limit; skipped]\n"
    );
    assert!(!report.contains("[3D asset]"));
}

#[test]
fn sample_arguments_are_validated_by_the_cli() {
    let directory = TestDir::new();
    for args in [
        vec!["--3d-samples", "1"],
        vec!["--include-3d", "--3d-samples", "1001"],
        vec!["--include-3d", "--3d-samples", "not-a-number"],
        vec!["--include-3d", "--3d-samples=-1"],
    ] {
        let output = directory.run(&args);
        assert_eq!(output.status.code(), Some(2));
        assert!(!directory.path.join("summary.txt").exists());
    }
}

fn binary_stl() -> Vec<u8> {
    let mut bytes = vec![0; 80];
    // A binary STL header is allowed to start with the ASCII keyword.
    bytes[..15].copy_from_slice(b"solid synthetic");
    bytes.extend_from_slice(&1u32.to_le_bytes());
    for value in [
        0.0f32, 0.0, 1.0, 0.0, 0.0, 0.0, 2.0, 0.0, 0.0, 0.0, 3.0, 0.0,
    ] {
        bytes.extend_from_slice(&value.to_le_bytes());
    }
    bytes.extend_from_slice(&0u16.to_le_bytes());
    bytes
}

fn binary_ply(little_endian: bool) -> Vec<u8> {
    let format = if little_endian {
        "binary_little_endian"
    } else {
        "binary_big_endian"
    };
    let mut bytes = format!("ply\nformat {format} 1.0\nelement vertex 3\nproperty float x\nproperty float y\nproperty float z\nelement face 1\nproperty list uchar int vertex_indices\nend_header\n").into_bytes();
    for value in [0.0f32, 0.0, 0.0, 2.0, 0.0, 0.0, 0.0, 3.0, 0.0] {
        bytes.extend_from_slice(&if little_endian {
            value.to_le_bytes()
        } else {
            value.to_be_bytes()
        });
    }
    bytes.push(3);
    for index in 0i32..3 {
        bytes.extend_from_slice(&if little_endian {
            index.to_le_bytes()
        } else {
            index.to_be_bytes()
        });
    }
    bytes
}

fn binary_pcd() -> Vec<u8> {
    let mut bytes = b"VERSION .7\nFIELDS x y z\nSIZE 4 4 4\nTYPE F F F\nCOUNT 1 1 1\nWIDTH 2\nHEIGHT 1\nPOINTS 2\nDATA binary\n".to_vec();
    for value in [-1.0f32, 2.0, 3.0, 4.0, 5.0, 6.0] {
        bytes.extend_from_slice(&value.to_le_bytes());
    }
    bytes
}
