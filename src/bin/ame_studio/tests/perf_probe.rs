use super::*;
use std::time::Instant;

#[test]
fn perf_probe_sync_bindings() {
    let _guard = crate::ame_studio_rust_i18n::locale_lock();
    let mut app = KagariStudio::new().expect("studio app");
    app.screen = Screen::Editor;
    // warm up
    for _ in 0..5 {
        app.sync_bindings_logged();
    }
    let start = Instant::now();
    let n = 50;
    for _ in 0..n {
        app.sync_bindings_logged();
    }
    let ms = start.elapsed().as_secs_f64() * 1000.0 / f64::from(n);
    eprintln!("PERF sync_bindings avg_ms={ms:.3}");

    let start = Instant::now();
    let n = 30;
    for _ in 0..n {
        app.handle_action(HostAction { name: "add_shape_layer".to_owned(), value: None, target: None }).unwrap();
    }
    let ms = start.elapsed().as_secs_f64() * 1000.0 / f64::from(n);
    eprintln!("PERF add_shape_layer avg_ms={ms:.3}");

    let start = Instant::now();
    let n = 30;
    for _ in 0..n {
        app.handle_action(HostAction { name: "undo_project".to_owned(), value: None, target: None }).unwrap();
        app.handle_action(HostAction { name: "redo_project".to_owned(), value: None, target: None }).unwrap();
    }
    let ms = start.elapsed().as_secs_f64() * 1000.0 / f64::from(n * 2);
    eprintln!("PERF undo_redo avg_ms={ms:.3}");

    let start = Instant::now();
    let n = 30;
    for _ in 0..n {
        app.handle_action(HostAction { name: "toggle_command_palette".to_owned(), value: None, target: None }).unwrap();
        app.handle_action(HostAction { name: "toggle_command_palette".to_owned(), value: None, target: None }).unwrap();
    }
    let ms = start.elapsed().as_secs_f64() * 1000.0 / f64::from(n * 2);
    eprintln!("PERF toggle_command_palette avg_ms={ms:.3}");
}
