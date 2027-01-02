use super::*;

#[test]
fn all_declared_ame_bindings_are_referenced_by_rust() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
    let mut declared = std::collections::BTreeSet::new();
    fn visit(dir: &std::path::Path, out: &mut std::collections::BTreeSet<String>) {
        for entry in std::fs::read_dir(dir).expect("read_dir") {
            let path = entry.expect("entry").path();
            if path.is_dir() {
                visit(&path, out);
            } else if path.extension().and_then(|e| e.to_str()) == Some("ame") {
                let text = std::fs::read_to_string(&path).expect("read .ame");
                for line in text.lines() {
                    if let Some(rest) = line.trim().strip_prefix("bind ") {
                        if let Some(name) = rest.split(':').next() {
                            out.insert(name.trim().to_owned());
                        }
                    }
                }
            }
        }
    }
    visit(&root.join("src/ui/ame"), &mut declared);
    let mut rust_src = std::fs::read_to_string(root.join("src/bin/ame_studio.rs")).expect("root");
    fn visit_rs(dir: &std::path::Path, out: &mut String) {
        for entry in std::fs::read_dir(dir).expect("read_dir") {
            let path = entry.expect("entry").path();
            if path.is_dir() {
                visit_rs(&path, out);
            } else if path.extension().and_then(|e| e.to_str()) == Some("rs") {
                out.push_str(&std::fs::read_to_string(&path).expect("read .rs"));
            }
        }
    }
    visit_rs(&root.join("src/bin/ame_studio"), &mut rust_src);
    let missing = declared
        .iter()
        .filter(|name| !rust_src.contains(&format!("\"{name}\"")))
        .cloned()
        .collect::<Vec<_>>();
    assert!(
        missing.is_empty(),
        "declared AME bindings with no Rust reference: {missing:?}"
    );
}

#[test]
fn ofx_param_and_modal_scrim_bindings_are_synced() {
    let app = KagariStudio::new().expect("studio");
    let expected = kagari_vfx::core::openfx_bridge::plugin::list_defined_ofx_params().len();
    assert_eq!(
        app.ui.binding("has_ofx_params"),
        Some(&Value::Bool(expected > 0))
    );
    assert_eq!(app.ui.binding("ofx_param_items"), Some(&Value::List(Vec::new())));
    assert_eq!(app.ui.binding("modal_scrim_opacity"), Some(&Value::Float(0.78)));
}
