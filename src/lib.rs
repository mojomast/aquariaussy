use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::fs;
use std::io::{self, Write};
use std::path::Path;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TankProfile {
    pub name: String,
    pub volume_gallons: f64,
    pub age_days: u32,
    pub freshwater: bool,
    pub filter: String,
    pub plant_level: PlantLevel,
    pub stocking_notes: String,
    pub feeding: String,
}

impl Default for TankProfile {
    fn default() -> Self {
        Self {
            name: "Unnamed aquarium".to_string(),
            volume_gallons: 10.0,
            age_days: 0,
            freshwater: true,
            filter: "unknown".to_string(),
            plant_level: PlantLevel::Low,
            stocking_notes: String::new(),
            feeding: String::new(),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum PlantLevel {
    None,
    Low,
    Medium,
    High,
}

impl PlantLevel {
    pub fn nitrate_uptake_factor(self) -> f64 {
        match self {
            PlantLevel::None => 0.0,
            PlantLevel::Low => 0.05,
            PlantLevel::Medium => 0.12,
            PlantLevel::High => 0.22,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WaterTest {
    pub date: String,
    pub ammonia: f64,
    pub nitrite: f64,
    pub nitrate: f64,
    pub ph: Option<f64>,
    pub temperature_f: Option<f64>,
    pub method: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum EventKind {
    WaterChange,
    FilterRinse,
    FilterReplace,
    NewFish,
    FishDeath,
    Medication,
    PowerOutage,
    DeepClean,
    Overfeeding,
    FeedingChange,
    CloudyWater,
    Note,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TankEvent {
    pub date: String,
    pub kind: EventKind,
    pub amount: Option<f64>,
    pub note: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum Severity {
    Info,
    Watch,
    Warning,
    Critical,
}

impl Severity {
    pub fn as_str(self) -> &'static str {
        match self {
            Severity::Info => "info",
            Severity::Watch => "watch",
            Severity::Warning => "warning",
            Severity::Critical => "critical",
        }
    }
    pub fn from_str(s: &str) -> Option<Self> {
        match s.to_ascii_lowercase().as_str() {
            "info" => Some(Severity::Info),
            "watch" => Some(Severity::Watch),
            "warning" => Some(Severity::Warning),
            "critical" => Some(Severity::Critical),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum CycleState {
    InsufficientData,
    Uncycled,
    AmmoniaLoad,
    NitriteConversion,
    NitrateExportMismatch,
    BiofilterDisrupted,
    StableMaintenance,
}

impl CycleState {
    pub fn label(&self) -> &'static str {
        match self {
            CycleState::InsufficientData => "insufficient data",
            CycleState::Uncycled => "uncycled or not yet producing nitrate",
            CycleState::AmmoniaLoad => "ammonia-load pressure",
            CycleState::NitriteConversion => "nitrite-conversion bottleneck",
            CycleState::NitrateExportMismatch => "nitrate-export mismatch",
            CycleState::BiofilterDisrupted => "possible biofilter disruption",
            CycleState::StableMaintenance => "stable maintenance trend",
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WarningCard {
    pub severity: Severity,
    pub title: String,
    pub explanation: String,
    pub action: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DilutionEstimate {
    pub fraction_changed: f64,
    pub ammonia_after: f64,
    pub nitrite_after: f64,
    pub nitrate_after: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AnalysisReport {
    pub profile: TankProfile,
    pub state: CycleState,
    pub confidence: f64,
    pub latest_test: Option<WaterTest>,
    pub warnings: Vec<WarningCard>,
    pub dilution_25_percent: Option<DilutionEstimate>,
    pub store_packet: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TankLog {
    pub profile: TankProfile,
    pub tests: Vec<WaterTest>,
    pub events: Vec<TankEvent>,
}

pub fn estimate_dilution(test: &WaterTest, fraction_changed: f64) -> DilutionEstimate {
    let retained = (1.0 - fraction_changed).clamp(0.0, 1.0);
    DilutionEstimate {
        fraction_changed,
        ammonia_after: round2(test.ammonia * retained),
        nitrite_after: round2(test.nitrite * retained),
        nitrate_after: round2(test.nitrate * retained),
    }
}

pub fn analyze(log: &TankLog) -> AnalysisReport {
    let mut tests = log.tests.clone();
    tests.sort_by(|a, b| a.date.cmp(&b.date));
    let latest = tests.last().cloned();
    let mut warnings = Vec::new();
    let recent_disruption = has_recent_disruption(&log.events);
    let recent_load_step = has_recent_load_step(&log.events);
    let state = classify_state(&log.profile, &tests, recent_disruption);

    if let Some(t) = &latest {
        if t.ammonia >= 1.0 || t.nitrite >= 1.0 {
            warnings.push(card(Severity::Critical, "Dangerous nitrogen reading", "Ammonia or nitrite is high enough that a beginner should stop guessing and seek experienced aquarium help.", "Do not replace all media. Confirm with a reliable test kit and contact an aquarium professional or aquatic veterinarian if animals show distress."));
        } else if t.ammonia > 0.0 || t.nitrite > 0.0 {
            warnings.push(card(Severity::Warning, "Conversion capacity is not keeping up", "Detectable ammonia or nitrite means waste input is outrunning microbial conversion somewhere in the cycle.", "Feed lightly, observe animals, preserve biofilter media, and re-test soon."));
        }
        if t.nitrate >= 40.0 {
            warnings.push(card(Severity::Warning, "Nitrate export mismatch", "Nitrate is accumulating, which usually means water changes and plant uptake are not exporting nitrogen as fast as it enters.", "Plan conservative water changes and review feeding/stocking load."));
        } else if t.nitrate == 0.0 && log.profile.age_days < 45 {
            warnings.push(card(Severity::Watch, "Clear water is not proof of a cycled tank", "A young tank with zero nitrate may simply not have built the bacteria needed to convert ammonia through nitrite to nitrate.", "Keep logging tests; avoid adding many animals at once."));
        }
    } else {
        warnings.push(card(Severity::Watch, "No water tests found", "Aquaria needs at least one ammonia/nitrite/nitrate reading to classify the nitrogen cycle.", "Add a tests.csv or tests.json file with recent readings."));
    }
    if recent_disruption {
        warnings.push(card(Severity::Warning, "Recent biofilter disruption", "Filter replacement, deep cleaning, medication, or power loss can reduce nitrifying bacteria even when water looks clear.", "Preserve old media when possible and treat the next readings as a mini-cycle watch."));
    }
    if recent_load_step {
        warnings.push(card(Severity::Watch, "Recent bioload step", "New animals, feeding increases, deaths, or overfeeding change the daily ammonia input.", "Expect lag before bacteria catch up; test more often for several days."));
    }
    warnings.sort_by(|a, b| b.severity.cmp(&a.severity));
    let confidence = confidence_score(&log.profile, &tests, &log.events);
    let dilution_25_percent = latest.as_ref().map(|t| estimate_dilution(t, 0.25));
    let store_packet = build_packet(&log.profile, &tests, &log.events, state.clone());
    AnalysisReport {
        profile: log.profile.clone(),
        state,
        confidence,
        latest_test: latest,
        warnings,
        dilution_25_percent,
        store_packet,
    }
}

fn classify_state(
    profile: &TankProfile,
    tests: &[WaterTest],
    recent_disruption: bool,
) -> CycleState {
    if tests.is_empty() {
        return CycleState::InsufficientData;
    }
    if recent_disruption {
        return CycleState::BiofilterDisrupted;
    }
    let latest = tests.last().unwrap();
    if profile.age_days < 21
        && latest.nitrate <= 1.0
        && latest.ammonia <= 0.0
        && latest.nitrite <= 0.0
    {
        return CycleState::Uncycled;
    }
    if latest.ammonia >= 0.25 {
        return CycleState::AmmoniaLoad;
    }
    if latest.nitrite >= 0.25 {
        return CycleState::NitriteConversion;
    }
    if latest.nitrate >= 30.0 || nitrate_trending_up(tests) {
        return CycleState::NitrateExportMismatch;
    }
    CycleState::StableMaintenance
}

fn nitrate_trending_up(tests: &[WaterTest]) -> bool {
    if tests.len() < 3 {
        return false;
    }
    let n = tests.len();
    tests[n - 1].nitrate > tests[n - 2].nitrate
        && tests[n - 2].nitrate > tests[n - 3].nitrate
        && tests[n - 1].nitrate >= 20.0
}

fn has_recent_disruption(events: &[TankEvent]) -> bool {
    events.iter().rev().take(5).any(|e| {
        matches!(
            e.kind,
            EventKind::FilterReplace
                | EventKind::DeepClean
                | EventKind::Medication
                | EventKind::PowerOutage
        )
    })
}

fn has_recent_load_step(events: &[TankEvent]) -> bool {
    events.iter().rev().take(5).any(|e| {
        matches!(
            e.kind,
            EventKind::NewFish
                | EventKind::Overfeeding
                | EventKind::FeedingChange
                | EventKind::FishDeath
        )
    })
}

fn confidence_score(profile: &TankProfile, tests: &[WaterTest], events: &[TankEvent]) -> f64 {
    let mut score: f64 = 0.30;
    if profile.volume_gallons > 0.0 {
        score += 0.10;
    }
    score += (tests.len() as f64 * 0.08).min(0.32);
    if tests
        .iter()
        .any(|t| t.method.as_deref().unwrap_or("") == "liquid")
    {
        score += 0.10;
    }
    if !events.is_empty() {
        score += 0.10;
    }
    round2(score.min(0.95))
}

fn card(severity: Severity, title: &str, explanation: &str, action: &str) -> WarningCard {
    WarningCard {
        severity,
        title: title.to_string(),
        explanation: explanation.to_string(),
        action: action.to_string(),
    }
}

fn build_packet(
    profile: &TankProfile,
    tests: &[WaterTest],
    events: &[TankEvent],
    state: CycleState,
) -> Vec<String> {
    let mut lines = vec![
        format!(
            "Tank: {} ({:.1} gal, {} days old, filter: {})",
            profile.name, profile.volume_gallons, profile.age_days, profile.filter
        ),
        format!("Current cycle state: {}", state.label()),
        format!("Stocking: {}", blank(&profile.stocking_notes)),
        format!("Feeding: {}", blank(&profile.feeding)),
    ];
    if let Some(t) = tests.last() {
        lines.push(format!(
            "Latest test {}: ammonia {:.2} ppm, nitrite {:.2} ppm, nitrate {:.1} ppm",
            t.date, t.ammonia, t.nitrite, t.nitrate
        ));
    }
    if let Some(e) = events.last() {
        lines.push(format!(
            "Latest event {}: {:?} {}",
            e.date,
            e.kind,
            e.note.clone().unwrap_or_default()
        ));
    }
    lines.push("Questions: Is this a cycling, load, export, or disruption problem? Which media should be preserved? When should readings be repeated?".to_string());
    lines
}

fn blank(s: &str) -> &str {
    if s.trim().is_empty() {
        "not recorded"
    } else {
        s
    }
}
fn round2(x: f64) -> f64 {
    (x * 100.0).round() / 100.0
}

pub fn read_tank_log(path: impl AsRef<Path>) -> io::Result<TankLog> {
    let path = path.as_ref();
    if path.is_file() {
        let text = fs::read_to_string(path)?;
        return serde_json::from_str(&text)
            .map_err(|e| io::Error::new(io::ErrorKind::InvalidData, e));
    }
    let profile = read_profile(path)?;
    let tests = read_tests(path)?;
    let events = read_events(path)?;
    Ok(TankLog {
        profile,
        tests,
        events,
    })
}

fn read_profile(dir: &Path) -> io::Result<TankProfile> {
    let p = dir.join("profile.json");
    if !p.exists() {
        return Ok(TankProfile::default());
    }
    serde_json::from_str(&fs::read_to_string(p)?)
        .map_err(|e| io::Error::new(io::ErrorKind::InvalidData, e))
}

fn read_tests(dir: &Path) -> io::Result<Vec<WaterTest>> {
    let json = dir.join("tests.json");
    if json.exists() {
        return serde_json::from_str(&fs::read_to_string(json)?)
            .map_err(|e| io::Error::new(io::ErrorKind::InvalidData, e));
    }
    let csv = dir.join("tests.csv");
    if !csv.exists() {
        return Ok(Vec::new());
    }
    parse_tests_csv(&fs::read_to_string(csv)?)
}

fn read_events(dir: &Path) -> io::Result<Vec<TankEvent>> {
    let json = dir.join("events.json");
    if json.exists() {
        return serde_json::from_str(&fs::read_to_string(json)?)
            .map_err(|e| io::Error::new(io::ErrorKind::InvalidData, e));
    }
    let csv = dir.join("events.csv");
    if !csv.exists() {
        return Ok(Vec::new());
    }
    parse_events_csv(&fs::read_to_string(csv)?)
}

pub fn parse_tests_csv(text: &str) -> io::Result<Vec<WaterTest>> {
    let mut out = Vec::new();
    let mut lines = text.lines().filter(|l| !l.trim().is_empty());
    let header = lines.next().unwrap_or("");
    let cols = index(header);
    for line in lines {
        let vals = split_csv(line);
        let get = |name: &str| {
            cols.get(name)
                .and_then(|&i| vals.get(i))
                .map(|s| s.trim())
                .unwrap_or("")
        };
        out.push(WaterTest {
            date: get("date").to_string(),
            ammonia: parse_f(get("ammonia")),
            nitrite: parse_f(get("nitrite")),
            nitrate: parse_f(get("nitrate")),
            ph: parse_opt(get("ph")),
            temperature_f: parse_opt(get("temperature_f")),
            method: nonempty(get("method")),
        });
    }
    Ok(out)
}

pub fn parse_events_csv(text: &str) -> io::Result<Vec<TankEvent>> {
    let mut out = Vec::new();
    let mut lines = text.lines().filter(|l| !l.trim().is_empty());
    let header = lines.next().unwrap_or("");
    let cols = index(header);
    for line in lines {
        let vals = split_csv(line);
        let get = |name: &str| {
            cols.get(name)
                .and_then(|&i| vals.get(i))
                .map(|s| s.trim())
                .unwrap_or("")
        };
        out.push(TankEvent {
            date: get("date").to_string(),
            kind: parse_event_kind(get("kind")),
            amount: parse_opt(get("amount")),
            note: nonempty(get("note")),
        });
    }
    Ok(out)
}

fn index(header: &str) -> HashMap<String, usize> {
    header
        .split(',')
        .enumerate()
        .map(|(i, h)| (h.trim().to_ascii_lowercase(), i))
        .collect()
}
fn split_csv(line: &str) -> Vec<String> {
    line.split(',')
        .map(|s| s.trim().trim_matches('"').to_string())
        .collect()
}
fn parse_f(s: &str) -> f64 {
    s.parse().unwrap_or(0.0)
}
fn parse_opt(s: &str) -> Option<f64> {
    if s.is_empty() {
        None
    } else {
        s.parse().ok()
    }
}
fn nonempty(s: &str) -> Option<String> {
    if s.trim().is_empty() {
        None
    } else {
        Some(s.trim().to_string())
    }
}
fn parse_event_kind(s: &str) -> EventKind {
    match s.to_ascii_lowercase().replace('-', "_").as_str() {
        "water_change" => EventKind::WaterChange,
        "filter_rinse" => EventKind::FilterRinse,
        "filter_replace" => EventKind::FilterReplace,
        "new_fish" => EventKind::NewFish,
        "fish_death" => EventKind::FishDeath,
        "medication" => EventKind::Medication,
        "power_outage" => EventKind::PowerOutage,
        "deep_clean" => EventKind::DeepClean,
        "overfeeding" => EventKind::Overfeeding,
        "feeding_change" => EventKind::FeedingChange,
        "cloudy_water" => EventKind::CloudyWater,
        _ => EventKind::Note,
    }
}

pub fn render_markdown(report: &AnalysisReport) -> String {
    let mut s = String::new();
    s.push_str(&format!(
        "# AQUARIA Nitrogen-Cycle Report: {}\n\n",
        report.profile.name
    ));
    s.push_str("> Educational household aquarium planning report. Not veterinary advice; seek experienced help for animal distress, deaths, or repeated dangerous readings.\n\n");
    s.push_str(&format!("**Cycle state:** {}  \n", report.state.label()));
    s.push_str(&format!(
        "**Confidence:** {:.0}%  \n",
        report.confidence * 100.0
    ));
    s.push_str(&format!(
        "**Tank:** {:.1} gallons, {} days old, plants: {:?}, filter: {}\n\n",
        report.profile.volume_gallons,
        report.profile.age_days,
        report.profile.plant_level,
        report.profile.filter
    ));
    if let Some(t) = &report.latest_test {
        s.push_str("## Latest water test\n\n");
        s.push_str(
            "| Date | Ammonia | Nitrite | Nitrate | pH | Temp |\n|---|---:|---:|---:|---:|---:|\n",
        );
        s.push_str(&format!(
            "| {} | {:.2} ppm | {:.2} ppm | {:.1} ppm | {} | {} |\n\n",
            t.date,
            t.ammonia,
            t.nitrite,
            t.nitrate,
            opt(t.ph),
            opt(t.temperature_f)
        ));
    }
    if let Some(d) = &report.dilution_25_percent {
        s.push_str("## 25% water-change dilution estimate\n\n");
        s.push_str(&format!("A 25% change mathematically lowers dissolved readings to about ammonia **{:.2}**, nitrite **{:.2}**, nitrate **{:.1}** ppm, before ongoing waste production.\n\n", d.ammonia_after, d.nitrite_after, d.nitrate_after));
    }
    s.push_str("## Warnings and next actions\n\n");
    if report.warnings.is_empty() {
        s.push_str("- No major nitrogen-cycle warnings found. Keep logging consistently.\n");
    }
    for w in &report.warnings {
        s.push_str(&format!(
            "- **{} — {}:** {} Action: {}\n",
            w.severity.as_str(),
            w.title,
            w.explanation,
            w.action
        ));
    }
    s.push_str("\n## Aquarium-store / vet conversation packet\n\n");
    for line in &report.store_packet {
        s.push_str(&format!("- {}\n", line));
    }
    s.push_str("\n## Biofilter protection checklist\n\n- Do not replace all filter media at once.\n- Rinse reusable media in dechlorinated/tank water, not untreated tap water.\n- Treat new fish, overfeeding, medication, power outages, and deep cleans as load or disruption events.\n- Remember: clear water can still contain ammonia or nitrite.\n");
    s
}

fn opt(x: Option<f64>) -> String {
    x.map(|v| format!("{:.1}", v))
        .unwrap_or_else(|| "—".to_string())
}

pub fn write_report(
    input: impl AsRef<Path>,
    output: impl AsRef<Path>,
    json: bool,
) -> io::Result<AnalysisReport> {
    let log = read_tank_log(input)?;
    let report = analyze(&log);
    let mut f = fs::File::create(output)?;
    if json {
        write!(f, "{}", serde_json::to_string_pretty(&report).unwrap())?;
    } else {
        write!(f, "{}", render_markdown(&report))?;
    }
    Ok(report)
}

pub fn highest_severity(report: &AnalysisReport) -> Severity {
    report
        .warnings
        .iter()
        .map(|w| w.severity)
        .max()
        .unwrap_or(Severity::Info)
}
