use std::collections::HashMap;
use std::io::Read;
use std::path::Path;

use quick_xml::events::Event;
use quick_xml::Reader;

use crate::error::{ParserError, Result};
use super::Converter;

/// PPTX 转换器（直接解析 OOXML）。
pub struct PptxConverter;

impl Converter for PptxConverter {
    fn convert(&self, path: &Path) -> Result<String> {
        let file = std::fs::File::open(path)?;
        let mut archive = zip::ZipArchive::new(file).map_err(|e| {
            ParserError::ParseError(
                path.display().to_string(),
                format!("无法解压 PPTX: {}", e),
            )
        })?;

        let slide_names = get_slide_names(&mut archive)?;

        let mut slides_text: Vec<String> = Vec::new();

        for (idx, slide_name) in slide_names.iter().enumerate() {
            let slide_xml = {
                let mut xml = String::new();
                let mut slide_file = archive.by_name(slide_name).map_err(|e| {
                    ParserError::ParseError(
                        path.display().to_string(),
                        format!("无法读取 {}: {}", slide_name, e),
                    )
                })?;
                slide_file.read_to_string(&mut xml).map_err(|e| {
                    ParserError::ParseError(
                        path.display().to_string(),
                        format!("解析 {} 失败: {}", slide_name, e),
                    )
                })?;
                xml
            };

            let slide_num = idx + 1;
            let mut text = extract_slide_text(&slide_xml, slide_num)?;

            // 提取演讲者备注
            let notes = extract_slide_notes(&mut archive, slide_name).unwrap_or_default();
            text.push_str("\n\n### Notes:\n");
            if !notes.is_empty() {
                text.push('\n');
                text.push_str(&notes);
            }

            if !text.is_empty() {
                slides_text.push(text);
            }
        }

        Ok(slides_text.join("\n\n---\n\n"))
    }
}

fn get_slide_names(archive: &mut zip::ZipArchive<std::fs::File>) -> Result<Vec<String>> {
    let pres_xml = {
        let mut xml = String::new();
        let mut pres_file = archive.by_name("ppt/presentation.xml").map_err(|_| {
            ParserError::ParseError(
                "PPTX".to_string(),
                "PPTX 中缺少 ppt/presentation.xml".to_string(),
            )
        })?;
        pres_file.read_to_string(&mut xml).map_err(|e| {
            ParserError::ParseError(
                "PPTX".to_string(),
                format!("读取 presentation.xml 失败: {}", e),
            )
        })?;
        xml
    };

    let slide_rids = parse_slide_rids(&pres_xml);
    let rel_map = parse_rels(archive)?;

    let mut slide_names = Vec::new();
    for rid in &slide_rids {
        if let Some(target) = rel_map.get(rid.as_str()) {
            slide_names.push(format!("ppt/{}", target));
        }
    }

    if slide_names.is_empty() {
        let file_count = archive.len();
        for i in 0..file_count {
            if let Ok(entry) = archive.by_index(i) {
                let name = entry.name().to_string();
                if name.starts_with("ppt/slides/slide") && name.ends_with(".xml") {
                    slide_names.push(name);
                }
            }
        }
        slide_names.sort();
    }

    Ok(slide_names)
}

fn parse_slide_rids(xml: &str) -> Vec<String> {
    let mut reader = Reader::from_str(xml);
    let mut rids = Vec::new();
    let mut buf = Vec::new();

    loop {
        match reader.read_event_into(&mut buf) {
            Ok(Event::Empty(ref e)) => {
                if e.name().as_ref() == b"p:sldId" {
                    if let Some(rid) = get_attr(e, b"r:id") {
                        rids.push(rid);
                    }
                }
            }
            Ok(Event::Start(ref e)) => {
                if e.name().as_ref() == b"p:sldId" {
                    if let Some(rid) = get_attr(e, b"r:id") {
                        rids.push(rid);
                    }
                }
            }
            Ok(Event::Eof) => break,
            Err(_) => break,
            _ => {}
        }
        buf.clear();
    }

    rids
}

fn parse_rels(
    archive: &mut zip::ZipArchive<std::fs::File>,
) -> Result<HashMap<String, String>> {
    let rels_xml = {
        let mut xml = String::new();
        let mut rels_file = archive.by_name("ppt/_rels/presentation.xml.rels").map_err(|_| {
            ParserError::ParseError(
                "PPTX".to_string(),
                "缺少 ppt/_rels/presentation.xml.rels".to_string(),
            )
        })?;
        rels_file.read_to_string(&mut xml).map_err(|e| {
            ParserError::ParseError(
                "PPTX".to_string(),
                format!("读取 rels 文件失败: {}", e),
            )
        })?;
        xml
    };

    let mut reader = Reader::from_str(&rels_xml);
    let mut map = HashMap::new();
    let mut buf = Vec::new();

    loop {
        match reader.read_event_into(&mut buf) {
            Ok(Event::Empty(ref e)) => {
                if e.name().as_ref() == b"Relationship" {
                    let mut id = None;
                    let mut target = None;
                    for attr in e.attributes().flatten() {
                        match attr.key.as_ref() {
                            b"Id" => {
                                id = Some(String::from_utf8_lossy(&attr.value).to_string());
                            }
                            b"Target" => {
                                target = Some(String::from_utf8_lossy(&attr.value).to_string());
                            }
                            _ => {}
                        }
                    }
                    if let (Some(id_val), Some(target_val)) = (id, target) {
                        map.insert(id_val, target_val);
                    }
                }
            }
            Ok(Event::Eof) => break,
            Err(_) => break,
            _ => {}
        }
        buf.clear();
    }

    Ok(map)
}

fn extract_slide_text(xml: &str, slide_num: usize) -> Result<String> {
    let mut reader = Reader::from_str(xml);

    // 幻灯片编号注释（与 markitdown 一致）
    let mut result = format!("<!-- Slide number: {} -->\n", slide_num);
    let mut current_text = String::new();
    let mut in_t = false;
    let mut in_table = false;
    let mut table_rows: Vec<Vec<String>> = Vec::new();
    let mut current_row: Vec<String> = Vec::new();
    let mut current_cell = String::new();
    let mut in_cell = false;

    let mut buf = Vec::new();
    loop {
        match reader.read_event_into(&mut buf) {
            Ok(Event::Start(ref e)) => {
                match e.name().as_ref() {
                    b"a:tbl" => {
                        in_table = true;
                        table_rows.clear();
                    }
                    b"a:tr" => {
                        if in_table {
                            current_row.clear();
                        }
                    }
                    b"a:tc" => {
                        if in_table {
                            in_cell = true;
                            current_cell.clear();
                        }
                    }
                    b"a:t" => {
                        if in_table && in_cell {
                            if let Ok(text) = read_text_content(&mut reader) {
                                current_cell.push_str(&text);
                            }
                        } else {
                            in_t = true;
                            if let Ok(text) = read_text_content(&mut reader) {
                                current_text.push_str(&text);
                            }
                        }
                    }
                    _ => {}
                }
            }
            Ok(Event::Text(ref e)) => {
                if in_t {
                    current_text.push_str(&e.unescape().unwrap_or_default());
                }
            }
            Ok(Event::End(ref e)) => {
                match e.name().as_ref() {
                    b"a:tc" => {
                        if in_table {
                            in_cell = false;
                            current_row.push(current_cell.clone());
                        }
                    }
                    b"a:tr" => {
                        if in_table && !current_row.is_empty() {
                            table_rows.push(current_row.clone());
                        }
                    }
                    b"a:tbl" => {
                        in_table = false;
                        // 输出 Markdown 表格
                        if !table_rows.is_empty() {
                            if !result.is_empty() {
                                result.push('\n');
                            }
                            for (i, row) in table_rows.iter().enumerate() {
                                result.push('|');
                                for cell in row {
                                    result.push_str(&format!(" {} ", cell.trim()));
                                    result.push('|');
                                }
                                result.push('\n');
                                // 表头分隔线
                                if i == 0 {
                                    result.push('|');
                                    for _ in row {
                                        result.push_str(" --- |");
                                    }
                                    result.push('\n');
                                }
                            }
                        }
                    }
                    b"a:t" => {
                        in_t = false;
                    }
                    b"a:p" => {
                        if !current_text.is_empty() {
                            if !result.is_empty() {
                                result.push('\n');
                            }
                            result.push_str(current_text.trim());
                            current_text.clear();
                        }
                    }
                    _ => {}
                }
            }
            Ok(Event::Eof) => break,
            Err(_) => break,
            _ => {}
        }
        buf.clear();
    }

    Ok(result)
}

fn read_text_content(reader: &mut Reader<&[u8]>) -> Result<String> {
    let mut buf = Vec::new();
    let mut text = String::new();

    loop {
        match reader.read_event_into(&mut buf) {
            Ok(Event::Text(e)) => {
                text.push_str(&e.unescape().unwrap_or_default());
            }
            Ok(Event::End(e)) if e.name().as_ref() == b"a:t" => break,
            Ok(Event::Eof) => break,
            Err(_) => break,
            _ => {}
        }
        buf.clear();
    }

    Ok(text)
}

fn get_attr(event: &quick_xml::events::BytesStart<'_>, name: &[u8]) -> Option<String> {
    for attr in event.attributes().flatten() {
        if attr.key.as_ref() == name {
            return Some(String::from_utf8_lossy(&attr.value).to_string());
        }
    }
    None
}

/// 提取幻灯片的演讲者备注。
fn extract_slide_notes(
    archive: &mut zip::ZipArchive<std::fs::File>,
    slide_name: &str,
) -> Result<String> {
    // 从幻灯片文件名推导备注文件路径
    let slide_file_name = Path::new(slide_name)
        .file_name()
        .map(|n| n.to_string_lossy().to_string())
        .unwrap_or_default();

    let rels_path = {
        // ppt/slides/slide1.xml -> ppt/slides/_rels/slide1.xml.rels
        let parent = Path::new(slide_name).parent().map(|p| p.display().to_string()).unwrap_or_default();
        let file = Path::new(slide_name).file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
        format!("{}/_rels/{}.rels", parent, file)
    };

    // 读取关系文件，找到 notes 的 r:id
    let mut rels_xml = String::new();
    if let Ok(mut rels_file) = archive.by_name(&rels_path) {
        if rels_file.read_to_string(&mut rels_xml).is_err() {
            return Ok(String::new());
        }
    } else {
        return Ok(String::new());
    }

    let mut reader = Reader::from_str(&rels_xml);
    let mut buf = Vec::new();
    let mut notes_rid = None;
    let mut notes_target = None;

    loop {
        match reader.read_event_into(&mut buf) {
            Ok(Event::Empty(ref e)) => {
                if e.name().as_ref() == b"Relationship" {
                    if let Some(rel_type) = get_attr(e, b"Type") {
                        if rel_type.contains("notesSlide") {
                            notes_rid = get_attr(e, b"Id");
                            notes_target = get_attr(e, b"Target");
                            break;
                        }
                    }
                }
            }
            Ok(Event::Eof) => break,
            Err(_) => break,
            _ => {}
        }
        buf.clear();
    }

    let notes_target = match notes_target {
        Some(t) => {
            // Target 是相对路径如 ../notesSlides/notesSlide1.xml
            // 需要解析为 ppt/notesSlides/notesSlide1.xml
            if let Some(stem) = Path::new(slide_name).parent() {
                format!("{}/{}", stem.display(), t)
            } else {
                t
            }
        }
        None => return Ok(String::new()),
    };

    // 读取备注文件内容
    let mut notes_xml = String::new();
    if let Ok(mut notes_file) = archive.by_name(&notes_target) {
        if notes_file.read_to_string(&mut notes_xml).is_err() {
            return Ok(String::new());
        }
    } else {
        return Ok(String::new());
    }

    // 解析备注文本
    let mut reader = Reader::from_str(&notes_xml);
    let mut result = String::new();
    let mut current_text = String::new();
    let mut in_t = false;
    let mut buf = Vec::new();

    loop {
        match reader.read_event_into(&mut buf) {
            Ok(Event::Start(ref e)) => {
                if e.name().as_ref() == b"a:t" {
                    in_t = true;
                    if let Ok(text) = read_text_content(&mut reader) {
                        current_text.push_str(&text);
                    }
                }
            }
            Ok(Event::Text(ref e)) => {
                if in_t {
                    current_text.push_str(&e.unescape().unwrap_or_default());
                }
            }
            Ok(Event::End(ref e)) => {
                if e.name().as_ref() == b"a:t" {
                    in_t = false;
                }
                if e.name().as_ref() == b"a:p" && !current_text.is_empty() {
                    if !result.is_empty() {
                        result.push('\n');
                    }
                    result.push_str(current_text.trim());
                    current_text.clear();
                }
            }
            Ok(Event::Eof) => break,
            Err(_) => break,
            _ => {}
        }
        buf.clear();
    }

    Ok(result)
}
