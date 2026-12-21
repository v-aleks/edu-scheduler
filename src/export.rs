//! Выгрузка упрощённого расписания в XLSX: преподаватели, дни месяца и слоты.

use std::fs;
use std::path::Path;

use chrono::{Datelike, NaiveDate};

use crate::app::App;
use crate::domain::date::month_grid;
use crate::domain::model::Weekday;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ExportRow {
    pub teacher: String,
    pub cells: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ExportTable {
    pub date_headers: Vec<String>,
    pub rows: Vec<ExportRow>,
}

pub fn build_table(app: &App) -> ExportTable {
    let dates = month_dates(app.anchor);
    let date_headers = dates
        .iter()
        .map(|date| {
            format!(
                "{:02}.{:02} {}",
                date.day(),
                date.month(),
                Weekday::from_date(*date).short_label()
            )
        })
        .collect();

    let rows = app
        .teachers
        .iter()
        .map(|teacher| {
            let cells = dates
                .iter()
                .map(|date| {
                    app.day_slots(teacher.id, *date)
                        .into_iter()
                        .map(|slot| {
                            format!("{} · {}", slot.order_index, app.slot_group_label(slot))
                        })
                        .collect::<Vec<_>>()
                        .join("\n")
                })
                .collect();
            ExportRow {
                teacher: teacher.display_name().to_string(),
                cells,
            }
        })
        .collect();

    ExportTable { date_headers, rows }
}

fn month_dates(anchor: NaiveDate) -> Vec<NaiveDate> {
    month_grid(anchor)
        .into_iter()
        .flatten()
        .filter(|date| date.month() == anchor.month())
        .collect()
}

pub fn write_schedule_xlsx(path: &Path, table: &ExportTable) -> std::io::Result<()> {
    if let Some(parent) = path.parent()
        && !parent.as_os_str().is_empty()
    {
        fs::create_dir_all(parent)?;
    }
    fs::write(path, schedule_xlsx_bytes(table))
}

pub fn schedule_xlsx_bytes(table: &ExportTable) -> Vec<u8> {
    let sheet = worksheet_xml(table);
    let files: [(&str, &[u8]); 6] = [
        ("[Content_Types].xml", CONTENT_TYPES.as_bytes()),
        ("_rels/.rels", ROOT_RELS.as_bytes()),
        ("xl/workbook.xml", WORKBOOK.as_bytes()),
        ("xl/_rels/workbook.xml.rels", WORKBOOK_RELS.as_bytes()),
        ("xl/styles.xml", STYLES.as_bytes()),
        ("xl/worksheets/sheet1.xml", sheet.as_bytes()),
    ];
    zip_stored(&files)
}

fn worksheet_xml(table: &ExportTable) -> String {
    let last_column = column_name(table.date_headers.len());
    let mut xml = format!(
        r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<worksheet xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main">
<dimension ref="A1:{last_column}{}"/>
<sheetViews><sheetView workbookViewId="0"><pane ySplit="1" topLeftCell="A2" activePane="bottomLeft" state="frozen"/></sheetView></sheetViews>
<cols><col min="1" max="1" width="36" customWidth="1"/><col min="2" max="{}" width="22" customWidth="1"/></cols>
<sheetData>
"#,
        table.rows.len() + 1,
        table.date_headers.len() + 1
    );

    xml.push_str(r#"<row r="1">"#);
    xml.push_str(&inline_cell(1, 0, "Преподаватель", Some(1)));
    for (index, header) in table.date_headers.iter().enumerate() {
        xml.push_str(&inline_cell(1, index + 1, header, Some(1)));
    }
    xml.push_str("</row>");

    for (row_index, item) in table.rows.iter().enumerate() {
        let row_number = row_index + 2;
        xml.push_str(&format!(r#"<row r="{row_number}">"#));
        xml.push_str(&inline_cell(row_number, 0, &item.teacher, Some(2)));
        for (column_index, value) in item.cells.iter().enumerate() {
            xml.push_str(&inline_cell(row_number, column_index + 1, value, Some(2)));
        }
        xml.push_str("</row>");
    }

    xml.push_str("</sheetData></worksheet>");
    xml
}

fn column_name(index: usize) -> String {
    let mut number = index + 1;
    let mut letters = Vec::new();
    while number > 0 {
        let remainder = (number - 1) % 26;
        letters.push(char::from(b'A' + remainder as u8));
        number = (number - 1) / 26;
    }
    letters.into_iter().rev().collect()
}

fn inline_cell(row: usize, column: usize, value: &str, style: Option<u8>) -> String {
    let reference = format!("{}{row}", column_name(column));
    let style = style
        .map(|style| format!(r#" s="{style}""#))
        .unwrap_or_default();
    format!(
        r#"<c r="{reference}" t="inlineStr"{style}><is><t xml:space="preserve">{}</t></is></c>"#,
        xml_escape(value)
    )
}

fn xml_escape(value: &str) -> String {
    let mut escaped = String::with_capacity(value.len());
    for character in value.chars() {
        match character {
            '&' => escaped.push_str("&amp;"),
            '<' => escaped.push_str("&lt;"),
            '>' => escaped.push_str("&gt;"),
            '"' => escaped.push_str("&quot;"),
            '\'' => escaped.push_str("&apos;"),
            character if character.is_control() && !matches!(character, '\n' | '\r' | '\t') => {}
            character => escaped.push(character),
        }
    }
    escaped
}

fn crc32(data: &[u8]) -> u32 {
    let mut crc = 0xFFFF_FFFF_u32;
    for byte in data {
        crc ^= u32::from(*byte);
        for _ in 0..8 {
            let mask = if crc & 1 != 0 { 0xEDB8_8320 } else { 0 };
            crc = (crc >> 1) ^ mask;
        }
    }
    !crc
}

fn push_u16(output: &mut Vec<u8>, value: u16) {
    output.extend_from_slice(&value.to_le_bytes());
}

fn push_u32(output: &mut Vec<u8>, value: u32) {
    output.extend_from_slice(&value.to_le_bytes());
}

/// Minimal ZIP writer with stored (uncompressed) entries. XLSX is a ZIP of XML
/// parts, so no external spreadsheet or compression dependency is required.
fn zip_stored(files: &[(&str, &[u8])]) -> Vec<u8> {
    const DOS_TIME: u16 = 0;
    const DOS_DATE: u16 = ((2020 - 1980) << 9) | (1 << 5) | 1;

    let mut output = Vec::new();
    let mut central = Vec::new();

    for (name, data) in files {
        let offset = output.len() as u32;
        let crc = crc32(data);
        let size = data.len() as u32;
        let name_bytes = name.as_bytes();

        push_u32(&mut output, 0x0403_4B50);
        push_u16(&mut output, 20);
        push_u16(&mut output, 0x0800);
        push_u16(&mut output, 0);
        push_u16(&mut output, DOS_TIME);
        push_u16(&mut output, DOS_DATE);
        push_u32(&mut output, crc);
        push_u32(&mut output, size);
        push_u32(&mut output, size);
        push_u16(&mut output, name_bytes.len() as u16);
        push_u16(&mut output, 0);
        output.extend_from_slice(name_bytes);
        output.extend_from_slice(data);

        push_u32(&mut central, 0x0201_4B50);
        push_u16(&mut central, 20);
        push_u16(&mut central, 20);
        push_u16(&mut central, 0x0800);
        push_u16(&mut central, 0);
        push_u16(&mut central, DOS_TIME);
        push_u16(&mut central, DOS_DATE);
        push_u32(&mut central, crc);
        push_u32(&mut central, size);
        push_u32(&mut central, size);
        push_u16(&mut central, name_bytes.len() as u16);
        push_u16(&mut central, 0);
        push_u16(&mut central, 0);
        push_u16(&mut central, 0);
        push_u16(&mut central, 0);
        push_u32(&mut central, 0);
        push_u32(&mut central, offset);
        central.extend_from_slice(name_bytes);
    }

    let central_offset = output.len() as u32;
    let central_size = central.len() as u32;
    output.extend_from_slice(&central);

    push_u32(&mut output, 0x0605_4B50);
    push_u16(&mut output, 0);
    push_u16(&mut output, 0);
    push_u16(&mut output, files.len() as u16);
    push_u16(&mut output, files.len() as u16);
    push_u32(&mut output, central_size);
    push_u32(&mut output, central_offset);
    push_u16(&mut output, 0);
    output
}

const CONTENT_TYPES: &str = r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types">
<Default Extension="rels" ContentType="application/vnd.openxmlformats-package.relationships+xml"/>
<Default Extension="xml" ContentType="application/xml"/>
<Override PartName="/xl/workbook.xml" ContentType="application/vnd.openxmlformats-officedocument.spreadsheetml.sheet.main+xml"/>
<Override PartName="/xl/worksheets/sheet1.xml" ContentType="application/vnd.openxmlformats-officedocument.spreadsheetml.worksheet+xml"/>
<Override PartName="/xl/styles.xml" ContentType="application/vnd.openxmlformats-officedocument.spreadsheetml.styles+xml"/>
</Types>"#;

const ROOT_RELS: &str = r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships">
<Relationship Id="rId1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/officeDocument" Target="xl/workbook.xml"/>
</Relationships>"#;

const WORKBOOK: &str = r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<workbook xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main" xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships">
<sheets><sheet name="Расписание" sheetId="1" r:id="rId1"/></sheets>
</workbook>"#;

const WORKBOOK_RELS: &str = r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships">
<Relationship Id="rId1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/worksheet" Target="worksheets/sheet1.xml"/>
<Relationship Id="rId2" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/styles" Target="styles.xml"/>
</Relationships>"#;

const STYLES: &str = r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<styleSheet xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main">
<fonts count="2"><font><sz val="11"/><name val="Calibri"/></font><font><b/><sz val="11"/><name val="Calibri"/></font></fonts>
<fills count="2"><fill><patternFill patternType="none"/></fill><fill><patternFill patternType="gray125"/></fill></fills>
<borders count="1"><border><left/><right/><top/><bottom/><diagonal/></border></borders>
<cellStyleXfs count="1"><xf numFmtId="0" fontId="0" fillId="0" borderId="0"/></cellStyleXfs>
<cellXfs count="3"><xf numFmtId="0" fontId="0" fillId="0" borderId="0" xfId="0"/><xf numFmtId="0" fontId="1" fillId="0" borderId="0" xfId="0" applyFont="1" applyAlignment="1"><alignment wrapText="1" vertical="center"/></xf><xf numFmtId="0" fontId="0" fillId="0" borderId="0" xfId="0" applyAlignment="1"><alignment wrapText="1" vertical="top"/></xf></cellXfs>
<cellStyles count="1"><cellStyle name="Normal" xfId="0" builtinId="0"/></cellStyles>
</styleSheet>"#;

#[cfg(test)]
mod tests {
    use super::*;
    use crate::db::Database;
    use crate::domain::validation::{SlotCandidate, ValidatedGroup, ValidatedTeacher};

    fn app_with_data() -> App {
        let mut app = App::with_database(
            Database::open_in_memory().unwrap(),
            std::path::PathBuf::from(":memory:"),
        );
        let teacher = app
            .db
            .as_mut()
            .unwrap()
            .save_teacher(&ValidatedTeacher {
                id: None,
                name: "Иванов".into(),
                subject_ids: Vec::new(),
                position_id: None,
                rate_bp: 10_000,
                note: String::new(),
                color: "#2563EB".into(),
            })
            .unwrap();
        app.db
            .as_mut()
            .unwrap()
            .save_teacher(&ValidatedTeacher {
                id: None,
                name: "Петров".into(),
                subject_ids: Vec::new(),
                position_id: None,
                rate_bp: 10_000,
                note: String::new(),
                color: "#059669".into(),
            })
            .unwrap();
        let group = app
            .db
            .as_mut()
            .unwrap()
            .save_group(&ValidatedGroup {
                id: None,
                name: "ИС-21".into(),
                stream_id: None,
            })
            .unwrap();
        app.db
            .as_mut()
            .unwrap()
            .save_slot(&SlotCandidate {
                id: None,
                weekday: Weekday::Monday,
                once_date: Some(chrono::NaiveDate::from_ymd_opt(2026, 12, 7).unwrap()),
                order_index: 1,
                type_id: 1,
                duration_minutes: 90,
                rating: None,
                location_id: None,
                subject_id: None,
                topic_number: String::new(),
                description: String::new(),
                teacher_ids: vec![teacher],
                group_ids: vec![group],
            })
            .unwrap();
        app.reload().unwrap();
        app.anchor = chrono::NaiveDate::from_ymd_opt(2026, 12, 16).unwrap();
        app
    }

    #[test]
    fn builds_month_headers_and_slot_cells() {
        let app = app_with_data();
        let table = build_table(&app);
        assert_eq!(table.date_headers.len(), 31);
        assert_eq!(table.date_headers[0], "01.12 Вт");
        assert_eq!(table.rows.len(), 2);
        assert_eq!(table.rows[0].teacher, "Иванов");
        assert_eq!(table.rows[0].cells.len(), 31);
        assert_eq!(table.rows[0].cells[6], "1 · ИС-21");
        assert_eq!(table.rows[0].cells[0], "");
        assert_eq!(table.rows[1].teacher, "Петров");
        assert!(table.rows[1].cells.iter().all(String::is_empty));
    }

    #[test]
    fn column_names_cover_end_of_month() {
        assert_eq!(column_name(0), "A");
        assert_eq!(column_name(25), "Z");
        assert_eq!(column_name(26), "AA");
        assert_eq!(column_name(31), "AF");
    }

    #[test]
    fn writes_valid_zip_container_with_month_grid() {
        let table = ExportTable {
            date_headers: vec!["01.12 Вт".into(), "02.12 Ср".into()],
            rows: vec![ExportRow {
                teacher: "Иванов & Ко".into(),
                cells: vec!["1 · ИС-21\n2 · ИС-22".into(), String::new()],
            }],
        };
        let bytes = schedule_xlsx_bytes(&table);
        assert_eq!(&bytes[..4], b"PK\x03\x04");
        let text = String::from_utf8_lossy(&bytes);
        assert!(text.contains("xl/worksheets/sheet1.xml"));
        assert!(text.contains("Преподаватель"));
        assert!(text.contains("01.12 Вт"));
        assert!(text.contains("Иванов &amp; Ко"));
        assert!(text.contains("1 · ИС-21\n2 · ИС-22"));
        assert!(text.contains("wrapText"));
    }
}
