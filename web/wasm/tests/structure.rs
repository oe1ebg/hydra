//! Tests of the build structure and the texts of the web app (capability product-web). They read tracked files only.

use std::path::Path;

fn read(relative: &str) -> String {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    std::fs::read_to_string(root.join(relative)).unwrap()
}

/// The lines of the table `[name]` of a manifest, up to the next table header.
fn table(manifest: &str, name: &str) -> Vec<String> {
    let mut lines = manifest
        .lines()
        .skip_while(|l| l.trim() != format!("[{name}]"));
    lines.next();
    lines
        .take_while(|l| !l.trim_start().starts_with('['))
        .map(str::to_owned)
        .collect()
}

#[test]
fn the_pack_has_no_usb_feature_in_its_dependencies_and_keeps_it_for_its_tests() {
    let manifest = read("packs/hytera/Cargo.toml");
    let deps = table(&manifest, "dependencies");
    let io: Vec<&String> = deps
        .iter()
        .filter(|l| l.starts_with("rigpack-io"))
        .collect();
    assert_eq!(io.len(), 1);
    assert!(!io[0].contains("usb"), "{}", io[0]);
    let dev = table(&manifest, "dev-dependencies");
    assert!(dev.iter().any(|l| l.starts_with("rigpack-io")
        && l.contains("\"usb\"")
        && l.contains("\"integration\"")));
}

#[test]
fn the_pack_exports_no_system_opener_and_the_product_builds_it() {
    let pack = read("packs/hytera/src/lib.rs");
    assert!(!pack.contains("system_opener"));
    assert!(!pack.contains("UsbOpener"));
    let product = read("product/src/lib.rs");
    assert!(product.contains("UsbOpener::system("));
    assert!(product.contains("hydra_pack::usb_settings()"));
}

#[test]
fn the_product_keeps_the_usb_feature_in_its_dependencies() {
    let deps = table(&read("product/Cargo.toml"), "dependencies").join("\n");
    assert!(deps.contains("rigpack-cli.features = [\"usb\"]"));
    assert!(deps.contains("rigpack-io = { workspace = true, features = [\"usb\"] }"));
}

#[test]
fn the_wasm_crate_has_no_dependency_on_the_kit_wasm_binding() {
    let manifest = read("web/wasm/Cargo.toml");
    assert!(!manifest.contains("rigpack-wasm"));
    assert!(table(&manifest, "dependencies")
        .iter()
        .any(|l| l.starts_with("wasm-bindgen")));
    // the workspace forbids unsafe code; only this crate has its own lints, with the glue as the one allowed place
    assert!(table(&manifest, "lints.rust")
        .iter()
        .any(|l| l.contains("unsafe_code = \"deny\"")));
    assert!(read("web/wasm/src/lib.rs").contains("#[allow(unsafe_code)]\nmod glue"));
}

#[test]
fn the_wasm_crate_holds_the_module_of_the_product_by_path_and_no_copy() {
    let lib = read("web/wasm/src/lib.rs");
    assert!(lib.contains("#[path = \"../../../product/src/document.rs\"]"));
    assert!(lib.contains("#[path = \"../../../product/src/names.rs\"]"));
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
    let files: Vec<_> = std::fs::read_dir(dir)
        .unwrap()
        .map(|e| e.unwrap().file_name())
        .collect();
    assert_eq!(files, ["lib.rs"]);
}

#[test]
fn the_toolchain_lists_the_browser_target() {
    assert!(read("rust-toolchain.toml").contains("targets = [\"wasm32-unknown-unknown\"]"));
}

#[test]
fn the_build_output_is_not_tracked() {
    let ignore = read(".gitignore");
    let lines: Vec<&str> = ignore.lines().collect();
    for entry in ["node_modules/", "/web/app/src/module/", "/web/app/dist/"] {
        assert!(lines.contains(&entry), "{entry}");
    }
}

#[test]
fn the_kit_has_one_commit_in_the_workspace_and_in_the_page() {
    let cargo = read("Cargo.toml");
    let package = read("web/app/package.json");
    let commit = cargo
        .split("rev = \"")
        .nth(1)
        .and_then(|s| s.split('"').next())
        .unwrap();
    assert_eq!(commit.len(), 40);
    assert_eq!(package.matches(commit).count(), 2);
    assert!(read("web/app/pnpm-workspace.yaml").contains(commit));
}

#[test]
fn the_readme_has_the_web_app_section() {
    let readme = read("README.md");
    let start = readme.find("## Web app").expect("a Web app section");
    let section = &readme[start..];
    let section = &section[..section[3..].find("\n## ").map_or(section.len(), |i| i + 3)];
    assert!(section.contains("GitHub Pages"));
    assert!(section.contains("shared view"));
    assert!(section.contains("shows no decoded table"));
    assert!(section.contains("The file stays in your browser"));
    assert!(section.contains("does not connect to a radio"));
}
