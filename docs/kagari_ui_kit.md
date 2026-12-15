# Kagari UI Kit

## Kagari Studio と AmeKit

`kagari-studio` は AmeUI で画面を構成する。共通の操作部品は、まず同じ親ディレクトリにある `../AmeKit/README.md` と `../AmeKit/components/` で探す。画面固有の状態やファイル操作は Kagari が管理する。

書き出し画面では AmeKit の `feedback.ame` から `ConfirmBar`、`inputs.ame` から `PathPickerRowWithHint`、`media.ame` から `TimecodeBadge` を取り込んでいる。確認バーと出力先のラベルは翻訳キーが文字列として表示されるのを避けるため、動画用と静止画用のテンプレートに展開する。実際の訳文は表示時のロケールで決まる。上書きとキャンセルの操作はそれぞれの呼び出し元で指定する。

- `python3 scripts/sync_amekit.py --check` で選択中の部品と取り込み元を照合する。
- 更新時は `python3 scripts/sync_amekit.py` を実行し、`src/ui/ame/components/amekit.ame` の差分を確認する。生成物も Kagari に含めるため、通常のビルドや単体の `amec check` では AmeKit の配置に依存しない。
- Linux ビルダーで `amekit_export_confirmations_keep_localized_labels_and_separate_actions` と `export_screen_tracks_worker_progress_without_reopening_editor` を実行し、UI マトリクスの日本語・英語の 480px ケースも確認する。

### Linux での Studio 実画面テスト

既存の Linux ビルダーで、検証対象と同じソースからビルドしたバイナリを指定する。必要なツールは Xvfb、xvfb-run、xdotool、ImageMagick の import、Python 3 と Pillow、FFmpeg と ffprobe。GPU のない環境では Mesa のソフトウェア Vulkan ドライバーを利用できる。

```bash
studio="$HOME/kagari-linux-check/target/debug/kagari-studio"
python3 scripts/studio_x11_roundtrip.py "$studio"
python3 scripts/studio_x11_soak.py "$studio" --cycles 90
```

実行ごとに検証用ディレクトリを作り、冒頭にその場所を表示する。テスト後も原因調査用の画像とログが残る。

- `studio_x11_roundtrip.py` は専用のホームと X11 画面を使う。新規作成、テキスト追加、保存の後、保存データのコピーに検証用の 440 Hz 音声を加える。再起動して再生・停止し、動画と PNG を書き出す。最後にテスト用コピーをバックアップだけの状態にして、もう一度再起動する。最近のプロジェクトから開いて再保存し、本体の復旧とバックアップの不変性を確認する。
- 出力だけを再検査するには `python3 scripts/check_studio_roundtrip.py "$dir/Movies/Tone.png" "$dir/Movies/Tone.mp4"` を実行する。`dir` は上で表示された検証用ディレクトリ。静止テキストの位置、全 48 フレームの輝度差、音声周波数、再生時間を検査する。この検査は 320×180、24 fps、2 秒の専用素材向け。
- `studio_x11_soak.py` はデモの再生・停止、フレーム移動、ウィンドウのリサイズ、コマンドパレット操作を繰り返す。各周期の画像と `rss.tsv` を照合し、描画の停止やメモリの増加を調べる。負荷の影響を避けるため、フレーム時間の比較は他の検査を止めて行う。

## 旧 egui 画面の構成

egui の通常の操作部品は `ui::kui` を入口とする。
Painterはタイムライン、ノード、カーブ、メーター、スコープ、ビューアーの特殊描画に使用する。

## 共通部品

- `button`: 通常・アクセント・補助操作。背景をeguiのVisualsで設定し、文字の上に背景を描かない。
- `tool_button`: 選択を保持する操作ボタン。長いラベルは省略して全文のツールチップを付ける。
- `section`: 折り返し可能な見出し。
- `PropertyGrid`: 実際のフォントでラベル幅を計測し、入力列を揃える。幅不足なら縦配置。
- `number` / `slider`: 数値・単位を同じ操作領域に表示。狭いスライダーは数値入力に切り替える。
- `drag`: 整数・小数の数値入力。単位、範囲、速度を指定し、操作はeguiのDragValueに委譲する。
- `vector` / `vector_axes`: 成分ごとの入力。幅不足なら縦配置し、位置と回転の軸名を指定できる。
- `panel` / `property`: 既存テーマのパネルと共通幅のプロパティ行。
- `combo`: 選択値を省略し、ホバーで全文を表示。
- `toggle`: eguiの入力処理を利用する切替操作。
- `text_field` / `color`: 名前とカラー編集の共通入口。
- `icon_label_button_at`: 既存のRectベース画面を移行するための互換入口。アイコンと文字の配置はeguiに任せる。新規画面では通常レイアウトを優先する。

ラベル集合は翻訳後の文言を渡す。言語や状態の決定をUIキットに持ち込まない。
スコープ内のスタイル変更だけを使い、他のパネルのスタイルを変更しない。
既存の `custom_widgets::ae_button` 系は互換入口としてUIキットへ委譲する。

## 移行状況

- 共通テキストボタン、アクセントボタン、文字アイコンボタン: 委譲済み。
- Align: 見出し、操作ボタン、折り返し、基準選択を移行。プロジェクト複製は操作時だけ。
- Audio: 見出し、音量・パンの入力列、波形切替を移行。
- Camera/Light: 画角、焦点距離、絞り、DoF、虹彩、最大ボケとキーフレーム操作、ライト名・種類・コーン・強度・色・影を移行。
- Home: 主操作ボタンの固定オフセット描画を共通アイコン付きボタンへ移行。
- DoF HUD: 共通フォームへ移行。ただし現在呼び出し元がなく、実画面での確認対象はCamera設定。
- Comp Settings: 名前、解像度、FPS、長さ、背景色などを共通フォームへ移行。プリセット表示を実際の値から決定。
- Character: 基本書式の入力列を共通化。可変フォントとText Animatorは未移行。
- CC Libraries: 検索、色、書式、素材行を共通化。素材行は可視行のみ生成。
- Camera Inspector: 位置・回転の入力を共通ベクトル部品へ移行。
- ノード表示: 画面外のノード・グリッド・接続線の描画を抑制し、長い名前を省略。ホバー背景をテーマに統一。

## ソース調査から残る設計課題

通常フォームはeguiのレイアウトと操作処理、特殊表示はPainter、画面全体はパネル配置の3層とする。
以下は関連部分の調査結果であり、GUI全ソースを全文読了したという意味ではない。

- ワークスペースの判定がツール状態、タブ番号、Contextの一時データに分散している。画面の責務を共通の状態へ整理する必要がある。
- workspace_managerはパネル幅・タイムライン高さを保存する。自由なドッキングの実装は確認できていない。
- Timelineは標準リサイズを無効にし、独自のドラッグ境界でPanelStateを書き換える構成。共通のリサイズ処理に整理する余地がある。
- Inspectorのキーフレームと式の更新処理は再利用する。外観変更のために編集ロジックを複製しない。
- Comp SettingsのWorking Color Spaceは一時的な選択状態で、実際のプロジェクト設定との接続は未解決。
- Characterの一部操作とレンズ設定などには標準部品が残る。共通化の完了とは扱わない。
- 右パネル選択は`RightPanel` enumへ移行済み。保存ワークスペースのJSONは従来の数値を維持し、読み書き時にenumへ変換する。
- Expressionの構文チェック結果は対象プロパティごとに保持し、入力文字列が変わった時だけ再compileする。
- 2つのFlowchartは共通の`FlowGraphModel`で親子・マット関係とノード位置を解決する。実行順はCompilerから取得するFlowchartだけで計算し、構造ビューではCompiler実行を省く。
- Inspector左ドックに残っていた旧Layer Properties実装は、タブ分岐がすべて先にreturnするため到達不能だった。Trackerイベント受信とProject/Effects表示を残し、到達不能な旧表示を削除。
- Graph Editorに型付き`GraphProperty`を追加。keyframe参照・Rove・interpolation更新・Puppet Pin/Effectの識別で利用し、既存の安定キー文字列はUI選択との互換境界に残す。残りの描画・編集分岐の型移行とファイル分割は継続課題。

## 継続する作業

1. Audioの残りの行を共通化する。Camera/Lightの表示中に作るUndo用のプロジェクト複製も見直す。
2. Inspector、ダイアログ、メニュー、タブへ順次展開する。
3. Assets/Effectsのヘッダーや通常フォームをeguiレイアウトへ移し、絶対座標を減らす。
4. UI共通のサイズ・余白・角丸のトークンを整理する。
5. 既存文言の一元管理とOS連動ローカライズを全画面へ適用する。
6. 実アプリで各画面、縮小幅、UIスケール、日英、無効状態、ドラッグ、Undoを確認する。

UI部品のテストだけでは視覚品質の完了判定にしない。

## 検証記録（2026-10-02）

- 全機能のビルドチェックとClippyは成功。依存の `block 0.1.6` に将来のRust互換性に関する通知がある。
- UIキットの回帰テスト: 入力列の整列と領域内配置（幅180/320/600、スケール1/2）、ホバー背景の描画順とRect維持、日本語のHome操作ボタンの領域内配置。
- 全機能テストは1350件成功・4件失敗。失敗はコマンドパレット2件、グラフ編集1件、既存プロパティ画面1件。空のレイヤー一覧参照が後者2件で発生。コマンドパレットの失敗条件は未特定。全テスト成功とは扱わない。
- UIキットの整数・ベクトル入力、ノードの画面外描画抑制、式のUnicode要約、および旧workspace数値とRightPanelの往復テストは成功。
- 右パネルenum・式compileキャッシュ・FlowGraph共通モデルを含むall-features checkとClippyは成功。FlowGraphの関係・配置と画面外描画のテストも成功。
- Inspector整理とGraphProperty型化後のGraph Editor関連テストは15件成功。最新Clippyは警告なし（外部依存blockの将来互換通知のみ）。
- ログ: `/tmp/kagari-property-system-tests.log`。前段階のログ: `/tmp/kagari-ui-kit-tests.log`。
- 最新の指示に従い、GUI確認を停止してコード修正を優先。最終変更後の実画面は未検証。
- 全テスト成功のコミット条件を満たしていないため、変更は未コミット。

## 4K・8K 素材の回帰検査

FFmpeg が使える Linux ビルダーで、既存のビルド先を指定して実行する。

```sh
python3 scripts/studio_large_media_probe.py ~/kagari-linux-check/target
```

100 枚の単色レイヤーで UI の状態更新と CPU 描画を計測する。960×540 のプレビューは 7 回の中央値、原寸描画は 1 回の参考値を出す。ウィンドウへの表示時間は含まない。

動画の検査では前半が赤、後半が青の 24 fps の MP4 を一時生成し、4K のコンポジションへ読み込む。選択枠の対角と、前後にシークした 10 フレームのプレビュー全画素で該当色の成分を確認する。左上の 5 個の正方形の緑成分からフレーム番号を読み取り、色の切り替わりの前後や最終フレームも含め、指定した番号と一致することを検査する。

Studio のプレビューワーカーを経由する場合は、同じコマンドの先頭に `KAGARI_PROBE_WORKER=1` を付ける。動画の計測にはコンポジションの複製、キュー待ち、描画、表示用の色変換を含む。ウィンドウの描画とディスプレイの更新は含まない。GPU の選択は Studio と同じで、ソフトウェア Vulkan 環境では CPU にフォールバックする。

CPU と Studio の GPU のオンデマンド動画プレビューは、投影変換のないレイヤーについて、表示に必要な幅と高さを下回らない範囲で FFmpeg の出力を 1/2 ずつ縮小する。元動画の寸法でレイアウトを維持し、フレームとストリームのキャッシュを出力寸法・フレームレートで区別する。書き出しでは元解像度を使う。
