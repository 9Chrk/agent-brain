//! Convertisseurs intégrés. Chacun est pur : octets → texte.

use crate::*;
use std::io::{Read, Seek};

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

fn decode_utf16(bytes: &[u8], read_unit: fn([u8; 2]) -> u16) -> Option<String> {
    let (pairs, remainder) = bytes.as_chunks::<2>();
    if !remainder.is_empty() {
        return None;
    }
    let units = pairs.iter().copied().map(read_unit);
    char::decode_utf16(units).collect::<Result<String, _>>().ok()
}

pub struct PlainText;
impl Converter for PlainText {
    fn id(&self) -> &'static str {
        "text"
    }
    fn accepts(&self, k: FileKind) -> bool {
        matches!(k, FileKind::Markdown | FileKind::Text)
    }
    fn convert(&self, name: &str, bytes: &[u8]) -> VkResult<Converted> {
        let text = match bytes {
            [0xFF, 0xFE, rest @ ..] => decode_utf16(rest, u16::from_le_bytes),
            [0xFE, 0xFF, rest @ ..] => decode_utf16(rest, u16::from_be_bytes),
            [0xEF, 0xBB, 0xBF, rest @ ..] => std::str::from_utf8(rest).ok().map(str::to_owned),
            _ => Some(std::str::from_utf8(bytes).map(str::to_owned).unwrap_or_else(|_| bytes.iter().copied().map(char::from).collect())),
        }
        .ok_or_else(|| VkError::Other(format!("{name} : encodage du texte invalide")))?;
        if text.chars().any(|c| c.is_control() && !matches!(c, '\n' | '\r' | '\t' | '\x0c')) {
            return Err(VkError::Other(format!("{name} : contenu binaire inattendu dans un fichier texte")));
        }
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
        // Texte direct, puis réparation de la xref, puis OCR rasterisé (`vk-agents`, page par page).
        match crate::pdf::analyze(name, bytes)? {
            crate::pdf::PdfText::Text(text) => {
                Ok(Converted::Docs(vec![Doc { title: title_from_name(name), text, meta: vec![("format".into(), "pdf".into())] }]))
            }
            crate::pdf::PdfText::NeedsOcr => Ok(Converted::NeedsTool("ocr".into())),
        }
    }
}

// ------------------------------------------------------------------ docx / odt

pub struct OfficeConverter;

fn read_zip_entry(bytes: &[u8], entry: &str) -> VkResult<String> {
    let mut z = zip::ZipArchive::new(std::io::Cursor::new(bytes)).map_err(|e| VkError::Other(format!("zip: {e}")))?;
    read_archive_text(&mut z, entry, MAX_UNZIPPED)
}

fn read_archive_text<R: Read + Seek>(archive: &mut zip::ZipArchive<R>, entry: &str, max_bytes: u64) -> VkResult<String> {
    let f = archive.by_name(entry).map_err(|e| VkError::Other(format!("{entry}: {e}")))?;
    if f.size() > max_bytes {
        return Err(VkError::Other(format!("{entry} : trop gros une fois décompressé")));
    }
    let mut s = String::new();
    // Limite dure même si l'en-tête ment sur la taille (bombe de décompression).
    f.take(max_bytes + 1).read_to_string(&mut s).map_err(|e| VkError::Other(e.to_string()))?;
    if s.len() as u64 > max_bytes {
        return Err(VkError::Other(format!("{entry} : bombe de décompression ?")));
    }
    Ok(s)
}

fn push_general_ref(out: &mut String, r: quick_xml::events::BytesRef<'_>) {
    if let Ok(Some(c)) = r.resolve_char_ref() {
        out.push(c);
    } else {
        match r.into_inner().as_ref() {
            "amp" => out.push('&'),
            "lt" => out.push('<'),
            "gt" => out.push('>'),
            "quot" => out.push('"'),
            "apos" => out.push('\''),
            _ => {}
        }
    }
}

/// Extrait le texte d'un XML Office : paragraphes → lignes, titres (`Heading1`..`6` / `outline-level`) → `#`.
fn office_xml_to_text(xml: &str, para_tags: &[&str], text_tags: &[&str]) -> VkResult<String> {
    use quick_xml::events::Event;
    let mut r = quick_xml::Reader::from_str(xml);
    r.config_mut().trim_text(false);
    let mut out = String::new();
    let mut in_text = 0usize;
    let mut cur_para = String::new();
    let mut cur_heading: Option<usize> = None;
    let mut is_list_item = false;

    let flush_para = |out: &mut String, cur_para: &mut String, cur_heading: &mut Option<usize>, is_list_item: &mut bool| {
        let trimmed = cur_para.trim();
        if !trimmed.is_empty() {
            if let Some(lvl) = cur_heading.take() {
                let hashes = "#".repeat(lvl.clamp(1, 6));
                if !out.is_empty() {
                    out.push('\n');
                }
                out.push_str(&format!("{hashes} {trimmed}\n"));
            } else if *is_list_item {
                out.push_str(&format!("- {trimmed}\n"));
            } else {
                out.push_str(trimmed);
                out.push('\n');
            }
        } else {
            *cur_heading = None;
        }
        cur_para.clear();
        *is_list_item = false;
    };

    loop {
        match r.read_event() {
            Ok(Event::Start(e)) => {
                let n = e.local_name();
                let n: &str = n.as_ref();
                if n == "h" {
                    for a in e.attributes().flatten() {
                        if a.key.local_name().as_ref() == "outline-level" {
                            if let Ok(parsed) = a.value.parse::<usize>() {
                                cur_heading = Some(parsed.clamp(1, 6));
                            }
                        }
                    }
                }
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
                    flush_para(&mut out, &mut cur_para, &mut cur_heading, &mut is_list_item);
                }
            }
            Ok(Event::Empty(e)) => match e.local_name().as_ref() {
                "tab" => cur_para.push('\t'),
                "br" | "line-break" => cur_para.push('\n'),
                "pStyle" => {
                    for a in e.attributes().flatten() {
                        if a.key.local_name().as_ref() == "val" {
                            let low = a.value.to_ascii_lowercase();
                            if let Some(rest) = low.strip_prefix("heading").or_else(|| low.strip_prefix("titre")) {
                                if let Ok(lvl) = rest.trim().parse::<usize>() {
                                    cur_heading = Some(lvl.clamp(1, 6));
                                }
                            } else if low.contains("listparagraph") || low.contains("listbullet") {
                                is_list_item = true;
                            }
                        }
                    }
                }
                "numPr" => is_list_item = true,
                _ => {}
            },
            Ok(Event::Text(t)) if in_text > 0 => {
                cur_para.push_str(&t.into_inner());
            }
            Ok(Event::GeneralRef(r)) if in_text > 0 => push_general_ref(&mut cur_para, r),
            Ok(Event::Eof) => break,
            Err(e) => return Err(VkError::Other(format!("XML: {e}"))),
            _ => {}
        }
    }
    flush_para(&mut out, &mut cur_para, &mut cur_heading, &mut is_list_item);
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

// ------------------------------------------------------------------ pptx / odp

fn list_zip_entries<R: Read + Seek>(archive: &zip::ZipArchive<R>, prefix: &str, suffix: &str) -> Vec<String> {
    let mut names: Vec<String> =
        archive.file_names().flatten().filter(|n| n.starts_with(prefix) && n.ends_with(suffix)).map(|n| n.into_owned()).collect();
    names.sort_by_key(|n| {
        let digits: String = n.chars().filter(|c| c.is_ascii_digit()).collect();
        (digits.parse::<u64>().unwrap_or(u64::MAX), n.clone())
    });
    names
}

fn read_office_part<R: Read + Seek>(archive: &mut zip::ZipArchive<R>, entry: &str, remaining: &mut u64) -> VkResult<String> {
    let text = read_archive_text(archive, entry, MAX_UNZIPPED.min(*remaining))?;
    *remaining -= text.len() as u64;
    Ok(text)
}

const OFFICE_OUTPUT_BYTES: usize = MAX_TEXT * 4;

fn append_office_text(out: &mut String, text: &str) -> VkResult<()> {
    if text.len() > OFFICE_OUTPUT_BYTES.saturating_sub(out.len()) {
        return Err(VkError::Other("document Office : taille de texte cumulée dépassée".into()));
    }
    out.push_str(text);
    Ok(())
}

pub struct PresentationConverter;
impl Converter for PresentationConverter {
    fn id(&self) -> &'static str {
        "presentation"
    }
    fn accepts(&self, k: FileKind) -> bool {
        matches!(k, FileKind::Pptx | FileKind::Odp)
    }
    fn convert(&self, name: &str, bytes: &[u8]) -> VkResult<Converted> {
        let text = if ext(name) == "odp" {
            let xml = read_zip_entry(bytes, "content.xml")?;
            office_xml_to_text(&xml, &["p", "h"], &["p", "h", "span"])?
        } else {
            let mut archive = zip::ZipArchive::new(std::io::Cursor::new(bytes)).map_err(|e| VkError::Other(format!("pptx : {e}")))?;
            let slides = list_zip_entries(&archive, "ppt/slides/slide", ".xml");
            if slides.len() > 400 {
                return Err(VkError::Other("présentation : plus de 400 diapositives".into()));
            }
            let mut out = String::new();
            let mut remaining = MAX_INPUT as u64;
            for (idx, slide_entry) in slides.iter().enumerate() {
                let xml = read_office_part(&mut archive, slide_entry, &mut remaining)?;
                let slide_text = office_xml_to_text(&xml, &["p"], &["t"])?;
                if slide_text.trim().is_empty() {
                    continue;
                }
                let num = idx + 1;
                append_office_text(&mut out, &format!("## Diapositive {num}\n\n{}\n", slide_text.trim()))?;
                let notes_entry = format!("ppt/notesSlides/notesSlide{num}.xml");
                if archive.index_for_name(&notes_entry).is_some() {
                    let notes_xml = read_office_part(&mut archive, &notes_entry, &mut remaining)?;
                    if let Ok(notes_text) = office_xml_to_text(&notes_xml, &["p"], &["t"]) {
                        let cleaned = notes_text.trim();
                        if !cleaned.is_empty() {
                            append_office_text(&mut out, &format!("\n> **Notes présentateur :** {cleaned}\n"))?;
                        }
                    }
                }
                append_office_text(&mut out, "\n")?;
            }
            out
        };
        Ok(Converted::Docs(vec![Doc {
            title: title_from_name(name),
            text: text.trim().to_string(),
            meta: vec![("format".into(), ext(name))],
        }]))
    }
}

// ------------------------------------------------------------------ xlsx / ods

fn parse_xlsx_shared_strings(xml: &str) -> Vec<String> {
    use quick_xml::events::Event;
    let mut r = quick_xml::Reader::from_str(xml);
    let mut out = vec![];
    let mut cur = String::new();
    let mut in_si = false;
    let mut in_t = false;
    loop {
        match r.read_event() {
            Ok(Event::Start(e)) => match e.local_name().as_ref() {
                "si" => {
                    in_si = true;
                    cur.clear();
                }
                "t" if in_si => in_t = true,
                _ => {}
            },
            Ok(Event::End(e)) => match e.local_name().as_ref() {
                "si" => {
                    in_si = false;
                    out.push(std::mem::take(&mut cur));
                }
                "t" => in_t = false,
                _ => {}
            },
            Ok(Event::Text(t)) if in_t => cur.push_str(&t.into_inner()),
            Ok(Event::GeneralRef(g)) if in_t => push_general_ref(&mut cur, g),
            Ok(Event::Eof) | Err(_) => break,
            _ => {}
        }
    }
    out
}

fn xlsx_sheet_to_md(xml: &str, shared: &[String]) -> VkResult<String> {
    use quick_xml::events::Event;
    let mut r = quick_xml::Reader::from_str(xml);
    let mut rows: Vec<Vec<String>> = vec![];
    let mut cur_row: Vec<String> = vec![];
    let mut cell_type = String::new();
    let mut cur_val = String::new();
    let mut in_val = false;
    let mut available = OFFICE_OUTPUT_BYTES;
    loop {
        match r.read_event() {
            Ok(Event::Start(e)) => match e.local_name().as_ref() {
                "row" => cur_row.clear(),
                "c" => {
                    cell_type.clear();
                    cur_val.clear();
                    for a in e.attributes().flatten() {
                        if a.key.local_name().as_ref() == "t" {
                            cell_type = a.value.to_string();
                        }
                    }
                }
                "v" | "t" => in_val = true,
                _ => {}
            },
            Ok(Event::End(e)) => match e.local_name().as_ref() {
                "v" | "t" => in_val = false,
                "c" => {
                    let resolved = if cell_type == "s" {
                        cur_val.trim().parse::<usize>().ok().and_then(|i| shared.get(i)).map_or("", String::as_str)
                    } else {
                        cur_val.trim()
                    };
                    let escaped_bytes = resolved.len() + resolved.bytes().filter(|b| *b == b'|').count() + 3;
                    available = available
                        .checked_sub(escaped_bytes)
                        .ok_or_else(|| VkError::Other("classeur : taille de texte cumulée dépassée".into()))?;
                    cur_row.push(resolved.replace('|', "\\|").replace(['\n', '\r'], " "));
                    cur_val.clear();
                }
                "row" => {
                    if cur_row.iter().any(|c| !c.is_empty()) {
                        rows.push(std::mem::take(&mut cur_row));
                    }
                    if rows.len() >= 500 {
                        break;
                    }
                }
                _ => {}
            },
            Ok(Event::Text(t)) if in_val => cur_val.push_str(&t.into_inner()),
            Ok(Event::GeneralRef(g)) if in_val => push_general_ref(&mut cur_val, g),
            Ok(Event::Eof) | Err(_) => break,
            _ => {}
        }
    }
    rows_to_md_table(&rows)
}

const MAX_ODS_COLS: usize = 256;

fn ods_repeat_attr(e: &quick_xml::events::BytesStart<'_>) -> usize {
    for a in e.attributes().flatten() {
        if a.key.local_name().as_ref() == "number-columns-repeated" {
            if let Ok(n) = a.value.parse::<usize>() {
                return n;
            }
        }
    }
    1
}

fn ods_to_md(xml: &str) -> VkResult<String> {
    use quick_xml::events::Event;
    let mut r = quick_xml::Reader::from_str(xml);
    let mut out = String::new();
    let mut rows: Vec<Vec<String>> = vec![];
    let mut cur_row: Vec<String> = vec![];
    let mut cur_cell = String::new();
    let mut cell_repeat = 1usize;
    let mut in_p = false;
    let mut sheet_name = String::new();
    let mut available = OFFICE_OUTPUT_BYTES;
    loop {
        match r.read_event() {
            Ok(Event::Start(e)) => match e.local_name().as_ref() {
                "table" => {
                    rows.clear();
                    sheet_name.clear();
                    for a in e.attributes().flatten() {
                        if a.key.local_name().as_ref() == "name" {
                            sheet_name = a.value.to_string();
                        }
                    }
                }
                "table-row" => cur_row.clear(),
                "table-cell" => {
                    cur_cell.clear();
                    cell_repeat = ods_repeat_attr(&e);
                }
                "p" => in_p = true,
                _ => {}
            },
            Ok(Event::Empty(e)) => {
                if e.local_name().as_ref() == "table-cell" {
                    let repeat = ods_repeat_attr(&e);
                    let to_push = repeat.min(MAX_ODS_COLS.saturating_sub(cur_row.len()));
                    cur_row.resize(cur_row.len() + to_push, String::new());
                }
            }
            Ok(Event::End(e)) => match e.local_name().as_ref() {
                "p" => in_p = false,
                "table-cell" => {
                    let cell = cur_cell.trim().replace('|', "\\|").replace(['\n', '\r'], " ");
                    let to_push = cell_repeat.min(MAX_ODS_COLS.saturating_sub(cur_row.len()));
                    if !cell.is_empty() && to_push > 0 {
                        let cost = (cell.len() + 3).saturating_mul(to_push);
                        available = available
                            .checked_sub(cost)
                            .ok_or_else(|| VkError::Other("classeur : taille de texte cumulée dépassée".into()))?;
                    }
                    for _ in 0..to_push {
                        cur_row.push(cell.clone());
                    }
                    cell_repeat = 1;
                }
                "table-row" => {
                    while cur_row.last().is_some_and(|c| c.is_empty()) {
                        cur_row.pop();
                    }
                    if !cur_row.is_empty() && rows.len() < 500 {
                        rows.push(std::mem::take(&mut cur_row));
                    }
                }
                "table" if !rows.is_empty() => {
                    if !sheet_name.is_empty() {
                        append_office_text(&mut out, &format!("## {sheet_name}\n\n"))?;
                    }
                    append_office_text(&mut out, &rows_to_md_table(&rows)?)?;
                    append_office_text(&mut out, "\n\n")?;
                }
                _ => {}
            },
            Ok(Event::Text(t)) if in_p => cur_cell.push_str(&t.into_inner()),
            Ok(Event::GeneralRef(g)) if in_p => push_general_ref(&mut cur_cell, g),
            Ok(Event::Eof) | Err(_) => break,
            _ => {}
        }
    }
    Ok(out)
}

fn rows_to_md_table(rows: &[Vec<String>]) -> VkResult<String> {
    if rows.is_empty() {
        return Ok(String::new());
    }
    let cols = rows.iter().map(|r| r.len()).max().unwrap_or(1).max(1);
    let mut out = String::new();
    for (i, r) in rows.iter().enumerate() {
        if i > 0 {
            append_office_text(&mut out, "\n")?;
        }
        append_office_text(&mut out, "|")?;
        for col in 0..cols {
            append_office_text(&mut out, " ")?;
            append_office_text(&mut out, r.get(col).map_or("", String::as_str))?;
            append_office_text(&mut out, " |")?;
        }
        if i == 0 {
            append_office_text(&mut out, "\n|")?;
            for _ in 0..cols {
                append_office_text(&mut out, "---|")?;
            }
        }
    }
    Ok(out)
}

pub struct SpreadsheetConverter;
impl Converter for SpreadsheetConverter {
    fn id(&self) -> &'static str {
        "spreadsheet"
    }
    fn accepts(&self, k: FileKind) -> bool {
        matches!(k, FileKind::Xlsx | FileKind::Ods)
    }
    fn convert(&self, name: &str, bytes: &[u8]) -> VkResult<Converted> {
        let text = if ext(name) == "ods" {
            let xml = read_zip_entry(bytes, "content.xml")?;
            ods_to_md(&xml)?
        } else {
            let mut archive = zip::ZipArchive::new(std::io::Cursor::new(bytes)).map_err(|e| VkError::Other(format!("xlsx : {e}")))?;
            let mut remaining = MAX_INPUT as u64;
            let shared_path = "xl/sharedStrings.xml";
            let shared = if archive.index_for_name(shared_path).is_some() {
                parse_xlsx_shared_strings(&read_office_part(&mut archive, shared_path, &mut remaining)?)
            } else {
                Vec::new()
            };
            let sheets = list_zip_entries(&archive, "xl/worksheets/sheet", ".xml");
            if sheets.len() > 40 {
                return Err(VkError::Other("classeur : plus de 40 feuilles".into()));
            }
            let mut out = String::new();
            for (idx, s) in sheets.iter().enumerate() {
                let xml = read_office_part(&mut archive, s, &mut remaining)?;
                let md = xlsx_sheet_to_md(&xml, &shared)?;
                if !md.is_empty() {
                    append_office_text(&mut out, &format!("## Feuille {}\n\n{md}\n\n", idx + 1))?;
                }
            }
            out
        };
        Ok(Converted::Docs(vec![Doc {
            title: title_from_name(name),
            text: text.trim().to_string(),
            meta: vec![("format".into(), ext(name))],
        }]))
    }
}

fn html_to_text(bytes: &[u8]) -> VkResult<String> {
    match html2text::config::plain().string_from_read(bytes, 100) {
        Ok(s) => Ok(s),
        Err(html2text::Error::TooNarrow) => html2text::config::plain()
            .allow_width_overflow()
            .string_from_read(bytes, 1024)
            .map_err(|e| VkError::Other(format!("html : {e}"))),
        Err(e) => Err(VkError::Other(format!("html : {e}"))),
    }
}

// ------------------------------------------------------------------ epub

pub struct EpubConverter;
impl Converter for EpubConverter {
    fn id(&self) -> &'static str {
        "epub"
    }
    fn accepts(&self, k: FileKind) -> bool {
        k == FileKind::Epub
    }
    fn convert(&self, name: &str, bytes: &[u8]) -> VkResult<Converted> {
        let mut archive = zip::ZipArchive::new(std::io::Cursor::new(bytes)).map_err(|e| VkError::Other(format!("epub: {e}")))?;
        let mut remaining = MAX_INPUT as u64;
        let mut chapters = vec![];
        let mut seen = std::collections::HashSet::new();
        if archive.index_for_name("META-INF/container.xml").is_some() {
            let container = read_office_part(&mut archive, "META-INF/container.xml", &mut remaining)?;
            if let Some(opf_path) =
                regex::Regex::new(r#"full-path="([^"]+)""#).ok().and_then(|re| re.captures(&container).map(|c| c[1].to_string()))
            {
                let base_dir = opf_path.rsplit_once('/').map(|(d, _)| format!("{d}/")).unwrap_or_default();
                if archive.index_for_name(&opf_path).is_some() {
                    let opf = read_office_part(&mut archive, &opf_path, &mut remaining)?;
                    let href_re = regex::Regex::new(r#"<item\b[^>]*href="([^"]+\.(?:x?html?|htm))""#).expect("regex");
                    for cap in href_re.captures_iter(&opf) {
                        let path = format!("{base_dir}{}", &cap[1]);
                        if seen.insert(path.clone()) {
                            chapters.push(path);
                            if chapters.len() >= 120 {
                                break;
                            }
                        }
                    }
                }
            }
        }
        if chapters.is_empty() {
            for n in archive.file_names().flatten() {
                if n.ends_with(".xhtml") || n.ends_with(".html") || n.ends_with(".htm") {
                    let owned = n.into_owned();
                    if seen.insert(owned.clone()) {
                        chapters.push(owned);
                    }
                }
            }
            chapters.sort();
            chapters.truncate(120);
        }
        let mut out = String::new();
        for ch in chapters {
            if out.len() >= MAX_TEXT / 2 {
                break;
            }
            if archive.index_for_name(&ch).is_none() {
                continue;
            }
            let html = read_office_part(&mut archive, &ch, &mut remaining)?;
            let txt = html_to_text(html.as_bytes())?;
            let trimmed = txt.trim();
            if !trimmed.is_empty() {
                out.push_str(trimmed);
                out.push_str("\n\n---\n\n");
            }
        }
        Ok(Converted::Docs(vec![Doc {
            title: title_from_name(name),
            text: out.trim().to_string(),
            meta: vec![("format".into(), "epub".into())],
        }]))
    }
}

// ------------------------------------------------------------------ ipynb / bib / eml

pub struct NotebookConverter;
impl Converter for NotebookConverter {
    fn id(&self) -> &'static str {
        "ipynb"
    }
    fn accepts(&self, k: FileKind) -> bool {
        k == FileKind::Ipynb
    }
    fn convert(&self, name: &str, bytes: &[u8]) -> VkResult<Converted> {
        let v: serde_json::Value = serde_json::from_slice(bytes).map_err(|e| VkError::Other(format!("ipynb: {e}")))?;
        let lang = v
            .pointer("/metadata/kernelspec/language")
            .or_else(|| v.pointer("/metadata/language_info/name"))
            .and_then(|s| s.as_str())
            .unwrap_or("python");
        let cells = v.get("cells").and_then(|c| c.as_array()).ok_or_else(|| VkError::Other("ipynb : cellules manquantes".into()))?;
        let mut out = String::new();
        for cell in cells.iter().take(1000) {
            let kind = cell.get("cell_type").and_then(|s| s.as_str()).unwrap_or("");
            let src = match cell.get("source") {
                Some(serde_json::Value::Array(arr)) => arr.iter().filter_map(|x| x.as_str()).collect::<String>(),
                Some(serde_json::Value::String(s)) => s.clone(),
                _ => continue,
            };
            if src.trim().is_empty() {
                continue;
            }
            match kind {
                "markdown" => {
                    out.push_str(src.trim());
                    out.push_str("\n\n");
                }
                "code" => {
                    out.push_str(&format!("```{lang}\n{}\n```\n\n", src.trim_end()));
                }
                _ => {
                    out.push_str(src.trim());
                    out.push_str("\n\n");
                }
            }
        }
        let title = first_heading(&out).unwrap_or_else(|| title_from_name(name));
        Ok(Converted::Docs(vec![Doc { title, text: out.trim().to_string(), meta: vec![("format".into(), "ipynb".into())] }]))
    }
}

pub struct BibtexConverter;
impl Converter for BibtexConverter {
    fn id(&self) -> &'static str {
        "bibtex"
    }
    fn accepts(&self, k: FileKind) -> bool {
        k == FileKind::Bib
    }
    fn convert(&self, name: &str, bytes: &[u8]) -> VkResult<Converted> {
        let raw = utf8(bytes);
        let entry_re = regex::Regex::new(r"(?s)@(\w+)\s*\{\s*([^,\s]+)\s*,(.*?)\n\}").expect("regex");
        let field_re = regex::Regex::new(r#"(?i)(\w+)\s*=\s*(?:\{([^{}]*)\}|"([^"]*)")"#).expect("regex");
        let mut out = String::new();
        for cap in entry_re.captures_iter(&raw).take(500) {
            let kind = &cap[1];
            let key = &cap[2];
            let body = &cap[3];
            let mut fields = std::collections::BTreeMap::new();
            for fc in field_re.captures_iter(body) {
                let k = fc[1].to_ascii_lowercase();
                let v = fc
                    .get(2)
                    .or_else(|| fc.get(3))
                    .map(|m| m.as_str().split_whitespace().collect::<Vec<_>>().join(" "))
                    .unwrap_or_default();
                fields.insert(k, v);
            }
            let title = fields.get("title").map(String::as_str).unwrap_or(key);
            out.push_str(&format!("## {title} (`@{key}`)\n\n"));
            out.push_str(&format!("- **Type :** {kind}\n"));
            for (label, fk) in
                [("Auteurs", "author"), ("Année", "year"), ("Revue / Conférence", "journal"), ("Actes", "booktitle"), ("DOI", "doi")]
            {
                if let Some(val) = fields.get(fk) {
                    if !val.is_empty() {
                        out.push_str(&format!("- **{label} :** {val}\n"));
                    }
                }
            }
            out.push('\n');
        }
        let text = if out.trim().is_empty() { raw } else { out.trim().to_string() };
        Ok(Converted::Docs(vec![Doc { title: title_from_name(name), text, meta: vec![("format".into(), "bibtex".into())] }]))
    }
}

pub struct EmailConverter;
impl Converter for EmailConverter {
    fn id(&self) -> &'static str {
        "eml"
    }
    fn accepts(&self, k: FileKind) -> bool {
        k == FileKind::Eml
    }
    fn convert(&self, name: &str, bytes: &[u8]) -> VkResult<Converted> {
        let raw = utf8(bytes);
        let (head, body) = raw.split_once("\r\n\r\n").or_else(|| raw.split_once("\n\n")).unwrap_or(("", raw.as_str()));
        let mut subject = None;
        let mut from = None;
        let mut date = None;
        for line in head.lines() {
            if let Some((k, v)) = line.split_once(':') {
                let val = v.trim().to_string();
                match k.trim().to_ascii_lowercase().as_str() {
                    "subject" => subject = Some(val),
                    "from" => from = Some(val),
                    "date" => date = Some(val),
                    _ => {}
                }
            }
        }
        let title = subject.clone().filter(|s| !s.is_empty()).unwrap_or_else(|| title_from_name(name));
        let clean_body = if body.to_ascii_lowercase().contains("<html") || body.to_ascii_lowercase().contains("<body") {
            html_to_text(body.as_bytes())?
        } else {
            body.trim().to_string()
        };
        let mut out = String::new();
        if let Some(f) = from {
            out.push_str(&format!("- **De :** {f}\n"));
        }
        if let Some(d) = date {
            out.push_str(&format!("- **Date :** {d}\n"));
        }
        if !out.is_empty() {
            out.push('\n');
        }
        out.push_str(clean_body.trim());
        Ok(Converted::Docs(vec![Doc { title, text: out, meta: vec![("format".into(), "eml".into())] }]))
    }
}

// ------------------------------------------------------------------ html

fn strip_html_noise(html: &str) -> String {
    static SCRIPT_RE: std::sync::OnceLock<regex::Regex> = std::sync::OnceLock::new();
    static STYLE_RE: std::sync::OnceLock<regex::Regex> = std::sync::OnceLock::new();
    static NOSCRIPT_RE: std::sync::OnceLock<regex::Regex> = std::sync::OnceLock::new();
    static IFRAME_RE: std::sync::OnceLock<regex::Regex> = std::sync::OnceLock::new();
    static OBJECT_RE: std::sync::OnceLock<regex::Regex> = std::sync::OnceLock::new();
    static EMBED_RE: std::sync::OnceLock<regex::Regex> = std::sync::OnceLock::new();

    let regs = [
        SCRIPT_RE.get_or_init(|| regex::Regex::new(r"(?is)<script\b[^>]*>.*?</script\s*>").expect("regex")),
        STYLE_RE.get_or_init(|| regex::Regex::new(r"(?is)<style\b[^>]*>.*?</style\s*>").expect("regex")),
        NOSCRIPT_RE.get_or_init(|| regex::Regex::new(r"(?is)<noscript\b[^>]*>.*?</noscript\s*>").expect("regex")),
        IFRAME_RE.get_or_init(|| regex::Regex::new(r"(?is)<iframe\b[^>]*>.*?</iframe\s*>").expect("regex")),
        OBJECT_RE.get_or_init(|| regex::Regex::new(r"(?is)<object\b[^>]*>.*?</object\s*>").expect("regex")),
        EMBED_RE.get_or_init(|| regex::Regex::new(r"(?is)<embed\b[^>]*>").expect("regex")),
    ];
    let mut out = html.to_string();
    for re in regs {
        if let std::borrow::Cow::Owned(next) = re.replace_all(&out, "") {
            out = next;
        }
    }
    out
}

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
        let cleaned = strip_html_noise(&html);
        let text = html_to_text(cleaned.as_bytes())?;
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
        let delim = if ext(name) == "tsv" {
            b'\t'
        } else {
            // Détection automatique `,` vs `;` (fréquent dans les exports Excel FR/EU).
            let first_line = bytes.split(|&b| b == b'\n').next().unwrap_or(bytes);
            let commas = first_line.iter().filter(|&&b| b == b',').count();
            let semis = first_line.iter().filter(|&&b| b == b';').count();
            if semis > commas {
                b';'
            } else {
                b','
            }
        };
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

fn convert_ndjson(name: &str, bytes: &[u8]) -> VkResult<Converted> {
    let text = std::str::from_utf8(bytes).map_err(|e| VkError::Other(format!("ndjson: {e}")))?;
    let mut has_record = false;
    for (index, line) in text.lines().enumerate() {
        if line.trim_matches([' ', '\t', '\r']).is_empty() {
            continue;
        }
        serde_json::from_str::<serde_json::Value>(line).map_err(|e| VkError::Other(format!("ndjson : ligne {} : {e}", index + 1)))?;
        has_record = true;
    }
    if !has_record {
        return Err(VkError::Other("ndjson : aucun enregistrement".into()));
    }
    Ok(Converted::Docs(vec![Doc {
        title: title_from_name(name),
        text: format!("```jsonl\n{}\n```", text.trim_end_matches(['\r', '\n'])),
        meta: vec![("format".into(), "ndjson".into())],
    }]))
}

impl Converter for JsonConverter {
    fn id(&self) -> &'static str {
        "json"
    }
    fn accepts(&self, k: FileKind) -> bool {
        k == FileKind::Json
    }
    fn convert(&self, name: &str, bytes: &[u8]) -> VkResult<Converted> {
        let bytes = bytes.strip_prefix(b"\xEF\xBB\xBF").unwrap_or(bytes);
        if matches!(ext(name).as_str(), "jsonl" | "ndjson") {
            return convert_ndjson(name, bytes);
        }
        let v = match serde_json::from_slice(bytes) {
            Ok(v) => v,
            Err(e) => return convert_ndjson(name, bytes).map_err(|_| VkError::Other(format!("json: {e}"))),
        };
        // Un export ChatGPT renommé est reconnu à sa structure.
        if looks_like_chat_export(&v) {
            return render_chat_export(&v).map(Converted::Docs);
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
/// Formats : ChatGPT (`mapping`, JSON ou ZIP) et Claude (`chat_messages`).
pub struct ChatExportConverter;
impl Converter for ChatExportConverter {
    fn id(&self) -> &'static str {
        "chat-export"
    }
    fn accepts(&self, k: FileKind) -> bool {
        k == FileKind::ChatExport
    }
    fn convert(&self, name: &str, bytes: &[u8]) -> VkResult<Converted> {
        let docs = if ext(name) == "zip" {
            read_chat_zip(bytes)?
        } else {
            let v = serde_json::from_slice(bytes).map_err(|e| VkError::Other(format!("export: {e}")))?;
            render_chat_export(&v)?
        };
        Ok(Converted::Docs(docs))
    }
}

fn read_chat_zip(bytes: &[u8]) -> VkResult<Vec<Doc>> {
    let mut archive = zip::ZipArchive::new(std::io::Cursor::new(bytes)).map_err(|e| VkError::Other(format!("export ZIP : {e}")))?;
    let mut entries: Vec<String> = archive
        .file_names()
        .flatten()
        .filter(|path| {
            let name = path.rsplit('/').next().unwrap_or(path);
            name == "conversations.json"
                || name
                    .strip_prefix("conversations-")
                    .and_then(|name| name.strip_suffix(".json"))
                    .is_some_and(|part| !part.is_empty() && part.bytes().all(|c| c.is_ascii_digit()))
        })
        .map(|name| name.into_owned())
        .collect();
    if entries.is_empty() {
        return Err(VkError::Other("export ZIP : conversations.json introuvable".into()));
    }
    entries.sort();
    let mut remaining = MAX_INPUT as u64;
    let mut docs = vec![];
    for entry in entries {
        let json = read_archive_text(&mut archive, &entry, remaining)?;
        remaining -= json.len() as u64;
        let value = serde_json::from_str(&json).map_err(|e| VkError::Other(format!("export {entry} : {e}")))?;
        docs.extend(render_chat_export(&value)?);
    }
    Ok(docs)
}

fn render_chat_export(v: &serde_json::Value) -> VkResult<Vec<Doc>> {
    let arr = v.as_array().ok_or_else(|| VkError::Other("export : tableau attendu".into()))?;
    let mut docs = vec![];
    for conv in arr {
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
                let text: String = parts.map(|ps| ps.iter().filter_map(|p| p.as_str()).collect::<Vec<_>>().join("\n")).unwrap_or_default();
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
    Ok(docs)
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

#[cfg(test)]
mod wave3_tests {
    use super::*;

    #[test]
    fn converts_ipynb_bib_eml_and_semicolon_csv() {
        let reg = Registry::default();

        // Jupyter Notebook
        let nb = br##"{"metadata":{"kernelspec":{"language":"python"}},"cells":[{"cell_type":"markdown","source":["# Analyse\n","Texte"]},{"cell_type":"code","source":["print(42)"]}]}"##;
        let (_, Converted::Docs(docs)) = reg.convert("tp.ipynb", nb).unwrap() else { panic!("docs") };
        assert_eq!(docs[0].title, "Analyse");
        assert!(docs[0].text.contains("```python\nprint(42)\n```"));

        // BibTeX
        let bib = b"@article{knuth1984,\n  title = {Literate Programming},\n  author = {Donald Knuth},\n  year = {1984},\n}\n";
        let (_, Converted::Docs(docs)) = reg.convert("refs.bib", bib).unwrap() else { panic!("docs") };
        assert!(docs[0].text.contains("Literate Programming"));
        assert!(docs[0].text.contains("Donald Knuth"));

        // EML
        let eml = b"From: alice@example.com\r\nSubject: Compte rendu\r\nDate: Mon, 1 Jan 2026\r\n\r\nBonjour,\nVoici les notes.";
        let (_, Converted::Docs(docs)) = reg.convert("mail.eml", eml).unwrap() else { panic!("docs") };
        assert_eq!(docs[0].title, "Compte rendu");
        assert!(docs[0].text.contains("alice@example.com"));
        assert!(docs[0].text.contains("Voici les notes."));

        // CSV européen à point-virgule
        let csv_fr = b"Nom;Score;Note\nAlice;18;Bien\nBob;15;OK\n";
        let (_, Converted::Docs(docs)) = reg.convert("notes.csv", csv_fr).unwrap() else { panic!("docs") };
        assert!(docs[0].text.contains("| Nom | Score | Note |"));
        assert!(docs[0].text.contains("| Alice | 18 | Bien |"));
    }
}
