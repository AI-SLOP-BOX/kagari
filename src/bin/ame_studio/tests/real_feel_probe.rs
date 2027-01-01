use super::*;
use ame_ui::app::{CanvasPointerEvent, CanvasPointerKind, CanvasPointerPhase, Viewport};
use ame_ui::event::KeyModifiers;
use ame_ui::testing::UiTestHarness;
use std::time::Instant;

fn mean(v: &[f64]) -> f64 {
    if v.is_empty() { 0.0 } else { v.iter().sum::<f64>() / v.len() as f64 }
}
fn p50(v: &[f64]) -> f64 {
    if v.is_empty() { return 0.0; }
    let mut s = v.to_vec();
    s.sort_by(|a, b| a.total_cmp(b));
    s[s.len() / 2]
}
fn p95(v: &[f64]) -> f64 {
    if v.is_empty() { return 0.0; }
    let mut s = v.to_vec();
    s.sort_by(|a, b| a.total_cmp(b));
    s[((0.95 * s.len() as f64).ceil() as usize).saturating_sub(1).min(s.len() - 1)]
}
fn cevent(phase: CanvasPointerPhase, x: f64, y: f64, button: bool) -> CanvasPointerEvent {
    CanvasPointerEvent {
        phase,
        kind: CanvasPointerKind::Mouse,
        pointer_id: None,
        x,
        y,
        button: if button { Some(ame_ui::event::PointerButton::Primary) } else { None },
        modifiers: KeyModifiers::default(),
        pressure: None,
        tilt: None,
        coalesced_samples: Vec::new(),
        click_count: 1,
        space_pressed: false,
        delta_x: 0.0,
        delta_y: 0.0,
        locked: false,
    }
}

#[test]
#[ignore = "p19 real GPU scrub benchmark + snapshot"]
fn p19_scrub_gpu_bench_and_shot() {
    std::thread::Builder::new()
        .stack_size(32 * 1024 * 1024)
        .spawn(|| {
            let mut app = KagariStudio::new().expect("studio");
            app.background_render = false;
            invoke(&mut app, "back_to_editor", None);
            for _ in 0..5 {
                invoke(&mut app, "add_solid_layer", None);
                invoke(&mut app, "add_text_layer", None);
                invoke(&mut app, "add_shape_layer", None);
                invoke(&mut app, "add_solid_layer", None);
            }
            app.sync_bindings().unwrap();
            let mut harness = UiTestHarness::new(app, Viewport { width: 1600, height: 1000 }).unwrap();
            for _ in 0..8 { let _ = harness.render_frame_no_readback(); }

            // Count ViewTree nodes
            fn cnt(n: &ame_ui::view::ViewNode) -> usize { 1 + n.children.iter().map(cnt).sum::<usize>() }
            let node_count = cnt(&harness.tree().root);
            println!("P19_METRIC editor_viewtree_nodes={}", node_count);

            // Real scrub loop: app Moved -> render_frame_no_readback (sync_view_tree included)
            harness.app_mut().on_canvas_pointer_event("kagari.timeline", cevent(CanvasPointerPhase::Down, 100.0, 5.0, true));
            harness.render_frame_no_readback().unwrap();
            assert!(harness.app().timeline_scrubbing, "scrub must engage");
            let mut e2e = Vec::new();
            let mut rec = Vec::new();
            let mut gpu = Vec::new();
            let mut tot = Vec::new();
            let mut s_nodes = Vec::new();
            let mut s_layout = Vec::new();
            let mut s_paint = Vec::new();
            let mut scrubs = Vec::new();
            for i in 0..30 {
                let t0 = Instant::now();
                harness.app_mut().on_canvas_pointer_event("kagari.timeline", cevent(CanvasPointerPhase::Moved, 100.0 + i as f64 * 8.0, 5.0, false));
                let s = harness.render_frame_no_readback().unwrap();
                e2e.push(t0.elapsed().as_secs_f64() * 1000.0);
                rec.push(s.record_ms);
                gpu.push(s.gpu_ms);
                tot.push(s.total_ms);
                let st = harness.last_frame_stages();
                s_nodes.push(st.nodes_ms);
                s_layout.push(st.layout_ms);
                s_paint.push(st.paint_ms);
                if i == 15 { scrubs.push(harness.app().current_frame); }
            }
            assert!(scrubs[0] > 0, "scrub frame must advance");
            println!(
                "P19_METRIC scrub_handler_e2e mean={:.2} p50={:.2} p95={:.2} | frame record mean={:.2} p50={:.2} | gpu mean={:.2} | total mean={:.2} p50={:.2} p95={:.2} | stages nodes={:.2} layout={:.2} paint={:.2} (cpu_est={:.2}ms) frame_sample={}",
                mean(&e2e), p50(&e2e), p95(&e2e), mean(&rec), p50(&rec), mean(&gpu),
                mean(&tot), p50(&tot), p95(&tot), mean(&s_nodes), mean(&s_layout), mean(&s_paint),
                mean(&tot) - mean(&gpu), scrubs.first().copied().unwrap_or(0)
            );

            // Mid-drag frame: the scrub canvas must cover the timecode fields
            let _ = harness.render_frame_png(std::path::Path::new("/tmp/p19_scrub_shot.png"));
            std::thread::sleep(std::time::Duration::from_millis(200));
            harness.app_mut().on_tick();
            println!(
                "P19_METRIC settle_sync current_time={:?} status_frame={:?} scrub_active={:?}",
                harness.app().ui.binding("current_time"),
                harness.app().ui.binding("status_frame"),
                harness.app().ui.binding("scrub_active"),
            );
            // Reset to a clean settled frame for pixel comparison
            harness.app_mut().on_canvas_pointer_event("kagari.timeline", cevent(CanvasPointerPhase::Up, 120.0, 5.0, true));
            harness.app_mut().current_frame = 0;
            harness.app_mut().sync_bindings().unwrap();
            harness.reset_animation_clock();
            for _ in 0..5 { let _ = harness.render_frame_no_readback(); }
            harness.render_frame_png(std::path::Path::new("/tmp/p19_shot.png")).expect("render png");
            println!("P19_METRIC saved /tmp/p19_shot.png");
        })
        .unwrap()
        .join()
        .unwrap();
}



#[test]
#[ignore = "p29 graph/effects/dockspace workspace snapshots"]
fn p29_workspace_shots() {
    std::thread::Builder::new()
        .stack_size(32 * 1024 * 1024)
        .spawn(|| {
            let mut app = KagariStudio::new().expect("studio");
            app.background_render = false;
            invoke(&mut app, "back_to_editor", None);
            for _ in 0..5 {
                invoke(&mut app, "add_solid_layer", None);
                invoke(&mut app, "add_text_layer", None);
                invoke(&mut app, "add_shape_layer", None);
                invoke(&mut app, "add_solid_layer", None);
            }
            app.sync_bindings().unwrap();
            let mut harness = UiTestHarness::new(app, Viewport { width: 1600, height: 1000 }).unwrap();
            for _ in 0..4 { let _ = harness.render_frame_no_readback(); }
            for (ws, file) in [
                ("workspace_graph", "/tmp/ws_graph.png"),
                ("workspace_effects", "/tmp/ws_effects.png"),
                ("workspace_dock", "/tmp/ws_dock.png"),
            ] {
                invoke(harness.app_mut(), ws, None);
                if ws == "workspace_graph" {
                    for f in [0, 30, 60] {
                        harness.app_mut().current_frame = f;
                        invoke(harness.app_mut(), "graph_add_keyframe", None);
                        invoke(harness.app_mut(), "graph_set_easy_ease", None);
                    }
                    harness.app_mut().current_frame = 24;
                }
                harness.app_mut().sync_bindings().unwrap();
                for _ in 0..8 { let _ = harness.render_frame_no_readback(); }
                fn cnt(n: &ame_ui::view::ViewNode) -> usize { 1 + n.children.iter().map(cnt).sum::<usize>() }
                let nodes = cnt(&harness.tree().root);
                harness.render_frame_png(std::path::Path::new(file)).expect("render ws png");
                println!("P29_SHOT ws={ws} nodes={nodes} path={file}");
            }
        })
        .unwrap()
        .join()
        .unwrap();
}

#[test]
#[ignore = "p20 viewtree census"]
fn p20_census() {
    use ame_ui::view::ViewNode;
    std::thread::Builder::new()
        .stack_size(32 * 1024 * 1024)
        .spawn(|| {
            let mut app = KagariStudio::new().expect("studio");
            app.background_render = false;
            invoke(&mut app, "back_to_editor", None);
            for _ in 0..5 {
                invoke(&mut app, "add_solid_layer", None);
                invoke(&mut app, "add_text_layer", None);
                invoke(&mut app, "add_shape_layer", None);
                invoke(&mut app, "add_solid_layer", None);
            }
            app.sync_bindings().unwrap();
            let mut harness = UiTestHarness::new(app, Viewport { width: 1600, height: 1000 }).unwrap();
            for _ in 0..8 { let _ = harness.render_frame_no_readback(); }

            fn kind_name(n: &ViewNode) -> String {
                let s = format!("{:?}", n.kind);
                s.split(|c| c == '{' || c == '(' || c == ' ').next().unwrap_or("?").to_string()
            }
            fn size(n: &ViewNode) -> usize { 1 + n.children.iter().map(size).sum::<usize>() }
            fn collect<'a>(n: &'a ViewNode, hist: &mut std::collections::HashMap<String, usize>, wrappers: &mut (usize, usize), path: &mut Vec<&'static str>, big: &mut Vec<(usize, String, String)>) {
                let k = kind_name(n);
                *hist.entry(k.clone()).or_insert(0) += 1;
                if n.children.len() == 1 && (k == "Stack" || k == "Conditional" || k == "LayoutLimits" || k == "Grow" || k == "MaxWidth") {
                    wrappers.0 += 1;
                }
                if n.children.is_empty() && (k == "Stack" || k == "Conditional") { wrappers.1 += 1; }
                let sz = size(n);
                if sz >= 25 {
                    let chain: Vec<String> = path.iter().rev().take(4).rev().map(|s| s.to_string()).collect();
                    big.push((sz, k.clone(), chain.join(">")));
                }
                for c in &n.children {
                    let ck = kind_name(c);
                    // leak-free: store &'static str via Box::leak only for census test
                    let leaked: &'static str = Box::leak(ck.into_boxed_str());
                    path.push(leaked);
                    collect(c, hist, wrappers, path, big);
                    path.pop();
                }
            }
            let tree = harness.tree();
            let total = size(&tree.root);
            let mut hist = std::collections::HashMap::new();
            let mut wrappers = (0usize, 0usize);
            let mut big = Vec::new();
            let leaked: &'static str = Box::leak(kind_name(&tree.root).into_boxed_str());
            let mut path: Vec<&'static str> = vec![leaked];
            collect(&tree.root, &mut hist, &mut wrappers, &mut path, &mut big);
            let mut hist_vec: Vec<(String, usize)> = hist.into_iter().collect();
            hist_vec.sort_by(|a, b| b.1.cmp(&a.1));
            println!("P20_CENSUS total_nodes={}", total);
            println!("P20_CENSUS hist={:?}", hist_vec.iter().take(18).collect::<Vec<_>>());
            println!("P20_CENSUS single_child_wrappers={} empty_wrappers={}", wrappers.0, wrappers.1);
            big.sort_by(|a, b| b.0.cmp(&a.0));
            big.truncate(28);
            for (sz, k, chain) in big {
                println!("P20_CENSUS big size={} kind={} chain={}", sz, k, chain);
            }
            // handler / sync breakdown on a scrub tick
            harness.app_mut().on_canvas_pointer_event("kagari.timeline", cevent(CanvasPointerPhase::Down, 100.0, 5.0, true));
            harness.render_frame_no_readback().unwrap();
            let mut h_ms = Vec::new();
            let mut s_ms = Vec::new();
            let mut sel_ms = Vec::new();
            for i in 0..20 {
                let t0 = Instant::now();
                harness.app_mut().on_canvas_pointer_event("kagari.timeline", cevent(CanvasPointerPhase::Moved, 100.0 + i as f64 * 8.0, 5.0, false));
                h_ms.push(t0.elapsed().as_secs_f64() * 1000.0);
                let t1 = Instant::now();
                harness.app_mut().sync_bindings().unwrap();
                s_ms.push(t1.elapsed().as_secs_f64() * 1000.0);
                let t2 = Instant::now();
                harness.app_mut().sync_selected_layer_controls();
                sel_ms.push(t2.elapsed().as_secs_f64() * 1000.0);
            }
            println!("P20_CENSUS handler_mean={:.2}ms sync_bindings_mean={:.2}ms sync_selected_mean={:.2}ms", mean(&h_ms), mean(&s_ms), mean(&sel_ms));
        })
        .unwrap()
        .join()
        .unwrap();
}


#[test]
#[ignore = "p20 build/validate micro + skeleton census"]
fn p20_micro() {
    use ame_ui::app::App as _;
    use ame_ui::view::ViewNode;
    std::thread::Builder::new()
        .stack_size(32 * 1024 * 1024)
        .spawn(|| {
            let mut app = KagariStudio::new().expect("studio");
            app.background_render = false;
            invoke(&mut app, "back_to_editor", None);
            for _ in 0..5 {
                invoke(&mut app, "add_solid_layer", None);
                invoke(&mut app, "add_text_layer", None);
                invoke(&mut app, "add_shape_layer", None);
                invoke(&mut app, "add_solid_layer", None);
            }
            app.sync_bindings().unwrap();
            let mut harness = UiTestHarness::new(app, Viewport { width: 1600, height: 1000 }).unwrap();
            for _ in 0..8 { let _ = harness.render_frame_no_readback(); }

            fn kind_name(n: &ViewNode) -> String {
                let s = format!("{:?}", n.kind);
                s.split(|c| c == '{' || c == '(' || c == ' ').next().unwrap_or("?").to_string()
            }
            fn size(n: &ViewNode) -> usize { 1 + n.children.iter().map(size).sum::<usize>() }
            fn depth_of(n: &ViewNode, target_id: u64, d: usize) -> Option<usize> {
                if n.id.0 == target_id { return Some(d); }
                for c in &n.children {
                    if let Some(r) = depth_of(c, target_id, d + 1) { return Some(r); }
                }
                None
            }
            let tree = harness.tree();
            let total = size(&tree.root);
            let mut branches: Vec<(usize, usize, String, usize)> = Vec::new();
            fn walk(n: &ViewNode, depth: usize, total: usize, branches: &mut Vec<(usize, usize, String, usize)>, empty_parents: &mut std::collections::HashMap<String, usize>, root: &ViewNode) {
                let k = kind_name(n);
                let sz = size(n);
                if n.children.len() >= 2 && sz >= 18 {
                    branches.push((sz, depth, k.clone(), n.children.len()));
                }
                if n.children.is_empty() && (k == "Stack" || k == "Conditional") {
                    *empty_parents.entry(format!("{}>{}", k, depth)).or_insert(0) += 1;
                }
                for c in &n.children {
                    walk(c, depth + 1, total, branches, empty_parents, root);
                }
            }
            let mut empty_parents = std::collections::HashMap::new();
            walk(&tree.root, 0, total, &mut branches, &mut empty_parents, &tree.root);
            branches.sort_by(|a, b| b.0.cmp(&a.0));
            println!("P20_MICRO total_nodes={}", total);
            for (sz, d, k, kids) in branches.iter().take(35) {
                println!("P20_MICRO branch size={} depth={} kind={} kids={}", sz, d, k, kids);
            }
            let mut ep: Vec<_> = empty_parents.into_iter().collect();
            ep.sort();
            println!("P20_MICRO empty_wrappers={:?}", ep);

            // Build/validate/clone micro benchmark on a scrub tick
            harness.app_mut().on_canvas_pointer_event("kagari.timeline", cevent(CanvasPointerPhase::Down, 100.0, 5.0, true));
            harness.render_frame_no_readback().unwrap();
            let mut build = Vec::new();
            let mut val = Vec::new();
            let mut clone = Vec::new();
            let mut handler = Vec::new();
            for i in 0..20 {
                let t0 = Instant::now();
                harness.app_mut().on_canvas_pointer_event("kagari.timeline", cevent(CanvasPointerPhase::Moved, 100.0 + i as f64 * 8.0, 5.0, false));
                handler.push(t0.elapsed().as_secs_f64() * 1000.0);
                let t1 = Instant::now();
                let arc = harness.app_mut().try_shared_view_tree_arc().unwrap().unwrap();
                build.push(t1.elapsed().as_secs_f64() * 1000.0);
                let t2 = Instant::now();
                arc.validate().unwrap();
                val.push(t2.elapsed().as_secs_f64() * 1000.0);
                let t3 = Instant::now();
                let cloned = (*arc).clone();
                clone.push(t3.elapsed().as_secs_f64() * 1000.0);
                std::hint::black_box(&cloned);
            }
            println!("P20_MICRO handler={:.2}ms build_view_tree={:.2}ms validate={:.2}ms clone={:.2}ms", mean(&handler), mean(&build), mean(&val), mean(&clone));
        })
        .unwrap()
        .join()
        .unwrap();
}


#[test]
#[ignore = "p20 paint profile loop"]
fn p20_paint_profile() {
    std::thread::Builder::new()
        .stack_size(32 * 1024 * 1024)
        .spawn(|| {
            let mut app = KagariStudio::new().expect("studio");
            app.background_render = false;
            invoke(&mut app, "back_to_editor", None);
            for _ in 0..5 {
                invoke(&mut app, "add_solid_layer", None);
                invoke(&mut app, "add_text_layer", None);
                invoke(&mut app, "add_shape_layer", None);
                invoke(&mut app, "add_solid_layer", None);
            }
            app.sync_bindings().unwrap();
            let mut harness = UiTestHarness::new(app, Viewport { width: 1600, height: 1000 }).unwrap();
            for _ in 0..8 { let _ = harness.render_frame_no_readback(); }
            let stats = harness.renderer().repaint_boundary_stats();
            println!("P20_PROFILE stats before scrub: {:?}", stats);
            harness.app_mut().on_canvas_pointer_event("kagari.timeline", cevent(CanvasPointerPhase::Down, 100.0, 5.0, true));
            harness.render_frame_no_readback().unwrap();
            eprintln!("P20_PROFILE loop_start");
            let n: usize = std::env::var("P20_LOOP").ok().and_then(|s| s.parse().ok()).unwrap_or(240);
            for i in 0..n {
                harness.app_mut().on_canvas_pointer_event("kagari.timeline", cevent(CanvasPointerPhase::Moved, 100.0 + (i % 40) as f64 * 8.0, 5.0, false));
                let _ = harness.render_frame_no_readback().unwrap();
            }
            let stats = harness.renderer().repaint_boundary_stats();
            println!("P20_PROFILE stats after scrub: {:?}", stats);
            println!("P20_PROFILE done {}", n);
        })
        .unwrap()
        .join()
        .unwrap();
}


#[test]
#[ignore = "p20 tree dump"]
fn p20_dump_tree() {
    use ame_ui::view::ViewNode;
    std::thread::Builder::new()
        .stack_size(32 * 1024 * 1024)
        .spawn(|| {
            let mut app = KagariStudio::new().expect("studio");
            app.background_render = false;
            invoke(&mut app, "back_to_editor", None);
            for _ in 0..5 {
                invoke(&mut app, "add_solid_layer", None);
                invoke(&mut app, "add_text_layer", None);
                invoke(&mut app, "add_shape_layer", None);
                invoke(&mut app, "add_solid_layer", None);
            }
            app.sync_bindings().unwrap();
            let mut harness = UiTestHarness::new(app, Viewport { width: 1600, height: 1000 }).unwrap();
            for _ in 0..8 { let _ = harness.render_frame_no_readback(); }
            fn kind_name(n: &ViewNode) -> String {
                let s = format!("{:?}", n.kind);
                s.split(|c| c == '{' || c == '(' || c == ' ').next().unwrap_or("?").to_string()
            }
            fn detail(n: &ViewNode) -> String {
                let s = format!("{:?}", n.kind);
                let short: String = s.chars().take(180).collect();
                short.replace('\n', " ")
            }
            fn size(n: &ViewNode) -> usize { 1 + n.children.iter().map(size).sum::<usize>() }
            fn walk(n: &ViewNode, depth: usize, out: &mut String) {
                out.push_str(&format!("{}{} [sz={}] id={} pathlen={} :: {}\n",
                    "  ".repeat(depth), kind_name(n), size(n), n.id.0, n.identity.segments.len(), detail(n)));
                for c in &n.children { walk(c, depth + 1, out); }
            }
            let tree = harness.tree();
            let mut out = String::new();
            walk(&tree.root, 0, &mut out);
            std::fs::write("/tmp/p20_tree.txt", out).unwrap();
            println!("P20_DUMP wrote /tmp/p20_tree.txt");
        })
        .unwrap()
        .join()
        .unwrap();
}


#[test]
#[ignore = "p23 real-host multi-interaction hand-feel suite"]
fn p23_hand_feel_suite() {
    std::thread::Builder::new()
        .stack_size(32 * 1024 * 1024)
        .spawn(|| {
            let mut app = KagariStudio::new().expect("studio");
            app.background_render = false;
            invoke(&mut app, "back_to_editor", None);
            for _ in 0..5 {
                invoke(&mut app, "add_solid_layer", None);
                invoke(&mut app, "add_text_layer", None);
                invoke(&mut app, "add_shape_layer", None);
                invoke(&mut app, "add_solid_layer", None);
            }
            app.sync_bindings().unwrap();
            let mut harness = UiTestHarness::new(app, Viewport { width: 1600, height: 1000 }).unwrap();
            for _ in 0..8 { let _ = harness.render_frame_no_readback(); }

            fn measure(
                harness: &mut UiTestHarness<KagariStudio>,
                label: &str,
                n: usize,
                mut f: impl FnMut(&mut UiTestHarness<KagariStudio>, usize),
            ) {
                let mut e2e = Vec::new();
                let mut rec = Vec::new();
                let mut gpu = Vec::new();
                let mut tot = Vec::new();
                let mut sn = Vec::new();
                let mut sl = Vec::new();
                let mut sp = Vec::new();
                for i in 0..n {
                    let t0 = Instant::now();
                    f(harness, i);
                    let st_frame = harness.render_frame_no_readback().unwrap();
                    e2e.push(t0.elapsed().as_secs_f64() * 1000.0);
                    rec.push(st_frame.record_ms);
                    gpu.push(st_frame.gpu_ms);
                    tot.push(st_frame.total_ms);
                    let st = harness.last_frame_stages();
                    sn.push(st.nodes_ms);
                    sl.push(st.layout_ms);
                    sp.push(st.paint_ms);
                }
                println!(
                    "P23_HANDFEEL {label} n={n} e2e mean={:.2} p50={:.2} p95={:.2} | record={:.2} gpu={:.2} total={:.2} | stages nodes={:.2} layout={:.2} paint={:.2} cpu_est={:.2}",
                    mean(&e2e), p50(&e2e), p95(&e2e), mean(&rec), mean(&gpu), mean(&tot),
                    mean(&sn), mean(&sl), mean(&sp), mean(&tot) - mean(&gpu)
                );
            }

            measure(&mut harness, "settled", 20, |_, _| {});

            harness.app_mut().on_canvas_pointer_event(
                "kagari.timeline", cevent(CanvasPointerPhase::Down, 100.0, 5.0, true));
            let _ = harness.render_frame_no_readback();
            measure(&mut harness, "scrub", 30, |h, i| {
                h.app_mut().on_canvas_pointer_event(
                    "kagari.timeline", cevent(CanvasPointerPhase::Moved, 100.0 + i as f64 * 8.0, 5.0, false));
            });
            harness.app_mut().on_canvas_pointer_event(
                "kagari.timeline", cevent(CanvasPointerPhase::Up, 120.0, 5.0, true));
            let _ = harness.render_frame_no_readback();

            measure(&mut harness, "hover_viewport", 20, |h, i| {
                h.app_mut().on_canvas_pointer_event(
                    "kagari.viewport", cevent(CanvasPointerPhase::Moved, 400.0 + i as f64 * 3.0, 200.0, false));
            });

            harness.app_mut().on_canvas_pointer_event(
                "kagari.viewport", cevent(CanvasPointerPhase::Down, 500.0, 260.0, true));
            let _ = harness.render_frame_no_readback();
            measure(&mut harness, "drag_layer", 20, |h, i| {
                h.app_mut().on_canvas_pointer_event(
                    "kagari.viewport", cevent(CanvasPointerPhase::Moved, 500.0 + i as f64 * 2.0, 260.0 + i as f64, false));
            });
            harness.app_mut().on_canvas_pointer_event(
                "kagari.viewport", cevent(CanvasPointerPhase::Up, 540.0, 280.0, true));
            let _ = harness.render_frame_no_readback();

            measure(&mut harness, "action_rebuild", 20, |h, i| {
                invoke(h.app_mut(), if i % 2 == 0 { "timeline_zoom_in" } else { "timeline_zoom_out" }, None);
            });
        })
        .unwrap()
        .join()
        .unwrap();
}
