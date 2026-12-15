use super::*;
use crate::skirt::{SkirtMeasurements, params, tight_skirt};

fn count(cmds: &[Command], name: &str) -> usize {
    cmds.iter().filter(|c| c.command == name).count()
}

fn default_cmds(font: Option<&str>) -> Vec<Command> {
    let m = SkirtMeasurements::default();
    emit(&params(&m, None), &tight_skirt(&m).unwrap(), font)
}

/// 最初のスケッチのコマンド（sketch.create の次から sketch.finish の前まで）。
fn first_sketch(cmds: &[Command]) -> &[Command] {
    let a = cmds
        .iter()
        .position(|c| c.command == "sketch.create")
        .unwrap();
    let b = cmds
        .iter()
        .position(|c| c.command == "sketch.finish")
        .unwrap();
    &cmds[a + 1..b]
}

#[test]
fn emits_params_first_then_one_sketch_per_piece() {
    let m = SkirtMeasurements::default();
    let cmds = emit(&params(&m, None), &tight_skirt(&m).unwrap(), None);
    assert_eq!(cmds[0].command, "parameters.add");
    let waist = cmds.iter().find(|c| c.params["name"] == "waist").unwrap();
    assert_eq!(waist.params["expression"], "640 mm");
    assert_eq!(waist.params["comment"], "ウエスト");
    let cmds9 = emit(&params(&m, Some("9")), &tight_skirt(&m).unwrap(), None);
    let waist9 = cmds9.iter().find(|c| c.params["name"] == "waist").unwrap();
    assert_eq!(waist9.params["expression"], "size9_waist");
    assert_eq!(count(&cmds, "parameters.add"), 17);
    assert_eq!(count(&cmds, "sketch.create"), 3);
    assert_eq!(count(&cmds, "sketch.finish"), 3);
    assert_eq!(count(&cmds, "sketch.offset"), 3);
    let names: Vec<_> = cmds
        .iter()
        .filter(|c| c.command == "sketch.create")
        .map(|c| c.params["name"].clone())
        .collect();
    assert_eq!(
        names,
        [json!("FrontSkirt"), json!("BackSkirt"), json!("Waistband")]
    );
    assert!(
        cmds.iter()
            .filter(|c| c.command == "sketch.create")
            .all(|c| c.params["plane"] == "XY")
    );
}

#[test]
fn offset_follows_the_seam_allowance_parameter() {
    let cmds = default_cmds(None);
    let off = cmds.iter().find(|c| c.command == "sketch.offset").unwrap();
    assert_eq!(off.params["distance"], "seam_allowance");
    assert_eq!(off.params["curves"], json!(["ab1"]));
    assert_eq!(off.params["param"], "sa_frontskirt");
    assert_eq!(off.params["side"], json!([-100.0, -100.0]));
}

#[test]
fn allowance_base_is_construction_and_closes_on_its_first_start() {
    let cmds = default_cmds(None);
    let sk = first_sketch(&cmds);
    let ab: Vec<_> = sk
        .iter()
        .filter(|c| c.params["construction"] == true)
        .collect();
    // 裾+脇直線、脇曲線、ウエスト線、中心
    assert_eq!(ab.len(), 4);
    assert_eq!(ab[0].command, "sketch.line");
    assert_eq!(ab[0].params["ids"], json!(["ab1", "ab2"]));
    assert_eq!(ab[0].params["connect"], false);
    assert_eq!(ab[1].params["points"][0], "ab2.end");
    assert_eq!(ab[2].params["points"][0], "s3.end");
    assert_eq!(ab[3].params["points"][0], "s4.end");
    assert_eq!(ab[3].params["points"][1], "ab1.start");
    // 縫い代は元線を引いた後
    let off = sk
        .iter()
        .position(|c| c.command == "sketch.offset")
        .unwrap();
    let last_ab = sk
        .iter()
        .rposition(|c| c.params["construction"] == true)
        .unwrap();
    assert!(off > last_ab);
}

#[test]
fn stitch_is_a_closed_chain_drawn_first() {
    let cmds = default_cmds(None);
    let sk = first_sketch(&cmds);
    assert_eq!(sk[0].command, "sketch.line");
    assert_eq!(sk[0].params["ids"], json!(["st1", "st2"]));
    assert_eq!(sk[0].params["points"][0], json!(["0", "0"]));
    assert_eq!(sk[1].command, "sketch.spline.fit_point");
    assert_eq!(sk[1].params["points"][0], "st2.end");
    assert_eq!(sk[2].params["points"][0], "s1.end");
    assert_eq!(sk[3].params["points"], json!(["s2.end", "st1.start"]));
    assert!(
        sk[..4]
            .iter()
            .all(|c| c.params.get("construction").is_none())
    );
}

#[test]
fn darts_grain_and_notch_have_their_own_ids() {
    let cmds = default_cmds(None);
    let ids: Vec<_> = first_sketch(&cmds)
        .iter()
        .filter(|c| c.command == "sketch.line" && c.params.get("construction").is_none())
        .map(|c| c.params["ids"].clone())
        .collect();
    assert!(ids.contains(&json!(["dt1", "dt2"])));
    assert!(ids.contains(&json!(["dt3", "dt4"])));
    assert!(ids.contains(&json!(["gr1"])));
    assert!(ids.contains(&json!(["nt1"])));
}

#[test]
fn waistband_is_a_closed_rectangle() {
    let cmds = default_cmds(None);
    let start = cmds
        .iter()
        .rposition(|c| c.command == "sketch.create")
        .unwrap();
    let rect = &cmds[start + 1];
    assert_eq!(rect.params["closed"], true);
    assert_eq!(rect.params["ids"], json!(["st1", "st2", "st3", "st4"]));
    let off = cmds[start..]
        .iter()
        .find(|c| c.command == "sketch.offset")
        .unwrap();
    assert_eq!(off.params["param"], "sa_waistband");
}

#[test]
fn labels_are_english_without_font_and_japanese_with_font() {
    let en = default_cmds(None);
    let t = en.iter().find(|c| c.command == "sketch.text").unwrap();
    assert_eq!(t.params["text"], "FRONT");
    assert!(t.params.get("font").is_none());
    assert_eq!(t.params["align"], "center");
    assert_eq!(t.params["vertical_align"], "middle");
    assert_eq!(t.params["height"], 8.0);
    assert_eq!(
        default_cmds(Some(""))
            .iter()
            .find(|c| c.command == "sketch.text")
            .unwrap()
            .params["text"],
        "FRONT"
    );
    let ja = default_cmds(Some("Yu Gothic"));
    let t = ja.iter().find(|c| c.command == "sketch.text").unwrap();
    assert_eq!(t.params["text"], "前スカート");
    assert_eq!(t.params["font"], "Yu Gothic");
}

#[test]
fn stays_under_200_commands() {
    // プラグインが足す parameters.list（1〜2 回）と出力時のファイル書き込みも host_calls に数えられるので、
    // 製図コマンドは 200 以下にして余裕を残す（Task 0 の試作では 18 コマンドで host_calls 21）。
    assert!(default_cmds(Some("Yu Gothic")).len() <= 200);
}

#[test]
fn script_json_wraps_commands() {
    let cmds = vec![Command {
        command: "sketch.finish".into(),
        params: json!({}),
    }];
    let v: Value = serde_json::from_str(&script_json(&cmds)).unwrap();
    assert_eq!(
        v,
        json!({"commands": [{"command": "sketch.finish", "params": {}}]})
    );
}
