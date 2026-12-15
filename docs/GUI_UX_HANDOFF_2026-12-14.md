# Kagari GUI/UX handoff — 2026-12-14

## Current takeover checkpoint — 2026-12-15 (latest)

- Added a project-wide missing-media filter and fixed the selected-asset relink button. List and grid share the same filtered records, and missing media cannot be placed. Leaving the filter returns to the selected asset's folder. Relinking updates duplicate references of the same media type.
- Fixed overflow in the wide Assets workspace by splitting preview and timeline into separately scrollable panes. Linux asset-grid regression tests and `amec check` passed. The full layout matrix passed **204 cases** in 470.34s. Four new cases cover the empty missing-media view in Japanese and English.

- Batch export now previews dimensions, loudness targets and destinations, offers a folder picker, and starts sequential renders after confirmation. Vertical output reframes a composition copy. Existing destinations are never overwritten. Changes after preview require a fresh preview. Failure or cancellation stops the queue.
- Linux regression test encoded two small files with the available H.264 and ProRes encoders and checked conflict protection, stale preview rejection and unchanged editor state. `amec check` and the full **200-case** matrix passed in 461.04s. Four new cases cover batch preview and progress in Japanese and English.

- Export controls now identify the current-frame QC check and the actual encoding settings. Presets update the output extension and report their application on the export page. Advanced settings are hidden during video rendering, and action handlers reject changes while an export is active.
- The existing batch button now explicitly previews planned output paths. **Batch execution remains unimplemented** in this UI. Composition reframing remains a separate action and reports its keyframe count.
- Linux `amec check`, preset regression test and QC regression test passed. The final full matrix passed **196 cases** in 451.38s, including eight new export-control cases. Temporary screenshots and logs were removed. Continue the broad GUI/UX goal, including the batch execution gap and native input evaluation.

- Workspace and timeline view changes now reset vertical timeline scrolling while preserving the selected layer and search. Added a Rust regression test including repeated selection of the same view.
- Audio editing controls now require a selected, unlocked audio track. Added an audio-selection hint and made the import action available on wide screens too. Locked track mute/solo controls are disabled.
- Linux verification passed: `amec check`, `cargo check --bin kagari-studio --features ame`, **23 ui_render tests**, and the full **188-case** matrix (including AOT and accessibility contracts) in 433.47s. Four new bilingual audio-selection cases passed. Temporary remote log removed.

- Timeline filtering now shows a no-match message and a **Show All** action when the filter excludes every layer. Search retains its separate clear action, and genuinely empty timelines retain their existing guidance.
- Added four Japanese/English filter-empty layout cases at 640×480 and 1600×1000. Linux `amec check` and the full matrix passed: **177 regular cases, 1 AOT build, 2 accessibility contracts and 4 hidden-action contracts**, in 423.83s. The temporary remote log was removed.
- This is a suitable handoff checkpoint. Native macOS pointer feel, dragging and scrubbing remain unverified. The headless checks cover layout and accessibility, not physical input latency. Continue with populated layer workflows and workspace transitions if further work is desired.
- The existing dirty tree remains intact. No Mac `target/` was created and no AmeUI source was changed in this pass.

- Latest effect workflow changes clear search and close the catalog after a successful addition, select an adjacent effect after removal, and provide routes from empty, no-match and locked states. Focused Linux checks passed. The full matrix result is recorded in the follow-up below.

- Worktree: branch `line/refactor-2026-10-10`, currently showing 214 changed/untracked paths, most of them pre-existing. Preserve the full tree; do not reset, clean, or assume the changes are all part of one patch.
- Most recent product changes: the workspace picker opens on left click and shows the current workspace in the toolbar. Narrow command search now stays within the viewport. See the latest follow-up below.
- Linux `amec check`, the workspace navigation Rust test, and focused Japanese/English layout checks passed. The final full matrix passed **167 regular cases + AOT bytecode + 6 accessibility contracts** in 448.52s.
- Local checks: `git diff --check`, matrix Python syntax, locale JSON parsing, and the `src/` 800-line limit all pass. No Kagari `target/` was created on this Mac; AmeUI source was not modified. Temporary matrix output in remote `/tmp` was removed after verification.
- Keep the broad GUI/UX goal active. Next, audit populated layer workflows at medium/wide layouts and continue checking remaining workspace transitions; this is a validated checkpoint, not completion. Use AmeC snapshots, click/type/drag/scroll probes, accessibility, and layout audits wherever the harness supports them; do not hand routine GUI evaluation to the user. Native macOS rendering and input-device-specific feel remain the boundary of headless AmeC evidence.
- Current evidence log and relevant matrix cases are maintained below; use the current worktree and Linux mirror as authoritative before making changes.

## Goal and boundaries

- Continue improving Kagari Studio's overall GUI/UX; the effect panel is one part of the goal, not its completion condition.
- Do not modify AmeUI source from the Kagari task. For standalone AmeUI defects, add a minimal reproduction to `../AmeUI/リクエスト.md` and file the GitHub issue through CLI when authorized.
- Do not build on this Mac or create/copy a `target/` here. Use `aislopbox@192.168.0.21` and its existing Linux targets/mirror. Keep remote storage use low; never duplicate build targets or generated media.
- Preserve the existing dirty worktree. It contains extensive ongoing changes across Rust, `.ame`, locales, scripts, and assets; do not reset or assume those changes belong to a single task.

## Known recent state

- The latest full `run_studio_matrix.py` run passed all configured cases, including locale, size, workspace, modal, effect-catalog, hidden-action accessibility contracts, and AOT checks. The latest run after the AppBar flow correction passed 150 regular cases plus AOT bytecode in **348.83 seconds**; see the final follow-up below.
- The prior toolbar small-width fix in `src/ui/ame/components/toolbar.ame` remains. Two attempted generic `.ame` component refactors were reverted after raw translation placeholders appeared in screenshots.
- An AmeUI responsiveness measurement supplement was previously added under REQ-720. It distinguishes offscreen Vello/readback timing from native window FPS; do not describe its p95 figures as native display frame rate.

## This handoff turn

- Rechecked five dense states on the Linux mirror: `asset_lists_ja_640`, `editor_1024_scene`, `effect_edit_ready_ja_640`, `ws_audio_ja_640`, and `prop_text_640`.
- A geometry heuristic found zero same-level rectangle-overlap candidates in these five reports. This is only a candidate scan, not a complete overlap proof or a substitute for targeted assertions.
- Found a real `amec` audit usability/documentation gap: parser syntax requires `--assert-no-overlap FIRST::SECOND`, while the checked-in usage says `LABEL` and Linux `amec measure --help` omits the operand. A standalone reproduction was checked with Linux `amec check` and the single-label command returns `overlap labels must be written \`FIRST::SECOND\``.
- Filed [AmeUI issue #288](https://github.com/AI-SLOP-BOX/ameui/issues/288) via `gh` and recorded it as REQ-733 in `../AmeUI/リクエスト.md`. No AmeUI source was changed.
- Only the small Kagari probe script was rsynced to the existing Linux mirror. No `target/` or generated media was copied.

## Follow-up: narrow composition preview

- The five-screen geometry scan showed the composition Canvas was only 64px high in narrow layouts and 36px in graph/flowchart layouts at 640×480. This made the preview a thin strip during editing.
- `src/ui/ame/components/workspace_layout.ame` now gives narrow preview canvases 112/144/176px based on viewport height, uses 96px for the effects workspace to preserve room for its parameter controls, keeps graph/flowchart previews at 80px, and overlays `CompositionEmptyState()` when there are no scene layers.
- Linux `amec check` passed. Focused `amec measure` runs passed missing-glyph, accessibility-completeness, and zero-overflow assertions. At 640×480 the audio preview measured 112px and graph preview 80px; the effects preview measured 96px and the no-layer state exposed its text-add action. The effect color-control regression case also passed its `--assert-no-clip` assertions after the effects-specific adjustment.
- The full studio matrix was rerun afterward and passed with exit code 0 in 237.12 seconds, including the effect-browser virtualization and AOT bytecode cases.

## Follow-up: English tool labels

- Scanning English `amec measure --output json` reports found a visible Japanese `Caption("選択")` in the wide status bar. It came from a Rust `selected_tool_label` binding that hard-coded Japanese for all locales.
- `StatusBar` now renders the current tool from `selected_tool_*` state using the existing translated `cmd_tool_*` labels. The stale Rust-generated binding and its `.ame` declaration were removed.
- Added seven English tool-label cases to `run_studio_matrix.py` (Selection, Hand, Zoom, Type, Shape, Pen, Roto Brush). All seven passed the text, glyph, accessibility, and layout checks. `amec check` and `CARGO_INCREMENTAL=0 cargo check --bin kagari-studio --features ame` passed on Linux.
- `CARGO_INCREMENTAL=0 cargo test --bin kagari-studio --features ame ui_render` passed: **22 passed, 0 failed**.
- The full studio matrix, including all seven new English status-label cases, passed with exit code 0 in **251.75 seconds**.

## Follow-up: explicit Save and Export controls

- The wide editor toolbar showed a Save button whose right-click menu was the only visible route to Export. This hid a high-value workflow behind a context menu and made export hard to discover.
- Replaced the wide toolbar's text-heavy command-search chip with a compact search icon button that retains a localized accessible name and shortcut tooltip. Added a visible Export button next to Save, with `save_project` and `go_export` actions kept distinct. The Save tooltip is localized without a mixed-language right-click hint.
- Added English and Japanese Save/Export visibility assertions to the 1600px editor matrix cases.
- Linux `amec check` passed. Focused `amec measure` runs passed for both locales with both controls present, zero clipped text, zero layout overflows, and zero missing glyphs. The full studio matrix passed all configured cases in **268.20 seconds**, including the new bilingual assertions; the editor performance case also passed its no-jitter check.
- After the full matrix, the final tooltip-only localization cleanup was synced and both bilingual focused measures were rerun successfully.

## Follow-up: HitArea accessibility names in English

- An English `amec measure --dump-a11y` audit found Japanese accessibility names on icon-only navigation controls across Home, Projects, Settings, Export, and Editor. Existing `.a11y_label("{t.nav_home}")` calls did not update the interactive `HitArea` node; the name remained the original Japanese HitArea ID. The English Home page had nine such controls, including navigation and showcase/search actions.
- Confirmed the framework defect with a standalone Ame app. `amec check` passes, but `amec measure --dump-a11y` shows the actual interactive `Button` still labeled `ホーム`; `Home` appears only on a non-interactive wrapper/container. The accessibility completeness audit reports zero unlabeled interactive controls, so it misses this incorrect name.
- Filed [AmeUI issue #289](https://github.com/AI-SLOP-BOX/ameui/issues/289) from the CLI and added REQ-734 to `../AmeUI/リクエスト.md`. No AmeUI source was modified.
- Follow up after the AmeUI fix: rerun English `--dump-a11y` for Home, Projects, Settings, Export, and Editor and assert role/name pairs for the HitArea controls. The existing completeness-only gate is insufficient for localization correctness.

## Follow-up: headless wide-layout parity

- Visual inspection of Linux `amec measure --snapshot` at 1600px showed the complete app centered in a 1240px-wide area. This is a headless-host limit, not the native Kagari editor's intended width: `src/bin/ame_studio/app.rs` overrides `content_max_width()` to `None` so the native editor can use the full window.
- A standalone 11-line `.ame` probe passed `amec check`, but `amec measure` returned root bounds `[180, 28, 1240, 36]` for a 1600px viewport. Adding `--full-bleed` changed the top inset but kept the 1240px cap. The CLI currently has no max-content-width override, so wide snapshots and split-pane measurements do not match the Kagari native host.
- Filed [AmeUI issue #290](https://github.com/AI-SLOP-BOX/ameui/issues/290) from the CLI and added REQ-735 to `../AmeUI/リクエスト.md`. No AmeUI source was modified.
- After the CLI override is available, rerun the 1600px editor, effects, settings, and export snapshots using `--content-max-width none`; retain the capped default cases for centered app layouts.

## Follow-up: distinguish effect copy scopes

- The selected-effect controls and the layer-wide effect-stack actions both displayed “Copy” / “Paste” (「コピー」/「貼付」), even though they operate on different scopes.
- Added localized layer-stack labels: `Copy All` / `Paste All` and 「全効果コピー」/「全効果貼付」. Kept the selected-effect labels unchanged. The English/Japanese `amec measure` cases assert all four visible labels and pass with zero missing glyphs, zero clipping, and zero layout overflow.
- A Japanese 1600×1000 AmeC snapshot showed quick actions wrapping individual buttons onto extra rows. Split them into two explicit groups: Bloom/Blur add actions, then the paired layer-stack copy/paste actions. The follow-up snapshot shows each pair together; the wide headless canvas remains centered by AmeC's documented 1240px cap.
- Found and fixed a no-op affordance: layer-stack Paste All was enabled before anything had been copied, and Copy All was enabled with an empty effect stack. A new synchronized clipboard binding now disables those actions until their prerequisites exist.
- Corrected the Paste All tooltip to match multi-selection behavior: it adds copied effects to every selected unlocked layer and preserves existing effects.
- Linux `amec check`, focused clipboard-state/locale measures, `CARGO_INCREMENTAL=0 cargo check --bin kagari-studio --features ame`, and the final full Studio matrix passed. The matrix completed in **260.26 seconds**, including the empty/ready clipboard states, effect-browser virtualization, and bytecode generation. No AmeUI source was changed and no build target was copied to the Mac.

## Follow-up: responsive viewport parity in AmeC probes

- Screenshot review caught that some 640×480 matrix cases left application-owned responsive bindings at AmeC defaults. One timeline case therefore rendered a wide toolbar and a 176px preview even though the native resize handler selects compact/narrow controls and the 112px tiny-height preview.
- The matrix runner now derives `compact`, `narrow`, `wide`, `medium`, `tiny_height`, hero sizes, and `home_scroll_tier` from each explicit viewport using the same thresholds as `app.rs`. It also asserts missing-glyph absence on tiny editor cases.
- Seven representative Home/editor cases across 640×480, 900×600, and 1024×768 passed with zero clipped text, zero layout overflow, and zero missing glyphs. The full Studio matrix passed all configured cases in **275.21 seconds** after the correction, including the added tiny editor glyph gate.

## Follow-up: selected-layer fixtures for property workspaces

- Review of the text workspace found that the AmeC fixture asserted `selected_is_text=true` while providing no selected scene/timeline layer. The same impossible setup affected the text, shape, and 3D property probes. Corrected the fixture data to include a selected layer with localized canonical `kind` values and consistent audio flags, then wired the selected layer into both scene and timeline bindings for all five affected cases.
- Focused Linux AmeC runs passed for `editor_1024_text`, `ws_text_ja_1600`, `prop_text_640`, `prop_shape_640`, and `prop_composite_640`: all reported zero clipped text pixels, zero layout overflows, and zero missing glyphs.
- The complete Studio matrix passed after the fixture correction in **256.94 seconds**, including AOT bytecode generation.
- Attempted native X11 screenshot/soak review on Linux, but Xvfb + Mesa could not present a rendered window (black capture; no DRI3 presentation support). This does not establish a Kagari rendering defect. Actual macOS interaction and visual feel remain unverified; AmeC validates declarative layout/state, not mouse feel or native rendering. No AmeUI source changed and no `target/` was created on the Mac.

## Follow-up: effect workspace probe coherence

- Visual inspection of the 640×480 effect browser snapshot showed an impossible test state: the effect inspector reported a selected layer and six effects, while the editor preview said no layer was selected. Audited the matrix and found the same missing scene/timeline context across effect search, browser, parameter, color, and stack-action cases.
- Updated all effect-focused editor probes that assert `selected_layer=true` to include the same selected layer in the scene and timeline. This changes test fixtures only; it does not change Kagari product behavior.
- Four representative post-fix cases (Japanese effect stack, English effect search, color controls, and English stack actions) passed with zero clipped text pixels, zero layout overflows, and zero missing glyphs. The corrected 640×480 screenshot no longer shows the contradictory “no layer” state.
- The complete Studio matrix passed in **274.38 seconds**, including effect-catalog virtualization and AOT bytecode generation.
- The AmeC viewport still does not provide evidence about native macOS pointer feel or real preview rendering; the Xvfb/Mesa presentation limitation above remains.

## Follow-up: color workspace empty-selection state

- A 1600×1000 AmeC snapshot of the Color workspace with no selected layer showed a black, apparently interactive color-wheel canvas and default Lift/Gamma/Gain values. Pointer edits cannot apply without a selected layer, so this read like an active control despite being a no-op. The Reset button also lacked a disabled condition for no selection or a locked layer.
- Extracted the duplicated compact/wide wheel section into `ColorWheelEditor()`. It now shows the localized “select a layer” prompt in place of the empty wheel and default values when no layer is selected. Reset is disabled with no selected layer or when the selected layer is locked, including the scope toolbar's optional reset action.
- The Japanese empty-state snapshot now displays the instruction instead of the blank wheel. English/Japanese color workspace text assertions and the full Studio matrix passed; full run took **255.69 seconds** with zero layout overflows or missing glyphs in all configured cases. AmeUI source was not changed; no Mac `target/` was created.
- Broader effect-catalog audit: all **90** `add_effect` IDs also exist in the searchable catalog, and the existing `effect_catalog_parameters_are_exposed_once_and_cover_scalar_tracks` test iterates every catalog item, checks its parameter mapping/ranges, and verifies extreme input clamping. No missing addable effect was found in this pass.

## Follow-up: color action availability and LUT export fidelity

- The compact Color workspace exposed three look presets as active with no selected layer, while the wide layout correctly disabled them. Matched the compact guards to wide mode. A 640×480 screenshot now shows those controls disabled; the `.cube` export control is also disabled without a selected layer.
- Traced the `.cube` export action and found it was exporting the first compositor-graph ColorWheel node (or an identity default), writing silently to a fixed temporary path, despite being labeled as the current color grade in the Color workspace. It now exports the selected layer's current Film Emulation Lift/Gamma/Gain/Hue values using the same render kernel, opens a `.cube` Save dialog, and writes atomically to the chosen path. Result/failure status is localized.
- Added a core test comparing a generated LUT sample to the Film Emulation render kernel. Linux `cargo test --lib core::color_qualifier_lut::tests::film_emulation_cube_matches_the_selected_layer_grade`, Studio `cargo check`, and AmeC `check` passed. The full Studio matrix passed in **256.69 seconds**, including compact/wide color empty states, all workspaces/locales, and AOT generation.
- Native macOS Save-dialog interaction has not been exercised in this headless review; the export generation path is covered by the core test and the UI compiles.

## Follow-up: empty color scopes without a preview frame

- The color grading scope canvases showed only a black panel when no preview frame was available, with no explanation. Added the `has_preview_image` application binding, synchronized from the current preview image, and localized empty-state copy in Japanese and English. The scope canvases now render only when a preview exists; otherwise the scope area explains when it will become available. This condition is independent of layer selection, so a selected layer with no preview is represented correctly.
- Reused the scope layout for wide/compact color controls while keeping AmeC-compatible fixed canvas heights (184px for normal and 112px for compact); AmeC does not accept a component parameter as a frame dimension. Added bilingual, empty-preview, compact, and preview-present assertions to the matrix. The CLI parser reads the checked-in `state/strings.ame`, so the matching fallback and Japanese entries were also added there alongside the locale JSON keys.
- Linux `amec check` and `CARGO_INCREMENTAL=0 cargo check --bin kagari-studio --features ame` passed. Four focused Japanese/English, wide/compact, empty/preview cases passed with zero clipped text pixels, zero layout overflows, and zero missing glyphs. The complete Studio matrix passed all configured cases in **270.85 seconds**, including catalog virtualization and AOT bytecode generation.
- Inspected a 1600×1000 AmeC snapshot with a selected layer and no preview frame: the color scope controls show the localized explanation in place of the scope canvases. This validates declarative UI rendering/state only; it does not exercise native macOS rendering or pointer feel.

## Follow-up: recent-project return path at minimum window size

- A 640×480 Japanese Home snapshot showed only New/Open actions followed by a large unused area. At this minimum supported size, the user had to leave Home and open Projects to resume their latest project.
- The tiny Home tier now keeps New/Open at the top and adds the existing Recent Projects section below them. The scroll viewport grows from 240px to 360px so the empty-state or most-recent project stays visible at minimum size while longer content remains scrollable.
- Added checks for Japanese empty state and English empty/populated states. Focused Linux AmeC runs and snapshots confirmed the recent project's name, format, date, and Resume action fit at 640×480; all had zero clipped text pixels, layout overflows, or missing glyphs. The full Studio matrix passed all configured cases in **269.28 seconds**, including AOT generation.
- A broader `--dump-a11y` scan reconfirmed the existing AmeUI #289 issue: localized labels attached to `HitArea` wrappers do not replace the interactive node's fixed ID, so some Home/Projects actions are announced by internal identifiers. The Kagari onboarding rule requires preserving those IDs; no duplicate issue or AmeUI source change was made.
- Contrast and 44dp touch-target reports were treated as diagnostics, not release gates: they include below-the-fold desktop controls, and the native target is a mouse/trackpad desktop UI. Visual snapshots showed readable text after scrolling. A standalone `Surface` probe did expose genuinely dark text on a dark custom surface, so it did not establish a false-positive repro for the contrast audit; no AmeUI issue was filed from that result.

## Follow-up: localized effect-result accessibility names

- The English/Japanese `--dump-a11y` scan showed the effect search results expose the intended direct Button names, including both effect name and category. The existing `--assert-a11y-complete` gate only checks for a non-empty label, so it would not catch a regression to an incorrect language or generic name.
- Added two exact role/name contracts to the Linux matrix: Japanese `Button / ぼかし (ブラー・光学)` and English `Button / Blur (Blur & Optics)`. Each locale produced exactly one matching interactive result button and passed `--assert-a11y-complete` and the missing-glyph assertion.
- The complete Studio matrix, including both new accessibility contracts and AOT bytecode generation, passed in **273.17 seconds**. AmeUI #289 remains **Open** as of 2026-12-15; fixed Kagari `HitArea` identifiers are still preserved, and no duplicate issue or AmeUI source change was made.

## Next useful steps

1. Continue broad GUI/UX review from actual rendered state data and user workflows, not only micro-spacing or source cleanup.
2. If pursuing overlap checks, obtain exact visible label pairs from `amec measure --output json` and use `--assert-no-overlap 'FIRST::SECOND'`. The option is pairwise; invoking it alone or with a single label is invalid. Snapshot/SVG inspection can help select pairs.
3. Review the latest dirty `.ame` changes for cross-workspace consistency, keyboard/mouse paths, empty/large-data states, and localization. Use the Linux AmeC matrix after meaningful edits; add role/name assertions to accessibility sweeps when labels must match the active locale.
4. Keep the GUI/UX goal active until a broader acceptance review is complete; this handoff is a checkpoint, not a claim of perfection.

## Follow-up: effect search synonym coverage

- Audited all 90 searchable effect IDs for common alternate names absent from the alias table. The catalog already supported IDs/display labels, but common queries such as `linear blur`, `negative image`, `lens distortion`, `median denoise`, and Japanese terms for Sobel/gradient map did not find their intended effects.
- Added 36 English/Japanese synonym queries for 32 effects. The matching aliases live in `src/bin/ame_studio/effect_search_aliases.rs`; the existing alias function delegates to this table after its original entries. This keeps every source file under the repository's 800-line limit.
- Added a Rust regression test covering all 36 queries. Linux `CARGO_INCREMENTAL=0 cargo test --bin kagari-studio --features ame effect_catalog_search_finds_common_synonyms_in_both_languages` passed (1 test); `CARGO_INCREMENTAL=0 cargo check --bin kagari-studio --features ame` passed. No `.ame` UI changed, so the full AmeC layout matrix was not rerun.
- Updated only the relevant Rust files in the existing Linux mirror. No target directory or build output was copied to this Mac; no AmeUI source was changed.

## Follow-up: order-independent multiword effect search

- The common-name search audit exposed another interaction gap: the search removes spaces and uses substring matching, so `linear blur` matched but `blur linear` did not. Queries that describe an effect with words in a different order were needlessly fragile.
- Search now also matches all query terms independently against effect IDs, localized/source labels, and aliases, while retaining the previous compact substring matching and exact/prefix ranking. Added reverse-order regression queries (`blur linear`, `denoise median`, `warp mesh`) beside the English/Japanese synonym coverage.
- Linux `CARGO_INCREMENTAL=0 cargo test --bin kagari-studio --features ame effect_catalog_search_finds_common_synonyms_in_both_languages` passed (39 search queries); Studio `cargo check` passed. All `src/` `.rs` and `.ame` files remain within 800 lines. No UI definition changed, so this did not require another AmeC matrix run. No Mac target or AmeUI source changes.

## Follow-up: asset-row width and component-probe reliability

- A 320px isolated ProjectAssetPanel snapshot showed the asset name and Place/Unregister actions crowded into one row. The filename control now takes a flexible column with a 128px cap, keeps the kind below it, and exposes the full name on hover; removing the redundant spacer reduced the row's measured overflow. The snapshot now shows an ellipsized name and clearly separated actions.
- Linux `amec check` passed. The complete Studio matrix passed with **0 failed cases** in **250.48 seconds**; the 640×480 asset-list case had zero clipped text pixels, zero layout overflows, and zero missing glyphs. The AOT bytecode case also passed.
- The isolated component script was using an invalid AmeC default path and stale typed-record fixtures. Updated its AmeC path to the verified `/home/aislopbox/work/ameui/target/debug/amec`, brought sample records in line with `records.ame`, and added `COMPONENT_FILTER` / `SNAPSHOT_COMPONENT` for focused runs. `EffectPanel` and `TimelinePanel` probes passed after fixture correction.
- The full isolated scan then ran 159 components: 132 had no reported overflow/clip and 27 had layout-bound warnings (zero clipped-text pixels). Several exercise components at 320px with mutually exclusive layer-type flags all enabled, so these warnings are not equivalent to real app-state defects. Use the coherent full-Studio cases as gates and improve component-specific fixtures before interpreting the remaining warnings as product bugs.

## Follow-up: timeline-workspace matrix coverage

- Reviewed a real 640×480 editor snapshot. In the default compact overview, the timeline tools are below the preview and need vertical scrolling to reach the layer rows. Scrolling reveals the layer track; the focused Timeline workspace instead places timeline filtering, search, keyframe navigation, and the selected layer in the initial viewport. Its compact layout intentionally prioritizes timeline editing over the composition viewer.
- The Timeline workspace had no dedicated cases in the studio matrix. Added Japanese 640×480 and English 1600×1000 cases with coherent selected scene/timeline fixtures, glyph and accessibility checks.
- The complete AmeC Studio matrix now passes with **0 failed cases** in **252.62 seconds**. The new cases report zero clipped text pixels, zero layout overflows, and zero missing glyphs (959 nodes at 640×480; 1219 at 1600×1000). AOT generation also passed.
- Tried increasing the tiny-height compact scroll extent from 280px to 300px; the 640×480 snapshot did not gain visible timeline area, so the no-op UI edit was reverted. Keep the measured scroll-first overview as a documented limitation rather than claiming that adjustment fixed it.


## Follow-up: coherent component-probe states

- The isolated component scan had combined camera, light, text, shape, video, and audio selection flags in one fixture, and it measured responsive components without the compact/narrow/tiny-height values derived from their probe dimensions. This created impossible properties panels and layout warnings unrelated to a real app state.
- The probe now selects one layer type per component, updates the scene/timeline record kind to match, and derives the responsive bindings from the viewport. Full-page content and compact-workspace components also use more representative minimum-window widths; sidebar components remain narrow probes. Focused filtering and snapshot output remain available.
- Camera, Light, 3D, and CameraLight workspace probes changed from 4 warnings to **4/4 clean** after coherent responsive bindings.
- The first full scan with coherent fixtures reported 140 clean / 19 with layout-bound warnings, with zero clipped-text pixels. After correcting the fixture sizes, the final 159-component scan reports **152 clean / 7 with layout-bound warnings**, again with zero clipped-text pixels. The 7 warnings are: three views of the same asset row at 320px (asset-panel aliases and the left dock), the mask-properties panel at 320px, a 99px parent-boundary report for DockSpaceWorkspace at 960×680, and four child-bound reports in WorkAreaWide at 960×680. These are isolated-probe diagnostics; they do not override the full Studio matrix, which passed with zero failed cases in 250.48 seconds.
- Updated `.agents/skills/amec-parallel-probe/scripts/run_component_matrix.py` to use the verified Linux AmeC binary, choose mutually exclusive layer types, derive responsive flags from each probe's dimensions, and use more representative sizes for full-page/workspace components. Python syntax compilation and `git diff --check` passed. The final component scan itself exited 1 because of the seven expected layout-bound warnings; inspect each in a native/app-level case before treating it as a product defect.

## Follow-up: compact default editor first viewport — 2026-12-15

- Revisited the measured 640×480 default editor snapshot: it showed the preview, but only the timeline title and search controls; the selected layer row and time ruler were below the initial viewport. This made the default workspace poor for immediate editing at the declared minimum window size.
- In the `tiny` height tier only, the default workspace now places the timeline before the composition preview. Its timeline view keeps the filter, time ruler, layer row, and track visible; search and secondary editing actions are tucked into the existing “More timeline tools” accordion. The timeline viewport is 150px so the composition preview controls and canvas also remain in the initial screen. Other workspaces and larger height tiers keep their prior order and density.
- Updated the Japanese/English 640×480 populated-editor AmeC cases to bind both `home_scroll_tier=tiny` and `tiny_height=true`; previously these cases omitted those production-responsive states. Both snapshots now show the selected layer row and ruler above the preview. `amec check` passed; focused AmeC measures passed missing-glyph and layout-overflow checks.
- The complete Studio matrix passed with exit code 0 in **259.99 seconds**. The Japanese and English tiny-editor cases both reported 0 clipped text pixels, 0 layout overflows, and 0 missing glyphs; the AOT bytecode case passed. No Kagari build target was copied to this Mac, and no AmeUI source was changed.
- This remains AmeC/headless evidence. Native macOS pointer feel, scrolling behavior, and text rendering still need a hands-on pass; the headless snapshots show declarative layout but cannot establish those runtime qualities.

## Follow-up: visible project identity across editor widths — 2026-12-15

- A rendered 1600×1000 editor snapshot showed the window header had the Kagari brand and Save/Export controls, but no indication of which project was open. Added the existing `project_name` binding beside the brand in the wide toolbar, the medium-width toolbar, and the narrow AppBar. Long names have a bounded label and a full-name tooltip; no new state or localization key was needed.
- Added exact visible-text contracts for Japanese and English at 1600px, both locales at the 640×480 minimum size, and the 1024×768 medium-width toolbar. Reviewed snapshots at all three widths; the project title stays on the toolbar row without pushing the existing controls down. AmeC `check` passed.
- The final complete Studio matrix passed with exit code 0 in **266.83 seconds**. All five project-name cases reported zero clipped text pixels, zero layout overflows, and zero missing glyphs; existing bilingual tiny-timeline cases and effect-catalog virtualization also passed, as did AOT bytecode generation.
- AmeC evidence verifies rendered labels and layout. It does not establish macOS native interaction feel. AmeUI source was not modified and no build target was copied to this Mac.

## Follow-up: compact effect editing and next-person checkpoint — 2026-12-15

- The 640×480 Japanese/English effect workspace probes had inconsistent density: the preview controls and canvas took most of the viewport, while the selected effect's parameter slider fell below the fold. In the tiny-height effects workspace, reduced the preview canvas to 64px, removed the redundant EffectPanel heading, and moved the applied-effect list into a collapsed accordion after the selected effect parameters. The effect stack stays accessible while the first viewport now includes the parameter label, value field, and slider alongside the compact preview area.
- Inspected the 640×480 AmeC snapshot after the first layout pass and caught the slider sitting at the viewport edge; reordered the applied-effects accordion after the parameter editor. The follow-up snapshot shows the full slider inside the initial viewport. Japanese/English 640×480 and 640×540 cases passed, as did the compact Japanese effect-color control case.
- The first full Studio matrix run found the effect-color probe had stale viewport-derived state: `tiny_height` was omitted and its fixed scroll offset was positioned against the old content order. Updated the fixture to set `tiny_height=true` and tune its scroll position to the revised panel. The corrected focused case passes with all shadow/midtone/highlight labels fully visible. The corrected complete Studio matrix passed with exit code 0 in **275.66 seconds**; no case reported a failure, and AOT bytecode generation passed.
- AmeC `check` passed. The local source tree also passed `git diff --check`, Python syntax compilation for the matrix script, and the `src/` 800-line scan at the time of this checkpoint. Linux remote builds only; no local `target/` and no AmeUI source changes.
- Handoff recommendation: continue broad app-level workflow review; this compact effect-editor improvement is one validated checkpoint, not a completion claim. AmeC confirms layout/snapshot behavior, but native macOS rendering and interaction feel remain unmeasured.

## Follow-up: primary export action at minimum height — 2026-12-15

- As a broader workflow scan, reviewed the empty and populated Home screen at 640×480 and the Japanese asset-import/browser surface at the same size. New/Open, empty-recent guidance, and the populated project's Resume action were visible and understandable in the Home snapshots. The import-type actions and project-assets panel were visible in the asset snapshot; no comparably high-confidence blocker emerged in those captures.
- The 640×480 export screenshot showed the primary “Start Export” action below the advanced-options accordion and partly clipped by the bottom viewport. On a narrow layout, moved the idle export/QC action row and the running Cancel/overwrite confirmation directly after core output settings, before advanced options. Wide layouts retain their existing order. This keeps the main render action available without scrolling while leaving advanced controls accessible below.
- Added Japanese and English 640×480 AmeC contracts for the visible Start Export button, including a targeted no-clip assertion. Both passed; the existing 640×480 render-running/cancel case also passed. Snapshots in both locales show the complete main action row above the bottom edge.
- AmeC `check` passed. The complete Studio matrix passed with exit code 0 in **276.91 seconds**, including AOT bytecode generation. Both new locale cases reported 0 clipped text pixels, 0 layout overflows, and 0 missing glyphs.
- This is evidence for narrow viewport placement only; render execution and native macOS interaction have not been manually exercised.

## Follow-up: Scene selection route from narrow animation views — 2026-12-15

- Snapshot review of the 640×480 Graph workspace showed an empty Motion panel telling users to select a layer from the Scene column, but the Scene workspace tab is tucked into the narrow `…` menu. Added a localized “Open Scene Workspace” CTA to the no-selection state in narrow animation views, wired to the existing `workspace_scene` action. The Japanese label was shortened after the first snapshot to fit cleanly; the English and Japanese snapshots now show a complete button.
- Added coherent Japanese/English empty-selection probes with an unselected scene row, and assertions for the CTA text, no clipping, no missing glyphs, and accessibility completeness. Focused cases and AmeC `check` pass. The existing Rust action handler sets the workspace to Scene; AmeC's headless interaction harness does not update the host workspace binding when clicking that bridged action, so the transition is verified in the handler rather than claimed from the click probe.
- The complete Studio matrix passed with exit code 0 in **283.83 seconds**, including AOT bytecode generation. Both new locale cases reported 0 clipped text pixels, 0 layout overflows, and 0 missing glyphs.

## Follow-up: narrow Graph workspace focus and fixture correction — 2026-12-15

- A selected-layer 640×480 Graph snapshot showed the preview and full Motion panel taking the initial viewport while the Graph Editor itself started below the fold. Narrow Graph workspace now puts Timeline/Graph Editor first when a layer is selected, followed by Motion controls and then the preview. With no selected layer it keeps the Motion prompt and Scene shortcut first, then the graph empty state; this avoids burying the recovery path. Animation workspace retains its preview-first order.
- Auditing the old graph screenshot also exposed a false-positive probe: `is_graph_workspace=true` had left `timeline_view_graph=false`, so it rendered timeline mode rather than the actual graph. The probe now enables graph mode and has coherent Japanese/English states for no layer and a selected layer with graph channels/keyframes. The selected-layer snapshot shows the Graph Editor controls in the first viewport; preview remains available below by scrolling.
- The focused four Graph cases pass in Japanese and English with visible text, zero clipping on the primary control label, zero overflows, zero missing glyphs, and complete a11y labels. AmeC `check` passed. The complete Studio matrix passed with exit code 0 in **326.84 seconds**, including AOT bytecode generation. All four Graph cases and the corrected filtered-timeline case reported 0 clipped text pixels, 0 layout overflows, and 0 missing glyphs.

## Follow-up: narrow audio workspace entry and mixer priority — 2026-12-15

- The 640×480 Audio workspace put the compact composition preview before the mixer, so the mixer header and empty-state guidance were below the fold. Reordered the narrow workspace to lead with Audio Mixer and Timeline, then show the preview and supporting panels on scroll.
- The empty mixer directed users to the Project panel, which is not visible in this initial view. Added a localized “Import Audio” / 「音声を読み込む」 button directly to the empty state, wired to the existing audio import action.
- Japanese/English empty and populated audio cases passed with zero clipping, overflow, missing glyphs, and unlabeled interactive controls. AmeC `check` passed; snapshots show the empty-state import action and the populated mixer actions in the first view. The complete Studio matrix passed with exit code 0 in **328.38 seconds**, including AOT bytecode generation. Both empty and populated Japanese/English audio cases reported 0 clipped text pixels, 0 layout overflows, and 0 missing glyphs.

## Follow-up: narrow Scene workspace hierarchy and layer creation — 2026-12-15

- The 640×480 Scene workspace opened on the preview and timeline, pushing the hierarchy and layer creation controls below the first viewport. Reordered the narrow Scene workspace to show Scene Hierarchy and Add Layer controls first, followed by the compact preview and timeline; alignment, layer operations, assets, and properties remain available by scrolling.
- Added four Japanese/English empty/populated Scene probes at 640×480. The snapshots put the empty-scene guidance or the selected layer row in the first viewport; the hierarchy and creation headings are present in both states. All four cases passed with zero clipped text pixels, layout overflows, missing glyphs, and unlabeled interactive controls.
- One initial English empty-state exact-text probe failed even though the snapshot visibly rendered the message. AmeC’s visible-text assertion did not resolve that sentence as an exact text node, so removed only that brittle English sentence assertion; retained the exact action/headline checks and accessibility/layout checks. The focused case then passed. Japanese empty guidance continues to have its exact text assertion.
- AmeC `check` passed. After the fixture correction, the complete Studio matrix passed with exit code 0 in **335.23 seconds** using four workers, including AOT bytecode generation; all 148 regular cases passed. All four new Scene cases reported zero clipped text pixels, layout overflows, and missing glyphs, with complete accessibility labels.
- Local static checks passed: `git diff --check`, Python syntax compilation, both locale JSON parses, and the `src/` 800-line scan. No local Kagari `target/` and no AmeUI source edits.
- This remains AmeC/headless layout evidence. Native macOS interaction and rendering feel are still unmeasured; the handoff should continue with broader app-level workflow review.

## Follow-up: re-audit isolated component overflow warnings — 2026-12-15

- Re-ran the seven previously flagged isolated components on the current Linux mirror. The asset-browser aliases report three horizontal layout overflows (filename button +5px, Place +2px, Unregister +2px) at 320px; the MaskProperties probe reports two small control-boundary overflows (Invert +5px, mode select +3px). Both snapshots show the text readable, and both report zero clipped-text pixels. Treat these as minor geometry warnings pending a production-width reproduction; do not squeeze controls merely to make isolated metrics green.
- A standalone 320px asset-row reproduction can produce a real overlap when unconstrained long button labels compete with action buttons. This is the expected minimum-content behavior after REQ-654 made action buttons resist shrinking; the responsive parent must stack or otherwise adapt when its available width is genuinely that small. In the Kagari component the filename already has `MaxWidth(128)`, and the actual 640px asset-workspace screenshot uses a full-width responsive layout. Existing closed AmeUI #20 covers similar host-only `MaxWidth`/flex anomalies but explicitly lacked an isolated repro. No duplicate AmeUI issue was filed from this probe.
- `WorkAreaWide` at 960px and `DockSpaceWorkspace` mounted directly at 960px still report overflows, but 960px is below the app's 1300px compact threshold: production `WorkArea()` routes to `ResponsiveWorkScroll()` instead of `WorkAreaWide()`. The 99px DockSpace stack warning therefore comes from bypassing the production router. Add coherent full-Studio medium-width dock cases only if later workflow evidence shows that path is reachable.
- No product code changed in this audit. This closes the old component-warning investigation as non-blocking measurement evidence; continue prioritizing user-visible workflow issues and use full-Studio states as the responsive-layout gate.

## Follow-up: hide irrelevant Export navigation during project setup — 2026-12-15

- A real 640×480 Studio snapshot of New Project Setup showed the narrow AppBar offering Export even though the project was not created. The `go_export` handler immediately switches to `Screen::Export`, whose navigation does not return directly to the setup form. The wide AppBar already omits Export outside the editor/export screens.
- Changed the narrow AppBar to show Export only while `editor_page` or `export_page` is active. This also removes the unsupported Home → Export shortcut at narrow widths and keeps the narrow and wide shell behavior consistent.
- Added Japanese/English 640×480 full-Studio cases that pin the setup title, project name, destination, and Create Project controls. All passed with zero clipped text pixels, layout overflows, and missing glyphs. Four additional `--dump-a11y` contracts verify that the Export button is absent on Home and Setup in both locales; each found zero matching interactive buttons. Existing editor/export cases continue to verify Export remains available where expected.
- Added positive `Export` text assertions to the existing narrow Japanese/English Editor cases. Both focused reruns passed with zero clipped text pixels, layout overflows, and missing glyphs, confirming Export remains visible in the editor.
- Linux `amec check` passed. The complete Studio matrix passed with exit code 0 in **348.83 seconds** using four workers: 150 regular cases, the four negative accessibility contracts, existing effect-result accessibility contracts, and AOT bytecode all passed. The two updated Editor cases passed separately afterward. Local `git diff --check`, matrix Python syntax, both locale JSON parses, and the `src/` 800-line scan passed. No local Kagari `target/` and no AmeUI source edits.
- This is still headless layout and accessibility evidence. The project-setup flow is now covered at the app root; native macOS pointer feel and scroll behavior remain open for later review.

## Follow-up: verify narrow Export return path — 2026-12-15

- Investigated whether the 640×480 Export screen lacks a route back to the editor. The Japanese and English snapshots both show an in-page “編集に戻る” / “Back to Editor” action in the first viewport, so no duplicate AppBar button was added.
- Extended the existing Japanese/English 640×480 export-ready AmeC cases to assert the return label and its unclipped rendering alongside the primary Start Export action. Both focused reruns passed with zero clipped text pixels, layout overflows, and missing glyphs.
- This closes the specific narrow return-navigation question with app-root screenshot evidence. It does not verify the bridged click transition or native pointer feel; the Rust action handler maps `back_to_editor` to the editor screen.

## Follow-up: narrow empty-state routes for specialized workspaces — 2026-12-15

- Audited actual full-Studio 640×480 empty states for Mask, Time Remap, Layer Style, and Camera/Light in Japanese. Camera/Light already provides Add Camera and Add Light actions. Mask, Layer Style, and Time Remap asked users to select a layer without giving a direct route to the Scene workspace, whose tab may be inside the narrow overflow menu.
- Reused the existing localized `an_open_scene_workspace` label and `workspace_scene` action in the three no-selection states, shown only when `narrow`. For narrow Layer Style with no selected layer, the empty-state panel now precedes the preview; selected-layer editing keeps its previous preview-first order.
- Added six full-Studio 640×480 matrix cases (three workspaces × Japanese/English) asserting that the CTA is present and unclipped, with zero missing glyphs and a complete accessibility tree. The first full run exposed the Layer Style CTA below the initial viewport in both locales; the conditional layout priority fixed it. All six focused cases then passed, followed by a complete Studio matrix with **155 regular cases + AOT bytecode + 6 accessibility contracts** passing in **365.45 seconds**. `amec check` passed.
- `git diff --check`, Python syntax compilation, and the `src/` 800-line scan pass. No local Kagari `target/`; no AmeUI source changes. Continue AmeC-driven inspection and interaction probes for GUI work, then widen review to medium/wide workflows before considering the broader goal done.

## Follow-up: Color workspace empty-state route and cross-width audit — 2026-12-15

- A medium/wide full-Studio audit of Mask, Layer Style, Time Remap, and Camera/Light (1320×800 and 1600×1000, Japanese) passed all missing-glyph, accessibility-completeness, and overflow checks. The empty guidance and actions were visible in the captures; Camera/Light already exposes Add Camera and Add Light.
- The audit also found that Color asks users to select a layer from Scene, while Scene is only in the workspace overflow menu. Added the existing localized Scene-workspace action to the empty Color panel header. In compact layouts it sits alongside the no-layer label above the disabled look presets; in non-compact layouts it appears immediately after the header, ahead of the color controls.
- Added six full-Studio checks for empty Color in Japanese and English at 640×480, 1320×800, and 1600×1000. The first focused pass showed the compact CTA below the fold; moving it alongside the no-layer label brought it into the first viewport. All six then passed with no clipping, overflow, missing glyphs, or unlabeled controls.
- After syncing only the source tree (excluding `target/` and `.git/`), `amec check` and the complete Studio matrix passed with exit code 0: **161 regular cases + AOT bytecode + 6 accessibility contracts** in **415.37 seconds**. Local `git diff --check`, Python syntax, locale JSON parsing, source line limits, and the no-local-`target/` check passed. No AmeUI source changes.
- The four-workspace medium/wide screenshots are evidence for empty states only. Continue with populated layer workflows at medium/wide widths, and keep using AmeC's interaction probes to check transitions and control behavior as well as static layout.

## Follow-up: camera property labels in medium and wide workspaces — 2026-12-15

- Populated-state snapshots for Mask, Layer Style, Color, and Time Remap at 1320×800 and 1600×1000 all passed clipping, overflow, missing-glyph, and accessibility checks. Selected Camera exposed cramped `DragValue` rows: Japanese labels were pushed into their numeric fields, and the full states reported 22 horizontal layout-frame overflows at both widths.
- Reflowed camera controls into label/keyframe rows followed by full-width value/slider rows. The responsive `compact` setting remains in effect, so medium/wide retains the full slider controls. Japanese and English Camera snapshots now render each label clearly; explicit text and no-clip assertions passed at 1320 and 1600 in both locales, with zero missing glyphs and complete accessibility labels.
- AmeC still reports 16 horizontal `Frame` overflows in `Transform3DProperties` after the Camera-specific reflow. The captured slider ink stays within the property panel and shows no clipped text; the remaining reports are child frame bounds extending beyond their immediate row, not camera label clipping. Do not suppress this metric or generalize the observation without a separate visual reproduction. This caveat is specific to populated Camera and remains outside the empty-state/full-matrix case set.
- After the Camera edit, `amec check` and the full Studio matrix passed: **161 regular cases + AOT bytecode + 6 accessibility contracts** in **434.05 seconds**. Local diff/Python/locale/line-limit/no-local-target checks pass. No AmeUI source changes.

## Follow-up: simplify Color guidance — 2026-12-15

- Color's no-selection state repeated the same instruction below the Scene action and left an empty card in the scroll area. Removed the duplicate caption and empty surface in both Color layouts.
- Updated matrix assertions to check the actionable Scene label. Six focused Color layouts and the revised assertions passed on Linux with zero clipping, overflow, and missing glyphs. The final full matrix passed all 168 results in 419.90s.
- The populated Camera frame-bound warnings described above remain a separate observation. Native macOS pointer feel is unverified. Continue with workspace transitions and interactive editing probes when taking over.

## Follow-up: workspace navigation and narrow command search — 2026-12-15

- The toolbar's ellipsis previously opened command search on left click and hid workspace navigation in a context menu. It now expands a workspace picker with all 16 workspaces, a highlighted current selection, and layout reset. Selecting a workspace closes the picker. Leaving the editor or opening command search also closes it.
- At 640×480, the command-search dialog appeared partly below the viewport in an AmeC screenshot. Bounding the modal base in the narrow, short layout brought the search field and close control into view. This is related to the existing AmeUI constraint issue #250. The workaround affects the modal base only while the modal is open.
- Focused Japanese and English picker and command-search cases passed with zero reported clipping, overflow and missing glyphs. The navigation Rust test passed on Linux. The picker and search were also inspected in 640×480 snapshots.
- The final full matrix passed all 174 results in 448.52s. The temporary probe and log were removed. Local diff checks and the source line limit passed.
- Native macOS input feel remains unverified. The worktree contains pre-existing changes; preserve them when taking over.

## Follow-up: effect discovery and editing — 2026-12-15

- Successful catalog additions now close the browser and clear the query so the selected effect's controls are immediately available. Failed additions preserve the search. Removing the selected effect selects the next remaining effect, or the previous one at the end of the stack.
- No selection now exposes Open Scene Workspace above search. No matching results offer Browse Effects. Locked layers show a short state and a Scene action in the effect, color and property inspectors.
- Linux `amec check`, six focused bilingual layout cases, and Rust tests for catalog addition and stack removal passed. The locked-state fixtures explicitly retain their locked layer state when the matrix normalizes other effect fixtures.
- The first full matrix exposed duplicate Scene actions in the Color workspace, which embeds the effect panel. The effect panel now receives an explicit guidance option so the enclosing Color panel owns its guidance. All 12 focused Color/effect cases passed after the fix.
- The final Linux matrix passed **173 regular cases + AOT bytecode + 6 accessibility contracts** in **410.29s**, with zero failures. Temporary logs and screenshots were removed.

## Handoff checkpoint — 2026-12-15

### Current state

- The latest asset-browser work adds a project-wide missing-media filter, selected-item relinking, missing badges in the grid, and prevents placing missing media. List and grid use the same filtered records. Leaving the filter returns to the selected folder. Relinking updates duplicate references.
- The Linux full Studio matrix passed **204 results** in **470.34s** before the final Rust-only folder-return change. Linux AmeC check, focused asset tests, and focused tests for that final change passed. The final Rust-only change was not followed by another full matrix.
- Earlier work includes effect discovery and editing, workspace navigation, responsive layouts, and sequential batch export with cancellation and overwrite protection. A real two-format FFmpeg batch export was tested on Linux.
- Native macOS pointer, drag, scrub, and scroll feel remain unverified. Populated Camera still has the frame-bound warnings documented above. Headless matrix success does not establish native interaction quality.

### Taking over

- Preserve the existing dirty worktree. It contains many tracked and untracked changes, including `src/bin/ame_studio/batch_export.rs` and this handoff document. Review `git status --short` before staging anything. No commit or push was made for this checkpoint.
- Run builds and tests on `aislopbox@192.168.0.21` in `~/kagari-linux-check`. Keep Mac `target/` absent. Sync only intended files with `rsync -azR`; avoid deleting remote files.
- Linux AmeC is `/home/aislopbox/work/ameui/target/debug/amec`. The full matrix command and setup are in AGENTS.md and the linux-builder / amec-parallel-probe skills. Use `CARGO_INCREMENTAL=0` for focused Rust tests when disk space is tight.
- Next useful work is interactive property/keyframe editing verification, especially selection changes, locked layers, undo and current-frame behavior. Reproduce actual behavior before changing UI. Preserve the 800-line source limit and bilingual UI conventions. AmeUI changes require a reproducible issue per AGENTS.md.
- Local checkpoint checks passed `git diff --check`, the source line limit, and absence of Mac `target/`.
