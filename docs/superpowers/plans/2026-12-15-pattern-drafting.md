# 型紙製図プラグイン Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** SolidCraft に入れると、採寸値からタイトスカートの型紙（縫い代・合印・地の目・ラベル付き）を製図し、サイズ変更と DXF / PDF 出力ができるプラグインを作る。

**Architecture:** 純粋な Rust の製図ライブラリ `pattern-core` が、採寸値から「式つきの点・線・曲線・ラベル」を作り、SolidCraft のコマンド列に変換する。WebAssembly プラグイン `pattern-plugin` はその列を `commands::run` で流すだけの薄い層にする。座標を採寸パラメータの式（例 `"(hip + hip_ease) / 4 + 5"`）で渡すことで、製図後の採寸変更に型紙が追従する。

**Tech Stack:** Rust 1.99.1、`serde_json`、`wit-bindgen`、`wasm-tools`、`solidcraft-cli` 0.65.0（`pip install solidcraft` で入る）。

**Spec:** `docs/superpowers/specs/2026-12-15-pattern-drafting-design.md`（要件 R1〜R7 は「利用者の声から足す要件」節）

**区切り（2026-12-15 改訂）:** タスクは 3 つの区切りで進め、区切りごとに 1 本のプルリクエストにする。

| 区切り | タスク | 終わりの状態 |
|---|---|---|
| A. 実寸で印刷できるタイトスカート | Task 0〜8 | プラグインから製図し、分割 PDF を出せる |
| B. DXF の受け渡しとサイズ展開 | Task 9〜10 | 読み戻し試験つきの DXF と、補正を残せるサイズ切り替え |
| C. 使い始めやすさ | Task 11 | 日本語の手順書とサンプル |

## Global Constraints

- 単位はすべて mm。出力は実寸（縮尺 1:1）。
- SolidCraft 本体のリポジトリには何も足さない。本体のコード・アイコン・文章を写さない。
- 他社の製図教本・製品の図、文章、テンプレート、固有の名称を使わない。製図式はこの計画に書いた独自の式を使う。
- プラグインが呼ぶコマンドは 1 回の実行で 200 回以下（既定上限 256 回）。計算時間は 5 秒以下。
- `unwrap` / `expect` / `panic` はテスト以外で使わない。不正な入力は `PluginError::InvalidInput` で返す。
- GPL / LGPL / AGPL のクレートを依存に入れない。
- SolidCraft のコマンド引数は推測せず `solidcraft commands --id <コマンド>` で確認する。プラグインの梱包・権限・テスト形式は SolidCraft ソースの `docs/book/src/dev/plugins.md` と `docs/plugins.md` に従う。

## Review Focus

1. ウエストがヒップ以上、または 0 以下・極端に大きい採寸値 → 型紙を作らず、どの値が不正かを示すエラーを返す（Task 2）。
2. 同じデザインで製図コマンドを 2 回実行 → パラメータ名の重複で壊れず、2 回目は「すでに製図済み」のエラーを返し何も変えない（Task 6）。
3. 日本語ラベルが標準フォントで字形にならない → 文字が空や豆腐にならないことを確かめ、ならない場合はラベルを英字（FRONT / BACK / WAISTBAND）にする（Task 5）。
4. 家庭用プリンタで PDF が拡大縮小される → 各ページに 100 mm の確認用正方形と貼り合わせ用の十字マークを入れ、ページ配置図を付ける（Task 7、R1）。
5. 大きいサイズで型紙が A4 何十枚にもなる、または出力先フォルダが未許可 → ページ数を返り値で知らせ、未許可は権限エラーをそのまま伝える（Task 7、Task 8、Task 9）。
6. DXF の曲線が PDF から抜け落ちる → Task 0 で DXF に出る図形の種類を確かめ、`dxf_entities` がそのすべてを読むことを試験する（Task 7）。
7. サイズを切り替えると利用者の補正が消える → サイズ表をパラメータとして持ち、切り替えは参照先を替えるだけにする（Task 10、R6）。

## File Structure

```text
pattern-drafting/
  Cargo.toml                    ワークスペース（members: crates/pattern-core, crates/pattern-plugin）
  rust-toolchain.toml           channel = "1.99.1", targets = ["wasm32-unknown-unknown"]
  crates/pattern-core/
    src/lib.rs                  モジュール公開
    src/expr.rs                 式と数値を同時に持つ値
    src/model.rs                Piece / Path / Label など型紙の表現
    src/skirt.rs                タイトスカートの製図式
    src/sizes.rs                サイズ表
    src/emit.rs                 Piece → SolidCraft コマンド列
    src/pdf.rs                  A4 分割の実寸 PDF
    tests/e2e.rs                solidcraft-cli を使う通し試験（#[ignore]）
  crates/pattern-plugin/
    src/lib.rs                  プラグインの入口
    wit/plugin.wit              SolidCraft の crates/craft-plugin/wit/plugin.wit の写し
  package/fashion-pattern/
    plugin.json                 マニフェスト
    tests/                      プラグインのテストケース
  scripts/build-plugin.sh       wasm ビルドと component 化、zip 作成
  spikes/plugin-probe/          Task 0 の使い捨て試作（区切り A の終わりに消す）
  README.md                     導入と使い方（日本語）
```

---

### Task 0: プラグイン経由で動くことの確認（試作）

事前検証は solidcraft-cli だけで行っており、WebAssembly のプラグインから同じコマンドが呼べるかは未確認。
ここで確かめ、結果によって後のタスクを直してから進む。

**Files:**
- Create: `spikes/plugin-probe/`（Task 6 と同じ梱包の形で、entry を 1 つだけ持つ最小プラグイン）

- [ ] **Step 1:** entry `probe` を作る。中身は次の順に呼ぶだけ: `parameters.add {name:"w", expression:"100 mm"}` → `sketch.create` → 式 `"w"` を使った直線 3 本とスプライン 1 本の閉じた輪郭 → `sketch.offset`（距離 10）→ `sketch.text {text:"前スカート"}` → `sketch.finish` → `sketch.export_dxf` → 許可フォルダへのファイル書き込み。
- [ ] **Step 2:** `solidcraft plugin test` で実行し、次を記録する。
  - 各コマンドが通るか、呼び出し回数と所要時間。
  - DXF に出る図形の種類（LINE、ARC、SPLINE、LWPOLYLINE など）。オフセットした曲線がどの種類で出るか。
  - 線の役割（補助線、通常線、文字）が DXF でどう出るか: 層名や色の違いで区別できるか、`sketch.text` の文字が TEXT か曲線か。
  - スプライン同士を ID でつなぐ形（`s1.end` を次のスプラインの始点に渡す）が通るか。
  - パラメータが別のパラメータを参照する式（`w2 = "w"`）と、その参照先の付け替え（`parameters.change` で `w2` を `"w3"` に）が通るか。`parameters.list` で式と値が読めるか。
  - 1 回の実行が SolidCraft の「元に戻す」1 回で丸ごと戻るか。
  - 途中のコマンドを故意に失敗させたとき、それまでの変更がデザインに残るか（残る場合は Task 6 で実行前の検査を厚くする）。
  - パラメータ `w` を変えたとき形が追従するか。
- [ ] **Step 3:** 結果をこの計画の末尾「Task 0 の結果」に書き、Task 6〜9 の前提と違う点があれば該当タスクを直す。
  どれかが不可能なら、設計書の「最初に確かめること」に従い設計を見直してから先へ進む。
- [ ] **Step 4:** コミットする。

### Task 1: 式つきの値と型紙モデル

**Files:**
- Create: `Cargo.toml`, `rust-toolchain.toml`, `.gitignore`（`target/`）, `crates/pattern-core/Cargo.toml`, `crates/pattern-core/src/{lib,expr,model}.rs`

**Interfaces:**
- Produces:
  - `pub struct Expr { pub text: String, pub value: f64 }`
  - `Expr::mm(v: f64) -> Expr`（text は `"12.5"` のような数値）
  - `Expr::param(name: &str, value: f64) -> Expr`（text はパラメータ名）
  - `impl Add / Sub for Expr`、`Expr::scale(self, k: f64) -> Expr`。text は必ず括弧で包む（例 `"((hip + hip_ease) * 0.25)"`）
  - `pub struct Pt { pub x: Expr, pub y: Expr }`
  - `pub enum Curve { Polyline { pts: Vec<Pt>, closed: bool }, Spline { pts: Vec<Pt> } }`
  - `pub enum Role { Stitch, AllowanceBase, Dart, Grain, Notch }`
  - `pub struct Path { pub role: Role, pub curve: Curve }`
  - `pub struct Label { pub at: Pt, pub text: String, pub height: f64 }`
  - `pub struct Piece { pub name: String, pub paths: Vec<Path>, pub labels: Vec<Label>, pub outside: (f64, f64) }`（`outside` は縫い代を付ける側にある数値の点）
  - `pub struct ParamDef { pub name: String, pub value_mm: f64, pub expression: Option<String>, pub comment: String }`（`expression` が `Some` なら他のパラメータを参照する式。`None` なら `"<value_mm> mm"`）

- [ ] **Step 1: 失敗するテストを書く**（`expr.rs` 内）

```rust
#[test]
fn expr_keeps_text_and_value_in_step() {
    let hip = Expr::param("hip", 910.0);
    let ease = Expr::param("hip_ease", 40.0);
    let w = (hip + ease).scale(0.25) + Expr::mm(5.0);
    assert_eq!(w.value, 242.5);
    assert_eq!(w.text, "(((hip + hip_ease) * 0.25) + 5)");
}
#[test]
fn sub_is_parenthesised() {
    let e = Expr::mm(10.0) - (Expr::mm(4.0) - Expr::mm(1.0));
    assert_eq!(e.value, 7.0);
    assert_eq!(e.text, "(10 - (4 - 1))");
}
```

- [ ] **Step 2:** `cargo test -p pattern-core` を実行し、未定義で失敗することを確認する。
- [ ] **Step 3:** `expr.rs` と `model.rs` を上の Interfaces どおりに実装する。数値の text は末尾の不要な `.0` を付けない。
- [ ] **Step 4:** `cargo test -p pattern-core` が通ることを確認する。
- [ ] **Step 5:** コミットする（`git commit -m "Add expression values and pattern model"`）。

### Task 2: タイトスカートの製図式

**Files:**
- Create: `crates/pattern-core/src/skirt.rs`, `crates/pattern-core/src/sizes.rs`

**Interfaces:**
- Consumes: Task 1 の型すべて。
- Produces:
  - `pub struct SkirtMeasurements { pub waist: f64, pub hip: f64, pub hip_depth: f64, pub length: f64, pub hip_ease: f64, pub waist_ease: f64, pub seam_allowance: f64, pub hem_allowance: f64, pub belt_width: f64, pub side_curve_adj: f64, pub waist_curve_adj: f64 }`
  - `impl Default`: waist 640, hip 910, hip_depth 180, length 600, hip_ease 40, waist_ease 10, seam_allowance 10, hem_allowance 40, belt_width 30, side_curve_adj 0, waist_curve_adj 0
  - `pub fn validate(m: &SkirtMeasurements) -> Result<(), (String, String)>`（不正な項目名と理由）
  - `pub fn warnings(m: &SkirtMeasurements) -> Vec<(String, String)>`（製図はできるが一般的な範囲外の項目名と理由。R3）
  - `pub fn params(m: &SkirtMeasurements, size: Option<&str>) -> Vec<ParamDef>`（先頭にサイズ表の `size7_waist`、`size7_hip`、`size9_waist`、… の 6 つ、続いて構造体の項目名と同じ名前。`size` が `Some("9")` なら `waist` と `hip` の `expression` は `"size9_waist"`、`"size9_hip"`、`None`（custom）なら数値。サイズ表の comment は「7 号のウエスト」など。他のcomment は日本語: ウエスト、ヒップ、腰丈、スカート丈、ヒップゆとり、ウエストゆとり、縫い代、裾の折り代、ベルト幅、脇の曲線の調整、ウエスト線の調整）
  - `pub fn tight_skirt(m: &SkirtMeasurements) -> Result<Vec<Piece>, (String, String)>`（順に `FrontSkirt`、`BackSkirt`、`Waistband`）
  - `pub const SIZES: [(&str, f64, f64); 3] = [("7", 610.0, 870.0), ("9", 640.0, 910.0), ("11", 670.0, 950.0)];`（号、ウエスト、ヒップ）

**製図式（独自定義。座標は各パーツ左下を原点、x は右、y は上。裾線が y = 0）**

- `H = (hip + hip_ease) / 4`、`W = (waist + waist_ease) / 4`、`D = 前: H + 5 − (W + 5)`、`後ろ: H − 5 − (W − 5)`（どちらも `H − W`）
- 前身頃の幅 `Wf = H + 5`、後ろ身頃の幅 `Wb = H − 5`
- 脇の絞り `0.4 × D`、ダーツ 2 本で各 `0.3 × D`
- 前スカート（前中心が x = 0、「わ」）:
  - 裾 `(0, 0)` → `(Wf, 0)`、脇の直線 `(Wf, 0)` → `(Wf, length − hip_depth)`
  - 脇の曲線（Spline）: `(Wf, length − hip_depth)` → `(Wf − 0.1×D + side_curve_adj, length − hip_depth/2)` → `(Wf − 0.4×D, length + 10)`。`side_curve_adj` を正にすると曲線が外へふくらむ（R5）。
  - ウエスト線（Spline）: 脇端 `(Wf − 0.4×D, length + 10)` から中心端 `(0, length)` へ、両端を結ぶ直線の 2/3 点と 1/3 点を `y` 方向に `waist_curve_adj` だけ上げた 2 点を通る（通過点 4 つ）。既定値 0 では直線と同じ形になる。後ろスカートも同じ規則で、端点だけが違う。
  - ダーツ: ウエスト線の 2 つの中間通過点を中心に（曲線上に必ず乗る）幅 `0.3×D`、長さは中心側 90、脇側 80。各ダーツは 3 点の折れ線（口・先・口）、`Role::Dart`
- 後ろスカート: 幅を `Wb` に替え、後ろ中心のウエストを 10 下げる（`(0, length − 10)`）。ダーツ長は中心側 130、脇側 115。原点は `x = Wf + 100` だけ右にずらす。
- ウエストベルト: 長さ `waist + waist_ease + 30`（持ち出し 30）、幅 `belt_width × 2` の長方形。原点は `y = −(belt_width×2 + hem_allowance + 100)`。
- `Role::Stitch`: 上の出来上がり線（閉じた輪郭になる順で、裾 → 脇直線 → 脇曲線 → ウエスト線 → 前中心）。
- `Role::AllowanceBase`: Stitch と同じ輪郭で、裾だけ `y = −(hem_allowance − seam_allowance)` に下げたもの。これに一律 `seam_allowance` のオフセットを掛けると、裾は折り代、他は縫い代になる。
- `Role::Grain`: 各身頃の中央に縦の直線（x = 幅/2、y = 150 から `length − 150`）。ベルトは横方向。
- `Role::Notch`: ヒップ線の脇位置（`y = length − hip_depth`）に、輪郭から内側へ長さ 5 の短い直線。
- ラベル: `FrontSkirt` に「前スカート」、`BackSkirt` に「後ろスカート」、`Waistband` に「ウエストベルト」。高さ 12。地の目線の右 20 に置く。
- `outside`: 各パーツ原点の左下外側（数値で、原点から `(-100, -100)`）。
- `validate` が拒否する条件: いずれかの値が 0 以下（調整値 2 つは除く）、`waist + waist_ease >= hip + hip_ease`、`hip_depth >= length`、`hip > 2000`、`length > 1500`、`seam_allowance > hem_allowance`、`side_curve_adj` が `−0.2×D` 未満か `0.05×D` 超、`waist_curve_adj` の絶対値が 15 超（既定サイズで脇線が `Wf` を越えない範囲。越えないことは Task 4 の通し試験で確かめる）。
- `warnings` が返す条件（R3。製図は続ける）: `waist` または `hip` が、`SIZES` の 7 号の値の 0.7 倍未満か 11 号の値の 1.5 倍超。`length` が 300 未満か 1000 超。理由は日本語（例「ヒップが一般的な範囲（609〜1425 mm）を外れています」）。

- [ ] **Step 1: 失敗するテストを書く**

```rust
#[test]
fn front_width_and_darts_at_size_9() {
    let m = SkirtMeasurements::default();
    let p = tight_skirt(&m).unwrap();
    assert_eq!(p.len(), 3);
    assert_eq!(p[0].name, "FrontSkirt");
    let (min, max) = bbox(&p[0], Role::Stitch);       // テスト用の補助関数
    assert!((max.0 - min.0 - 242.5).abs() < 1e-9);     // H + 5 = 237.5 + 5
    assert!((max.1 - 610.0).abs() < 1e-9);             // length + 10
    let darts: Vec<_> = p[0].paths.iter().filter(|x| x.role == Role::Dart).collect();
    assert_eq!(darts.len(), 2);
    assert!((dart_width(darts[0]) - 22.5).abs() < 1e-9); // 0.3 × (237.5 − 162.5)
}
#[test]
fn back_is_10mm_narrower_than_front() { /* Wf − Wb == 10 */ }
#[test]
fn waistband_length() { /* 640 + 10 + 30 == 680、高さ 60 */ }
#[test]
fn allowance_base_drops_hem_by_30() { /* AllowanceBase の最小 y == −30 */ }
#[test]
fn every_coordinate_text_names_only_known_params() { /* text に現れる識別子が params() の名前だけ */ }
#[test]
fn rejects_waist_not_smaller_than_hip() {
    let m = SkirtMeasurements { waist: 950.0, ..Default::default() };
    assert_eq!(tight_skirt(&m).unwrap_err().0, "waist");
}
#[test]
fn rejects_zero_and_oversize() { /* length 0 → "length"、hip 2500 → "hip" */ }
#[test]
fn curve_adjustments_default_to_no_change() { /* 調整値 0 のとき前スカートの幅と高さが上の値のまま */ }
#[test]
fn side_curve_adj_moves_only_the_mid_point() { /* side_curve_adj 3 → 脇曲線の中間点の x が +3、他の点は不変 */ }
#[test]
fn darts_sit_on_the_waist_curve() { /* waist_curve_adj 8 → 各ダーツの口の中心がウエスト線の通過点と一致 */ }
#[test]
fn rejects_out_of_range_adjustments() { /* side_curve_adj 0.06×D → "side_curve_adj"、waist_curve_adj 16 → "waist_curve_adj" */ }
#[test]
fn size_table_params_and_references() { /* params(&m, Some("9")) で waist の expression が "size9_waist"、size11_hip の value_mm が 950 */ }
#[test]
fn warns_but_drafts_for_unusual_hip() { /* hip 1500 → validate は Ok、warnings に "hip" */ }
```

- [ ] **Step 2:** `cargo test -p pattern-core skirt` を実行し、失敗を確認する。
- [ ] **Step 3:** `skirt.rs` と `sizes.rs` を上の製図式どおりに実装する。すべての座標は `Expr` の演算で組み立て、数値の直書きは定数（5、10、90 など）だけにする。
- [ ] **Step 4:** テストが通ることを確認する。
- [ ] **Step 5:** コミットする。

### Task 3: コマンド列への変換

**Files:**
- Create: `crates/pattern-core/src/emit.rs`

**Interfaces:**
- Consumes: `ParamDef`、`Piece`、`Path`、`Role`、`Curve`、`Label`。
- Produces:
  - `pub struct Command { pub command: String, pub params: serde_json::Value }`
  - `pub fn emit(params: &[ParamDef], pieces: &[Piece]) -> Vec<Command>`
  - `pub fn script_json(cmds: &[Command]) -> String`（`{"commands":[{"command":…,"params":…}]}`）

**変換規則（事前検証で動作を確認済みの形）**

- 各 `ParamDef` → `parameters.add {name, expression, comment}`。`expression` は `ParamDef.expression` があればそれ、なければ `"<値> mm"`。参照先が先に追加されるよう `params` の順に出す。
- 各 `Piece` → `sketch.create {plane:"XY", name}` … `sketch.finish {}`。
- スケッチ内では `AllowanceBase` を最初に出す。直線は `sketch.line {points, construction:true}`、曲線は `sketch.spline.fit_point {points, construction:true}`。点は `[x.text, y.text]`。
- 連続する曲線の始点は座標を書かず、直前の曲線の終点 ID（`"l3.end"`、`"s1.end"`）を渡す。輪郭を閉じる最後の点は最初の曲線の始点 ID（`"l1.start"`）を渡す。ID はスケッチごとに種類別の連番（直線 `l1…`、スプライン `s1…`）なので、変換側で数える。
- 続けて `sketch.offset {curves:["l1"], distance:"seam_allowance", side:[outside.0, outside.1], param:"sa_<パーツ名の小文字>"}`。
- その後に `Stitch`（construction なし）、`Dart`、`Grain`、`Notch` を出し、ラベルを `sketch.text {at, text, height}` で出す。

- [ ] **Step 1: 失敗するテストを書く**

```rust
#[test]
fn emits_params_first_then_one_sketch_per_piece() {
    let m = SkirtMeasurements::default();
    let cmds = emit(&params(&m, None), &tight_skirt(&m).unwrap());
    assert_eq!(cmds[0].command, "parameters.add");
    let waist = cmds.iter().find(|c| c.params["name"] == "waist").unwrap();
    assert_eq!(waist.params["expression"], "640 mm");
    let cmds9 = emit(&params(&m, Some("9")), &tight_skirt(&m).unwrap());
    let waist9 = cmds9.iter().find(|c| c.params["name"] == "waist").unwrap();
    assert_eq!(waist9.params["expression"], "size9_waist");
    assert_eq!(count(&cmds, "sketch.create"), 3);
    assert_eq!(count(&cmds, "sketch.finish"), 3);
    assert_eq!(count(&cmds, "sketch.offset"), 3);
}
#[test]
fn offset_follows_the_seam_allowance_parameter() {
    /* 最初の sketch.offset の distance == "seam_allowance"、curves == ["l1"]、param == "sa_frontskirt" */
}
#[test]
fn allowance_base_is_construction_and_closes_on_l1_start() { /* … */ }
#[test]
fn stays_under_200_commands() { assert!(cmds.len() <= 200); }
```

- [ ] **Step 2:** 失敗を確認する。 **Step 3:** 実装する。 **Step 4:** 通ることを確認する。 **Step 5:** コミットする。

### Task 4: solidcraft-cli での通し試験

**Files:**
- Create: `crates/pattern-core/tests/e2e.rs`、`crates/pattern-core/src/bin/pattern-script.rs`

**Interfaces:**
- Consumes: `emit`、`script_json`、`tight_skirt`、`params`。
- Produces: `pattern-script [--waist N] [--hip N] …` が標準出力にコマンドスクリプト JSON を出す実行ファイル。環境変数 `SOLIDCRAFT_CLI` が CLI の場所。

- [ ] **Step 1: 失敗するテストを書く**（すべて `#[ignore]`、`SOLIDCRAFT_CLI` が無ければ理由つきで失敗）

```rust
#[test] #[ignore]
fn script_runs_and_every_piece_has_one_cut_profile() {
    // スクリプト末尾に各スケッチの sketch.solve を足し、`run --results` の返り値で
    // status == "solved"、failing が空であること。
}
#[test] #[ignore]
fn dxf_is_true_scale_and_follows_hip() {
    // sketch.export_dxf {sketch:"FrontSkirt"} の座標範囲の幅が 242.5 + 2×10 = 262.5（±0.01）。
    // parameters.change {name:"hip", expression:"950 mm"} の後は 272.5（±0.01）。
    // 高さは 610 + 40 + 10 = 660（±0.01）。
}
#[test] #[ignore]
fn seam_allowance_change_moves_cut_line_only() {
    // seam_allowance を 15 mm にすると幅が 272.5、Stitch 側の線の範囲は変わらない。
}
#[test] #[ignore]
fn side_line_stays_inside_wf_at_the_adjustment_limit() {
    // side_curve_adj = 0.05×D で製図し、FrontSkirt の DXF の幅が 262.5（±0.01）のまま。
}
#[test] #[ignore]
fn measurements_survive_save_and_reopen() {
    // R4。製図 → hip を 950 mm に変更 → 保存 → 開き直し → hip が 950、FrontSkirt の DXF の幅が 272.5。
    // 保存と読み込みのコマンド名は `solidcraft commands` で確かめる。
}
```

- [ ] **Step 2:** `SOLIDCRAFT_CLI=$(which solidcraft) cargo test -p pattern-core -- --ignored` で失敗を確認する。
- [ ] **Step 3:** `pattern-script` を実装し、試験が通るまで `emit` を直す。スプラインの自由度が残って形が追従しない場合は、中間点を `sketch.constraint.fix` ではなく式つきの寸法（`sketch.dimension` を原点から水平・垂直に）で止める。
- [ ] **Step 4:** 試験が通ることを確認する。 **Step 5:** コミットする。

### Task 5: ラベルの字形確認

**Files:**
- Modify: `crates/pattern-core/src/skirt.rs`、`crates/pattern-core/tests/e2e.rs`

- [ ] **Step 1:** 通し試験を足す: `sketch.text` に「前スカート」を渡したとき、返り値 `created.curves` の数が、同じ高さの `"FRONT"` より多いこと（空や単一の代替字形でないこと）。`sketch.export_svg` を保存し、目で字形を確かめる。
- [ ] **Step 2:** 字形が出ない場合は `Label.text` を `FRONT` / `BACK` / `WAISTBAND` に変え、Task 2 のラベルのテストも合わせて直す。出る場合は何も変えない。
- [ ] **Step 3:** 結果（日本語が出たか）を README 用のメモとしてコミットメッセージに書き、コミットする。

### Task 6: プラグイン本体

**Files:**
- Create: `crates/pattern-plugin/Cargo.toml`（`crate-type = ["cdylib"]`、release は `opt-level = "s"`, `lto = true`, `strip = true`）、`crates/pattern-plugin/src/lib.rs`、`crates/pattern-plugin/wit/plugin.wit`、`package/fashion-pattern/plugin.json`、`package/fashion-pattern/tests/*.json`、`scripts/build-plugin.sh`

**Interfaces:**
- Consumes: `pattern-core` の `SkirtMeasurements`、`validate`、`params`、`tight_skirt`、`emit`、`SIZES`。
- Produces（マニフェストの entries）:
  - `tight_skirt`（effect: edit）: 入力は `size`（enum `"7" | "9" | "11" | "custom"`、既定 `"9"`）と、`SkirtMeasurements` の各項目（title は Task 2 の日本語名、unit `mm`、既定値は Default）。`size` が `custom` 以外ならウエストとヒップは `SIZES` の値を使う。
  - `set_size`（effect: edit）: 入力 `size`（enum `"7" | "9" | "11"`）。`parameters.change` で `waist` と `hip` の式を `"size<号>_waist"` と `"size<号>_hip"` に替える（数値は書き込まない）。検証は Task 10 で足す。
  - `tight_skirt` の返り値に `warnings`（R3）を入れる。
- マニフェスト: `id` は `fashion-pattern`、`name` は `型紙製図`、`capabilities` は `["commands@0.2"]`、`runtime.commands` は実際に呼ぶコマンドだけ（`parameters.add`、`parameters.change`、`parameters.list`、`sketch.create`、`sketch.line`、`sketch.spline.fit_point`、`sketch.offset`、`sketch.text`、`sketch.finish`）、`slots` は `[{"kind":"ribbon","name":"Pattern"}]`、`limits` は `fuel 1000000000, memory_mib 32, deadline_ms 5000`。

- [ ] **Step 1:** `package/fashion-pattern/tests/` に失敗するテストケースを書く（形式は `docs/plugins.md` のテストの節に従う）。
  - `tight_skirt` を既定値で実行 → 成功し、パラメータ `hip` が 910、スケッチ `FrontSkirt`・`BackSkirt`・`Waistband` がある。
  - `tight_skirt` を `size: "custom", waist: 950` で実行 → `invalid-input`、field は `waist`。
  - `tight_skirt` を `size: "custom", hip: 1500` で実行 → 成功し、返り値の `warnings` に `hip` がある。
  - `tight_skirt` を 2 回実行 → 2 回目は `invalid-input`（理由「すでに製図済みです。サイズ変更は set_size を使ってください」）で、デザインは変わらない。
  - `set_size {"size":"11"}` → `hip` が 950、`waist` が 670。
- [ ] **Step 2:** `scripts/build-plugin.sh` を書く: `cargo build -p pattern-plugin --release --target wasm32-unknown-unknown` → `wasm-tools component new` → `package/fashion-pattern/fashion-pattern.wasm` → tests を除いて `dist/fashion-pattern.zip`。
- [ ] **Step 3:** `solidcraft plugin test package/fashion-pattern --json --require-cases` を実行し、失敗を確認する。
- [ ] **Step 4:** `lib.rs` を実装する。`execute` は entry 名で分岐し、`tight_skirt` は最初に `parameters.list` で `waist` の有無を見て 2 回目を拒否し、`validate` の失敗を `PluginError::InvalidInput(FieldFailure { field, reason })` に変換し、`emit` の結果を順に `commands::run` へ渡す。返り値は `{"pieces":[…], "commands": 件数, "warnings":[{"field":…, "reason":…}]}`（R3）。
- [ ] **Step 5:** `solidcraft plugin check package/fashion-pattern` と `plugin test … --require-cases` が通ることを確認する。
- [ ] **Step 6:** コミットする。

### Task 7: A4 分割の実寸 PDF

**Files:**
- Create: `crates/pattern-core/src/pdf.rs`

**Interfaces:**
- Consumes: `Piece`（座標は `Expr.value` を使う）。
- Produces:
  - `pub struct Tiling { pub pages: usize, pub cols: usize, pub rows: usize }`
  - `pub fn tiled_pdf(pieces: &[Piece], cut_lines: &[Vec<(f64, f64)>]) -> (Vec<u8>, Tiling)`
  - `cut_lines` は縫い代線の折れ線（mm）。呼び出し側が `sketch.export_dxf` の返り値から読み取って渡す。
  - `pub enum DxfEntity { Path { kind: String, layer: String, pts: Vec<(f64, f64)>, closed: bool }, Text { layer: String, at: (f64, f64), text: String } }`
  - `pub fn dxf_entities(text: &str) -> Result<Vec<DxfEntity>, String>`: Task 0 で確かめた図形の種類（LINE、ARC、SPLINE、LWPOLYLINE、TEXT / MTEXT など）をすべて読む。曲線は弦の誤差 0.1 mm 以下の折れ線にし、端でつながる線は 1 本の `Path` に連結する。読めない種類が来たら黙って捨てず、その種類名を `Err` で返す。
  - `pub fn cut_lines(entities: &[DxfEntity]) -> Vec<Vec<(f64, f64)>>`: 線だけを取り出す（文字は除く）。PDF にはこれを渡す。
- 仕様: A4 縦（210 × 297 mm）、余白 10 mm、有効範囲 190 × 277 mm。1 pt = 25.4/72 mm。全パーツの範囲を左下から格子に割る。各ページに、四隅の貼り合わせ用十字マーク、`列-行` のページ番号、左下に 100 × 100 mm の確認用正方形と「100 mm」の文字、上端に「Print at 100% / Actual size」を入れる。最初のページは、全ページの並びと番号を縮小して示すページ配置図にする（R1）。線が 1 本も掛からないページは出さない。外部クレートを使わず、PDF 1.4 を直接書く（線と標準フォント Helvetica の英数字だけ）。

- [ ] **Step 1: 失敗するテストを書く**

```rust
#[test]
fn front_skirt_tiles_to_2_by_3_pages() {
    // 幅 262.5、高さ 660 の範囲 → cols 2、rows 3、pages <= 7（ページ配置図 1 枚を含む）
}
#[test]
fn pdf_starts_and_ends_correctly_and_page_is_a4() {
    // 先頭が b"%PDF-1.4"、末尾が b"%%EOF\n"、"/MediaBox [0 0 595.28 841.89]" を含む
}
#[test]
fn check_square_is_100mm() {
    // 2 ページ目（最初の型紙ページ）の内容に 283.46 pt（= 100 mm）の辺を持つ re 演算子がある
}
#[test]
fn first_page_is_the_page_map() { /* 1 ページ目に全ページの "列-行" 番号がある */ }
#[test]
fn dxf_entities_joins_line_entities() { /* 2 本の LINE → 連結した 1 本の Path */ }
#[test]
fn hundred_mm_line_is_283_46pt() { /* 長さ 100 の裁ち線 → 内容に 283.46 pt の線分がある（正方形とは別経路の確認） */ }
#[test]
fn dxf_entities_reads_curve_entities() { /* Task 0 で見た曲線の種類 → 端点と中間点が元の曲線と ±0.1 で一致 */ }
#[test]
fn dxf_entities_reads_text() { /* TEXT → Text、cut_lines には含まれない */ }
#[test]
fn dxf_entities_reports_unknown_entities() { /* 未知の種類 → Err にその種類名 */ }
#[test]
fn empty_input_gives_page_map_and_one_page_with_check_square_only() { /* pages == 2 */ }
```

- [ ] **Step 2:** 失敗を確認する。 **Step 3:** 実装する。 **Step 4:** 通ることを確認する。
- [ ] **Step 5:** 生成した PDF の 2 ページ目（最初の型紙ページ）を `pdftoppm` などで画像にし、目印と正方形が見えることを目で確かめる。
- [ ] **Step 6:** コミットする。

### Task 8: PDF 出力コマンド（区切り A の最後）

**Files:**
- Modify: `crates/pattern-plugin/src/lib.rs`、`package/fashion-pattern/plugin.json`、`package/fashion-pattern/tests/`
- Delete: `spikes/plugin-probe/`

**Interfaces:**
- Consumes: `tiled_pdf`、`dxf_entities`、`cut_lines`、WIT の `files::write_file(grant, path, data)`。
- Produces（entries）:
  - `export_pdf`（effect: read）: 入力 `file_prefix`（既定 `"skirt"`）。各スケッチを `sketch.export_dxf {sketch, units:"mm"}` で取り、その DXF 文字列から `tiled_pdf` を作って許可フォルダ `output` に `<prefix>.pdf` を書く。返り値に `pages`、`cols`、`rows`。
- マニフェストに `sketch.export_dxf` と、名前つきフォルダ `output` への書き込み権限を足す（書式は `docs/plugins.md` の Permissions に従う）。

- [ ] **Step 1:** テストケースを足す: 製図後に `export_pdf` → 先頭 8 バイトが `%PDF-1.4`、返り値の `pages` が 2 以上。フォルダ未許可で実行 → `permission-denied`。製図前に実行 → `invalid-input`（理由「先に型紙を製図してください」）。
- [ ] **Step 2:** 失敗を確認する。 **Step 3:** 実装する。 **Step 4:** `plugin check` と `plugin test` が通ることを確認する。
- [ ] **Step 5:** 出力した PDF の 2 ページ目を画像にし、確認用正方形と十字マーク、裁ち線の曲線が載っていることを目で確かめる。依頼者に印刷と実測（100 mm ± 1 mm）を頼む。
- [ ] **Step 6:** 試作 `spikes/plugin-probe/` を消し、コミットする。

### Task 9: DXF 出力コマンドと読み戻し試験（区切り B）

**Files:**
- Modify: `crates/pattern-core/src/emit.rs`、`crates/pattern-plugin/src/lib.rs`、`package/fashion-pattern/plugin.json`、`package/fashion-pattern/tests/`、`crates/pattern-core/tests/e2e.rs`

**Interfaces:**
- Produces（entries）:
  - `export_dxf`（effect: read）: 入力 `file_prefix`（既定 `"skirt"`）。各スケッチを `sketch.export_dxf {sketch, units:"mm"}` で取り、`<prefix>-<パーツ名>.dxf` として書く。
- 地の目線・合印・パーツ名が DXF に載るよう、Task 0 の結果に合わせて `emit` を直す（補助線は DXF に出ないので、地の目線と合印は construction にしない）。
- サイズは型紙の中の文字にせず（`set_size` の後に古いまま残るため）、出力時に `parameters.list` で `waist` の参照先から号を読み、ファイル名 `<prefix>-<号>-<パーツ名>.dxf`（custom は `custom`）に入れる。
- 読み戻しで線の役割を見分ける方法は Task 0 の結果で決める。層名で区別できなければ形で判定する（裁ち線は最外周の閉じた線、地の目線は長さ `length − 300` の縦線、合印は長さ 5 の線）。
- AAMA / ASTM 形式は、設計書の未決事項「最初に DXF を渡す相手の CAD」が決まるまで着手しない（R2）。

- [ ] **Step 1:** テストケースを足す: `export_dxf` → 3 ファイルができる。フォルダ未許可 → `permission-denied`、製図前 → `invalid-input`。通し試験で `skirt-9-FrontSkirt.dxf` を `dxf_entities` で読み戻し、裁ち線の幅が 262.5、地の目線の長さが `length − 300`、合印が 1 本（ヒップ線の脇）、文字にパーツ名があること。
- [ ] **Step 2:** 失敗を確認する。 **Step 3:** 実装する。 **Step 4:** すべての試験が通ることを確認する。
- [ ] **Step 5:** 無料の DXF ビューアで開き、実寸が合うことを目で確かめる（規格適合の確認ではない）。コミットする。

### Task 10: 補正を残せるサイズ展開（区切り B）

**Files:**
- Modify: `crates/pattern-plugin/src/lib.rs`、`package/fashion-pattern/tests/`

**Interfaces:**
- サイズ表パラメータと参照式は Task 2〜3 ですでに出している。`set_size` も Task 6 で参照先の付け替えになっている。ここでは利用者の補正が残ることを試験で固め、検証を足す（R6）。
- 付け替える前に `parameters.list` で全採寸値を読み、付け替え後の値で `validate` と `warnings` を通す。不正なら何も変えずに `invalid-input`、警告は返り値の `warnings` に入れる。
- 上書きできるのは採寸値だけ。グレード後の点の補正は対象外。7・9・11 号の値は仮置き。

- [ ] **Step 1:** テストケースを足す: 9 号で製図 → `size11_hip` を 960 に変える → `set_size {"size":"11"}` → `hip` が 960。`set_size {"size":"9"}` → `hip` が 910 に戻り、`size11_hip` は 960 のまま。`size7_hip` を `waist` 以下に書き換えてから `set_size {"size":"7"}` → `invalid-input` で何も変わらない。
- [ ] **Step 2:** 失敗を確認する。 **Step 3:** 実装する。 **Step 4:** 通ることを確認する。 **Step 5:** コミットする。

### Task 11: 導入手順と使い方（区切り C）

**Files:**
- Create: `README.md`

- [ ] **Step 1:** README（日本語）を書く: 何ができるか、ビルド方法（`scripts/build-plugin.sh`）、SolidCraft への入れ方（Preferences › Plugins から `dist/fashion-pattern.zip`、出力フォルダの許可）、4 つのコマンドの使い方、採寸パラメータの一覧と既定値、曲線の調整値の使い方、サイズごとの値の書き換え方、`warnings` の見方、製図式の説明、既知の制限（縫い代の角が丸い、PDF は英数字のみ、スカート 1 型のみ、プラグイン基盤が実験的、DXF は業界規格の適合を確かめていない）、PDF 印刷時は「実際のサイズ」で刷り、ページ配置図に従って貼り合わせ、100 mm 正方形を測ること。採寸入力から印刷までを通しで説明し、タイトスカートの完成例の画像を載せる（R7）。
- [ ] **Step 2:** README の手順どおりに、まっさらな状態から zip を作り、`solidcraft plugin install` の `dry_run: true` で内容が表示されることを確かめる。
- [ ] **Step 3:** `cargo test --workspace`、`cargo clippy --workspace -- -D warnings`、通し試験（`-- --ignored`）、`plugin test` をすべて実行し、結果を確かめてからコミットする。
- [ ] **Step 4:** 依頼者が決めた試用者に README だけで採寸入力から印刷まで進めてもらい、詰まった箇所を README に反映する。

## Task 0 の結果

（Task 0 の Step 3 で記入する）
