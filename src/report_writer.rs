// Import the report types - Purpose: What is written
use crate::verification::Report;

// Define a function called report_writer_clean with a text - Purpose: Text from a file must not steer the terminal
pub fn report_writer_clean(text: &str) -> String {
    // Replace control characters - Purpose: One visible mark each
    text.chars().map(|character| if character.is_control() { '?' } else { character }).collect()
}

// Define a function called report_writer_json with a report - Purpose: The machine form
pub fn report_writer_json(report: &Report) -> String {
    // Write indented JSON with a final line end - Purpose: Numbers and text only, so it cannot fail
    serde_json::to_string_pretty(report).unwrap_or_default() + "\n"
}

// Define a function called report_writer_text with a report - Purpose: The human form
pub fn report_writer_text(report: &Report) -> String {
    // Start with the heading lines - Purpose: What was checked and how it ended
    let mut lines = vec![format!("{} {}", report.tool, report.tool_version), format!("claim: {}", report_writer_clean(&report.claim_location)), format!("tolerance_percent: {}", report.tolerance_percent), format!("status: {}", report.status)];
    // Loop block: missing fields - Purpose: One line each
    lines.extend(report.missing_required_fields.iter().map(|name| format!("missing required field: {name}")));
    // Loop block: for each check, one line - Purpose: With the numbers when they exist
    for check in &report.checks {
        // Conditional block: numbers exist - Purpose: Show them
        match (check.stated, check.computed) {
            // Arm for numbers - Purpose: Stated, computed and difference
            (Some(stated), Some(computed)) => lines.push(format!("{} {}: stated {stated} {}, computed {computed} {}{}", check.status, check.name, check.unit, check.unit, check.difference_percent.map(|value| format!(", difference {value:.2} percent")).unwrap_or_default())),
            // Arm for no numbers - Purpose: Show the detail
            _ => lines.push(format!("{} {}: {}", check.status, check.name, check.detail)),
        }
    }
    // Loop block: flags - Purpose: Warnings with their source
    lines.extend(report.flags.iter().map(|flag| format!("flag {}: {} intensity equals {} (source: {})", flag.name, flag.matched, report_writer_clean(&flag.label), report_writer_clean(&flag.source))));
    // Loop block: gaps - Purpose: What was not checked
    lines.extend(report.scope_gaps.iter().map(|gap| format!("scope gap: {gap}")));
    // Add the statement - Purpose: Consistency is not truth
    lines.push(report.statement.clone());
    // Join the lines - Purpose: With a final line end
    lines.join("\n") + "\n"
}
