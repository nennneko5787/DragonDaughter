# UI / UX 仕様

## レイアウト

### FR-UI-001 全体レイアウト
- Status: manual
- Acceptance: 上からメニューバー、コンテキストバー、ドキュメントタブ、キャンバス（ルーラー付き）、ステータスバー。左にツールレール、右にスタジオパネル。中央にアートボードを表示する。
- Implementation: `src/app.rs`

### FR-UI-002 ツールレールと描画ツール
- Status: implemented
- Acceptance: 選択 `V`、図形 `M`（`L` で楕円、`S` で星を選択）、テキスト `T`、ハンド `H`、ズーム `Z` を切り替えられる。図形ツールは1つに統合し、コンテキストバーで四角形／楕円／星のタイプを選ぶ。ドラッグで作成し、クリックで既定サイズを作成する。
- Implementation: `src/app.rs`
- Tests: `app::tests::tool_rail_switches_tool`, `app::tests::shape_type_selector_switches_tool`, `app::tests::shape_tool_draw_creates_object`

### FR-UI-003 コンテキストバー
- Status: manual
- Acceptance: 選択要素の X / Y / W / H（テキストはサイズ）・角度・塗り・線・線幅・整列・Undo / Redo を上部で操作できる。図形ツール選択中は図形タイプを切り替えられる。複数選択時は選択数を表示する。
- Implementation: `src/app.rs`

### FR-UI-004 スタジオパネル
- Status: manual
- Acceptance: 右パネルは「オブジェクト」「プロパティ」のタブを持つ。オブジェクトはツリー表示で、グループの展開／折りたたみ、行のドラッグによるZ順変更、右クリックメニュー、サムネイル・表示・ロック・選択・追加・削除・複製・並び替え・グループ化／解除ができる。プロパティはプロジェクトサイズ（幅・高さとプリセット）・背景色、オブジェクトの名前・不透明度・変形・図形タイプ（四角形／楕円／星）・図形／テキスト／パス／画像固有の設定に加え、オブジェクトごとの「エフェクト」スタック（色調補正・モノクロ・反転・前景塗りつぶし・部分色変更・ドロップシャドウの追加／削除／有効化とパラメータ）を持つ。
- Implementation: `src/app.rs`

## メニュー・ダイアログ

### FR-UI-005 メニューバー
- Status: implemented
- Acceptance: ファイル・編集・オブジェクト・文字・表示・ウインドウ・ヘルプを持つ。ファイルメニューから SVG／画像の読み込み、フォント管理（追加・削除）、PNG／SVG 書き出し、保存／開く／自動保存復元ができる。
- Implementation: `src/app.rs`
- Tests: `app::tests::menu_opens_svg_import_dialog`, `app::tests::menu_opens_svg_shape_dialog`, `app::tests::save_menu_opens_project_dialog_with_0vk_name`, `app::tests::toolbar_adds_and_undo_restores_object`

### FR-UI-006 ファイルダイアログ
- Status: implemented
- Acceptance: ディレクトリ移動、SVG / PNG / JPEG / `.0vk` のフィルタ、ファイル名入力、保存時の拡張子補完、存在しないファイルの拒否を行う。フォルダ・画像・SVG・その他ファイルの行頭アイコンは同梱の Material Symbols で描画し、豆腐文字を表示しない。
- Implementation: `src/filedialog.rs`, `src/icons.rs`
- Tests: `filedialog::tests::save_dialog_adds_project_extension`, `filedialog::tests::open_dialog_rejects_missing_file`, `app::tests::save_dialog_writes_0vk_project`, `icons::tests::file_icons_cover_supported_extensions`

### FR-UI-007 ドラッグ＆ドロップ
- Status: manual
- Acceptance: `.0vk` をドロップするとプロジェクトを開き、`.svg` はインポート、`.png` / `.jpg` / `.jpeg` は画像として配置する。未対応形式はステータスに表示する。
- Implementation: `src/app.rs`

## キャンバス・表示

### FR-UI-008 ルーラーとスマートガイド
- Status: manual
- Acceptance: ルーラーはドキュメント座標の目盛りとカーソル位置を表示する。スマートガイドは吸着位置にピンクの線を表示し、表示メニューでオン／オフできる。
- Implementation: `src/app.rs`

### FR-UI-009 ステータスバーとドキュメントタブ
- Status: manual
- Acceptance: ステータスバーはカーソル座標、アートボードサイズ、選択サイズ、ズーム、フィット、メッセージを表示する。ドキュメントタブはファイル名と未保存マーク（●）を表示する。
- Implementation: `src/app.rs`

### FR-UI-010 ズームとパン
- Status: manual
- Acceptance: ホイールでカーソル位置を中心にズームする。中ボタンドラッグまたは `Space`＋ドラッグでパンする。ズームツールはクリックで拡大、`Alt`＋クリックで縮小する。
- Implementation: `src/app.rs`

## ショートカット

### FR-UI-011 キーボードショートカット
- Status: manual
- Acceptance: `Ctrl+N/O/S`、`Ctrl+Shift+S`、`Ctrl+Z`、`Ctrl+Shift+Z` / `Ctrl+Y`、`Ctrl+D`、`Ctrl+G`、`Ctrl+Shift+G`、`Delete`、矢印キー、`Ctrl+E`、`Esc` が仕様どおり動作する。
- Implementation: `src/app.rs`

## 見た目

### FR-UI-012 アイコンとテーマ
- Status: manual
- Acceptance: アイコンは同梱の Material Symbols フォントを使用し、手描きアイコンやフォント外の記号を使わない。ファイルダイアログの行頭アイコンも同じフォントで描画する。ダークテーマ、アクセントカラー、パネル境界、選択色、ハンドル、ルーラーが一貫している。
- Implementation: `src/app.rs`, `src/filedialog.rs`, `src/icons.rs`, `assets/MaterialSymbolsRounded_Filled-Regular.ttf`

### FR-UI-013 アクセシビリティ
- Status: partial
- Acceptance: アイコンボタンはツールチップとアクセシブルラベルを持つ。キーボードだけで全機能を操作できることまでは保証しない。
- Implementation: `src/app.rs`
