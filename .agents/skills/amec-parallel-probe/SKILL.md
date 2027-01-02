---
name: amec-parallel-probe
description: Linux リモートビルダー (192.168.0.21, 16コア) で amec measure / check / svg / build を並列実行し、Kagari Studio や最小再現 .ame のレイアウトオーバーフロー・文字クリップ・スケール耐性・多言語表示を数秒で一斉検証するスキル。
---

# `amec` 超並列プローブ＆UI品質検証ガイド

GUI ウィンドウを開かずに、Linux リモートビルダーの 16 コアを使って複数画面・複数ロケール・複数解像度・エッジケースを並列検証する手順。

---

## 1. Kagari Studio 全画面マトリクス一斉計測（推奨フロー）

UI ファイル（`src/ui/ame/**/*.ame`）や翻訳（`src/ui/locales/*.json`）を変更したら、まず `rsync` で Linux へ同期したうえで同梱スクリプトをリモート実行する。

検証スクリプトは `/home/aislopbox/work/ameui/target/debug/amec` を使う。これはLinux上で存在と `measure` の操作・品質検査オプションを確認済み。別のAmeCを検証するときは `AMEC_BIN` で明示する。

```bash
rsync -az --delete --exclude 'target/' --exclude '.git/' \
  /Users/dev/Desktop/AI-SLOP-Family/Kagari/ \
  aislopbox@192.168.0.21:~/kagari-linux-check/

ssh aislopbox@192.168.0.21 'python3 - ~/kagari-linux-check/src/ui/ame/kagari_studio.ame' \
  < .agents/skills/amec-parallel-probe/scripts/run_studio_matrix.py
```

### マトリクスに含まれる標準ケース
1. `home_ja_1600`: Home 日本語 (`1600×1000`)
2. `home_en_1600`: Home 英語 (`1600×1000`, `ui_locale=en`)
3. `editor_ja_1600`: Editor 日本語 (`1600×1000`, `home_page=false, editor_page=true`)
4. `settings_en_1600`: 環境設定 英語 (`1600×1000`, `ui_locale=en, settings_page=true`)
5. `export_en_1600`: 書き出し 英語 (`1600×1000`, `ui_locale=en, home_page=false, export_page=true`)
6. `scale_200_1600`: 高DPI 200% (`--scale 2.0`)
7. `scale_125_1600`: 高DPI 125% (`--scale 1.25`)
8. `theme_light_1600`: ライトテーマ (`--system-theme light`)
9. `min_size_640`: 最小ウィンドウ幅 (`640×480`)
10. `aot_bytecode`: `amec build --target bytecode` 検証

### 手触り・体感スコアカード（`run_feel_audit.py`）

レイアウト検証に加えて、クリック/アクションの応答時間、フレームペーシング
（`--bench-frames` + `--max-p95-ms` + `--assert-no-jitter`）、ドラッグ安定性、
スクロールスイープ、スケール 125/150/200%、ライトテーマ、非フォーカス、
CPU/GPU レンダリングパリティ、コントラスト、タッチターゲット被覆率を
1 本のスコアカードで計測する。ゲートはレイアウト・グリフ・a11y・ジッター・
スクロール・応答時間・フレーム予算。コントラストとタッチターゲットは
無効化コントロールやデスクトップ密度を考慮して参考値として出力する。

```bash
python3 .agents/skills/amec-parallel-probe/scripts/run_feel_audit.py --json /tmp/feel.json
```

マトリクス側にも同じ予算のゲートケース（`editor_feel_*` / `home_feel_*` /
`editor_populated_bench_1600` / `editor_populated_click_1600`）を含めてあるので、
通常の全画面計測で同時に回帰検出できる。

スコアカードには `editor_populated_ja_1600`（`timeline_layers` / `scene_layers` に
12 レイヤーを投入した実編集状態）を含める。空のタイムラインだけを測ると実使用時の
行あたりレイアウトコストを見逃すため。なおレイヤー数は仮想化リストのため、表示中の
行数分だけコストが増え、表示領域を超える 32/64 レイヤーではフレーム時間は頭打ちになる。

### ツールチップとスタンドアロン `--probe-ime` の注意（第9パス時点）

- AmeUI の `.tooltip()` は `render_template` を通さないため `{t.*}` が生表示され
  （Issue #653）、非 Button への修飾では内部 JSON をラベルに持つ `Status` ノードを
  大量生成する（Issue #654）。Kagari 側では `.tooltip` を全撤去し、ローカライズ済みの
  `.a11y_label(...)` を付ける方針とした（27ファイル・527箇所撤去で JSON ラベルの
  Status ノード 267 個が消滅）。
- その後 upstream では #653（PR #663）・#654（`ModifierBag` 化）・#655（PR #664）・
  #595 が 2026-12-23 に修正/クローズされた。ただし比較基準の baseline
  `/home/aislopbox/work/ameui/target/debug/amec` は **2026-12-14 ビルド**（修正前）で、
  12-18 の `AmeUI-main` ビルドは別のレイアウトオーバーフロー回帰（118件）があるため
  基準に使わない。baseline を修正込みに更新して #654 の重複 bounds 解消と
  Kagari 全ゲート再検証を行うまでは `.a11y_label` 運用を維持する（git diff から復元可能）。
- `amec measure` 単体の `--probe-ime` は明示的な `action:` を持つ制御された
  `TextField`（Kagari のほぼ全フィールド）でホスト側のバインディング書き戻しを
  実行できないため、数値ズーム欄など不適切な先頭候補で失敗する（Issue #655 は
  upstream で修正済みだが baseline には未収録）。実ホスト込みの IME 検証は
  `src/bin/ame_studio/tests/ime_repro.rs` の `UiTestHarness<KagariStudio>` テストで行う。
- baseline `amec` の追加既知事項:
  - コントラスト監査が `paint_clips` の `visible_bounds`（高さ 0＝完全にスクロール
    クリップ外）を見ずに未クリップ bounds をサンプリングする（Issue #669。12レイヤー
    エディタで low-contrast 57件中43件がこれによる誤検知）。
  - `EmberTab` のような非インタラクティブ `stack` ラッパーに子 Button の展開前
    テンプレ文字列 `{t.ws_timeline}` が label として付く（Issue #670）。
  - `ScrollView(H)` は `Grow(1)` / `.frame(height:)` / `.relative_frame(...)` を
    無視して常に `H` ピクセル固定でレイアウトされる（Issue #673）。親スロットだけ
    広がるため下に空白が残る。サイズ区分ごとに `If(...)` で別リテラル `H` を
    渡すか、1 つの外側 `ScrollView` にまとめる回避策が必要。
- `editor_populated_ja_1600` / `editor_populated_click_1600` のワークスペースタブ切替
  クリック予算は **200ms** とする。12レイヤー（約1800ノード）の木全体を再構築するため
  実測 151〜155ms であり、単純なパネル内トグルの 90ms 予算と区別する。
  フレーム p95 予算は **560ms**（単独実測 491ms＋共用マシン負荷の余裕）。

### 密度とタイムライン行ピッチのゲート（第10パス）

- `run_feel_audit.py` の `density_and_alignment_probe()` が 12レイヤー編集画面の
  `report.nodes` と `report.paint_clips` を解析し、左レイヤー列表の **可視行数 ≥ 7** と
  タイムライン・ヘッダ行の **28px ピッチ**（Rust キャンバス `track_height = 28.0`
  と一致）をハードゲートする。
- `ProjectPanel` は `row_height: 54`・`height: 152`・`overscan: 6` で実行高 32px に対し
  26px の無駄な間隔があり、外側 `ScrollView(150)` と相まって 1600×1000 で **1行しか
  見えなかった**。`ProjectLayerRow` コンポーネント化＋34px ピッチ＋`overscan: 1`＋
  高さ区分（102/170/272）で **8行可視** に改善（p95 は +10ms のみ、900x600 以下は
  ノード数 125〜219 削減）。
- `SceneHierarchyPanel` も実行高 107px（3行＋間隔）に対し `row_height: 160`・`overscan: 5`
  で 53px の隙間があった。`SceneLayerRow` コンポーネント化＋`row_height: 112`（107px＋5px）
  で可視 3行 → 6行。旧来 `ForEach` 内各行に重复していた
  `If(!has_scene_layer_matches) { Caption }` をリスト直後に 1回だけへ移動し、
  行あたり 19px の余分な高さと 1024×768 compact での 15px オーバーフローを解消した。
  `ForEach` の `height` は `tiny_height` 240 / `compact` 460 / それ以外 620 に tier 分けする。
- `DefaultLeftDock` の固定 `ScrollView` 高さを `tiny_height` / `compact` /
  `home_scroll_tier == "full"` / `wide` で tier 分けし、プロジェクトパネルに
  150px → 520px を割り当てた。
- `TimelineRows` の `overscan` も見直す（第11パス）。非 compact 4→1、compact 6→2 に
  すると可視行は不変のまま、12レイヤー編集で p50 489.8→437.1ms / p95 496.3→439.6ms /
  アクション再構築 164.0→134.8ms（静かなマシンで A/B 計測）と約 11〜18% 高速化した。
  オーバースキャンは隠し行を大量に実体化するため、体感フレームとクリック応答に直結する。
- 第12パスで実 12 レイヤー編集のアクション再構築 (`add_shape_layer` / `undo_project` /
  `redo_project`、260ms 予算) とタイムライン 40 ステップドラッグのジッタ無作業を
  feel audit のハードゲートへ追加し **46 ゲート** になった。`--probe-production` は
  baseline `amec` で `--sweep-scroll` の状態汚染 (AmeUI #680) と host-action 付き
  `TextField` の `--probe-ime` 失敗 (#655) が絡むため、個別プローブで切り分けて検証する。
  `.ame theme` は `disabled_text` / `disabled_button` を公開しないため (#681)、
  ヘッドレス amec のコントラスト監査と Rust host の無効テキスト色が一致しない点に注意。
- 第13パスで `--scale 1.0 --change-scale 2.0` の切替レイテンシとレイアウト健全性
  (`editor.dynamic_scale_*`)、およびエフェクトワークスペースのカテゴリチップ可視数
  (`editor.effects_browser_density`) を追加し **49 ゲート** になった。baseline `amec`
  では `--assert-no-overflow` と `--assert-no-missing-glyphs` を同時に付けると
  誤失敗する (#683) ため、動的スケール検査は JSON の `report.overflows` と
  `text_rasters[].missing_glyphs` を直接確認する。`--assert-no-overlap` は help に
  載っているがパーサが拒否する (#684)。`Icon` / `Surface` の色・名前もテンプレート
  バインディング非対応 (#682) で、仮想リスト行の `If` 連鎖がノード数を押し上げる。
- 第14パスで `ProjectLayerRow` / `TimelineLayerHeaderRow` の種別→アクセント色・アイコン
  `If` 連鎖を使用頻度順 (`テキスト` → `シェイプ/平面` → `動画/画像` → …) に並べ替えた。
  AmeUI は評価パス上の `Conditional` を実体化するため、先頭によく使う種別を置くだけで
  12 レイヤー編集が **1673→1421 ノード (-15%)**、p95 436.6→390.2ms、クリック
  137.8→115.6ms、アクション再構築 136→112ms と **0 ピクセル差分** で高速化した。
  feel audit は **50 ゲート** (`editor.populated_node_budget` ≤1500 を追加) で、
  実編集の予算も p95 460ms / click 150ms / action 170ms / dynamic_scale 170ms へ締めた。
  #682 が upstream で直るまでは、この「頻度順ショートサーキット」が最も効く最適化である。
- 第15パスで 3 つのレイヤー仮想リストの `overscan` を **0** に下げた（0 ピクセル差分で
  1421→1353 ノード、p95 392→368ms、40 ステップドラッグ p95 114.6→107.9ms）。
  ただし `scene_assets` の `overscan: 0` は 640×480 で可視 4 行目を落とすため **1** を維持。
  オーバースキャン変更後は必ず `rows_instantiated == rows_visible` と `--assert-text` を
  確認すること。並列 `If(false)` はスタックの spacing スロットを 1 つ消費するバグ
  （AmeUI #687）があり、`TransformDragValue` の 6 並列 `If` を頻度順ネストへ直したら
  プロパティパネルの縦方向の余白 30,969px が消え、見出し折り返しと入力欄の埋もれが
  解消した。逆に `Grow(1)` が余白を吸収する `DocGuideCard` では視覚変化 0 かつ
  ネスト化でビルドが約 25% 遅くなったため **元に戻した**——`If` 変換は実測、
  ノード種別の推測だけで判断しないこと。`continuous_interaction_probe`
  (`--pointer` / `--pinch-zoom` / `--drag` 連続入力の 1 ステップ ≤140ms) を追加し
  **53 ゲート**、実編集予算を p95 420ms / click 135ms / action 145ms / scale 150ms へ締めた。
- 第16パスでキーボード／テキスト入力レイテンシをゲート化 (`editor.typing_dispatch` / `typing_focus` / `key_press_dispatch`、各 ≤90ms、`--type` は **placeholder** で一致させる点に注意) し **56 ゲート**。20 アクション横断計測では dispatch <0.013ms・rebuild 105.4〜107.3ms で全アクションほぼ一定、ノード総数が唯一の有效的なレバーであることを確認。DockSpace のタブ閉じるボタン 26px が CJK ラベルを省略させる upstream 制約 (#694) があり、左/右/中央の 3 カラムを同時に全文表示する分割比は 1600px では存在しない。

640×480 の画面はアプリが実際に導出する狭幅バインディング
（`narrow` / `compact` / `wide=false` / `medium=false` / `tiny_height` /
`home_scroll_tier=tiny` / `home_hero_large=false` / `home_hero_xlarge=false`）を
併せて渡すこと。これらを省くと下端トランスポートバーが 480px で見切れ、
コントラスト監査が 1.0:1 の誤検知を出す。

---

## 2. 合格基準と結果の見方

- **`clipped_text_pixels`**: 結果の診断値として記録する。現在のAmeUI #255では、正常表示されている`Button`/`IconButton`のラベルもクリップ扱いになるため、0件を合格条件にしない。実際の欠けはスナップショットと対象ラベルを確認し、Issue #255解消後にゲートへ戻す。
- **`missing_glyphs == 0`**: フォントに存在しない文字がないこと（必須）。
- **`layout_overflows == 0`**: 親コンテナからはみ出す子要素が 0 であること。
  - もし `overflow_details` にテキストが出たら、`HStack` 内の `VStack` に `Grow(1)` を付け忘れていないか確認する（`ameui-pitfalls` 参照）。
- **スナップショットの目視確認**:
  異常や新規画面追加時は `--snapshot ~/amec_snaps/<name>.png` を付けて `scp` で取り、`read_file` で直接視覚確認する。

---

## 3. AmeUI の新しい穴を探すとき（鬼門並列プローブ）

新しい機能やバグ報告用の検証をするときは、Linux 上の `python3` + `concurrent.futures.ThreadPoolExecutor(max_workers=os.cpu_count())` で一時 `.ame` を生成し、以下を並列で叩く：
- **BiDi / RTL 混在**: アラビア語・ヘブライ語・日本語混在
- **複合絵文字 / ZWJ**: `👨‍👩‍👧‍👦🏳️‍🌈🇯🇵👍🏽` の `Text` / `TextField`
- **動的スケール切替**: `--scale 1.0 --change-scale 2.0`
- **入力＋ショートカット**: `--type 検索=日本語入力テスト --key-press 検索=Primary+A --assert-focused 検索`
- **AmeUI 側への報告**: 再現する最小 `.ame`（10〜30行・`amec check` 通過確認済み）を作り、`../AmeUI/リクエスト.md` のルール（`ameui-guide` スキル）に従って追記する。
- 共有 QEMU ビルダーで 4 worker 並列するとソフトウェア layout/record の frame p95 が約 15% 膨らみ、単体では 12〜16% 余裕のあるゲートが誤失敗する。`run_studio_matrix.py` は既定 3 worker (`AMEC_MATRIX_WORKERS` で上書き可) を使い、単体 feel audit の厳しい予算 (420ms) は維持しつつ、共有マトリクスの populated bench のみ 460ms へ現実化して安定させること。
