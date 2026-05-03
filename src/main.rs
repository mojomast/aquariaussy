use aquaria::{highest_severity, write_report, Severity};
use std::env;
use std::process;

fn main() {
    let mut input = ".aquaria".to_string();
    let mut output = "AQUARIA-REPORT.md".to_string();
    let mut json = false;
    let mut print = false;
    let mut fail_on: Option<Severity> = None;
    let mut args = env::args().skip(1);
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--input" | "-i" => input = args.next().unwrap_or_else(|| die("--input needs a path")),
            "--output" | "-o" => {
                output = args.next().unwrap_or_else(|| die("--output needs a path"))
            }
            "--format" => {
                let v = args
                    .next()
                    .unwrap_or_else(|| die("--format needs markdown or json"));
                json = v == "json";
            }
            "--json" => json = true,
            "--print" => print = true,
            "--fail-on" => {
                let v = args
                    .next()
                    .unwrap_or_else(|| die("--fail-on needs severity"));
                fail_on = Severity::from_str(&v);
                if fail_on.is_none() {
                    die("--fail-on must be info, watch, warning, or critical");
                }
            }
            "--help" | "-h" => {
                help();
                return;
            }
            other => die(&format!("unknown argument: {}", other)),
        }
    }
    match write_report(&input, &output, json) {
        Ok(report) => {
            if print {
                println!(
                    "{}",
                    if json {
                        serde_json::to_string_pretty(&report).unwrap()
                    } else {
                        aquaria::render_markdown(&report)
                    }
                );
            }
            eprintln!(
                "Aquaria report written to {} (state: {}, highest: {})",
                output,
                report.state.label(),
                highest_severity(&report).as_str()
            );
            if let Some(threshold) = fail_on {
                if highest_severity(&report) >= threshold {
                    process::exit(2);
                }
            }
        }
        Err(e) => {
            eprintln!("Aquaria failed: {}", e);
            process::exit(1);
        }
    }
}

fn die(msg: &str) -> ! {
    eprintln!("{}\n", msg);
    help();
    process::exit(1);
}
fn help() {
    println!("Aquaria — aquarium nitrogen-cycle report generator\n\nUSAGE:\n  aquaria --input <dir-or-json> --output <report.md> [--format markdown|json] [--fail-on warning] [--print]\n\nInput directory files: profile.json, tests.csv or tests.json, events.csv or events.json.");
}
