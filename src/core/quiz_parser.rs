//! Pure-Rust parser turning Moodle `mod_quiz` question HTML into native interactive controls
//! (single-choice radio, multi-choice checkboxes, true/false, short answer, numerical, essay,
//! and matching dropdowns) plus review feedback extraction.

use std::collections::HashMap;

use scraper::{Html, Selector};

use crate::core::html::{decode_moodle_text, html_to_plain_text};

#[derive(Debug, Clone)]
pub struct QuizRadioOption {
    pub value: String,
    pub label: String,
}

#[derive(Debug, Clone)]
pub struct QuizCheckboxOption {
    pub field_name: String,
    pub value: String,
    pub label: String,
    pub initial_checked: bool,
}

#[derive(Debug, Clone)]
pub struct QuizMatchRow {
    pub prompt: String,
    pub field_name: String,
    pub options: Vec<(String, String)>,
    pub initial_value: String,
}

#[derive(Debug, Clone)]
pub enum QuizInputKind {
    SingleChoice {
        field_name: String,
        options: Vec<QuizRadioOption>,
        initial_value: Option<String>,
    },
    MultiChoice {
        options: Vec<QuizCheckboxOption>,
    },
    TextInput {
        field_name: String,
        initial_value: String,
        multiline: bool,
    },
    Matching {
        rows: Vec<QuizMatchRow>,
    },
    /// Description/information item with no graded input required.
    InfoOnly,
    /// Interactive question type (e.g. drag-and-drop canvas) best completed in browser.
    Unsupported(String),
}

#[derive(Debug, Clone)]
pub struct ParsedQuizQuestion {
    pub prompt: String,
    pub input: QuizInputKind,
    /// Hidden fields required by Moodle's question engine (e.g. `q12:1_:sequencecheck`).
    pub hidden_fields: Vec<(String, String)>,
    /// Extracted grading/review feedback when viewing a completed attempt.
    pub feedback: Vec<String>,
}

/// Parses a Moodle question HTML payload from `mod_quiz_get_attempt_data` or `mod_quiz_get_attempt_review`.
pub fn parse_quiz_question_html(html: &str, question_type: &str) -> ParsedQuizQuestion {
    let doc = Html::parse_fragment(html);

    let prompt = extract_prompt(&doc);
    let hidden_fields = extract_hidden_fields(&doc);
    let feedback = extract_feedback(&doc);
    let labels = extract_label_map(&doc);

    let input = if question_type == "description" {
        QuizInputKind::InfoOnly
    } else if let Some(kind) = try_parse_matching(&doc) {
        kind
    } else if let Some(kind) = try_parse_radios(&doc, &labels) {
        kind
    } else if let Some(kind) = try_parse_checkboxes(&doc, &labels) {
        kind
    } else if let Some(kind) = try_parse_text_or_textarea(&doc) {
        kind
    } else {
        QuizInputKind::Unsupported(format!(
            "Question type \"{}\" uses custom web controls. Use \"Open in Browser\" to answer it.",
            if question_type.is_empty() {
                "interactive"
            } else {
                question_type
            }
        ))
    };

    ParsedQuizQuestion {
        prompt,
        input,
        hidden_fields,
        feedback,
    }
}

/// Builds the `(name, value)` payload expected by `mod_quiz_process_attempt` for a single parsed
/// question given the user's current in-memory answers.
pub fn collect_question_submission_data(
    parsed: &ParsedQuizQuestion,
    answers: &HashMap<String, String>,
    checked_boxes: &HashMap<String, bool>,
) -> Vec<(String, String)> {
    let mut out: Vec<(String, String)> = Vec::new();
    let mut seen_names: std::collections::HashSet<String> = std::collections::HashSet::new();

    match &parsed.input {
        QuizInputKind::SingleChoice {
            field_name,
            initial_value,
            ..
        } => {
            if let Some(val) = answers.get(field_name).or(initial_value.as_ref()) {
                seen_names.insert(field_name.clone());
                out.push((field_name.clone(), val.clone()));
            }
        }
        QuizInputKind::MultiChoice { options } => {
            for opt in options {
                let checked = checked_boxes
                    .get(&opt.field_name)
                    .copied()
                    .unwrap_or(opt.initial_checked);
                seen_names.insert(opt.field_name.clone());
                out.push((
                    opt.field_name.clone(),
                    if checked {
                        opt.value.clone()
                    } else {
                        "0".to_string()
                    },
                ));
            }
        }
        QuizInputKind::TextInput {
            field_name,
            initial_value,
            ..
        } => {
            let val = answers
                .get(field_name)
                .cloned()
                .unwrap_or_else(|| initial_value.clone());
            seen_names.insert(field_name.clone());
            out.push((field_name.clone(), val));
        }
        QuizInputKind::Matching { rows } => {
            for row in rows {
                let val = answers
                    .get(&row.field_name)
                    .cloned()
                    .unwrap_or_else(|| row.initial_value.clone());
                seen_names.insert(row.field_name.clone());
                out.push((row.field_name.clone(), val));
            }
        }
        QuizInputKind::InfoOnly | QuizInputKind::Unsupported(_) => {}
    }

    // Preserve required hidden fields (sequencecheck, answerformat, etc.) without duplicating
    // checkbox fallback `0` inputs already emitted above.
    for (name, val) in &parsed.hidden_fields {
        if !seen_names.contains(name) {
            out.push((name.clone(), val.clone()));
        }
    }

    out
}

fn extract_prompt(doc: &Html) -> String {
    if let Ok(sel) = Selector::parse(".qtext") {
        let parts: Vec<String> = doc
            .select(&sel)
            .map(|el| html_to_plain_text(&el.inner_html()))
            .filter(|t| !t.trim().is_empty())
            .collect();
        if !parts.is_empty() {
            return parts.join("\n\n");
        }
    }
    if let Ok(sel) = Selector::parse(".formulation") {
        if let Some(el) = doc.select(&sel).next() {
            return html_to_plain_text(&el.inner_html());
        }
    }
    String::new()
}

fn extract_hidden_fields(doc: &Html) -> Vec<(String, String)> {
    let mut fields = Vec::new();
    let Ok(sel) = Selector::parse("input[type=\"hidden\"]") else {
        return fields;
    };
    for el in doc.select(&sel) {
        let Some(name) = el.value().attr("name") else {
            continue;
        };
        if name.is_empty() || name.ends_with(":flagged") {
            continue;
        }
        let val = el.value().attr("value").unwrap_or("").to_string();
        fields.push((name.to_string(), val));
    }
    fields
}

fn extract_feedback(doc: &Html) -> Vec<String> {
    let mut out = Vec::new();
    for selector_str in [
        ".specificfeedback",
        ".generalfeedback",
        ".rightanswer",
        ".numpartscorrect",
    ] {
        let Ok(sel) = Selector::parse(selector_str) else {
            continue;
        };
        for el in doc.select(&sel) {
            let txt = html_to_plain_text(&el.inner_html());
            let clean = txt.trim();
            if !clean.is_empty() && !out.iter().any(|existing| existing == clean) {
                out.push(clean.to_string());
            }
        }
    }
    out
}

fn extract_label_map(doc: &Html) -> HashMap<String, String> {
    let mut map = HashMap::new();
    if let Ok(sel) = Selector::parse("label[for]") {
        for el in doc.select(&sel) {
            if let Some(for_id) = el.value().attr("for") {
                let text = decode_moodle_text(&el.inner_html());
                if !text.is_empty() {
                    map.insert(for_id.to_string(), text);
                }
            }
        }
    }
    // Moodle 4.x multichoice often wraps option text in `<div data-region="answer-label" id="..._label">`
    if let Ok(sel) = Selector::parse("[data-region=\"answer-label\"]") {
        for el in doc.select(&sel) {
            if let Some(id) = el.value().attr("id") {
                let text = decode_moodle_text(&el.inner_html());
                if !text.is_empty() {
                    map.insert(id.to_string(), text);
                }
            }
        }
    }
    map
}

fn resolve_input_label(el: &scraper::ElementRef<'_>, labels: &HashMap<String, String>) -> String {
    if let Some(labelledby) = el.value().attr("aria-labelledby") {
        for id in labelledby.split_whitespace() {
            if let Some(text) = labels.get(id) {
                return text.clone();
            }
        }
    }
    if let Some(id) = el.value().attr("id") {
        if let Some(text) = labels.get(id) {
            return text.clone();
        }
        let suffixed = format!("{id}_label");
        if let Some(text) = labels.get(&suffixed) {
            return text.clone();
        }
    }
    // Fallback: inspect parent element text (e.g. `<div class="r0"><input .../> Choice A</div>`)
    if let Some(parent) = el.parent() {
        if let Some(parent_el) = scraper::ElementRef::wrap(parent) {
            let txt = decode_moodle_text(&parent_el.inner_html());
            if !txt.is_empty() {
                return txt;
            }
        }
    }
    el.value().attr("value").unwrap_or("Option").to_string()
}

fn try_parse_radios(doc: &Html, labels: &HashMap<String, String>) -> Option<QuizInputKind> {
    let sel = Selector::parse("input[type=\"radio\"]").ok()?;
    let mut field_name: Option<String> = None;
    let mut options = Vec::new();
    let mut initial_value = None;

    for el in doc.select(&sel) {
        let Some(name) = el.value().attr("name") else {
            continue;
        };
        let value = el.value().attr("value").unwrap_or("").to_string();
        // Skip Moodle's hidden "-1" clear-choice radio
        if value == "-1" || name.ends_with("clearchoice") {
            continue;
        }
        if field_name.is_none() {
            field_name = Some(name.to_string());
        }
        if el.value().attr("checked").is_some() {
            initial_value = Some(value.clone());
        }
        let label = resolve_input_label(&el, labels);
        options.push(QuizRadioOption { value, label });
    }

    if options.is_empty() {
        return None;
    }

    Some(QuizInputKind::SingleChoice {
        field_name: field_name?,
        options,
        initial_value,
    })
}

fn try_parse_checkboxes(doc: &Html, labels: &HashMap<String, String>) -> Option<QuizInputKind> {
    let sel = Selector::parse("input[type=\"checkbox\"]").ok()?;
    let mut options = Vec::new();

    for el in doc.select(&sel) {
        let Some(name) = el.value().attr("name") else {
            continue;
        };
        if name.ends_with(":flagged") {
            continue;
        }
        let value = el.value().attr("value").unwrap_or("1").to_string();
        let initial_checked = el.value().attr("checked").is_some();
        let label = resolve_input_label(&el, labels);
        options.push(QuizCheckboxOption {
            field_name: name.to_string(),
            value,
            label,
            initial_checked,
        });
    }

    if options.is_empty() {
        return None;
    }

    Some(QuizInputKind::MultiChoice { options })
}

fn try_parse_text_or_textarea(doc: &Html) -> Option<QuizInputKind> {
    if let Ok(sel) = Selector::parse("textarea[name]") {
        if let Some(el) = doc.select(&sel).next() {
            if let Some(name) = el.value().attr("name") {
                let initial_value = decode_moodle_text(&el.inner_html());
                return Some(QuizInputKind::TextInput {
                    field_name: name.to_string(),
                    initial_value,
                    multiline: true,
                });
            }
        }
    }

    if let Ok(sel) = Selector::parse("input[type=\"text\"][name], input[type=\"number\"][name]") {
        if let Some(el) = doc.select(&sel).next() {
            if let Some(name) = el.value().attr("name") {
                let initial_value = el.value().attr("value").unwrap_or("").to_string();
                return Some(QuizInputKind::TextInput {
                    field_name: name.to_string(),
                    initial_value,
                    multiline: false,
                });
            }
        }
    }

    None
}

fn try_parse_matching(doc: &Html) -> Option<QuizInputKind> {
    let tr_sel = Selector::parse("table.answer tr").ok()?;
    let text_sel = Selector::parse("td.text").ok()?;
    let select_sel = Selector::parse("select[name]").ok()?;
    let opt_sel = Selector::parse("option").ok()?;

    let mut rows = Vec::new();
    for tr in doc.select(&tr_sel) {
        let Some(select_el) = tr.select(&select_sel).next() else {
            continue;
        };
        let Some(field_name) = select_el.value().attr("name") else {
            continue;
        };
        let prompt = tr
            .select(&text_sel)
            .next()
            .map(|td| decode_moodle_text(&td.inner_html()))
            .unwrap_or_default();

        let mut options = Vec::new();
        let mut initial_value = String::new();
        for opt in select_el.select(&opt_sel) {
            let val = opt.value().attr("value").unwrap_or("").to_string();
            let lbl = decode_moodle_text(&opt.inner_html());
            if opt.value().attr("selected").is_some() {
                initial_value = val.clone();
            }
            options.push((val, lbl));
        }
        if initial_value.is_empty() {
            if let Some((first_val, _)) = options.first() {
                initial_value = first_val.clone();
            }
        }
        rows.push(QuizMatchRow {
            prompt,
            field_name: field_name.to_string(),
            options,
            initial_value,
        });
    }

    if rows.is_empty() {
        None
    } else {
        Some(QuizInputKind::Matching { rows })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_parse_multichoice_radio_and_hidden_fields() {
        let html = r#"
        <div class="formulation">
            <input type="hidden" name="q42:1_:sequencecheck" value="2" />
            <div class="qtext"><p>What is 2 + 2?</p></div>
            <div class="answer">
                <div class="r0">
                    <input type="radio" name="q42:1_answer" value="0" id="q42_1_0" aria-labelledby="q42_1_0_label" />
                    <div data-region="answer-label" id="q42_1_0_label"><span class="answernumber">a. </span>3</div>
                </div>
                <div class="r1">
                    <input type="radio" name="q42:1_answer" value="1" id="q42_1_1" aria-labelledby="q42_1_1_label" checked="checked" />
                    <div data-region="answer-label" id="q42_1_1_label"><span class="answernumber">b. </span>4</div>
                </div>
            </div>
            <div class="rightanswer">The correct answer is: 4</div>
        </div>
        "#;

        let parsed = parse_quiz_question_html(html, "multichoice");
        assert_eq!(parsed.prompt, "What is 2 + 2?");
        assert_eq!(
            parsed.hidden_fields,
            vec![("q42:1_:sequencecheck".to_string(), "2".to_string())]
        );
        assert_eq!(parsed.feedback, vec!["The correct answer is: 4"]);

        match &parsed.input {
            QuizInputKind::SingleChoice {
                field_name,
                options,
                initial_value,
            } => {
                assert_eq!(field_name, "q42:1_answer");
                assert_eq!(options.len(), 2);
                assert_eq!(options[0].label, "a. 3");
                assert_eq!(options[1].label, "b. 4");
                assert_eq!(initial_value.as_deref(), Some("1"));
            }
            other => panic!("Expected SingleChoice, got {other:?}"),
        }

        let payload = collect_question_submission_data(&parsed, &HashMap::new(), &HashMap::new());
        assert!(payload.contains(&("q42:1_answer".to_string(), "1".to_string())));
        assert!(payload.contains(&("q42:1_:sequencecheck".to_string(), "2".to_string())));
    }

    #[test]
    fn test_parse_shortanswer_and_matching() {
        let short_html = r#"
        <div class="formulation">
            <input type="hidden" name="q10:2_:sequencecheck" value="1" />
            <div class="qtext">Capital of Slovakia?</div>
            <input type="text" name="q10:2_answer" value="Bratislava" />
        </div>
        "#;
        let parsed = parse_quiz_question_html(short_html, "shortanswer");
        match parsed.input {
            QuizInputKind::TextInput {
                field_name,
                initial_value,
                multiline,
            } => {
                assert_eq!(field_name, "q10:2_answer");
                assert_eq!(initial_value, "Bratislava");
                assert!(!multiline);
            }
            other => panic!("Expected TextInput, got {other:?}"),
        }

        let match_html = r#"
        <div class="formulation">
            <div class="qtext">Match languages</div>
            <table class="answer">
                <tr>
                    <td class="text">Rust</td>
                    <td>
                        <select name="q10:3_sub0">
                            <option value="0">Choose...</option>
                            <option value="1" selected="selected">Systems</option>
                            <option value="2">Spreadsheet</option>
                        </select>
                    </td>
                </tr>
            </table>
        </div>
        "#;
        let parsed_match = parse_quiz_question_html(match_html, "match");
        match parsed_match.input {
            QuizInputKind::Matching { rows } => {
                assert_eq!(rows.len(), 1);
                assert_eq!(rows[0].prompt, "Rust");
                assert_eq!(rows[0].initial_value, "1");
                assert_eq!(rows[0].options.len(), 3);
            }
            other => panic!("Expected Matching, got {other:?}"),
        }
    }
}
