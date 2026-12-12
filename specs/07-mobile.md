# モバイル仕様

### FR-MOB-001 アプリ内ドキュメント領域
- Status: implemented
- Acceptance: Android / iOS ではアプリ専用領域の `Documents` を自動保存とフォントライブラリの基準ディレクトリにし、起動時に作成する。Android はアプリ専用外部領域（利用できなければ内部領域）、iOS はサンドボックスの `Documents` を使う。macOS は `~/Documents/DragonDaughter`、Linux / Windows は従来どおりカレントディレクトリを使う。
- Implementation: `src/platform.rs`, `src/lib.rs`, `src/app.rs`
- Tests: `platform::tests::mobile_documents_and_export_dirs_are_in_app_storage`, `platform::tests::desktop_paths_keep_current_directory_layout`, `platform::tests::macos_uses_a_writable_documents_directory`

### FR-MOB-002 モバイルのファイル入出力
- Status: manual
- Acceptance: モバイルのプロジェクトを開く／保存、SVG 読み込み、PNG / SVG 書き出し、フォント追加は OS のファイルピッカー（Android は Storage Access Framework、iOS は UIDocumentPicker）を使う。Android の画像読み込みはフォトピッカー（Android 13 以上は `ACTION_PICK_IMAGES`、それ未満は `image/*` の SAF）、iOS は PHPicker を使う。PC のダウンロード／Google Drive／USB から持ち込んだ `.0vk`・SVG・フォントを開け、保存・書き出し先も Downloads／Drive などに選べる。プロジェクトの保存は毎回保存先を選ぶ。iOS の読み込みはコピー（`asCopy`）として受け取り、iCloud などの外部プロバイダでもローカルコピーから読む。デスクトップは従来のアプリ内ファイルダイアログを使う。
- Implementation: `src/picker.rs`, `src/android_picker.rs`, `src/ios_picker.rs`, `src/app.rs`, `src/project.rs`, `android/app/src/main/java/net/nennneko5787/dragondaughter/MainActivity.java`, `mobile/ios/DragonDaughter/Picker.m`
- Tests: `platform::tests::autosave_uses_documents_directory_on_mobile`

### FR-MOB-003 同梱日本語フォント
- Status: implemented
- Acceptance: Noto Sans JP Regular / Bold を同梱し、UI とプロジェクトテキストの両方で利用できる。モバイルでは OS のフォントディレクトリも追加で読み込む。SVG 読み込み時のテキストも同梱フォントで解決する。プロジェクトの既定フォントは Noto Sans JP を優先する。
- Implementation: `src/text.rs`, `src/app.rs`, `src/import.rs`, `assets/NotoSansJP-Regular.otf`, `assets/NotoSansJP-Bold.otf`
- Tests: `text::tests::bundled_japanese_font_is_available`, `text::tests::bundled_japanese_font_outlines_glyphs`, `app::tests::ui_uses_bundled_japanese_font`

### FR-MOB-004 モバイルUI
- Status: manual
- Acceptance: モバイルでは上下のセーフエリアを確保し、上部にメニュー・Undo / Redo・ドキュメント名・ズーム・オブジェクト表示切替、下部にツールドック（選択・図形・テキスト・ハンド・ズーム・画像・塗り／線・オブジェクト）を表示する。図形ツール選択中はツールドック上で四角形／楕円／星を切り替えられる。オブジェクト／プロパティは縦画面では下部シート、横画面では右パネルに表示する。メニューは1つのボタンから開く。タップで図形やテキストを配置でき、タッチを離すとドラッグプレビューやドラッグ状態が解除される。2本指のパンとピンチズームができる。デスクトップのレイアウトと操作は変えない。
- Implementation: `src/app.rs`, `src/filedialog.rs`, `src/platform.rs`, `android/app/src/main/java/net/nennneko5787/dragondaughter/MainActivity.java`, `mobile/ios/DragonDaughter/Info.plist`
- Tests: `app::tests::mobile_tap_places_default_shape`

### FR-MOB-005 フォントの追加と管理
- Status: implemented
- Acceptance: `ファイル > フォント管理...` から ttf / otf / ttc / otc を追加でき、アプリのフォントライブラリにコピーしてプロジェクトのフォント一覧に反映する。追加したフォントは再起動後も利用でき、管理画面から削除できる。保存先はモバイルが `Documents/Fonts`、macOS が `Documents/DragonDaughter/Fonts`、Linux / Windows がアプリデータ領域。フォントは `.0vk` に埋め込まない。
- Implementation: `src/fonts.rs`, `src/text.rs`, `src/app.rs`, `src/filedialog.rs`, `src/platform.rs`
- Tests: `fonts::tests::accepts_supported_font_extensions`, `fonts::tests::unique_font_name_adds_suffix`, `fonts::tests::installs_font_into_library`, `fonts::tests::installs_font_bytes_into_library`, `fonts::tests::lists_only_font_files_in_library`, `app::tests::menu_opens_font_manager`, `platform::tests::mobile_fonts_dir_is_in_documents`

### FR-MOB-006 AndroidのSAFフォント選択
- Status: manual
- Acceptance: Android で「フォントを追加...」を選ぶと OS の Storage Access Framework（`ACTION_OPEN_DOCUMENT`）が開き、ダウンロードやクラウド上の ttf / otf / ttc / otc を選択できる。選択したファイルは URI の読み取り権限で読み込み、アプリのフォントライブラリへコピーする。ストレージ全体の権限や `Android/data` への手動コピーを必要としない。キャンセル・読み込み失敗時はステータスバーに表示する。
- Implementation: `android/app/src/main/java/net/nennneko5787/dragondaughter/MainActivity.java`, `src/android_picker.rs`, `src/app.rs`, `.github/workflows/build.yml`
