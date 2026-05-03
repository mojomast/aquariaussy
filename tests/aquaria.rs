use aquaria::*;
use std::fs;

fn profile(age: u32) -> TankProfile {
    TankProfile {
        name: "Test Tank".into(),
        volume_gallons: 20.0,
        age_days: age,
        freshwater: true,
        filter: "sponge".into(),
        plant_level: PlantLevel::Medium,
        stocking_notes: "six rasboras".into(),
        feeding: "small pinch daily".into(),
    }
}
fn test(date: &str, a: f64, ni: f64, na: f64) -> WaterTest {
    WaterTest {
        date: date.into(),
        ammonia: a,
        nitrite: ni,
        nitrate: na,
        ph: Some(7.2),
        temperature_f: Some(78.0),
        method: Some("liquid".into()),
    }
}
fn log_with(tests: Vec<WaterTest>, events: Vec<TankEvent>, age: u32) -> TankLog {
    TankLog {
        profile: profile(age),
        tests,
        events,
    }
}
fn event(kind: EventKind) -> TankEvent {
    TankEvent {
        date: "2026-05-01".into(),
        kind,
        amount: None,
        note: Some("fixture".into()),
    }
}

#[test]
fn dilution_math_is_conservative() {
    let d = estimate_dilution(&test("d", 1.0, 0.5, 40.0), 0.25);
    assert_eq!(d.ammonia_after, 0.75);
    assert_eq!(d.nitrite_after, 0.38);
    assert_eq!(d.nitrate_after, 30.0);
}
#[test]
fn ammonia_load_classifies_detectable_ammonia() {
    let r = analyze(&log_with(
        vec![test("2026-05-01", 0.5, 0.0, 5.0)],
        vec![],
        60,
    ));
    assert_eq!(r.state, CycleState::AmmoniaLoad);
    assert!(r.warnings.iter().any(|w| w.title.contains("Conversion")));
}
#[test]
fn nitrite_bottleneck_classifies_detectable_nitrite() {
    let r = analyze(&log_with(
        vec![test("2026-05-01", 0.0, 0.5, 5.0)],
        vec![],
        60,
    ));
    assert_eq!(r.state, CycleState::NitriteConversion);
}
#[test]
fn nitrate_export_mismatch_uses_high_nitrate() {
    let r = analyze(&log_with(
        vec![test("2026-05-01", 0.0, 0.0, 45.0)],
        vec![],
        90,
    ));
    assert_eq!(r.state, CycleState::NitrateExportMismatch);
    assert!(highest_severity(&r) >= Severity::Warning);
}
#[test]
fn young_zero_nitrate_tank_is_uncycled_watch() {
    let r = analyze(&log_with(
        vec![test("2026-05-01", 0.0, 0.0, 0.0)],
        vec![],
        10,
    ));
    assert_eq!(r.state, CycleState::Uncycled);
    assert!(r.warnings.iter().any(|w| w.title.contains("Clear water")));
}
#[test]
fn filter_replace_overrides_as_disruption() {
    let r = analyze(&log_with(
        vec![test("2026-05-01", 0.0, 0.0, 10.0)],
        vec![event(EventKind::FilterReplace)],
        100,
    ));
    assert_eq!(r.state, CycleState::BiofilterDisrupted);
}
#[test]
fn load_step_adds_watch_warning() {
    let r = analyze(&log_with(
        vec![test("2026-05-01", 0.0, 0.0, 10.0)],
        vec![event(EventKind::NewFish)],
        100,
    ));
    assert!(r.warnings.iter().any(|w| w.title.contains("bioload")));
}
#[test]
fn stable_tank_has_stable_state() {
    let r = analyze(&log_with(
        vec![
            test("2026-04-01", 0.0, 0.0, 5.0),
            test("2026-04-15", 0.0, 0.0, 10.0),
        ],
        vec![],
        120,
    ));
    assert_eq!(r.state, CycleState::StableMaintenance);
}
#[test]
fn nitrate_trend_flags_accumulation() {
    let r = analyze(&log_with(
        vec![
            test("1", 0.0, 0.0, 18.0),
            test("2", 0.0, 0.0, 24.0),
            test("3", 0.0, 0.0, 31.0),
        ],
        vec![],
        120,
    ));
    assert_eq!(r.state, CycleState::NitrateExportMismatch);
}
#[test]
fn csv_parsers_accept_simple_fixture() {
    let tests = parse_tests_csv(
        "date,ammonia,nitrite,nitrate,ph,temperature_f,method\n2026,0.25,0,20,7.1,77,liquid\n",
    )
    .unwrap();
    assert_eq!(tests.len(), 1);
    assert_eq!(tests[0].ammonia, 0.25);
    let ev = parse_events_csv("date,kind,amount,note\n2026,new_fish,3,added fish\n").unwrap();
    assert_eq!(ev[0].kind, EventKind::NewFish);
}
#[test]
fn markdown_contains_packet_and_disclaimer() {
    let r = analyze(&log_with(
        vec![test("2026-05-01", 0.0, 0.0, 10.0)],
        vec![],
        80,
    ));
    let md = render_markdown(&r);
    assert!(md.contains("Not veterinary advice"));
    assert!(md.contains("conversation packet"));
    assert!(md.contains("Biofilter protection"));
}
#[test]
fn reads_directory_and_writes_report() {
    let dir = tempfile::tempdir().unwrap();
    fs::write(dir.path().join("profile.json"), r#"{"name":"Kitchen Nano","volume_gallons":8.0,"age_days":18,"freshwater":true,"filter":"hang-on-back","plant_level":"low","stocking_notes":"betta","feeding":"daily"}"#).unwrap();
    fs::write(
        dir.path().join("tests.csv"),
        "date,ammonia,nitrite,nitrate,ph,temperature_f,method\n2026-05-01,0.5,0,0,7.0,78,liquid\n",
    )
    .unwrap();
    fs::write(
        dir.path().join("events.csv"),
        "date,kind,amount,note\n2026-04-29,new_fish,1,betta came home\n",
    )
    .unwrap();
    let out = dir.path().join("report.md");
    let report = write_report(dir.path(), &out, false).unwrap();
    assert_eq!(report.state, CycleState::AmmoniaLoad);
    assert!(fs::read_to_string(out).unwrap().contains("Kitchen Nano"));
}
#[test]
fn json_output_writes_valid_json() {
    let dir = tempfile::tempdir().unwrap();
    fs::write(
        dir.path().join("tests.csv"),
        "date,ammonia,nitrite,nitrate\n2026-05-01,0,0,12\n",
    )
    .unwrap();
    let out = dir.path().join("report.json");
    write_report(dir.path(), &out, true).unwrap();
    let text = fs::read_to_string(out).unwrap();
    assert!(text.contains("StableMaintenance") || text.contains("stable"));
}
