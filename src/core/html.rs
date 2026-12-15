use scraper::{Html, Node};

/// Structured blocks extracted from Moodle HTML content so pure-Rust egui
/// can render course summaries, assignment briefs, forum posts, and notifications cleanly.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum HtmlBlock {
    Heading(String),
    Paragraph(String),
    Bullet(String),
    Link { label: String, href: String },
    Quote(String),
    CodeBlock { language: Option<String>, code: String },
    Table { headers: Vec<String>, rows: Vec<Vec<String>> },
    Image { src: String, alt: String },
}

/// Decodes HTML entities (`&nbsp;`, `&amp;`, `&quot;`, `&#39;`, etc.) and strips HTML tags,
/// normalizing non-breaking spaces (`\u{00a0}`) into regular spaces for clean single-line UI text.
/// Use this for Moodle fields like `gradeformatted`, `percentageformatted`, `itemname`, course names, etc.
pub fn decode_moodle_text(raw: &str) -> String {
    if raw.is_empty() {
        return String::new();
    }
    let text = if raw.contains('<') || raw.contains('&') {
        let fragment = Html::parse_fragment(raw);
        let mut out = String::new();
        collect_plain_text(fragment.root_element(), &mut out);
        out
    } else {
        raw.to_string()
    };

    // Replace NBSP (\u{00a0}), narrow NBSP (\u{202f}), and zero-width space with normal spaces/empty
    let normalized = text
        .replace('\u{00a0}', " ")
        .replace('\u{202f}', " ")
        .replace('\u{200b}', "");

    normalized.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// Converts HTML into readable multi-line plain text (e.g. for OS toast notifications or previews).
pub fn html_to_plain_text(html: &str) -> String {
    if !html.contains('<') && !html.contains('&') {
        return html
            .replace('\u{00a0}', " ")
            .trim()
            .to_string();
    }
    let fragment = Html::parse_fragment(html);
    let mut out = String::new();
    collect_plain_text(fragment.root_element(), &mut out);
    collapse_whitespace(&out)
}

fn collect_plain_text(node: scraper::ElementRef<'_>, out: &mut String) {
    for child in node.children() {
        match child.value() {
            Node::Text(t) => {
                out.push_str(t);
            }
            Node::Element(el) => {
                let name = el.name();
                if matches!(name, "script" | "style") {
                    continue;
                }
                if matches!(name, "br" | "p" | "div" | "li" | "tr" | "h1" | "h2" | "h3" | "h4") {
                    if !out.ends_with('\n') && !out.is_empty() {
                        out.push('\n');
                    }
                }
                if name == "li" {
                    out.push_str("• ");
                }
                if let Some(el_ref) = scraper::ElementRef::wrap(child) {
                    collect_plain_text(el_ref, out);
                }
                if matches!(name, "p" | "div" | "li" | "h1" | "h2" | "h3" | "h4")
                    && !out.ends_with('\n')
                {
                    out.push('\n');
                }
            }
            _ => {}
        }
    }
}

fn collapse_whitespace(input: &str) -> String {
    let cleaned_nbsp = input
        .replace('\u{00a0}', " ")
        .replace('\u{202f}', " ")
        .replace('\u{200b}', "");
    let mut lines = Vec::new();
    for line in cleaned_nbsp.lines() {
        let cleaned = line.split_whitespace().collect::<Vec<_>>().join(" ");
        if !cleaned.is_empty() {
            lines.push(cleaned);
        }
    }
    lines.join("\n")
}

/// Parses Moodle HTML into display blocks (headings, paragraphs, bullets, links, quotes).
pub fn parse_html_blocks(html: &str) -> Vec<HtmlBlock> {
    if html.trim().is_empty() {
        return Vec::new();
    }
    if !html.contains('<') && !html.contains('&') {
        return html
            .lines()
            .map(|l| l.replace('\u{00a0}', " "))
            .map(|l| l.trim().to_string())
            .filter(|l| !l.is_empty())
            .map(HtmlBlock::Paragraph)
            .collect();
    }

    let doc = Html::parse_fragment(html);
    let mut blocks = Vec::new();
    walk_blocks(doc.root_element(), &mut blocks);

    if blocks.is_empty() {
        let plain = html_to_plain_text(html);
        if !plain.is_empty() {
            blocks.push(HtmlBlock::Paragraph(plain));
        }
    }
    blocks
}

fn walk_blocks(el: scraper::ElementRef<'_>, out: &mut Vec<HtmlBlock>) {
    for child in el.children() {
        match child.value() {
            Node::Text(t) => {
                let s = t
                    .replace('\u{00a0}', " ")
                    .split_whitespace()
                    .collect::<Vec<_>>()
                    .join(" ");
                if !s.is_empty() {
                    out.push(HtmlBlock::Paragraph(s));
                }
            }
            Node::Element(elem) => {
                let Some(child_ref) = scraper::ElementRef::wrap(child) else {
                    continue;
                };
                match elem.name() {
                    "script" | "style" => continue,
                    "h1" | "h2" | "h3" | "h4" | "h5" | "h6" => {
                        let text = inner_text(child_ref);
                        if !text.is_empty() {
                            out.push(HtmlBlock::Heading(text));
                        }
                    }
                    "li" => {
                        let text = inner_text(child_ref);
                        if !text.is_empty() {
                            out.push(HtmlBlock::Bullet(text));
                        }
                    }
                    "blockquote" => {
                        let text = inner_text(child_ref);
                        if !text.is_empty() {
                            out.push(HtmlBlock::Quote(text));
                        }
                    }
                    "pre" => {
                        let language = extract_code_language(child_ref);
                        let code = collect_code_text(child_ref);
                        if !code.is_empty() {
                            out.push(HtmlBlock::CodeBlock { language, code });
                        }
                    }
                    "table" => {
                        if let Some((headers, rows)) = parse_html_table(child_ref) {
                            out.push(HtmlBlock::Table { headers, rows });
                        }
                    }
                    "img" => {
                        if let Some(src) = elem.attr("src").map(str::trim).filter(|s| !s.is_empty())
                        {
                            let alt = elem
                                .attr("alt")
                                .map(decode_moodle_text)
                                .unwrap_or_default();
                            out.push(HtmlBlock::Image {
                                src: src.to_string(),
                                alt,
                            });
                        }
                    }
                    "a" => {
                        if let Some(href) = elem.attr("href") {
                            let label = inner_text(child_ref);
                            let label = if label.is_empty() {
                                href.to_string()
                            } else {
                                label
                            };
                            out.push(HtmlBlock::Link {
                                label,
                                href: href.to_string(),
                            });
                        }
                    }
                    "p" => {
                        let text = inner_text(child_ref);
                        if !text.is_empty() {
                            out.push(HtmlBlock::Paragraph(text));
                        }
                        if let Ok(sel) = scraper::Selector::parse("img[src]") {
                            for img_el in child_ref.select(&sel) {
                                if let Some(src) = img_el
                                    .value()
                                    .attr("src")
                                    .map(str::trim)
                                    .filter(|s| !s.is_empty())
                                {
                                    let alt = img_el
                                        .value()
                                        .attr("alt")
                                        .map(decode_moodle_text)
                                        .unwrap_or_default();
                                    out.push(HtmlBlock::Image {
                                        src: src.to_string(),
                                        alt,
                                    });
                                }
                            }
                        }
                        if let Ok(sel) = scraper::Selector::parse("a[href]") {
                            for link_el in child_ref.select(&sel) {
                                if let Some(href) = link_el.value().attr("href") {
                                    if href.starts_with("http://") || href.starts_with("https://") {
                                        let label = inner_text(link_el);
                                        out.push(HtmlBlock::Link {
                                            label: if label.is_empty() {
                                                href.to_string()
                                            } else {
                                                label
                                            },
                                            href: href.to_string(),
                                        });
                                    }
                                }
                            }
                        }
                    }
                    _ => walk_blocks(child_ref, out),
                }
            }
            _ => {}
        }
    }
}

fn inner_text(el: scraper::ElementRef<'_>) -> String {
    let mut raw = String::new();
    collect_plain_text(el, &mut raw);
    raw.replace('\u{00a0}', " ")
        .replace('\u{202f}', " ")
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
}

fn extract_code_language(pre_el: scraper::ElementRef<'_>) -> Option<String> {
    let mut classes = Vec::new();
    if let Some(c) = pre_el.value().attr("class") {
        classes.push(c);
    }
    if let Ok(sel) = scraper::Selector::parse("code") {
        if let Some(code_el) = pre_el.select(&sel).next() {
            if let Some(c) = code_el.value().attr("class") {
                classes.push(c);
            }
        }
    }
    for cls_list in classes {
        for tok in cls_list.split_whitespace() {
            if let Some(lang) = tok
                .strip_prefix("language-")
                .or_else(|| tok.strip_prefix("lang-"))
            {
                let clean = lang.trim();
                if !clean.is_empty() {
                    return Some(clean.to_string());
                }
            }
        }
    }
    None
}

fn collect_code_text(el: scraper::ElementRef<'_>) -> String {
    fn walk_raw(node: scraper::ElementRef<'_>, out: &mut String) {
        for child in node.children() {
            match child.value() {
                Node::Text(t) => out.push_str(t),
                Node::Element(elem) => {
                    if elem.name() == "br" {
                        out.push('\n');
                    } else if let Some(child_ref) = scraper::ElementRef::wrap(child) {
                        walk_raw(child_ref, out);
                    }
                }
                _ => {}
            }
        }
    }

    let mut raw = String::new();
    walk_raw(el, &mut raw);
    let normalized = raw
        .replace("\r\n", "\n")
        .replace('\r', "\n")
        .replace('\u{00a0}', " ");
    let trimmed = normalized.trim_matches('\n');
    trimmed.to_string()
}

fn parse_html_table(table_el: scraper::ElementRef<'_>) -> Option<(Vec<String>, Vec<Vec<String>>)> {
    let tr_sel = scraper::Selector::parse("tr").ok()?;
    let mut headers: Vec<String> = Vec::new();
    let mut rows: Vec<Vec<String>> = Vec::new();

    for tr in table_el.select(&tr_sel) {
        // Skip rows belonging to nested tables inside this table
        let mut ancestor = tr.parent();
        let mut inside_nested_table = false;
        while let Some(anc) = ancestor {
            if anc.id() == table_el.id() {
                break;
            }
            if let Some(el) = anc.value().as_element() {
                if el.name() == "table" {
                    inside_nested_table = true;
                    break;
                }
            }
            ancestor = anc.parent();
        }
        if inside_nested_table {
            continue;
        }

        let mut cells = Vec::new();
        let mut all_th = true;
        let mut has_cells = false;
        for child in tr.children() {
            let Some(cell_el) = scraper::ElementRef::wrap(child) else {
                continue;
            };
            let tag = cell_el.value().name();
            if tag == "th" || tag == "td" {
                has_cells = true;
                if tag != "th" {
                    all_th = false;
                }
                cells.push(inner_text(cell_el));
            }
        }
        if !has_cells || cells.iter().all(|c| c.is_empty()) {
            continue;
        }
        if headers.is_empty() && all_th {
            headers = cells;
        } else {
            rows.push(cells);
        }
    }

    if headers.is_empty() && rows.is_empty() {
        None
    } else {
        Some((headers, rows))
    }
}

/// Returns `true` if a filename or MIME type represents an image supported by the in-app lightbox.
pub fn is_previewable_image(filename: &str, mimetype: Option<&str>) -> bool {
    if let Some(mime) = mimetype {
        let m = mime.trim().to_ascii_lowercase();
        if matches!(
            m.as_str(),
            "image/png" | "image/jpeg" | "image/jpg" | "image/gif" | "image/webp"
        ) {
            return true;
        }
    }
    let clean = filename
        .split('?')
        .next()
        .unwrap_or(filename)
        .trim()
        .to_ascii_lowercase();
    matches!(
        clean.rsplit('.').next(),
        Some("png" | "jpg" | "jpeg" | "gif" | "webp")
    )
}

/// Extracts readable structured blocks from Moodle Mobile Ionic/Angular HTML templates
/// returned by `tool_mobile_get_content` (e.g., `mod_attendance` views).
pub fn parse_mobile_template_blocks(html: &str) -> Vec<HtmlBlock> {
    if html.trim().is_empty() {
        return Vec::new();
    }
    let doc = Html::parse_fragment(html);
    let mut blocks = Vec::new();
    walk_mobile_template(doc.root_element(), &mut blocks);
    blocks
}

fn strip_angular_expressions(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut rest = s;
    while let Some(start) = rest.find("{{") {
        out.push_str(&rest[..start]);
        if let Some(end) = rest[start + 2..].find("}}") {
            let expr = rest[start + 2..start + 2 + end].trim();
            if let Some(translated) = translate_moodle_mobile_expr(expr) {
                out.push_str(&translated);
            }
            rest = &rest[start + 2 + end + 2..];
        } else {
            rest = "";
            break;
        }
    }
    out.push_str(rest);
    decode_moodle_text(&out)
}

/// Maps common Moodle Mobile `{{ 'plugin.mod_attendance.<key>' | translate }}` strings
/// into clean human-readable labels.
fn translate_moodle_mobile_expr(expr: &str) -> Option<String> {
    if !expr.contains("translate") {
        return None;
    }
    let quote_start = expr.find('\'').or_else(|| expr.find('"'))?;
    let quote_char = expr.as_bytes()[quote_start] as char;
    let after = &expr[quote_start + 1..];
    let quote_end = after.find(quote_char)?;
    let full_key = &after[..quote_end];
    let key = full_key.rsplit('.').next().unwrap_or(full_key);

    let mapped = match key {
        "sessionscompleted" => "Taken sessions",
        "pointssessionscompleted" => "Points over taken sessions",
        "percentagesessionscompleted" => "Percentage over taken sessions",
        "sessionstotal" => "All sessions",
        "pointsallsessions" => "Points over all sessions",
        "percentageallsessions" => "Percentage over all sessions",
        "maxpossiblepoints" => "Maximum possible points",
        "maxpossiblepercentage" => "Maximum possible percentage",
        "submitattendance" => "Submit attendance",
        "attendancesuccess" => "Attendance has been successfully taken",
        "attendance_already_submitted" => "Attendance already submitted",
        "attendance_no_status" => "No valid status available",
        "closed" => "Session is closed",
        "subnetwrong" => "Attendance can only be recorded from approved locations",
        "preventsharederror" => "Self-recording is disabled for this session",
        "enterpassword" => "Enter session password",
        "incorrectpasswordshort" => "Incorrect password",
        "invalidstatus" => "Selected status is no longer available",
        _ => return Some(key.replace('_', " ")),
    };
    Some(mapped.to_string())
}

fn walk_mobile_template(el: scraper::ElementRef<'_>, out: &mut Vec<HtmlBlock>) {
    for child in el.children() {
        match child.value() {
            Node::Text(t) => {
                let cleaned = strip_angular_expressions(t);
                if !cleaned.is_empty() {
                    out.push(HtmlBlock::Paragraph(cleaned));
                }
            }
            Node::Element(elem) => {
                let Some(child_ref) = scraper::ElementRef::wrap(child) else {
                    continue;
                };
                match elem.name() {
                    "script" | "style" | "ion-icon" => continue,
                    "core-format-text" => {
                        if let Some(txt) = elem.attr("text") {
                            let cleaned = strip_angular_expressions(txt);
                            if !cleaned.is_empty() {
                                out.push(HtmlBlock::Paragraph(cleaned));
                            }
                        } else {
                            walk_mobile_template(child_ref, out);
                        }
                    }
                    "h1" | "h2" | "h3" | "h4" | "h5" | "h6" | "ion-card-title"
                    | "ion-list-header" => {
                        let cleaned = strip_angular_expressions(&inner_text(child_ref));
                        if !cleaned.is_empty() {
                            out.push(HtmlBlock::Heading(cleaned));
                        }
                    }
                    "tr" | "ion-row" => {
                        let mut cols = Vec::new();
                        for c in child_ref.children() {
                            if let Some(cel) = scraper::ElementRef::wrap(c) {
                                let txt = strip_angular_expressions(&inner_text(cel));
                                if !txt.is_empty() {
                                    cols.push(txt);
                                }
                            }
                        }
                        if !cols.is_empty() {
                            out.push(HtmlBlock::Bullet(cols.join("  ·  ")));
                        }
                    }
                    "ion-item" => {
                        // Recurse if it wraps a grid/rows (like mod_attendance summary), otherwise extract text
                        let has_grid = child_ref
                            .select(&scraper::Selector::parse("ion-grid, ion-row, h2, h3").unwrap())
                            .next()
                            .is_some();
                        if has_grid {
                            walk_mobile_template(child_ref, out);
                        } else {
                            let cleaned = strip_angular_expressions(&inner_text(child_ref));
                            if !cleaned.is_empty() {
                                out.push(HtmlBlock::Paragraph(cleaned));
                            }
                        }
                    }
                    "a" => {
                        if let Some(href) = elem.attr("href") {
                            let label = strip_angular_expressions(&inner_text(child_ref));
                            if href.starts_with("http://") || href.starts_with("https://") {
                                out.push(HtmlBlock::Link {
                                    label: if label.is_empty() {
                                        href.to_string()
                                    } else {
                                        label
                                    },
                                    href: href.to_string(),
                                });
                            }
                        }
                    }
                    _ => walk_mobile_template(child_ref, out),
                }
            }
            _ => {}
        }
    }
}

/// Converts raw Moodle API status tokens (e.g. `notgraded`, `inprogress`, `readyforreview`)
/// into clean, properly spaced human-readable labels.
pub fn format_moodle_status(raw: &str) -> String {
    let cleaned = decode_moodle_text(raw);
    let key = cleaned.trim().to_ascii_lowercase();
    match key.as_str() {
        "notgraded" => "Not graded".to_string(),
        "graded" => "Graded".to_string(),
        "gradedfollowupsubmit" => "Graded (follow-up submitted)".to_string(),
        "notmarked" => "Not marked".to_string(),
        "inmarking" => "In marking".to_string(),
        "readyforreview" => "Ready for review".to_string(),
        "inreview" => "In review".to_string(),
        "readyforrelease" => "Ready for release".to_string(),
        "released" => "Released".to_string(),
        "submitted" => "Submitted".to_string(),
        "draft" => "Draft".to_string(),
        "new" => "No submission".to_string(),
        "reopened" => "Reopened".to_string(),
        "inprogress" => "In progress".to_string(),
        "finished" => "Finished".to_string(),
        "overdue" => "Overdue".to_string(),
        "abandoned" => "Abandoned".to_string(),
        "" => String::new(),
        _ => {
            let spaced = cleaned.replace(['_', '-'], " ");
            let mut chars = spaced.chars();
            match chars.next() {
                Some(first) => first.to_uppercase().collect::<String>() + chars.as_str(),
                None => String::new(),
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_format_moodle_status() {
        assert_eq!(format_moodle_status("notgraded"), "Not graded");
        assert_eq!(format_moodle_status("graded"), "Graded");
        assert_eq!(format_moodle_status("inprogress"), "In progress");
        assert_eq!(format_moodle_status("submitted"), "Submitted");
        assert_eq!(format_moodle_status("new"), "No submission");
    }

    #[test]
    fn test_html_to_plain_text() {
        let html = "<p>Hello <b>VŠEM</b>!</p><ul><li>Assignment 1</li><li>Quiz 2</li></ul>";
        let plain = html_to_plain_text(html);
        assert!(plain.contains("Hello VŠEM!"));
        assert!(plain.contains("• Assignment 1"));
    }

    #[test]
    fn test_decode_moodle_nbsp_and_entities() {
        assert_eq!(decode_moodle_text("85.00 %&nbsp;"), "85.00 %");
        assert_eq!(decode_moodle_text("10&nbsp;/&nbsp;10"), "10 / 10");
        assert_eq!(
            decode_moodle_text("<span class=\"grade\">92,50&nbsp;%</span>"),
            "92,50 %"
        );
        assert_eq!(decode_moodle_text("Q&amp;A &ndash; Final"), "Q&A – Final");
    }

    #[test]
    fn test_parse_attendance_mobile_template() {
        let html = r#"
            <div class="attendance_mobile_view_page">
              <ion-item><ion-label><ion-grid>
                <ion-row>
                  <ion-col size="9">{{ 'plugin.mod_attendance.sessionscompleted' | translate }}</ion-col>
                  <ion-col size="2">5</ion-col>
                </ion-row>
                <ion-row>
                  <ion-col size="9">{{ 'plugin.mod_attendance.percentagesessionscompleted' | translate }}</ion-col>
                  <ion-col size="2">100.0%</ion-col>
                </ion-row>
              </ion-grid></ion-label></ion-item>
            </div>
        "#;
        let blocks = parse_mobile_template_blocks(html);
        assert_eq!(blocks.len(), 2);
        match &blocks[0] {
            HtmlBlock::Bullet(t) => assert_eq!(t, "Taken sessions  ·  5"),
            other => panic!("Unexpected block: {:?}", other),
        }
        match &blocks[1] {
            HtmlBlock::Bullet(t) => assert_eq!(t, "Percentage over taken sessions  ·  100.0%"),
            other => panic!("Unexpected block: {:?}", other),
        }
    }

    #[test]
    fn test_parse_rich_html_table_code_and_image() {
        let html = r#"
            <h3>Complexity Summary</h3>
            <table>
              <thead><tr><th>Algorithm</th><th>Time</th></tr></thead>
              <tbody>
                <tr><td>Dijkstra (Binary Heap)</td><td>O((V + E) log V)</td></tr>
                <tr><td>Bellman-Ford</td><td>O(V * E)</td></tr>
              </tbody>
            </table>
            <pre><code class="language-rust">fn relax(d: &amp;mut [u64], u: usize, v: usize, w: u64) {
    if d[u] + w &lt; d[v] {
        d[v] = d[u] + w;
    }
}</code></pre>
            <p>See graph diagram below: <img src="https://moodle.example.edu/pluginfile.php/12/graph.png" alt="Shortest path diagram" /></p>
        "#;
        let blocks = parse_html_blocks(html);
        assert!(matches!(&blocks[0], HtmlBlock::Heading(h) if h == "Complexity Summary"));
        assert!(matches!(
            &blocks[1],
            HtmlBlock::Table { headers, rows }
            if headers == &vec!["Algorithm".to_string(), "Time".to_string()]
                && rows.len() == 2
                && rows[0][0] == "Dijkstra (Binary Heap)"
        ));
        assert!(matches!(
            &blocks[2],
            HtmlBlock::CodeBlock { language, code }
            if language.as_deref() == Some("rust")
                && code.contains("fn relax(d: &mut [u64]")
                && code.contains("\n    if d[u] + w < d[v] {")
        ));
        assert!(blocks.iter().any(|b| matches!(
            b,
            HtmlBlock::Image { src, alt }
            if src.ends_with("/graph.png") && alt == "Shortest path diagram"
        )));
    }

    #[test]
    fn test_is_previewable_image() {
        assert!(is_previewable_image("diagram.PNG", None));
        assert!(is_previewable_image("photo.jpeg?forcedownload=1", None));
        assert!(is_previewable_image("blob", Some("image/webp")));
        assert!(!is_previewable_image("syllabus.pdf", Some("application/pdf")));
        assert!(!is_previewable_image("archive.zip", None));
    }
}
