//! Validates the shared crab sprite sheet every frontend loads.

use claudia_protocol::{ActivityKind, Mood};
use serde_json::Value;
use std::collections::HashSet;

fn sheet() -> Value {
    let path = concat!(env!("CARGO_MANIFEST_DIR"), "/../../assets/crab/crab.json");
    let text = std::fs::read_to_string(path).expect("assets/crab/crab.json missing — run tools/make_crab_sprites.py");
    serde_json::from_str(&text).expect("crab.json is not valid JSON")
}

fn name<T: serde::Serialize>(v: T) -> String {
    serde_json::to_value(v).unwrap().as_str().unwrap().to_string()
}

#[test]
fn parts_are_well_formed() {
    let s = sheet();
    let (w, h) = (s["width"].as_i64().unwrap(), s["height"].as_i64().unwrap());
    let palette: HashSet<char> =
        s["palette"].as_object().unwrap().keys().map(|k| k.chars().next().unwrap()).collect();
    for (pname, part) in s["parts"].as_object().unwrap() {
        let rows: Vec<&str> = part["rows"].as_array().unwrap().iter().map(|r| r.as_str().unwrap()).collect();
        assert!(!rows.is_empty(), "{pname}: no rows");
        let width = rows[0].chars().count();
        for r in &rows {
            assert_eq!(r.chars().count(), width, "{pname}: ragged rows");
            for c in r.chars().filter(|c| *c != '.') {
                assert!(palette.contains(&c), "{pname}: colour '{c}' not in palette");
            }
        }
        let (x, y) = (part["x"].as_i64().unwrap(), part["y"].as_i64().unwrap());
        assert!(
            x >= 0 && y >= 0 && x + width as i64 <= w && y + rows.len() as i64 <= h,
            "{pname}: outside the {w}x{h} canvas"
        );
    }
}

#[test]
fn animations_reference_real_parts() {
    let s = sheet();
    let parts = s["parts"].as_object().unwrap();
    let anims = s["animations"].as_object().unwrap();
    for (aname, a) in anims {
        let frames = a["frames"].as_array().unwrap();
        assert!(!frames.is_empty(), "{aname}: no frames");
        for f in frames {
            assert!(f["ms"].as_u64().unwrap() > 0, "{aname}: zero-length frame");
            for l in f["layers"].as_array().unwrap() {
                let l = l.as_array().unwrap();
                assert_eq!(l.len(), 3, "{aname}: a layer must be [part, dx, dy]");
                let p = l[0].as_str().unwrap();
                assert!(parts.contains_key(p), "{aname}: unknown part {p}");
            }
        }
    }
    for (k, v) in s["transitions"].as_object().unwrap() {
        let t = v.as_str().unwrap();
        if !t.contains("{kind}") {
            assert!(anims.contains_key(t), "transition {k} → missing animation {t}");
        }
    }
}

#[test]
fn every_mood_and_activity_has_an_animation() {
    let s = sheet();
    let anims = s["animations"].as_object().unwrap();
    use Mood::*;
    for m in [Sleeping, Idle, Done, Thinking, Compacting, Working, Error, NeedsInput] {
        let a = s["moods"][name(m)].as_str().unwrap_or_else(|| panic!("no animation for mood {m:?}"));
        assert!(anims.contains_key(a), "mood {m:?} → missing {a}");
        assert!(anims[a]["loop"].as_bool().unwrap(), "mood animation {a} must loop");
    }
    use ActivityKind::*;
    let tmpl = s["transitions"]["activity_change"].as_str().unwrap();
    for k in [Read, Edit, Run, Search, Web, Agent, Mcp, Plan, Ask, Other] {
        let a = s["activities"][name(k)].as_str().unwrap_or_else(|| panic!("no animation for activity {k:?}"));
        assert!(anims.contains_key(a), "activity {k:?} → missing {a}");
        let catch = tmpl.replace("{kind}", a.trim_start_matches("work."));
        assert!(anims.contains_key(&catch), "missing one-shot {catch}");
    }
}

#[test]
fn frontend_states_have_looping_animations() {
    let s = sheet();
    let anims = s["animations"].as_object().unwrap();
    let states = s["states"].as_object().expect("states map");
    assert!(states.contains_key("usage_exhausted"));
    for (k, a) in states {
        let a = a.as_str().unwrap();
        assert!(anims.contains_key(a), "state {k} → missing {a}");
        assert!(anims[a]["loop"].as_bool().unwrap(), "state animation {a} must loop");
    }
}
