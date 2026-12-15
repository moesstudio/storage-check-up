use chrono::Utc;

use crate::identity::mask_serial;
use crate::models::{DriveSummary, LogEvent, ReportFormat, SmartAttribute};

pub struct ReportInput<'a> {
    pub drives: &'a [DriveSummary],
    pub attributes_by_drive: &'a [(String, Vec<SmartAttribute>)],
    pub logs: &'a [LogEvent],
    pub format: ReportFormat,
    pub mask_serials: bool,
}

pub fn render_report(input: &ReportInput<'_>) -> String {
    let generated_at = Utc::now().to_rfc3339();
    match input.format {
        ReportFormat::Json => render_json(input, &generated_at),
        ReportFormat::Csv => render_csv(input),
        ReportFormat::Txt => render_txt(input, &generated_at),
        ReportFormat::Html => render_html(input, &generated_at),
    }
}

fn display_serial(serial: &str, mask: bool) -> String {
    if mask {
        mask_serial(serial)
    } else if serial.trim().is_empty() {
        "Unavailable".to_string()
    } else {
        serial.to_string()
    }
}

fn render_json(input: &ReportInput<'_>, generated_at: &str) -> String {
    let drives: Vec<DriveSummary> = input
        .drives
        .iter()
        .cloned()
        .map(|mut d| {
            d.serial = display_serial(&d.serial, input.mask_serials);
            d
        })
        .collect();

    let payload = serde_json::json!({
        "generator": "Storage Check Up",
        "generated_at": generated_at,
        "serials_masked": input.mask_serials,
        "drives": drives,
        "attributes": input.attributes_by_drive.iter().map(|(id, attrs)| {
            serde_json::json!({ "drive_id": id, "items": attrs })
        }).collect::<Vec<_>>(),
        "logs": input.logs,
    });
    serde_json::to_string_pretty(&payload).unwrap_or_else(|_| "{}".to_string())
}

fn render_csv(input: &ReportInput<'_>) -> String {
    let mut lines = vec![
        "drive_id,node,model,serial,interface,capacity_bytes,health_pct,performance_pct,temp_c,status_text".to_string(),
    ];
    for d in input.drives {
        let serial = display_serial(&d.serial, input.mask_serials);
        let status = d.status_text.replace('"', "\"\"");
        let model = d.model.replace('"', "\"\"");
        lines.push(format!(
            "\"{}\",\"{}\",\"{}\",\"{}\",{},{},{},{},{},\"{}\"",
            d.id,
            d.node_name,
            model,
            serial,
            d.interface.as_str(),
            d.capacity_bytes,
            d.health_pct.map(|v| v.to_string()).unwrap_or_default(),
            d.performance_pct.map(|v| v.to_string()).unwrap_or_default(),
            d.temp_current_c
                .map(|t| format!("{:.1}", t))
                .unwrap_or_default(),
            status
        ));
    }
    lines.join("\n")
}

fn render_txt(input: &ReportInput<'_>, generated_at: &str) -> String {
    let mut out = String::new();
    out.push_str("============================================================\n");
    out.push_str("Storage Check Up — Diagnostic Report\n");
    out.push_str(&format!("Generated: {}\n", generated_at));
    out.push_str(&format!(
        "Serial Redaction: {}\n",
        if input.mask_serials { "Enabled" } else { "Disabled" }
    ));
    out.push_str("============================================================\n\n");

    for d in input.drives {
        let gb = d.capacity_bytes as f64 / 1_000_000_000.0;
        out.push_str(&format!("Drive: {} ({})\n", d.model, d.device_path));
        out.push_str(&format!("  Node:        {}\n", d.node_name));
        out.push_str(&format!(
            "  Serial:      {}\n",
            display_serial(&d.serial, input.mask_serials)
        ));
        out.push_str(&format!("  Interface:   {}\n", d.interface.as_str()));
        out.push_str(&format!("  Capacity:    {:.1} GB\n", gb));
        out.push_str(&format!(
            "  Health:      {}\n",
            d.health_pct
                .map(|v| format!("{}%", v))
                .unwrap_or_else(|| "Unknown".to_string())
        ));
        out.push_str(&format!(
            "  Temperature: {}\n",
            d.temp_current_c
                .map(|t| format!("{:.1} °C", t))
                .unwrap_or_else(|| "Unavailable".to_string())
        ));
        out.push_str(&format!("  Diagnosis:   {}\n\n", d.status_text));
    }
    out
}

fn render_html(input: &ReportInput<'_>, generated_at: &str) -> String {
    let mut rows = String::new();
    for d in input.drives {
        let serial = html_escape(&display_serial(&d.serial, input.mask_serials));
        let health = d
            .health_pct
            .map(|v| format!("{}%", v))
            .unwrap_or_else(|| "Unknown".to_string());
        let temp = d
            .temp_current_c
            .map(|t| format!("{:.1} °C", t))
            .unwrap_or_else(|| "—".to_string());
        rows.push_str(&format!(
            "<tr><td>{}</td><td><code>{}</code></td><td>{}</td><td>{}</td><td>{}</td><td>{}</td></tr>\n",
            html_escape(&d.model),
            serial,
            d.interface.as_str(),
            health,
            temp,
            html_escape(&d.status_text)
        ));
    }

    format!(
        "<!doctype html>
<html lang=\"en\">
<head>
<meta charset=\"utf-8\" />
<title>Storage Check Up — Diagnostic Report</title>
<style>
body {{ font-family: Inter, system-ui, sans-serif; background: #0B0F14; color: #F3F6FA; padding: 32px; }}
h1 {{ color: #10B981; margin-bottom: 4px; }}
.meta {{ color: #9FB0C3; font-size: 13px; margin-bottom: 24px; }}
table {{ width: 100%; border-collapse: collapse; background: #131A22; border-radius: 10px; overflow: hidden; }}
th, td {{ text-align: left; padding: 12px 14px; border-bottom: 1px solid #2A3646; font-size: 13px; }}
th {{ background: #1B2430; color: #9FB0C3; font-weight: 600; }}
code {{ font-family: 'JetBrains Mono', monospace; color: #38BDF8; }}
</style>
</head>
<body>
<h1>Storage Check Up — Diagnostic Report</h1>
<p class=\"meta\">Generated {} &bull; Serial redaction: {}</p>
<table>
<thead><tr><th>Drive</th><th>Serial</th><th>Bus</th><th>Health</th><th>Temp</th><th>Diagnosis</th></tr></thead>
<tbody>
{}
</tbody>
</table>
</body>
</html>",
        html_escape(generated_at),
        if input.mask_serials { "Enabled" } else { "Disabled" },
        rows
    )
}

fn html_escape(input: &str) -> String {
    input
        .replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}
