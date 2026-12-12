# エディタコア仕様

## ドキュメント

### FR-DOC-001 アートボードと背景
- Status: implemented
- Acceptance: 任意の幅・高さ（16〜8000）を持ち、背景色は任意。プロパティの「プロジェクト / キャンバス」から幅・高さをいつでも変更できる。背景なしの場合は PNG の透明部分が透明になる。書き出しサイズはアートボードと倍率から決まる。
- Implementation: `src/model.rs`, `src/render.rs`, `src/svg.rs`, `src/app.rs`
- Tests: `render::tests::renders_background_size_and_visibility`, `render::tests::renders_demo_png_and_svg`, `app::tests::document_size_presets_resize_artboard`

### FR-DOC-002 新規ドキュメント
- Status: implemented
- Acceptance: 新規作成でオブジェクトツリーが空になり、選択・ドラッグ状態・プロジェクトパスがリセットされる。現在のアートボードサイズは維持する。
- Implementation: `src/app.rs`
- Tests: `app::tests::new_document_clears_objects_and_project_path`

### FR-DOC-003 起動時のドキュメント
- Status: implemented
- Acceptance: 起動時はオブジェクトが空の新規ドキュメントを開き、デモ用ロゴを表示しない。自動保存ファイルがあればステータスバーに復元方法を表示する。
- Implementation: `src/app.rs`
- Tests: `app::tests::initial_document_is_blank`

### FR-DOC-004 プロジェクトサイズの変更
- Status: implemented
- Acceptance: プロパティの「プロジェクト / キャンバス」で幅・高さを16〜8000の範囲で編集できる。1024×1024、512×512、1920×1080、1080×1080、1080×1920 のプリセットを選べる。変更はプレビュー・PNG・SVGに即時反映し、プリセット選択時はアートボードにフィットする。
- Implementation: `src/app.rs`
- Tests: `app::tests::document_size_presets_resize_artboard`

## オブジェクト

### FR-OBJ-001 オブジェクトとZ順
- Status: implemented
- Acceptance: 1オブジェクトは1要素を持ち、グループは子オブジェクトを持つ。配列の先頭が最背面、末尾が最前面。キャンバスのヒットテストは前面から行う。
- Implementation: `src/model.rs`, `src/app.rs`
- Tests: `app::tests::add_element_and_hit_test`, `app::tests::duplicate_delete_and_reorder_objects`

### FR-OBJ-002 表示と不透明度
- Status: implemented
- Acceptance: 非表示オブジェクトは描画・ヒットテストの対象外。不透明度 0〜1 は塗り・線・テキスト・画像に乗算される。
- Implementation: `src/model.rs`, `src/render.rs`, `src/app.rs`
- Tests: `render::tests::renders_background_size_and_visibility`

### FR-OBJ-003 オブジェクトロック
- Status: implemented
- Acceptance: ロックされたオブジェクトはキャンバス上でヒットテストされない。オブジェクトパネルからは選択・ロック解除できる。
- Implementation: `src/app.rs`
- Tests: `app::tests::locked_objects_are_not_hit_testable`

### FR-OBJ-004 オブジェクト並び替え
- Status: implemented
- Acceptance: 選択オブジェクトを1段ずつ前面／背面へ移動できる。端では何もしない。子オブジェクトを選択している場合は、そのグループ内で並び替える。
- Implementation: `src/app.rs`
- Tests: `app::tests::duplicate_delete_and_reorder_objects`, `app::tests::object_tree_reorders_nested_child`

### FR-OBJ-005 複製と削除
- Status: implemented
- Acceptance: 選択オブジェクト（複数可）を複製・削除できる。複製は 24px ずらし、名前に「コピー」を付ける。最上位の削除後は選択が解除され、子オブジェクト削除時は親グループを選択したままにする。
- Implementation: `src/app.rs`
- Tests: `app::tests::duplicate_delete_and_reorder_objects`, `app::tests::toolbar_adds_and_undo_restores_object`

### FR-OBJ-006 オブジェクト名変更
- Status: manual
- Acceptance: プロパティパネルで名前を編集でき、オブジェクトパネルに反映される。
- Implementation: `src/app.rs`

### FR-OBJ-007 オブジェクトツリー
- Status: implemented
- Acceptance: オブジェクトパネルはグループを展開／折りたたみして子オブジェクトを表示する。子オブジェクトを選択するとプロパティ編集・複製・削除ができ、キャンバスに子の輪郭を表示する。ネストしたグループも解除できる。
- Implementation: `src/app.rs`, `src/model.rs`
- Tests: `app::tests::object_tree_selects_and_ungroups_nested_group`, `app::tests::object_tree_selects_child_row`, `app::tests::object_tree_keeps_expansion_after_reorder_and_delete`, `app::tests::groups_and_ungroups_objects`

### FR-OBJ-008 ドラッグによる並び替え
- Status: implemented
- Acceptance: オブジェクトパネルの行をドラッグし、同じ親の中での前後（Z順）を変更できる。行の上半分へのドロップは前面、下半分は背面へ挿入し、ドラッグ中は挿入線を表示する。選択とグループの展開状態は移動後も追従する。
- Implementation: `src/app.rs`
- Tests: `app::tests::reorders_objects_by_drag`, `app::tests::reorders_group_child_by_drag`, `app::tests::object_row_drag_reorders_in_ui`, `app::tests::object_tree_keeps_expansion_after_reorder_and_delete`

### FR-OBJ-009 右クリックメニュー
- Status: implemented
- Acceptance: オブジェクトパネルの行を右クリックすると、前面／背面への移動、複製、削除、グループ化／解除、展開／折りたたみ、表示／非表示、ロック／解除、プロパティ表示を選べる。右クリックした行が未選択なら選択する。
- Implementation: `src/app.rs`
- Tests: `app::tests::object_right_click_menu_deletes_object`

## 図形

### FR-SHP-001 図形の生成とタイプ
- Status: implemented
- Acceptance: ツールレールの「図形」ツールで四角形・楕円・星を生成できる。タイプはコンテキストバーの四角形／楕円／星から選び、選択中の図形はプロパティパネルの「タイプ」でも切り替えられる。追加メニューの「図形を追加」は現在のタイプで生成する。ツールのドラッグでは開始点と終点を対角とする bounds になる。
- Implementation: `src/app.rs`, `src/model.rs`
- Tests: `app::tests::add_element_and_hit_test`, `app::tests::shape_tool_draw_creates_object`, `app::tests::shape_type_selector_switches_tool`, `app::tests::shape_type_selector_converts_selected_shape`, `app::tests::creates_selected_shape_type`, `app::tests::toolbar_adds_and_undo_restores_object`

### FR-SHP-002 図形パラメータ
- Status: manual
- Acceptance: 四角形は角丸半径、星は角数 3〜24 と内側比率 0.1〜0.9 を変更できる。
- Implementation: `src/model.rs`, `src/app.rs`

### FR-SHP-003 塗りと線
- Status: implemented
- Acceptance: 塗りは任意 RGBA、線は色・太さを持ち、両方 None も許可する。線幅 0 は描画しない。
- Implementation: `src/model.rs`, `src/render.rs`, `src/svg.rs`
- Tests: `render::tests::renders_stroke_only_shape`

## テキスト

### FR-TXT-001 テキストレイアウト
- Status: implemented
- Acceptance: フォントファミリー・サイズ・太字・揃え・色・改行を保持し、メトリクスから選択 bounds を計算できる。
- Implementation: `src/model.rs`, `src/text.rs`
- Tests: `app::tests::text_element_has_measurable_bounds`

### FR-TXT-002 テキスト折り返し
- Status: implemented
- Acceptance: 折り返し幅を指定すると、その幅で単語折り返しを行い、高さが増える。未指定時は明示改行のみ。
- Implementation: `src/model.rs`, `src/text.rs`
- Tests: `app::tests::wrapping_text_increases_height`

### FR-TXT-003 カラー絵文字フォールバック
- Status: implemented
- Acceptance: アウトラインを持たないカラー glyph は RGBA ビットマップとして抽出し、PNG 描画と SVG 出力（埋め込み PNG）の両方で表示する。
- Implementation: `src/text.rs`, `src/render.rs`, `src/svg.rs`
- Tests: `render::tests::renders_and_exports_color_emoji`

### FR-TXT-004 日本語フォント
- Status: implemented
- Acceptance: システムの日本語フォント（Noto Sans CJK 等）を選択・描画でき、日本語のシェーピング結果が PNG に出る。
- Implementation: `src/text.rs`, `src/render.rs`, `src/app.rs`
- Tests: `render::tests::renders_japanese_text`

### FR-TXT-005 SVGテキストのアウトライン化
- Status: implemented
- Acceptance: SVG 書き出しでは通常のテキストを `<text>` ではなく `<path>` で出力し、フォント非依存にする。回転したテキストも同じアウトラインを使う。
- Implementation: `src/svg.rs`, `src/text.rs`
- Tests: `render::tests::renders_demo_png_and_svg`, `render::tests::rotate_text_outline`

### FR-TXT-006 テキスト編集UI
- Status: manual
- Acceptance: プロパティパネルで内容・フォント・サイズ・太字・揃え・色・折り返しを編集でき、即座にキャンバスへ反映される。
- Implementation: `src/app.rs`

## 画像

### FR-IMG-001 画像の読み込み
- Status: implemented
- Acceptance: PNG / JPEG を読み込み、内部で正規化した PNG と premultiplied RGBA を保持する。アートボードの 80% 以内に収まるよう配置する。
- Implementation: `src/model.rs`, `src/import.rs`
- Tests: `import::tests::imports_and_renders_image`

### FR-IMG-002 画像の変形と描画
- Status: implemented
- Acceptance: 画像は移動・リサイズ・回転・傾き・反転でき、バイリニア／バイキュービックで描画される。SVG では data URI として埋め込む。
- Implementation: `src/render.rs`, `src/svg.rs`, `src/app.rs`
- Tests: `render::tests::renders_transform_and_image_showcase`

## 変形

### FR-XFR-001 移動
- Status: implemented
- Acceptance: 選択要素をキャンバス上でドラッグして移動できる。複数選択時はすべて同じ差分だけ移動する。
- Implementation: `src/app.rs`
- Tests: `app::tests::drag_moves_shape_and_undo_restores_it`

### FR-XFR-002 回転
- Status: implemented
- Acceptance: 選択枠上部のハンドルで回転できる。`Shift` で 15° 単位にスナップする。インスペクタでも角度を指定できる。
- Implementation: `src/model.rs`, `src/app.rs`
- Tests: `app::tests::rotate_handle_rotates_shape`, `render::tests::renders_transform_and_image_showcase`, `render::tests::rotate_text_outline`

### FR-XFR-003 リサイズ
- Status: implemented
- Acceptance: 8方向のハンドルでローカル bounds を変更できる。幅・高さは最小 2px。テキストはハンドル操作でフォントサイズが変わり、反対側の辺／角が固定される。グループはハンドルを持たない。
- Implementation: `src/app.rs`
- Tests: `app::tests::drag_handle_resizes_shape`, `app::tests::text_handles_scale_font_size`

### FR-XFR-004 回転後のリサイズ
- Status: implemented
- Acceptance: 回転・傾斜した要素でも、ドラッグしたハンドルの反対側の点がスクリーン上で固定される。テキストのフォントサイズ変更でも同じアンカーを保つ。
- Implementation: `src/app.rs`, `src/model.rs`
- Tests: `app::tests::resizing_rotated_shape_keeps_opposite_corner`, `app::tests::rotated_text_resize_keeps_opposite_corner`

### FR-XFR-005 逆変換ヒットテスト
- Status: implemented
- Acceptance: 回転・傾斜・反転した要素の当たり判定は、スクリーン座標を逆行列でローカル座標へ戻して行う。
- Implementation: `src/model.rs`, `src/app.rs`
- Tests: `app::tests::rotated_shape_hit_test_uses_inverse_transform`

### FR-XFR-006 スマートガイド
- Status: implemented
- Acceptance: 移動時にアートボードおよび他要素の端・中心へ 6px（スクリーン）以内で吸着し、ガイド線を表示する。オフにもできる。
- Implementation: `src/app.rs`
- Tests: `app::tests::smart_guides_snap_to_artboard`

## 選択・整列

### FR-SEL-001 選択とヒットテスト
- Status: implemented
- Acceptance: 最前面の可視・非ロック要素をクリックで選択できる。空白クリックで選択解除。選択枠は要素の変形後の四隅に沿う。
- Implementation: `src/app.rs`, `src/model.rs`
- Tests: `app::tests::add_element_and_hit_test`

### FR-SEL-002 複数選択
- Status: implemented
- Acceptance: `Ctrl`＋クリックでオブジェクトを追加・解除できる。`Shift`＋クリックでオブジェクトパネルの範囲選択ができる。主選択は1つ。
- Implementation: `src/app.rs`
- Tests: `app::tests::ctrl_click_multi_select_and_group`

### FR-SEL-003 複数移動
- Status: implemented
- Acceptance: 複数選択した要素は、主選択をドラッグするとすべて同じ差分で移動する。
- Implementation: `src/app.rs`
- Tests: `app::tests::multi_selection_moves_together`

### FR-SEL-004 整列
- Status: implemented
- Acceptance: 選択要素（複数可）をアートボードの左・中央・右・上・中央・下に整列できる。整列後も要素のサイズは変わらない。
- Implementation: `src/app.rs`
- Tests: `app::tests::align_selected_centers_shape`

## グループ・パス

### FR-GRP-001 グループ化
- Status: implemented
- Acceptance: オブジェクトパネルまたはキャンバスで選択した2つ以上のオブジェクトを1つのグループにまとめる。元の描画順・名前・表示・ロック・不透明度を保持し、グループは最前面の選択オブジェクトの位置に挿入される。グループは移動・回転でき、オブジェクトパネルで展開できる。
- Implementation: `src/model.rs`, `src/app.rs`
- Tests: `app::tests::groups_and_ungroups_objects`, `app::tests::ctrl_click_multi_select_and_group`, `app::tests::grouping_non_contiguous_keeps_topmost_position`

### FR-GRP-002 グループ解除
- Status: implemented
- Acceptance: グループを子オブジェクトに戻す。最上位・ネストしたグループの両方を解除できる。回転・傾斜付きグループは子要素へ変形を近似的に合成する。
- Implementation: `src/app.rs`
- Tests: `app::tests::groups_and_ungroups_objects`, `app::tests::object_tree_selects_and_ungroups_nested_group`

### FR-GRP-003 グループの描画・保存
- Status: implemented
- Acceptance: グループは子要素を再帰的に描画し、PNG / SVG / `.0vk` で保持される。
- Implementation: `src/render.rs`, `src/svg.rs`, `src/project.rs`
- Tests: `render::tests::renders_group_with_transform`, `project::tests::saves_and_loads_project`

### FR-PATH-001 パス演算
- Status: implemented
- Acceptance: 2つ以上の図形・パス・テキスト・グループから、合体・交差・前面で切り抜き・除外を実行し、新しいパスオブジェクトを作る。曲線は折れ線に近似される。
- Implementation: `src/app.rs`, `src/model.rs`
- Tests: `app::tests::boolean_union_creates_path`

### FR-PATH-002 パスのヒットテスト
- Status: implemented
- Acceptance: パスは塗り（nonzero / even-odd）と線幅を考慮してヒットテストする。曲線は折れ線に近似する。
- Implementation: `src/model.rs`
- Tests: `app::tests::path_hit_test_inside_and_outside`

## エフェクト

### FR-EFF-001 エフェクトスタック
- Status: implemented
- Acceptance: 各オブジェクトは順序付きのエフェクト一覧を持ち、プロパティパネルから追加・削除・有効／無効を切り替えられる。エフェクト設定は Undo / Redo と `.0vk` 保存の対象になる。
- Implementation: `src/model.rs`, `src/app.rs`
- Tests: `project::tests::saves_and_loads_project`, `app::tests::group_effect_stack_adds_monochrome`

### FR-EFF-002 色調補正・モノクロ・反転
- Status: implemented
- Acceptance: 色調補正（明るさ・コントラスト・彩度・色相）、モノクロ、反転をオブジェクトに適用できる。塗り・線・テキスト色とグループ内の子に反映し、プレビュー・PNG・SVG の色が一致する。
- Implementation: `src/effects.rs`, `src/render.rs`, `src/svg.rs`, `src/app.rs`
- Tests: `effects::tests::color_effects_change_shape_colors`, `render::tests::color_effect_changes_rendered_pixels`

### FR-EFF-003 ドロップシャドウ
- Status: implemented
- Acceptance: 色・X/Y オフセット・不透明度を指定したドロップシャドウをオブジェクトの背面に描画する。プレビュー・PNG・SVG に反映する。画像を含むオブジェクトには適用しない。
- Implementation: `src/effects.rs`, `src/render.rs`, `src/svg.rs`, `src/app.rs`
- Tests: `effects::tests::drop_shadow_specs_are_reported`, `render::tests::drop_shadow_renders_under_object`

### FR-EFF-004 前景塗りつぶし
- Status: implemented
- Acceptance: オブジェクトのシルエットを指定色で前面から塗りつぶす「前景塗りつぶし」エフェクトを追加できる。色・不透明度・合成モード（通常／乗算／スクリーン／加算／オーバーレイ／比較暗／比較明／差）・模様のみを設定できる。模様のみでは元のオブジェクトを隠して塗りだけを表示する。プレビュー・PNG・SVG に反映する。現行のブラシは単色のみ。
- Implementation: `src/model.rs`, `src/effects.rs`, `src/render.rs`, `src/svg.rs`, `src/app.rs`
- Tests: `render::tests::foreground_fill_effect_overlays_object`, `render::tests::foreground_fill_brush_only_hides_original`, `render::tests::foreground_fill_blend_multiply`

### FR-EFF-005 部分色変更
- Status: implemented
- Acceptance: オブジェクトの一部だけを指定色に変える「部分色変更」エフェクトを追加できる。マスク形状は四角形・楕円・星・SVG から選べ、位置・サイズ・角度をオブジェクト bounds に対する比率で指定する。SVG マスクはドキュメント内の SVG 図形から選択する。「マスクを編集」でキャンバス上にマスクの枠とハンドルを表示し、ドラッグで移動・回転・リサイズできる。色・不透明度・合成モードを持ち、プレビュー・PNG・SVG に反映する。
- Implementation: `src/model.rs`, `src/render.rs`, `src/svg.rs`, `src/app.rs`
- Tests: `render::tests::partial_color_changes_only_mask_region`, `render::tests::partial_color_supports_svg_mask`, `render::tests::partial_color_does_not_affect_other_objects`, `app::tests::group_effect_stack_adds_partial_color`, `app::tests::mask_drag_moves_partial_color_mask`, `app::tests::mask_drag_resizes_and_rotates_partial_color_mask`

## Undo / Redo

### FR-UNDO-001 構造操作のUndo
- Status: implemented
- Acceptance: 追加・削除・複製・移動・リサイズ・回転・グループ・パス演算を Undo / Redo できる。上限は100ステップ。
- Implementation: `src/app.rs`
- Tests: `app::tests::drag_moves_shape_and_undo_restores_it`, `app::tests::toolbar_adds_and_undo_restores_object`

### FR-UNDO-002 インスペクタ編集のUndo
- Status: implemented
- Acceptance: 数値・色・テキスト内容の変更も Undo / Redo の対象になる。連続したドラッグ／入力は1操作にまとめる。
- Implementation: `src/app.rs`
- Tests: `app::tests::auto_undo_records_inspector_changes`

### FR-UNDO-003 操作のまとめ
- Status: manual
- Acceptance: ポインタを押している間の連続変更、および同一テキストフィールドの連続入力は、1つの Undo 単位にまとまる。
- Implementation: `src/app.rs`
