use std::collections::HashMap;
use std::io::Read;
use std::path::Path;

use quick_xml::events::Event;
use quick_xml::Reader;

use crate::error::{ParserError, Result};
use super::Converter;

/// DOCX 转换器（直接解析 OOXML）。
pub struct DocxConverter;

impl Converter for DocxConverter {
    fn convert(&self, path: &Path) -> Result<String> {
        let file = std::fs::File::open(path)?;

        let mut archive = zip::ZipArchive::new(file).map_err(|e| {
            ParserError::ParseError(
                path.display().to_string(),
                format!("无法解压 DOCX: {}", e),
            )
        })?;

        let style_map = load_styles(&mut archive).unwrap_or_default();

        let mut doc_xml = String::new();
        let mut doc_file = archive.by_name("word/document.xml").map_err(|_| {
            ParserError::ParseError(
                path.display().to_string(),
                "DOCX 中缺少 word/document.xml".to_string(),
            )
        })?;
        doc_file.read_to_string(&mut doc_xml).map_err(|e| {
            ParserError::ParseError(
                path.display().to_string(),
                format!("读取 document.xml 失败: {}", e),
            )
        })?;

        let content = parse_body(&doc_xml, &style_map)?;
        let tables = parse_tables(&doc_xml)?;

        let mut output = String::new();
        if !content.is_empty() {
            output.push_str(&content);
        }
        if !tables.is_empty() {
            if !output.is_empty() {
                output.push_str("\n\n");
            }
            output.push_str(&tables);
        }

        Ok(output)
    }
}

fn load_styles(archive: &mut zip::ZipArchive<std::fs::File>) -> Option<HashMap<String, usize>> {
    let mut styles_xml = String::new();
    let mut styles_file = archive.by_name("word/styles.xml").ok()?;
    styles_file.read_to_string(&mut styles_xml).ok()?;

    let mut map = HashMap::new();
    let mut reader = Reader::from_str(&styles_xml);

    let mut buf = Vec::new();
    loop {
        match reader.read_event_into(&mut buf) {
            Ok(Event::Start(ref e)) => {
                if e.name().as_ref() == b"w:style" {
                    if let Some(style_id) = get_attr(e, b"w:styleId") {
                        if let Some(heading_level) = style_id.strip_prefix("Heading") {
                            if let Ok(level) = heading_level.parse::<usize>() {
                                map.insert(style_id, level);
                            }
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

    Some(map)
}

fn parse_body(xml: &str, _style_map: &HashMap<String, usize>) -> Result<String> {
    let mut reader = Reader::from_str(xml);

    let mut result = String::new();
    let mut current_paragraph = String::new();
    let mut in_paragraph = false;
    let mut in_table = false;
    let mut in_run_props = false;
    let mut run_is_bold = false;

    let mut buf = Vec::new();
    loop {
        match reader.read_event_into(&mut buf) {
            Ok(Event::Empty(ref e)) => {
                if e.name().as_ref() == b"w:tbl" {
                    in_table = true;
                }
                // w:b 在 rPr 内 = 当前 run 加粗
                if e.name().as_ref() == b"w:b" && in_run_props && !in_table {
                    run_is_bold = true;
                }
            }
            Ok(Event::Start(ref e)) => {
                if e.name().as_ref() == b"w:tbl" {
                    in_table = true;
                }
                if e.name().as_ref() == b"w:rPr" {
                    in_run_props = true;
                }
                if e.name().as_ref() == b"w:p" && !in_table {
                    in_paragraph = true;
                }
                if e.name().as_ref() == b"w:t" && !in_table {
                    if let Ok(text) = read_text_content(&mut reader) {
                        if run_is_bold {
                            current_paragraph.push_str("**");
                        }
                        current_paragraph.push_str(&text);
                        if run_is_bold {
                            current_paragraph.push_str("**");
                        }
                        run_is_bold = false;
                    }
                }
            }
            Ok(Event::End(ref e)) => {
                if e.name().as_ref() == b"w:tbl" {
                    in_table = false;
                }
                if e.name().as_ref() == b"w:rPr" {
                    in_run_props = false;
                }
                if e.name().as_ref() == b"w:p" && in_paragraph && !in_table {
                    in_paragraph = false;
                    let text = current_paragraph.trim().to_string();
                    if !text.is_empty() {
                        if !result.is_empty() {
                            result.push('\n');
                        }
                        result.push_str(&text);
                    }
                    current_paragraph.clear();
                }
            }
            Ok(Event::Text(ref e)) => {
                if in_paragraph && !in_table {
                    current_paragraph.push_str(&e.unescape().unwrap_or_default());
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
            Ok(Event::End(e)) if e.name().as_ref() == b"w:t" => break,
            Ok(Event::Eof) => break,
            Err(_) => break,
            _ => {}
        }
        buf.clear();
    }

    Ok(text)
}

fn parse_tables(xml: &str) -> Result<String> {
    let mut reader = Reader::from_str(xml);

    let mut tables: Vec<String> = Vec::new();
    let mut current_table: Vec<Vec<String>> = Vec::new();
    let mut current_row: Vec<String> = Vec::new();
    let mut current_cell = String::new();
    let mut grid_span = 1;

    let mut buf = Vec::new();
    loop {
        match reader.read_event_into(&mut buf) {
            Ok(Event::Start(ref e)) => {
                match e.name().as_ref() {
                    b"w:tbl" => { current_table.clear(); }
                    b"w:tr" => { current_row.clear(); }
                    b"w:tc" => {
                        current_cell.clear();
                        grid_span = 1;
                    }
                    b"w:gridSpan" => {
                        if let Some(span_str) = get_attr(e, b"w:val") {
                            grid_span = span_str.parse::<usize>().unwrap_or(1);
                        }
                    }
                    b"w:t" => {
                        if let Ok(text) = read_text_content(&mut reader) {
                            current_cell.push_str(&text);
                        }
                    }
                    _ => {}
                }
            }
            Ok(Event::End(ref e)) => {
                match e.name().as_ref() {
                    b"w:tc" => {
                        // 如果 gridSpan > 1，插入多个空单元格来模拟合并
                        current_row.push(current_cell.clone());
                        for _ in 1..grid_span {
                            current_row.push(String::new());
                        }
                    }
                    b"w:tr" => {
                        if !current_row.is_empty() {
                            current_table.push(current_row.clone());
                        }
                    }
                    b"w:tbl" => {
                        if !current_table.is_empty() {
                            tables.push(format_table(&current_table));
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

    Ok(tables.join("\n\n"))
}

fn format_table(rows: &[Vec<String>]) -> String {
    if rows.is_empty() {
        return String::new();
    }

    // 找到最大列数，确保所有行列数一致
    let max_cols = rows.iter().map(|r| r.len()).max().unwrap_or(0);
    if max_cols == 0 {
        return String::new();
    }

    let mut output = String::new();

    // 输出所有行，使用 | col | col | 格式（与 markitdown 一致）
    for (i, row) in rows.iter().enumerate() {
        output.push('|');
        for col_idx in 0..max_cols {
            let cell = row.get(col_idx).map(|s| s.as_str()).unwrap_or("");
            let cell_text = if cell.trim().is_empty() {
                String::new()
            } else {
                cell.trim().replace('|', "\\|").replace('\n', " ")
            };
            output.push_str(&format!(" {} ", cell_text));
            output.push('|');
        }
        output.push('\n');

        // 表头分隔线
        if i == 0 {
            output.push('|');
            for _ in 0..max_cols {
                output.push_str(" --- |");
            }
            output.push('\n');
        }
    }

    output.trim_end().to_string()
}

fn get_attr(event: &quick_xml::events::BytesStart<'_>, name: &[u8]) -> Option<String> {
    for attr in event.attributes().flatten() {
        if attr.key.as_ref() == name {
            return Some(String::from_utf8_lossy(&attr.value).to_string());
        }
    }
    None
}
