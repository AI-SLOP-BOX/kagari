use std::path::PathBuf;

fn ame_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("src/ui/ame")
}

#[test]
fn all_ame_sliders_and_icon_buttons_have_a11y_labels() {
    let root = ame_root();
    let mut missing = Vec::new();
    let mut checked = 0usize;
    for entry in std::fs::read_dir(&root).unwrap() {
        let path = entry.unwrap().path();
        let mut stack = vec![path];
        while let Some(p) = stack.pop() {
            if p.is_dir() {
                for child in std::fs::read_dir(&p).unwrap() {
                    stack.push(child.unwrap().path());
                }
            } else if p.extension().and_then(|s| s.to_str()) == Some("ame") {
                let text = std::fs::read_to_string(&p).unwrap();
                let lines: Vec<&str> = text.lines().collect();
                for (i, line) in lines.iter().enumerate() {
                    let is_control = line.contains("Slider(")
                        || (line.contains("IconButton(")
                            && !line.contains("CommandSearchIconButton("));
                    if !is_control {
                        continue;
                    }
                    checked += 1;
                    let window = lines[i..(i + 3).min(lines.len())].join("\n");
                    if !window.contains(".a11y_label(") {
                        missing.push(format!("{}:{}: {}", p.display(), i + 1, line.trim()));
                    }
                }
            }
        }
    }
    assert!(checked > 0, "no AME slider/icon controls found");
    assert!(
        missing.is_empty(),
        "AME controls missing a11y_label ({} of {}):\n{}",
        missing.len(),
        checked,
        missing.join("\n")
    );
}
