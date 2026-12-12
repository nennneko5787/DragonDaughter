# ロードマップ／未実装要件

`Status: planned` または `partial` の要件を管理します。実装するときは、このファイルから該当要件を外し、実装先の仕様ファイルへ移動してください。

### FR-ROAD-001 ネイティブなグラデーション／パターン塗り
- Status: planned
- Acceptance: インスペクタから線形／放射グラデーションとパターン塗りを作成・編集でき、PNG / SVG に同じ見た目で出力される。
- Implementation: `src/model.rs`, `src/render.rs`, `src/svg.rs`, `src/app.rs`

### FR-ROAD-002 ペンツール／ノード編集
- Status: planned
- Acceptance: パスのアンカー・制御点を追加・移動・削除でき、曲線を維持したまま編集できる。
- Implementation: `src/model.rs`, `src/app.rs`

### FR-ROAD-003 テキストオンパス
- Status: planned
- Acceptance: パスに沿ってテキストを配置し、開始位置・反転・間隔を調整できる。
- Implementation: `src/text.rs`, `src/app.rs`

### FR-ROAD-004 複数アートボード／ページ
- Status: planned
- Acceptance: 1ドキュメントに複数のアートボードを持ち、それぞれを PNG / SVG に書き出せる。
- Implementation: `src/model.rs`, `src/app.rs`

### FR-ROAD-005 複雑なSVGのベクター編集
- Status: partial
- Acceptance: テキスト・画像・クリップ・マスク・フィルタ・グラデーション・パターンを含む SVG も、要素ごとのベクターオブジェクトとして編集できる。現行は1枚の画像オブジェクトとして取り込む。
- Implementation: `src/import.rs`

### FR-ROAD-006 自動保存の起動時復元
- Status: partial
- Acceptance: 起動時に自動保存が見つかった場合、復元するか破棄するかをダイアログで選べる。現行はメニューからの手動復元のみ。
- Implementation: `src/app.rs`

### FR-ROAD-007 グループ解除の正確な変形合成
- Status: partial
- Acceptance: 回転・傾斜・反転したグループを解除しても、子要素の見た目が完全に一致する。現行は中心移動と回転・傾斜の加算による近似。
- Implementation: `src/app.rs`, `src/model.rs`

### FR-ROAD-008 曲線を保持するパス演算
- Status: partial
- Acceptance: パス演算でベジェ曲線を折れ線に近似せず、曲線のまま結果を生成する。現行は折れ線近似。
- Implementation: `src/app.rs`, `src/model.rs`
