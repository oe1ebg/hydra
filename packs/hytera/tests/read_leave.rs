//! Tests of the step timeouts, the block retry and the leave step as the pack declares them (capabilities
//! frame-protocol and read-gate). The pack holds no session loop: the kit's prepared read runs the steps. These
//! tests read the declaration and use no device.

mod support;

use hydra_pack::{proto, spec};

fn declaration() -> String {
    spec().dictionary("protocol.json").unwrap().to_string()
}

// REQ-2
#[test]
fn the_placeholders_are_gone_and_the_declaration_loads() {
    let _ = rigpack_proto::Protocol::from_spec(spec()).expect("the declaration loads");
    let value = spec().dictionary("protocol.json").unwrap();
    assert!(!declaration().contains("placeholder"));
    assert!(!value["framings"].as_array().unwrap().is_empty());
    assert!(!value["steps"].as_array().unwrap().is_empty());
    assert!(!value["sequences"].as_array().unwrap().is_empty());
    assert_eq!(value["schema_version"], "1.1.0");
}

// REQ-8
#[test]
fn each_step_has_its_timeout() {
    let value = spec().dictionary("protocol.json").unwrap();
    let mut seen = std::collections::BTreeSet::new();
    for step in value["steps"].as_array().unwrap() {
        let key = step["key"].as_str().unwrap();
        let ms = step["timeout_ms"].as_u64().unwrap();
        let (group, want) = if key.contains("prepare") {
            ("prepare", 30_000)
        } else if key.contains("connect") {
            ("connect", 3000)
        } else if key.contains("enter") {
            ("enter", 3000)
        } else if key.contains("leave") {
            ("leave", 3000)
        } else if key.contains("block") {
            ("block", 3000)
        } else {
            ("identity", 3000)
        };
        assert_eq!(ms, want, "step {key}");
        seen.insert(group);
    }
    for group in ["connect", "identity", "enter", "prepare", "block", "leave"] {
        assert!(seen.contains(group), "no step for {group}");
    }
}

// REQ-8
#[test]
fn the_block_retry_is_limit_2_pause_50_window_50() {
    let text = declaration();
    let start = text
        .find("\"block_retry\":{")
        .expect("block_retry is declared");
    let object = &text[start..start + text[start..].find('}').unwrap()];
    for member in ["\"limit\":2", "\"pause_ms\":50", "\"window_ms\":50"] {
        assert!(object.contains(member), "{member} missing in {object}");
    }
}

// REQ-16
#[test]
fn the_read_is_declared_with_the_kits_prepared_read_members() {
    let text = declaration();
    assert!(text.contains("\"prepared_read\""));
    for member in ["\"enter\"", "\"leave\"", "\"block_retry\""] {
        assert!(text.contains(member), "{member} is not declared");
    }
}

// REQ-16
#[test]
fn the_proto_module_has_no_session_loop_of_its_own() {
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src/proto");
    let mut files = vec![dir];
    while let Some(path) = files.pop() {
        if path.is_dir() {
            files.extend(std::fs::read_dir(&path).unwrap().map(|e| e.unwrap().path()));
        } else if path.extension().is_some_and(|e| e == "rs") {
            let source = std::fs::read_to_string(&path).unwrap();
            for banned in ["thread::sleep", "Instant::now", "reconnect", "UsbOpener"] {
                assert!(!source.contains(banned), "{} uses {banned}", path.display());
            }
        }
    }
}

// REQ-16
#[test]
fn a_lost_enter_answer_tells_the_user_to_switch_the_radio_off_and_on() {
    assert!(proto::LOST_ENTER_HINT.contains("off and on"));
}
