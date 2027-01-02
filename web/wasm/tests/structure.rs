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

/// True when the text has the Pages host preceded by a subdomain label. The host is built from parts, so that this
/// source does not match itself.
fn has_pages_subdomain(text: &str) -> bool {
    let host = format!("{}.{}", "github", "io");
    let mut from = 0;
    while let Some(i) = text[from..].find(&host) {
        let at = from + i;
        let before = &text.as_bytes()[..at];
        if before.len() >= 2
            && before[before.len() - 1] == b'.'
            && (before[before.len() - 2].is_ascii_alphanumeric()
                || before[before.len() - 2] == b'-')
        {
            return true;
        }
        from = at + host.len();
    }
    false
}

fn files_under(relative: &str, extensions: &[&str], out: &mut Vec<String>) {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    for entry in std::fs::read_dir(root.join(relative)).unwrap() {
        let entry = entry.unwrap();
        let name = entry.file_name().into_string().unwrap();
        if ["node_modules", "dist", "module", "target"].contains(&name.as_str()) {
            continue;
        }
        let path = format!("{relative}/{name}");
        if entry.file_type().unwrap().is_dir() {
            files_under(&path, extensions, out);
        } else if extensions.iter().any(|e| name.ends_with(e)) {
            out.push(path);
        }
    }
}

#[test]
fn the_pages_host_is_never_written_with_a_subdomain() {
    let mut files: Vec<String> = [
        "README.md",
        ".github/workflows/pages.yml",
        "openspec/specs/product-web/spec.md",
    ]
    .map(str::to_owned)
    .to_vec();
    // the pnpm lock file is left out on purpose: a dependency's homepage could match
    files_under(
        "web/app",
        &[".ts", ".svelte", ".html", ".json", ".yaml", ".rs"],
        &mut files,
    );
    files.retain(|f| !f.ends_with("pnpm-lock.yaml"));
    files_under("web/wasm", &[".rs", ".toml"], &mut files);
    files_under(
        "tools",
        &[
            "check_web_build.py",
            "test_check_web_build.py",
            "check_pages_workflow.py",
            "test_check_pages_workflow.py",
            "pages_plan.py",
            "pages_index.py",
            "pages_publish.py",
            "pages_comment.py",
            "pages_api.py",
            "pages_missing.py",
            "test_pages_plan.py",
            "test_pages_publish.py",
            "test_pages_comment.py",
        ],
        &mut files,
    );
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    for entry in std::fs::read_dir(root.join("openspec/changes/archive")).unwrap() {
        let name = entry.unwrap().file_name().into_string().unwrap();
        if name.contains("product-web") {
            files_under(
                &format!("openspec/changes/archive/{name}"),
                &[".md"],
                &mut files,
            );
        }
    }
    assert!(files.len() > 15, "{files:?}");
    for file in &files {
        assert!(!has_pages_subdomain(&read(file)), "{file}");
    }
    assert!(has_pages_subdomain(&format!(
        "https://x.{}.{}/",
        "github", "io"
    )));
    assert!(!has_pages_subdomain("the github.io host"));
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
    assert!(section.contains("About"));
    assert!(section.contains("Deployments"));
    assert!(!has_pages_subdomain(section));
    assert!(section.contains("local view"));
    assert!(section.contains("shared view"));
    assert!(section.contains("For another person"));
    for table in ["digital channels", "analog channels", "contacts", "zones"] {
        assert!(section.contains(table), "{table}");
    }
    assert!(section.contains("Hidden values stay hidden in both views"));
    assert!(!section.contains("shows no decoded table"));
    assert!(!section.contains("It shows no decoded table"));
    assert!(!section.contains("shared view\nonly"));
    assert!(section.contains("The file stays in your browser"));
    assert!(section.contains("does not connect to a radio"));
    assert!(section.contains("main/"));
    assert!(section.contains("pr/"));
    assert!(section.contains("release/"));
}
