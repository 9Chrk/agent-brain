//! Convertisseurs intégrés. Chacun est pur : octets → texte.

use crate::*;
use std::io::Read;

fn utf8(bytes: &[u8]) -> String {
    let b = bytes.strip_prefix(b"\xEF\xBB\xBF").unwrap_or(bytes);
    String::from_utf8_lossy(b).into_owned()
}

fn first_heading(text: &str) -> Option<String> {
    let body = vk_strip_frontmatter(text);
    body.lines().find_map(|l| l.strip_prefix("# ").map(|t| t.trim().to_string())).filter(|t| !t.is_empty())
}

fn vk_strip_frontmatter(text: &str) -> &str {
    if let Some(rest) = text.strip_prefix("---\n") {
        if let Some(end) = rest.find("\n---") {
            return rest[end + 4..].trim_start_matches(['\n', '\r']);
        }
    }
    text
}

// ------------------------------------------------------------------ md / txt

pub struct PlainText;
impl Converter for PlainText {
    fn id(&self) -> &'static str {
        "text"
    }
    fn accepts(&self, k: FileKind) -> bool {
        matches!(k, FileKind::Markdown | FileKind::Text)
    }
    fn convert(&self, name: &str, bytes: &[u8]) -> VkResult<Converted> {
        let text = utf8(bytes);
        let title = first_heading(&text).unwrap_or_else(|| title_from_name(name));
        Ok(Converted::Docs(vec![Doc { title, text, meta: vec![] }]))
    }
}

// ------------------------------------------------------------------ pdf

pub struct PdfConverter;
impl Converter for PdfConverter {
    fn id(&self) -> &'static str {
        "pdf"
    }
    fn accepts(&self, k: FileKind) -> bool {
        k == FileKind::Pdf
    }
    fn convert(&self, name: &str, bytes: &[u8]) -> VkResult<Converted> {
        // pdf-extract peut paniquer sur des PDF malformés : on isole.
        let owned = bytes.to_vec();
        let res = std::panic::catch_unwind(move || pdf_extract::extract_text_from_mem(&owned));
        let text = match res {
            Ok(Ok(t)) => t,
            Ok(Err(e)) => return Err(VkError::Other(format!("{name} : PDF illisible ({e})"))),
            Err(_) => return Err(VkError::Other(format!("{name} : PDF malformé"))),
        };
        let text = text.lines().map(str::trim_end).collect::<Vec<_>>().join("\n");
        if text.trim().is_empty() {
            // PDF scanné : OCR possible si tesseract est installé.
            return Ok(Converted::NeedsTool("ocr".into()));
        }
        Ok(Converted::Docs(vec![Doc { title: title_from_name(name), text, meta: vec![("format".into(), "pdf".into())] }]))
    }
}

// ------------------------------------------------------------------ docx / odt

pub struct OfficeConverter;

fn read_zip_entry(bytes: &[u8], entry: &str) -> VkResult<String> {
    let mut z = zip::ZipArchive::new(std::io::Cursor::new(bytes)).map_err(|e| VkError::Other(format!("zip: {e}")))?;
    let f = z.by_name(entry).map_err(|e| VkError::Other(format!("{entry}: {e}")))?;
    if f.size() > MAX_UNZIPPED {
        return Err(VkError::Other(format!("{entry} : trop gros une fois décompressé")));
    }
    let mut s = String::new();
    // Limite dure même si l'en-tête ment sur la taille (bombe de décompression).
    f.take(MAX_UNZIPPED + 1).read_to_string(&mut s).map_err(|e| VkError::Other(e.to_string()))?;
    if s.len() as u64 > MAX_UNZIPPED {
        return Err(VkError::Other(format!("{entry} : bombe de décompression ?")));
    }
    Ok(s)
}

/// Extrait le texte d'un XML Office : paragraphes → lignes, tabulations, sauts.
fn office_xml_to_text(xml: &str, para_tags: &[&str], text_tags: &[&str]) -> VkResult<String> {
    use quick_xml::events::Event;
    let mut r = quick_xml::Reader::from_str(xml);
    r.config_mut().trim_text(false);
    let mut out = String::new();
    let mut in_text = 0usize;
    loop {
        match r.read_event() {
            Ok(Event::Start(e)) => {
                let n = e.local_name();
                let n: &str = n.as_ref();
                if text_tags.contains(&n) {
                    in_text += 1;
                }
            }
            Ok(Event::End(e)) => {
                let n = e.local_name();
                let n: &str = n.as_ref();
                if text_tags.contains(&n) {
                    in_text = in_text.saturating_sub(1);
                }
                if para_tags.contains(&n) {
                    out.push('\n');
                }
            }
            Ok(Event::Empty(e)) => match e.local_name().as_ref() {
                "tab" => out.push('\t'),
                "br" | "line-break" => out.push('\n'),
                _ => {}
            },
            Ok(Event::Text(t)) if in_text > 0 => {
                out.push_str(&t.into_inner());
            }
            // Entités : seules les 5 prédéfinies et les références numériques sont
            // résolues ; une entité déclarée (DTD, potentiellement externe) est ignorée.
            Ok(Event::GeneralRef(r)) if in_text > 0 => {
                if let Ok(Some(c)) = r.resolve_char_ref() {
                    out.push(c);
                } else {
                    let name = r.into_inner();
                    match name.as_ref() {
                        "amp" => out.push('&'),
                        "lt" => out.push('<'),
                        "gt" => out.push('>'),
                        "quot" => out.push('"'),
                        "apos" => out.push('\''),
                        _ => {}
                    }
                }
            }
            Ok(Event::Eof) => break,
            Err(e) => return Err(VkError::Other(format!("XML: {e}"))),
            _ => {}
        }
    }
    Ok(out)
}

impl Converter for OfficeConverter {
    fn id(&self) -> &'static str {
        "office"
    }
    fn accepts(&self, k: FileKind) -> bool {
        matches!(k, FileKind::Docx | FileKind::Odt)
    }
    fn convert(&self, name: &str, bytes: &[u8]) -> VkResult<Converted> {
        let text = if ext(name) == "odt" {
            let xml = read_zip_entry(bytes, "content.xml")?;
            office_xml_to_text(&xml, &["p", "h"], &["p", "h", "span"])?
        } else {
            let xml = read_zip_entry(bytes, "word/document.xml")?;
            office_xml_to_text(&xml, &["p"], &["t"])?
        };
        Ok(Converted::Docs(vec![Doc { title: title_from_name(name), text, meta: vec![("format".into(), ext(name))] }]))
    }
}

// ------------------------------------------------------------------ html

pub struct HtmlConverter;
impl Converter for HtmlConverter {
    fn id(&self) -> &'static str {
        "html"
    }
    fn accepts(&self, k: FileKind) -> bool {
        k == FileKind::Html
    }
    fn convert(&self, name: &str, bytes: &[u8]) -> VkResult<Converted> {
        let html = utf8(bytes);
        let title = regex::Regex::new(r"(?is)<title[^>]*>(.*?)</title>")
            .ok()
            .and_then(|r| r.captures(&html).map(|c| c[1].trim().to_string()))
            .filter(|t| !t.is_empty())
            .unwrap_or_else(|| title_from_name(name));
        // Retire scripts/styles avant conversion ; html2text ne fait aucune requête réseau
        // et les images distantes deviennent du texte (jamais téléchargées).
        let cleaned =
            regex::Regex::new(r"(?is)<(script|style|noscript|iframe|object|embed)[^>]*>.*?</(script|style|noscript|iframe|object|embed)>")
                .map(|r| r.replace_all(&html, "").into_owned())
                .unwrap_or(html);
        let text = html2text::from_read(cleaned.as_bytes(), 100);
        Ok(Converted::Docs(vec![Doc { title, text, meta: vec![("format".into(), "html".into())] }]))
    }
}

// ------------------------------------------------------------------ csv / json

pub struct CsvConverter;
impl Converter for CsvConverter {
    fn id(&self) -> &'static str {
        "csv"
    }
    fn accepts(&self, k: FileKind) -> bool {
        k == FileKind::Csv
    }
    fn convert(&self, name: &str, bytes: &[u8]) -> VkResult<Converted> {
        let delim = if ext(name) == "tsv" { b'\t' } else { b',' };
        let mut rdr = csv::ReaderBuilder::new().delimiter(delim).flexible(true).has_headers(false).from_reader(bytes);
        let mut lines = vec![];
        for (i, rec) in rdr.records().take(2000).enumerate() {
            let rec = rec.map_err(|e| VkError::Other(format!("csv: {e}")))?;
            let cells: Vec<String> = rec.iter().map(|c| c.replace('|', "\\|").replace('\n', " ")).collect();
            lines.push(format!("| {} |", cells.join(" | ")));
            if i == 0 {
                lines.push(format!("|{}|", vec!["---"; cells.len().max(1)].join("|")));
            }
        }
        Ok(Converted::Docs(vec![Doc { title: title_from_name(name), text: lines.join("\n"), meta: vec![("format".into(), "csv".into())] }]))
    }
}

pub struct JsonConverter;
impl Converter for JsonConverter {
    fn id(&self) -> &'static str {
        "json"
    }
    fn accepts(&self, k: FileKind) -> bool {
        k == FileKind::Json
    }
    fn convert(&self, name: &str, bytes: &[u8]) -> VkResult<Converted> {
        let v: serde_json::Value = serde_json::from_slice(bytes).map_err(|e| VkError::Other(format!("json: {e}")))?;
        // Un export ChatGPT renommé est reconnu à sa structure.
        if looks_like_chat_export(&v) {
            return ChatExportConverter.convert(name, bytes);
        }
        let pretty = serde_json::to_string_pretty(&v).unwrap_or_default();
        Ok(Converted::Docs(vec![Doc { title: title_from_name(name), text: format!("```json\n{pretty}\n```"), meta: vec![] }]))
    }
}

// ------------------------------------------------------------------ export ChatGPT / Claude

fn looks_like_chat_export(v: &serde_json::Value) -> bool {
    v.as_array().and_then(|a| a.first()).map(|c| c.get("mapping").is_some() || c.get("chat_messages").is_some()).unwrap_or(false)
}

/// Port de `kb/importers/chatgpt.py` : une note par conversation.
/// Formats : ChatGPT (`mapping`) et Claude (`chat_messages`).
pub struct ChatExportConverter;
impl Converter for ChatExportConverter {
    fn id(&self) -> &'static str {
        "chat-export"
    }
    fn accepts(&self, k: FileKind) -> bool {
        k == FileKind::ChatExport
    }
    fn convert(&self, _name: &str, bytes: &[u8]) -> VkResult<Converted> {
        let v: serde_json::Value = serde_json::from_slice(bytes).map_err(|e| VkError::Other(format!("export: {e}")))?;
        let arr = v.as_array().ok_or_else(|| VkError::Other("export : tableau attendu".into()))?;
        let mut docs = vec![];
        for conv in arr.iter().take(1000) {
            let title = conv.get("title").or_else(|| conv.get("name")).and_then(|t| t.as_str()).unwrap_or("Conversation").to_string();
            let mut turns: Vec<(f64, String, String)> = vec![];
            if let Some(map) = conv.get("mapping").and_then(|m| m.as_object()) {
                for node in map.values() {
                    let Some(msg) = node.get("message") else { continue };
                    let role = msg.pointer("/author/role").and_then(|r| r.as_str()).unwrap_or("");
                    if role != "user" && role != "assistant" {
                        continue;
                    }
                    let parts = msg.pointer("/content/parts").and_then(|p| p.as_array());
                    let text: String =
                        parts.map(|ps| ps.iter().filter_map(|p| p.as_str()).collect::<Vec<_>>().join("\n")).unwrap_or_default();
                    if text.trim().is_empty() {
                        continue;
                    }
                    let t = msg.get("create_time").and_then(|x| x.as_f64()).unwrap_or(0.0);
                    turns.push((t, role.to_string(), text));
                }
            } else if let Some(msgs) = conv.get("chat_messages").and_then(|m| m.as_array()) {
                for (i, m) in msgs.iter().enumerate() {
                    let role = match m.get("sender").and_then(|s| s.as_str()) {
                        Some("human") => "user",
                        Some("assistant") => "assistant",
                        _ => continue,
                    };
                    let text = m.get("text").and_then(|t| t.as_str()).unwrap_or("").to_string();
                    if !text.trim().is_empty() {
                        turns.push((i as f64, role.into(), text));
                    }
                }
            }
            if turns.is_empty() {
                continue;
            }
            turns.sort_by(|a, b| a.0.partial_cmp(&b.0).unwrap_or(std::cmp::Ordering::Equal));
            let text = turns
                .iter()
                .map(|(_, r, t)| format!("**{}** : {}", if r == "user" { "Moi" } else { "IA" }, t.trim()))
                .collect::<Vec<_>>()
                .join("\n\n");
            docs.push(Doc { title, text, meta: vec![("format".into(), "chat-export".into())] });
        }
        Ok(Converted::Docs(docs))
    }
}

// ------------------------------------------------------------------ images / audio

pub struct MediaConverter;
impl Converter for MediaConverter {
    fn id(&self) -> &'static str {
        "media"
    }
    fn accepts(&self, k: FileKind) -> bool {
        matches!(k, FileKind::Image | FileKind::Audio)
    }
    fn convert(&self, name: &str, bytes: &[u8]) -> VkResult<Converted> {
        Ok(Converted::NeedsTool(if detect(name, bytes) == FileKind::Image { "ocr".into() } else { "transcribe".into() }))
    }
}
