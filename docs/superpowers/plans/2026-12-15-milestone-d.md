# 区切り D（役割別 DXF と 2 つ目の型）Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** 区切り A〜C（Task 0〜11）の上に、(1) 他の CAD や裁断機が線の役割を見分けられる DXF と、(2) 2 つ目の型「A ラインスカート（台形スカート）」を足す。

**Spec:** `docs/superpowers/specs/2026-12-15-pattern-drafting-design.md`。前の計画は `docs/superpowers/plans/2026-12-15-pattern-drafting.md`（Global Constraints はそのまま引き継ぐ）。

## 依頼者の未決事項に置いた仮の前提（2026-12-15）

依頼者は服飾の専門家ではなく、設計書の未決事項を今は決められないので、作り手が次の前提を置いて進める。どれも後で決まった時点で差し替えられるようにする。

| 未決事項 | 置いた前提 | 差し替えやすくする工夫 |
|---|---|---|
| 印刷の実測（100 mm ± 1 mm） | 自動試験（正方形と裁ち線が 283.46 pt）を根拠に進める。実測は依頼者の都合のよいときに | 実測でずれが出たら PDF だけ直せばよい構成のまま |
| 最初に DXF を渡す相手の CAD | 特定の CAD に合わせない。線の役割ごとに層を分けた汎用の DXF を足し、AAMA / ASTM への適合は主張しない | 層名を 1 か所の表にまとめ、相手が決まったら表だけ替える |
| スカートの次の型 | A ラインスカート。設計書では次を身頃原型としていたが（作り手の判断）、身頃は製図式も試験も大きいので、その前に、型を増やす仕組みを小さい型で確かめる。A ラインはタイトスカートのウエスト・ダーツ・ベルトをそのまま使える。身頃原型はこの後 | 型ごとに製図関数を分け、型の追加がプラグインの入口 1 つで済むようにする |
| 寸法体系 | 今の仮のサイズ表（7・9・11 号）のまま | 変更なし |
| パタンナーへの聞き取り、手順書の試用者 | 未定のまま。README の「確認していない」の記載を保つ | 変更なし |

## 区切り D のタスク

| タスク | 終わりの状態 |
|---|---|
| Task 12 | `export-dxf` に `style: "roles"`（既定は今の `plain` のまま）を足し、裁ち線・出来上がり線・ダーツ・地の目線・合印・ラベルを別の層に、パーツ名とサイズを TEXT で書く |
| Task 13 | 製図式を型ごとに分け、A ラインスカートの製図式を足す（`pattern-core` だけ） |
| Task 14 | プラグインに `a-line-skirt` entry を足し、通し試験とテストケースを通す |
| Task 15 | README に A ラインスカートと役割別 DXF を足す |

PR はタスクごとに 1 本（これまでと同じ）。

## Review Focus

1. 役割の見分けを形だけに頼ると、採寸値によっては合印（長さ 5 の線）と他の短い線を取り違える → 可能なら線の id で見分ける（Task 12 Step 0 で確かめる）。形で見分ける場合は、見分けられない線があれば層 `UNKNOWN` に置き、黙って捨てない。
2. A ラインの裾の広がりが大きすぎると、脇の線が裾で内側に折れたり、裾線が裁ち線の縫い代と交差したりする → 広がりの範囲を `validate` で制限し、範囲の上限で通し試験をする。
3. タイトスカートの製図済みファイル（`tests/drafted-9.sc` など）が型の分離で壊れる → `tight_skirt` の出すコマンド列が分離の前後で 1 バイトも変わらないことを単体試験で固める。
4. 1 つのデザインに 2 つの型を製図するとパラメータ名が重なる → 既存の「すでに製図済み」の拒否を A ラインにも効かせる。
5. 層名・TEXT の文字が日本語だと他の CAD で化ける → 層名と TEXT は英数字だけにする。TEXT の部品名はスケッチ名から作り、ラベル（日本語のことがある）は使わない。
6. A ラインの脇は斜めなので、タイトのように裾の角を真下に下げると縫い代の幅が裾で細り、広がりが大きいと裁ち線が出来上がり線の内側に入る → 縫い代の元線の脇は脇の線の延長にする。裁ち線が出来上がり線から `seam_allowance − 0.01` 以上外にあることを通し試験で確かめる。
7. 裾が広がると前と後ろが PDF の上で重なる（後ろは `Wf + 100` の位置）→ A ラインでは後ろを `Wf + flare + 100` に置き、`flare` の上限で重ならないことを試験する。

## Fable のレビュー（2026-12-15）で直したこと

- 縫い代の元線（Review Focus 6）、前後の重なり（7）、`Expr` に掛け算と割り算がない（Task 13 で足す）を直した。
- `sketch.inspect` は線の id と、ラベルの字形が `kind: "text"` のリンクを持つことを返すが、形はスプラインの通過点しか返さない。形は `sketch.export_dxf` から取り、両端の点を `inspect` の `start_at` / `end_at` と突き合わせて役割を決める（案 A）。`sketch.inspect` をマニフェストの `runtime.commands` に足す。返り値は英字ラベルの前スカートで約 88 KB なので、日本語フォントでも 1 MiB の上限に収まるかを確かめる。
- `style` の既定は今の `plain` のまま（依頼者が新しい出力を確かめられないため）。入力欄に選択肢として出す。
- DXF に最小の TABLES 節（LTYPE `CONTINUOUS` と層ごとの LAYER）を書く。TEXT 図形の層名は `ANNOTATION`。
- `flare` の上限は `0.25 × (丈 − 腰丈)`（0.5 ではヒップ点の角が 27° と鋭すぎる）。`rise` の式は脇の長さを保つためのもので、裾と脇を直角にするものではないと書き直した。裾の中心での傾きを試験する。
- 試験を足した: `flare` 0 と上限を `side_curve_adj` の端や短い丈と組み合わせる、製図後に丈を変える、A ラインの `set-size` 7 と 11、A ラインの `export-pdf` のページ数。
- 設計書の未決事項に前提を書き足す。

---

### Task 12: 役割別の層をもつ DXF（R2 の続き）

**Files:**
- Create: `crates/pattern-core/src/dxf.rs`（+ `dxf_tests.rs`）
- Modify: `crates/pattern-core/src/pdf.rs`（`raw_entities` を `dxf.rs` と共有）、`crates/pattern-plugin/src/lib.rs`、`package/fashion-pattern/plugin.json`、`package/fashion-pattern/tests/`、`crates/pattern-core/tests/e2e.rs`

**Interfaces:**
- `export-dxf` に入力 `style` を足す: `"plain"`（今の出力そのまま、既定）と `"roles"`。入力欄では選択肢として見せる。既定を替えるのは、相手の CAD で読めると分かってから。
- 層の表（1 か所の定数）: `CUT`（裁ち線）、`STITCH`（出来上がり線）、`DART`、`GRAIN`、`NOTCH`、`LABEL`（パーツ名の字形の輪郭）、`ANNOTATION`（TEXT 図形）、`UNKNOWN`（見分けられなかった線）。
- 各パーツの DXF に TEXT 図形を 1 つ足す: `"<スケッチ名> SIZE <号>"`（例 `FrontSkirt SIZE 9`、採寸値で製図したものは `SIZE CUSTOM`）。置き場所はラベルの少し下、高さ 5 mm。
- 出力は AutoCAD R12 形式の ASCII: HEADER に `$INSUNITS` 4、TABLES に LTYPE `CONTINUOUS` と層ごとの LAYER、ENTITIES に LINE・ARC・TEXT。
- 役割の見分け方（Step 0 の結果で決める）:
  - 案 A（id で見分ける。レビューで実現できると確認済み）: 形は `sketch.export_dxf` の図形、役割は `sketch.inspect` の線から取る。`emit` で付けた id の頭（`st`・`dt`・`gr`・`nt`）で役割を決め、リンクの `kind` が `text` の線を `LABEL`、残りのリンクなし・補助線でない線を `CUT` にする。DXF の図形と inspect の線は両端の点（誤差 0.001 mm）で対応づける。
  - 案 B（形で見分ける）: Task 9 の通し試験と同じ規則（裁ち線 = 範囲が最大の閉じた線、地の目線 = 長さ `length − 300` の縦線（ベルトは横線）、合印 = 長さ 5 の 2 点の線、ダーツ = 3 点の開いた線、出来上がり線 = 残りの開いた線とベルトの 2 番目に大きい閉じた線、ラベル = 残りの閉じた線）。当てはまらない線は `UNKNOWN`。
- 返り値: `{size, style, files, layers: {"CUT": n, ...}}`（層ごとの図形数。`UNKNOWN` が 0 でなければ `warnings` にも入れる）。

- [x] **Step 0:** 案 A の突き合わせ（DXF の図形の両端 ↔ inspect の `start_at` / `end_at`）が 3 パーツすべてで取りこぼしなくできることと、日本語フォントのラベルで inspect の返り値が 1 MiB 未満であることを solidcraft-cli 0.65.0 で確かめる。できなければ案 B にして計画に書く。
  - 結果: 案 A で決まった。3 パーツ・9 号と 7 号の調整値の端・日本語フォント（IPAGothic）のラベルで `UNKNOWN` は 0、inspect の返り値は 1 MiB 未満。線どうしは点の ID を共有してつながるので、スプラインの役割は同じまとまりの `st` 線から決まる（`s1` などの ID は本体が振るため頭では決められない）。ezdxf で 11 号の 3 ファイルを読み、層の宣言と層ごとの図形数を確かめた。
- [x] **Step 1:** `dxf.rs` の単体試験を書く: 役割つきの線から DXF を書き、`dxf_entities` で読み戻すと点が一致する（`dxf_entities` は TEXT を読み飛ばすよう直す）。各図形の層コード 8 が表の層名で、使った層がすべて TABLES の LAYER にある。TEXT の文字と高さ。英数字以外を含む文字は書かずに `Err`。
- [x] **Step 2:** テストケース: `drafted-9.sc` で `export-dxf {style:"roles"}` → 3 ファイル、返り値の `layers` の `UNKNOWN` が 0。既定（`plain`）は今の返り値と同じ。未知の `style` → `invalid_input`。
- [x] **Step 3:** 通し試験: 9 号と、7 号の採寸値の端（`side_curve_adj` を上限、`waist_curve_adj` を ±15）で、前スカートの `CUT` の幅、`GRAIN` 1 本の長さ、`NOTCH` 1 本、`DART` 2 本、`UNKNOWN` 0 本。
- [x] **Step 4:** 実装し、`plugin check`・`plugin test`・`session-check.py`・clippy・全試験を通す。ezdxf で層ごとの図形数を数えて確かめる。コミットする。

### Task 13: 型ごとの製図関数と A ラインスカートの製図式

**Files:**
- Create: `crates/pattern-core/src/aline.rs`（+ `aline_tests.rs`）
- Modify: `crates/pattern-core/src/expr.rs`（式どうしの掛け算と割り算。今ある式の文字列は 1 バイトも変えない）、`crates/pattern-core/src/skirt.rs`（身頃の形を作る部分を、裾の広がりを受け取れるよう引数化）、`crates/pattern-core/src/lib.rs`

**Interfaces:**
- `SkirtMeasurements` に項目は足さない。A ライン用に `ALineOptions { flare: f64 }` を別に持ち、`a_line_skirt(m, &opts) -> Result<Vec<Piece>, (String, String)>` と `a_line_params(m, opts, size)`（`tight_skirt` のパラメータに `flare` を足したもの）を足す。
- 製図式（独自）: `flare` は 1/4 身頃あたりの裾の脇の広がり（既定 40 mm）。
  - 脇: ヒップ線の脇の点 `(幅, 丈 − 腰丈)` から裾の脇 `(幅 + flare, rise)` への直線。ヒップ線より上（脇の曲線、ウエスト線、ダーツ）はタイトスカートと同じ。
  - 裾: 中心 `(0, 0)` から裾の脇 `(幅 + flare, rise)` への曲線。`rise = flare² / (2 × (丈 − 腰丈))`（脇の線の長さを、広がりの無いときとほぼ同じに保つため脇側を上げる。脇と裾を直角にするものではない）。通過点 `((幅 + flare) / 2, rise / 4)` を通すスプラインにし、中心での傾きが 1° 以下であることを試験する（超えるなら中心に接線の拘束を足す）。
  - 縫い代の元線: 裾は `hem_allowance − seam_allowance` 下げ、脇の直線はその高さまで脇の線の延長として伸ばす（真下には下げない）。
  - 後ろスカートの x のずらしは `Wf + flare + 100`（前と重ならないように）。
  - 合印・地の目線・ラベルはタイトスカートと同じ位置。縫い代の元線は裾だけ `hem_allowance − seam_allowance` 下げる（タイトと同じ考え方）。
- `validate`: `flare` は 0 以上 `0.25 × (丈 − 腰丈)` 以下（それより大きい広がりは別の製図法が要る）。0 はタイトスカートと同じ形になる（裾は直線ではなく曲線のまま）。
- パラメータ `flare` を足すので、製図後に `flare` を変えると追従する。
- タイトスカートの `tight_skirt` と `params` の出力は変えない（Review Focus 3）。

- [x] **Step 1:** 単体試験: `Expr` の掛け算と割り算（値と式の文字列）。既定値で前の裾の脇の点が `(242.5 + 40, rise)`、`rise` が式どおり、縫い代の元線の脇が脇の線の延長上にある。`flare` の範囲外は項目名 `flare` で `Err`。`tight_skirt` のコマンド列が変更前に保存した JSON と一致する（変更前に `pattern-script` で書き出しておく）。
- [x] **Step 2:** 失敗を確認し、実装し、通す。clippy。コミットする。

### Task 14: `a-line-skirt` entry

**Files:**
- Modify: `crates/pattern-plugin/src/lib.rs`、`package/fashion-pattern/plugin.json`、`package/fashion-pattern/tests/`、`crates/pattern-core/tests/e2e.rs`、`scripts/session-check.py`

**Interfaces:**
- entry `a-line-skirt`（effect: edit、ボタン名「A ラインスカートを製図」）: 入力は `tight-skirt` と同じ項目に `flare`（「裾の広がり」、既定 40、mm、`minimum: 0`。上限は `validate`）を足したもの。製図前のエラー文は「先に型紙を製図してください（タイトスカートか A ラインスカート）」にする。返り値も同じ形で `style: "a-line"` を足す。
- 製図済みの判定は今と同じ（`waist` があれば拒否）。`tight-skirt` で製図済みのデザインで `a-line-skirt` を押しても拒否、逆も同じ。
- `set-size`、`export-pdf`、`export-dxf` はそのまま使える（パーツ名が同じため）。コマンド数が 200 以下に収まることを確かめる。

- [x] **Step 1:** テストケース: 既定で製図 → `pieces` 3 つ、`commands` ≤ 200。`flare` 範囲外 → `invalid_input`。製図済み（`drafted-9.sc`）→ 拒否。A ラインで製図した `.sc` を `drafted-aline-9.sc` として保存し、その上で `export-pdf` と `export-dxf` が通る。
- [x] **Step 2:** 通し試験: スケッチが解け（`sketch.solve` が `solved`）、各スケッチのオフセットが 1 輪郭。前の裁ち線の幅を式から計算した値と比べる（脇の延長ぶん `262.5 + flare` より少し広い）。裁ち線が出来上がり線から `seam_allowance − 0.01` 以上外にある。前と後ろの範囲が重ならない。これを `flare` 0 と上限、`side_curve_adj` の両端、短い丈（300）の組み合わせで行う。製図後に `flare` と `length` を変えても裁ち線が 1 輪郭のまま追従する。裾の中心での傾きが 1° 以下。
  - 結果: 丈 300 では地の目線（裾から 150〜丈 − 150）の長さが 0 になり製図できなかったので、`validate` で丈を 350 mm 以上にした（タイトスカートも同じ）。試験は丈 600 と 350 で行う。
- [x] **Step 3:** `session-check.py` に A ラインの製図 → `set-size 7` → `set-size 11` → `export-pdf`（ページ数を確認）→ `export-dxf` → 元に戻す 3 回で製図前に戻る、を足す。
- [x] **Step 4:** 実装し、すべて通す。PDF の 1 ページ目を画像にして目で確かめる。コミットする。

### Task 15: README の更新

- [ ] **Step 1:** README に、A ラインスカートのボタンと `flare` の説明、製図式、完成例の画像、`export-dxf` の `style` と層の表、既知の制限（層名は汎用で AAMA / ASTM 適合ではない。合印は点ではなく長さ 5 mm の線。広がった裾の折り代は縫うときにいせ込みが要る）を足す。
- [ ] **Step 2:** 全試験を通し、コミットする。
