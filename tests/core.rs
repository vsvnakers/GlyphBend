use glyphbend::*;
use ttf_parser::{Face, Tag};
const LATIN: &[u8] = include_bytes!("../samples/dmserifdisplay/sample.ttf");
const CJK: &[u8] = include_bytes!("../samples/zcoolkuaile/sample.ttf");
const VARIABLE: &[u8] = include_bytes!("../samples/inter/sample.ttf");

#[test]
fn width_slant_and_replay() {
    let f = Face::parse(LATIN, 0).unwrap();
    let a = f.glyph_index('A').unwrap();
    let before = glyph(&f, a, None, &Params::default(), None).unwrap();
    let s: Params = serde_json::from_str(r#"{"width":95,"slant":6}"#).unwrap();
    let gl = glyph(&f, a, None, &s, None).unwrap();
    assert_eq!(gl.advance, (before.advance as f32 * 0.95).round() as i32);
    for (p, q) in before
        .contours
        .iter()
        .flatten()
        .zip(gl.contours.iter().flatten())
    {
        assert!((p[0] * 0.95 + p[1] * 6f32.to_radians().tan() - q[0]).abs() < 1.1);
        assert_eq!(p[1], q[1]);
    }
    let again: Params = serde_json::from_str(&serde_json::to_string(&s).unwrap()).unwrap();
    assert_eq!(
        gl.contours,
        glyph(&f, a, None, &again, None).unwrap().contours
    );
}
#[test]
fn default_round_trip_and_missing() {
    for data in [LATIN, CJK, VARIABLE] {
        let f = Face::parse(data, 0).unwrap();
        let s = Params::default();
        let b = export(&f, &s, None, "Review Family", "ttf", || false).unwrap();
        let out = Face::parse(&b, 0).unwrap();
        assert_eq!(f.number_of_glyphs(), out.number_of_glyphs());
        assert_eq!(face_name(&out), "Review Family");
        for c in "字塑AaéÀ 123".chars() {
            let id = f.glyph_index(c);
            assert_eq!(id, out.glyph_index(c));
            if let Some(i) = id {
                assert_eq!(f.glyph_hor_advance(i), out.glyph_hor_advance(i));
                let src = glyph(&f, i, Some(c), &s, None).unwrap();
                let dst = glyph(&out, i, Some(c), &s, None).unwrap();
                assert_eq!(src.bounds, dst.bounds);
            }
        }
        assert!(preview(&out, &s, None, "\u{10ffff}").unwrap()["\u{10ffff}"].is_null())
    }
}
#[test]
fn axis_and_web_roundtrip() {
    let f = Face::parse(LATIN, 0).unwrap();
    let s = Params::default();
    let web = export(&f, &s, None, "Sample Web", "woff", || false).unwrap();
    let sfnt = decode(web).unwrap();
    assert_eq!(
        Face::parse(&sfnt, 0).unwrap().number_of_glyphs(),
        f.number_of_glyphs()
    );
    let data = export(&f, &s, None, "Sample Flex", "variable", || false).unwrap();
    let mut v = Face::parse(&data, 0).unwrap();
    let g = v.glyph_index('H').unwrap();
    let mut xs = vec![];
    for w in [75., 100., 125.] {
        v.set_variation(Tag::from_bytes(b"wdth"), w).unwrap();
        xs.push(v.glyph_bounding_box(g).unwrap().x_max)
    }
    assert!(xs[0] < xs[1] && xs[1] < xs[2]);
}
#[test]
fn node_script_and_spacing() {
    let f = Face::parse(CJK, 0).unwrap();
    let mut s = Params::default();
    let id = f.glyph_index('字').unwrap();
    let base = glyph(&f, id, Some('字'), &s, None).unwrap();
    s.scripts.insert("han".into(), [80., 100., 0., 0.]);
    let shrunk = glyph(&f, id, Some('字'), &s, None).unwrap();
    assert!(shrunk.advance < base.advance);
    s.local.insert(id.0, [100., 100., 0., 0.]);
    s.edits.entry(id.0).or_default().insert(0, [20., 0.]);
    let changed = glyph(&f, id, Some('字'), &s, None).unwrap();
    assert_eq!(changed.advance, base.advance);
    assert_eq!(changed.contours[0][0][0], base.contours[0][0][0] + 20.);
    s.pairs.insert("字塑".into(), -30.);
    let bytes = export(&f, &s, None, "Chinese Test", "ttf", || false).unwrap();
    let f = Face::parse(&bytes, 0).unwrap();
    assert!(
        f.tables()
            .kern
            .unwrap()
            .subtables
            .into_iter()
            .next()
            .unwrap()
            .glyphs_kerning(id, f.glyph_index('塑').unwrap())
            .unwrap()
            < 0
    )
}
#[test]
fn guarded_failure_paths() {
    let f = Face::parse(LATIN, 0).unwrap();
    let s = Params::default();
    assert!(export(&f, &s, None, "Canceled", "ttf", || true).is_err());
    assert!(export(&f, &s, None, &face_name(&f), "ttf", || false).is_err());
    assert!(decode(b"wOFF-invalid".to_vec()).is_err());
    assert!(describe(&[0; 9], 0).is_err());
    assert!(describe(LATIN, 3).is_err());
    let mut bad = Params {
        width: -1.,
        ..Params::default()
    };
    let mut f = f;
    assert!(bad.apply(&mut f).is_err());
    bad.width = 100.;
    bad.axes.insert("nope".into(), 3.);
    assert!(bad.apply(&mut f).is_err());
    let target = std::env::temp_dir().join(format!("gb-{}-write-test", std::process::id()));
    write_new(&target, b"original").unwrap();
    assert!(write_new(&target, b"change").is_err());
    assert_eq!(std::fs::read(&target).unwrap(), b"original");
    std::fs::remove_file(target).unwrap();
}
#[test]
fn shape_matches_are_ranked() {
    let f = Face::parse(LATIN, 0).unwrap();
    let other = Face::parse(VARIABLE, 0).unwrap();
    let s = Params::default();
    let target = matching::Target::new(&f, &s, "AgHijk023").unwrap();
    assert!(target.score(&f).unwrap().0 < target.score(&other).unwrap().0);
    let mut s = s;
    s.mix = 50.;
    let id = f.glyph_index('O').unwrap();
    assert!(glyph(&f, id, Some('O'), &s, Some(&f)).unwrap().mixed);
}

#[test]
fn cached_preview_tracks_source_axis_edits_and_reference() {
    let mut cache = PreviewCache::default();
    for (data, text) in [(VARIABLE, "AgUa Ag"), (LATIN, "Ag☃ "), (CJK, "永字塑A")] {
        let id = fingerprint(data);
        for n in 0..5 {
            let mut f = Face::parse(data, 0).unwrap();
            let mut settings = Params {
                width: 85. + n as f32,
                weight: if n == 2 { 12. } else { 0. },
                ..Default::default()
            };
            if n == 2 || n == 3 {
                if let Some(a) = f.variation_axes().into_iter().next() {
                    settings.axes.insert(a.tag.to_string(), a.max_value);
                }
            }
            let base = Face::parse(data, 0).unwrap();
            if n == 3 {
                settings.mix = 35.;
            }
            if n == 4 {
                let gid = f.glyph_index(text.chars().next().unwrap()).unwrap();
                settings
                    .edits
                    .entry(gid.0)
                    .or_default()
                    .insert(0, [10., -15.]);
            }
            settings.apply(&mut f).unwrap();
            let buf = cache
                .encode((&id, 0), &f, &settings, Some(&base), text)
                .unwrap();
            let got: serde_json::Value = serde_json::from_slice(&buf).unwrap();
            assert_eq!(got, preview(&f, &settings, Some(&base), text).unwrap());
        }
    }
}

#[test]
fn index_reuses_features_and_invalidates_when_file_changes() {
    let path = std::env::temp_dir().join(format!("gb-index-{}.ttf", std::process::id()));
    let mut cache = matching::Index::default();
    let f = Face::parse(LATIN, 0).unwrap();
    for data in [LATIN, CJK, VARIABLE] {
        std::fs::write(&path, data).unwrap();
        for text in ["Forma", "Forma", "Forma永"] {
            let t = matching::Target::new(&f, &Params::default(), text).unwrap();
            let meta = path.metadata().unwrap();
            let got = cache.candidate(0, &path, &meta, &t, ("other", 0)).unwrap();
            let face = Face::parse(data, 0).unwrap();
            assert_eq!(got.name, face_name(&face));
            assert_eq!(got.score, t.score(&face));
            assert!(cache
                .candidate(0, &path, &meta, &t, (&fingerprint(data), data.len()))
                .is_none());
        }
    }
    std::fs::remove_file(path).unwrap();
}

#[test]
fn spacing_matches_export_and_explicit_zero() {
    let f = Face::parse(LATIN, 0).unwrap();
    let native = Spacing::read(&f).unwrap();
    assert_eq!(native.sample(&f, &Params::default(), "AV")["AV"], -113);
    let mut s = Params {
        width: 80.,
        ..Default::default()
    };
    for desired in [None, Some(-27.), Some(0.)] {
        if let Some(v) = desired {
            s.pairs.insert("AV".into(), v);
        }
        let data = export(&f, &s, None, "Pair Review", "ttf", || false).unwrap();
        let result = Face::parse(&data, 0).unwrap();
        let pairs = Spacing::read(&result)
            .unwrap()
            .sample(&result, &Params::default(), "AV");
        assert_eq!(
            pairs.get("AV").copied().unwrap_or_default(),
            desired.unwrap_or(-90.) as i32
        );
    }
}

#[test]
fn cjk_parallel_export_preserves_points_and_handles_cancel() {
    let f = Face::parse(CJK, 0).unwrap();
    let s = Params {
        weight: 8.,
        width: 94.,
        slant: 6.,
        ..Default::default()
    };
    assert!(export_job(&f, &s, None, "Test", "ttf", "", |n| n > 30).is_err());
    let bytes = export(&f, &s, None, "Outline Check", "ttf", || false).unwrap();
    let out = Face::parse(&bytes, 0).unwrap();
    for id in (0..f.number_of_glyphs()).step_by(37) {
        let g = ttf_parser::GlyphId(id);
        let expected = glyph(&f, g, None, &s, None).unwrap();
        let actual = glyph(&out, g, None, &Params::default(), None).unwrap();
        assert_eq!(actual.advance, expected.advance);
        assert_eq!(actual.contours, expected.contours, "gid {id}");
    }
}

#[test]
fn fitting_improves_known_transform_without_changing_project() {
    let f = Face::parse(LATIN, 0).unwrap();
    let synthetic = Params {
        width: 84.,
        height: 108.,
        slant: 9.,
        weight: 12.,
        tracking: 24.,
        ..Default::default()
    };
    let data = export(&f, &synthetic, None, "Synthetic Target", "ttf", || false).unwrap();
    let target = Face::parse(&data, 0).unwrap();
    let base = Params::default();
    let r = matching::fit(&f, &target, &base, "AVATAR Forma").unwrap();
    let fit: Params = serde_json::from_value(r["values"].clone()).unwrap();
    assert!(
        r["after"].as_f64().unwrap() < r["before"].as_f64().unwrap() * 0.35,
        "{r}"
    );
    assert_eq!(base.width, 100.);
    let mut errors = [0., 0.];
    for c in "xyzHJKLgj679".chars() {
        let id = f.glyph_index(c).unwrap();
        let goal = glyph(&target, id, Some(c), &base, None).unwrap();
        for (i, p) in [&base, &fit].into_iter().enumerate() {
            let found = glyph(&f, id, Some(c), p, None).unwrap();
            errors[i] += (found.advance - goal.advance).abs() as f32;
            for (a, b) in found
                .contours
                .iter()
                .flatten()
                .zip(goal.contours.iter().flatten())
            {
                errors[i] += (a[0] - b[0]).hypot(a[1] - b[1]);
            }
        }
    }
    println!("fit {r}, held-out point and advance error {errors:?}");
    assert!(errors[1] < 0.4 * errors[0]);
    let same = matching::fit(&f, &f, &base, "Forma").unwrap();
    assert_eq!(same["after"].as_f64(), Some(0.));
}
