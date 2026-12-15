use super::*;
use serde_json::json;

fn layers_of(text: &str) -> Vec<String> {
    // 図形ごとの層名（コード 8）。ENTITIES 節だけを見る
    let lines: Vec<&str> = text.lines().collect();
    let mut inside = false;
    let mut out = Vec::new();
    for p in lines.chunks(2) {
        if p[0] == "2" && p[1] == "ENTITIES" {
            inside = true;
        } else if inside && p[0] == "8" {
            out.push(p[1].to_string());
        }
    }
    out
}

#[test]
fn written_dxf_reads_back_with_layers_declared() {
    let ents = vec![
        (Ent::Line((0.0, 0.0), (100.0, 0.0)), Layer::Cut),
        (
            Ent::Arc {
                c: (100.0, 10.0),
                r: 10.0,
                a0: 270.0,
                a1: 0.0,
            },
            Layer::Cut,
        ),
        (Ent::Line((50.0, 20.0), (50.0, 80.0)), Layer::Grain),
    ];
    let texts = vec![Text {
        at: (50.0, 50.0),
        height: 5.0,
        text: "FrontSkirt SIZE 9".into(),
    }];
    let dxf = write_dxf(&ents, &texts).unwrap();
    // 線として読み戻すと TEXT は飛ばされ、点が一致する
    let back = read_entities(&dxf).unwrap();
    assert_eq!(
        back,
        ents.iter().map(|(e, _)| e.clone()).collect::<Vec<_>>()
    );
    let paths = crate::pdf::dxf_entities(&dxf).unwrap();
    assert_eq!(paths.len(), 2);
    // 図形の層名と、TABLES での宣言
    assert_eq!(layers_of(&dxf), ["CUT", "CUT", "GRAIN", "ANNOTATION"]);
    let tables = &dxf[dxf.find("TABLES").unwrap()..dxf.find("ENTITIES").unwrap()];
    for l in Layer::ALL {
        assert!(
            tables.contains(&format!("0\nLAYER\n2\n{}\n", l.name())),
            "{l:?}"
        );
    }
    assert!(dxf.contains("0\nTEXT\n8\nANNOTATION\n"));
    assert!(dxf.contains("40\n5.000000000\n1\nFrontSkirt SIZE 9\n"));
    assert!(dxf.contains("9\n$INSUNITS\n70\n4\n"));
    assert!(dxf.ends_with("0\nEOF\n"));
}

#[test]
fn non_ascii_text_is_refused() {
    let t = Text {
        at: (0.0, 0.0),
        height: 5.0,
        text: "前スカート".into(),
    };
    assert!(write_dxf(&[], &[t]).is_err());
    let empty = Text {
        at: (0.0, 0.0),
        height: 5.0,
        text: String::new(),
    };
    assert!(write_dxf(&[], &[empty]).is_err());
}

fn inspect_fixture() -> serde_json::Value {
    json!({
        "curves": [
            {"id": "st1", "type": "line", "construction": false, "start": "p1", "end": "p2",
             "start_at": [0.0, 0.0], "end_at": [10.0, 0.0]},
            {"id": "s1", "type": "spline", "construction": false, "points": ["p2", "p3", "p4"],
             "points_at": [[10.0, 0.0], [11.0, 5.0], [10.0, 10.0]]},
            {"id": "dt1", "type": "line", "construction": false, "start": "p5", "end": "p6",
             "start_at": [3.0, 10.0], "end_at": [4.0, 6.0]},
            {"id": "ab1", "type": "line", "construction": true, "start": "p7", "end": "p8",
             "start_at": [0.0, -5.0], "end_at": [10.0, -5.0]},
            {"id": "l1", "type": "line", "construction": false, "start": "p9", "end": "p10",
             "start_at": [-1.0, -6.0], "end_at": [11.0, -6.0]},
            {"id": "s2", "type": "spline", "construction": false, "points": ["p10", "p11", "p12"],
             "points_at": [[11.0, -6.0], [12.0, 5.0], [11.0, 11.0]]},
            {"id": "l4", "type": "line", "construction": false, "link": "j1", "start": "p13", "end": "p14",
             "start_at": [5.0, 5.0], "end_at": [5.0, 6.0]}
        ],
        "links": [{"id": "j1", "kind": "text"}]
    })
}

#[test]
fn curve_roles_follow_ids_links_and_connections() {
    let c = curve_ends(&inspect_fixture());
    let layers: Vec<Layer> = c.iter().map(|c| c.layer).collect();
    // 補助線 ab1 は除く。s1 は st1 と点 p2 を共有するので出来上がり線、l1 と s2 は裁ち線
    assert_eq!(
        layers,
        [
            Layer::Stitch,
            Layer::Stitch,
            Layer::Dart,
            Layer::Cut,
            Layer::Cut,
            Layer::Label
        ]
    );
    assert_eq!(c[1].a, (10.0, 0.0));
    assert_eq!(c[1].b, (10.0, 10.0));
}

#[test]
fn tessellated_curves_take_the_layer_of_their_curve() {
    let curves = curve_ends(&inspect_fixture());
    let ents = vec![
        Ent::Line((0.0, 0.0), (10.0, 0.0)),
        // s1 を 3 本に
        Ent::Line((10.0, 0.0), (10.8, 3.0)),
        Ent::Line((10.8, 3.0), (10.8, 7.0)),
        Ent::Line((10.8, 7.0), (10.0, 10.0)),
        Ent::Line((4.0, 6.0), (3.0, 10.0)),
        Ent::Line((-1.0, -6.0), (11.0, -6.0)),
        // s2 を 2 本に
        Ent::Line((11.0, -6.0), (12.0, 3.0)),
        Ent::Line((12.0, 3.0), (11.0, 11.0)),
        Ent::Line((5.0, 5.0), (5.0, 6.0)),
        // どの線にも当たらない図形
        Ent::Line((50.0, 50.0), (60.0, 60.0)),
    ];
    use Layer::*;
    assert_eq!(
        assign_layers(&ents, &curves),
        [
            Stitch, Stitch, Stitch, Stitch, Dart, Cut, Cut, Cut, Label, Unknown
        ]
    );
}

#[test]
fn ambiguous_ends_are_unknown() {
    let curves = vec![
        CurveEnds {
            layer: Layer::Stitch,
            a: (0.0, 0.0),
            b: (1.0, 0.0),
        },
        CurveEnds {
            layer: Layer::Cut,
            a: (1.0, 0.0),
            b: (0.0, 0.0),
        },
    ];
    let ents = vec![Ent::Line((0.0, 0.0), (1.0, 0.0))];
    assert_eq!(assign_layers(&ents, &curves), [Layer::Unknown]);
}
