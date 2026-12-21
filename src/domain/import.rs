//! Разбор XLS/XLSX-выгрузки расписания и отчёт о её импорте.

use std::collections::{BTreeMap, HashMap};
use std::fs::File;
use std::io::BufReader;
use std::path::Path;

use calamine::{Data, Dimensions, Range, Reader, Xls, Xlsx, open_workbook};
use chrono::NaiveDate;

use crate::domain::validation::{DICTIONARY_NAME_MAX, SLOT_TOPIC_NUMBER_MAX, TEACHER_NAME_MAX};

pub const IMPORT_HEADERS: [&str; 10] = [
    "Дата",
    "Пара",
    "Поток",
    "Группа",
    "Дисциплина",
    "Номер темы",
    "Вид занятия",
    "Кафедра",
    "Преподаватели",
    "Аудитории",
];

#[derive(Debug, thiserror::Error)]
pub enum ImportError {
    #[error("Выберите файл .xlsx или .xls")]
    UnsupportedFormat,
    #[error("Не удалось открыть книгу: {0}")]
    Workbook(String),
    #[error("В книге нет листа «{0}»")]
    MissingSheet(String),
    #[error("На листе «{sheet}» не найдены обязательные заголовки: {missing}")]
    MissingHeaders { sheet: String, missing: String },
    #[error("Укажите номер кафедры одним целым числом")]
    Department,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ImportIssue {
    pub row: u32,
    pub message: String,
}

impl std::fmt::Display for ImportIssue {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "Строка {}: {}", self.row, self.message)
    }
}

/// Строка файла, прошедшая отбор по кафедре и разбор значений.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SourceLesson {
    pub row: u32,
    pub date: NaiveDate,
    pub order: u8,
    pub departments: Vec<u32>,
    pub stream: Option<String>,
    pub group: String,
    pub subject: String,
    pub topic_number: String,
    pub lesson_type: String,
    pub teachers: Vec<String>,
    pub location: Option<String>,
}

#[derive(Debug, Clone, Default)]
pub struct ParsedImport {
    pub matched_rows: usize,
    pub lessons: Vec<SourceLesson>,
    pub skipped: Vec<ImportIssue>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ImportCreated {
    pub subjects: Vec<String>,
    pub slot_types: Vec<String>,
    pub streams: Vec<String>,
    pub groups: Vec<String>,
}

/// Результат планирования или выполнения импорта по уже разобранным строкам.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ImportReport {
    /// Для предпросмотра — число занятий, которые будут добавлены;
    /// после выполнения — число фактически добавленных занятий.
    pub accepted_rows: usize,
    pub existing_rows: usize,
    pub skipped: Vec<ImportIssue>,
    pub warnings: Vec<ImportIssue>,
    /// Для предпросмотра перечисляет справочники, которые будут созданы;
    /// после выполнения — справочники, которые фактически созданы.
    pub created: ImportCreated,
}

pub fn parse_department_number(value: &str) -> Result<u32, ImportError> {
    let value = value.trim();
    if value.is_empty() || !value.chars().all(|character| character.is_ascii_digit()) {
        return Err(ImportError::Department);
    }
    value.parse().map_err(|_| ImportError::Department)
}

/// Ключ для сопоставления названий, alias и частей ФИО.
pub fn normalize_key(value: &str) -> String {
    let lowered: String = value
        .trim()
        .chars()
        .flat_map(char::to_lowercase)
        .map(|character| if character == 'ё' { 'е' } else { character })
        .collect();
    lowered.split_whitespace().collect::<Vec<_>>().join(" ")
}

pub fn clean_text(value: &str) -> String {
    value.split_whitespace().collect::<Vec<_>>().join(" ")
}

pub fn canonical_alias(value: &str) -> String {
    normalize_key(value)
}

enum ImportWorkbook {
    Xls(Xls<BufReader<File>>),
    Xlsx(Xlsx<BufReader<File>>),
}

impl ImportWorkbook {
    fn sheet_names(&self) -> Vec<String> {
        match self {
            Self::Xls(workbook) => workbook.sheet_names().to_vec(),
            Self::Xlsx(workbook) => workbook.sheet_names().to_vec(),
        }
    }

    fn read_sheet(&mut self, sheet: &str) -> Result<(Range<Data>, Vec<Dimensions>), ImportError> {
        match self {
            Self::Xls(workbook) => {
                let range = workbook
                    .worksheet_range(sheet)
                    .map_err(|error| ImportError::Workbook(error.to_string()))?;
                let merged = workbook.worksheet_merge_cells(sheet).unwrap_or_default();
                Ok((range, merged))
            }
            Self::Xlsx(workbook) => {
                let merged = workbook
                    .worksheet_merge_cells(sheet)
                    .transpose()
                    .map_err(|error| ImportError::Workbook(error.to_string()))?
                    .unwrap_or_default();
                let range = workbook
                    .worksheet_range(sheet)
                    .map_err(|error| ImportError::Workbook(error.to_string()))?;
                Ok((range, merged))
            }
        }
    }
}

fn open_import_workbook(path: &Path) -> Result<ImportWorkbook, ImportError> {
    let extension = path
        .extension()
        .and_then(|extension| extension.to_str())
        .map(str::to_ascii_lowercase);
    match extension.as_deref() {
        Some("xls") => open_workbook::<Xls<_>, _>(path)
            .map(ImportWorkbook::Xls)
            .map_err(|error| ImportError::Workbook(error.to_string())),
        Some("xlsx") => open_workbook::<Xlsx<_>, _>(path)
            .map(ImportWorkbook::Xlsx)
            .map_err(|error| ImportError::Workbook(error.to_string())),
        _ => Err(ImportError::UnsupportedFormat),
    }
}

pub fn import_sheet_names(path: &Path) -> Result<Vec<String>, ImportError> {
    Ok(open_import_workbook(path)?.sheet_names())
}

fn data_text(value: &Data) -> String {
    match value {
        Data::Empty | Data::Error(_) => String::new(),
        Data::String(value) => value.clone(),
        Data::Int(value) => value.to_string(),
        Data::Float(value) if value.is_finite() => {
            if value.fract() == 0.0 {
                format!("{value:.0}")
            } else {
                value.to_string()
            }
        }
        Data::Float(_) => String::new(),
        Data::Bool(value) => value.to_string(),
        Data::DateTime(value) => value
            .as_datetime()
            .map(|value| value.date().format("%d.%m.%Y").to_string())
            .unwrap_or_default(),
        Data::DateTimeIso(value) => value.clone(),
        Data::DurationIso(value) => value.clone(),
    }
}

fn data_date(value: &Data) -> Option<NaiveDate> {
    match value {
        Data::DateTime(value) => value.as_datetime().map(|value| value.date()),
        Data::DateTimeIso(value) => {
            let date = value.get(..10).unwrap_or(value);
            NaiveDate::parse_from_str(date, "%Y-%m-%d").ok()
        }
        Data::String(value) => parse_text_date(value),
        _ => parse_text_date(&data_text(value)),
    }
}

fn parse_text_date(value: &str) -> Option<NaiveDate> {
    let value = value.trim();
    NaiveDate::parse_from_str(value, "%d.%m.%Y")
        .or_else(|_| NaiveDate::parse_from_str(value, "%d/%m/%Y"))
        .ok()
}

/// Выделяет отдельные номера кафедр из текста ячейки.
///
/// Номер — это самостоятельная последовательность цифр, поэтому `15`
/// находится в «12, 13, 15» и не находится в «115». Подписи и разделители
/// вокруг номеров не мешают отбору.
fn department_numbers(value: &str) -> Vec<u32> {
    let mut numbers = Vec::new();
    let mut digits = String::new();
    for character in value.chars().chain(std::iter::once(' ')) {
        if character.is_ascii_digit() {
            digits.push(character);
        } else if !digits.is_empty() {
            if let Ok(number) = digits.parse()
                && !numbers.contains(&number)
            {
                numbers.push(number);
            }
            digits.clear();
        }
    }
    numbers
}

fn split_teachers(value: &str) -> Vec<String> {
    value
        .split([',', ';', '\n', '\r'])
        .map(clean_text)
        .filter(|name| !name.is_empty())
        .collect()
}

/// Ключ заголовка не зависит от регистра, пробелов, переносов строк и
/// двоеточий, которыми иногда оформляют названия столбцов.
fn header_key(value: &str) -> String {
    normalize_key(value)
        .chars()
        .filter(|character| character.is_alphanumeric())
        .collect()
}

fn header_matches(expected: &str, cell_key: &str) -> bool {
    header_key(expected) == cell_key
        // В прежних выгрузках встречалось единственное число.
        || (expected == "Аудитории" && cell_key == header_key("Аудитория"))
}

/// Ищет строку со всеми обязательными заголовками по всему листу.
///
/// Над ней могут находиться название расписания, реквизиты документа и
/// пустые строки. Если полного набора нет, возвращается строка с наибольшим
/// числом найденных заголовков — по ней сообщение покажет недостающие.
fn find_header_row(
    range: &Range<Data>,
    merged_values: &HashMap<(u32, u32), Data>,
) -> Option<(u32, BTreeMap<&'static str, usize>)> {
    let (first_row, first_column) = range.start()?;
    let (last_row, last_column) = range.end()?;
    let mut best: Option<(u32, BTreeMap<&'static str, usize>)> = None;
    let mut best_count = 0;

    for row in first_row..=last_row {
        let mut columns = BTreeMap::new();
        for column in first_column..=last_column {
            let value = merged_values
                .get(&(row, column))
                .or_else(|| range.get_value((row, column)))
                .unwrap_or(&Data::Empty);
            let text = header_key(&data_text(value));
            if let Some(header) = IMPORT_HEADERS
                .iter()
                .find(|header| header_matches(header, &text))
            {
                columns.entry(*header).or_insert(column as usize);
            }
        }
        if columns.len() == IMPORT_HEADERS.len() {
            return Some((row, columns));
        }
        if columns.len() > best_count {
            best_count = columns.len();
            best = Some((row, columns));
        }
    }

    best
}

/// Читает выбранный лист XLS/XLSX и отбирает строки по точному вхождению номера кафедры.
pub fn parse_import_sheet(
    path: &Path,
    sheet: &str,
    department: &str,
) -> Result<ParsedImport, ImportError> {
    let department = parse_department_number(department)?;
    let mut workbook = open_import_workbook(path)?;
    if !workbook.sheet_names().iter().any(|name| name == sheet) {
        return Err(ImportError::MissingSheet(sheet.to_string()));
    }
    let (range, merged_regions) = workbook.read_sheet(sheet)?;
    let Some((first_row, _)) = range.start() else {
        return Err(ImportError::MissingHeaders {
            sheet: sheet.to_string(),
            missing: IMPORT_HEADERS.join(", "),
        });
    };
    let (last_row, _) = range.end().unwrap_or((first_row, 0));

    // calamine возвращает только верхние левые значения объединённых диапазонов.
    // Копируем их во все ячейки диапазона, не трогая обычные пустые ячейки.
    let mut merged_values: HashMap<(u32, u32), Data> = HashMap::new();
    for dimensions in merged_regions {
        let Some(value) = range.get_value(dimensions.start).cloned() else {
            continue;
        };
        for row in dimensions.start.0..=dimensions.end.0 {
            for column in dimensions.start.1..=dimensions.end.1 {
                merged_values.insert((row, column), value.clone());
            }
        }
    }
    let cell = |row: u32, column: u32| -> &Data {
        merged_values
            .get(&(row, column))
            .or_else(|| range.get_value((row, column)))
            .unwrap_or(&Data::Empty)
    };

    let Some((header_row, best_columns)) = find_header_row(&range, &merged_values) else {
        return Err(ImportError::MissingHeaders {
            sheet: sheet.to_string(),
            missing: IMPORT_HEADERS.join(", "),
        });
    };
    if best_columns.len() != IMPORT_HEADERS.len() {
        let missing = IMPORT_HEADERS
            .iter()
            .filter(|header| !best_columns.contains_key(*header))
            .copied()
            .collect::<Vec<_>>()
            .join(", ");
        return Err(ImportError::MissingHeaders {
            sheet: sheet.to_string(),
            missing,
        });
    }

    let column =
        |header: &str| -> u32 { best_columns.get(header).copied().unwrap_or_default() as u32 };
    let mut parsed = ParsedImport::default();

    for row in (header_row + 1)..=last_row {
        let text = |header: &str| data_text(cell(row, column(header)));
        let is_header_repeat = IMPORT_HEADERS
            .iter()
            .all(|header| header_matches(header, &header_key(&text(header))));
        if is_header_repeat {
            continue;
        }

        let date_cell = cell(row, column("Дата"));
        let lesson_present = [
            "Поток",
            "Группа",
            "Дисциплина",
            "Вид занятия",
            "Преподаватели",
        ]
        .iter()
        .any(|header| !text(header).trim().is_empty());
        if !lesson_present {
            continue;
        }

        let department_text = text("Кафедра");
        // Строка без номера кафедры к импорту не относится: это не ошибка
        // и она не должна засорять отчёт пропусков.
        if department_text.trim().is_empty() {
            continue;
        }
        let departments = department_numbers(&department_text);
        if departments.is_empty() {
            parsed.skipped.push(ImportIssue {
                row: row + 1,
                message: format!(
                    "Не удалось разобрать номера кафедр: «{}»",
                    clean_text(&department_text)
                ),
            });
            continue;
        }
        if !departments.contains(&department) {
            continue;
        }
        parsed.matched_rows += 1;

        let mut errors = Vec::new();
        let date = data_date(date_cell);
        if date.is_none() {
            errors.push("не удалось прочитать дату".to_string());
        }
        let order = text("Пара")
            .trim()
            .parse::<u8>()
            .ok()
            .filter(|value| (1..=5).contains(value));
        if order.is_none() {
            errors.push("«Пара» должна быть целым числом от 1 до 5".to_string());
        }

        let group = clean_text(&text("Группа"));
        if group.is_empty() {
            errors.push("не указана группа".to_string());
        }
        let subject = clean_text(&text("Дисциплина"));
        if subject.is_empty() {
            errors.push("не указана дисциплина".to_string());
        }
        let lesson_type = clean_text(&text("Вид занятия"));
        if lesson_type.is_empty() {
            errors.push("не указан вид занятия".to_string());
        }
        let teachers = split_teachers(&text("Преподаватели"));
        if teachers.is_empty() && departments.len() == 1 {
            errors.push("не указаны преподаватели".to_string());
        }
        let topic_number = clean_text(&text("Номер темы"));
        let stream = clean_text(&text("Поток"));
        let location = clean_text(&text("Аудитории"));

        for (value, limit, label) in [
            (&group, DICTIONARY_NAME_MAX, "название группы"),
            (&subject, DICTIONARY_NAME_MAX, "название дисциплины"),
            (&lesson_type, DICTIONARY_NAME_MAX, "название вида занятия"),
            (&stream, DICTIONARY_NAME_MAX, "название потока"),
            (&location, DICTIONARY_NAME_MAX, "название аудитории"),
            (&topic_number, SLOT_TOPIC_NUMBER_MAX, "номер темы"),
        ] {
            if value.chars().count() > limit {
                errors.push(format!("{label} длиннее {limit} символов"));
            }
        }
        for teacher in &teachers {
            if teacher.chars().count() > TEACHER_NAME_MAX {
                errors.push(format!(
                    "ФИО преподавателя длиннее {TEACHER_NAME_MAX} символов"
                ));
            }
        }

        if errors.is_empty() {
            parsed.lessons.push(SourceLesson {
                row: row + 1,
                date: date.expect("validated above"),
                order: order.expect("validated above"),
                departments: departments.clone(),
                stream: (!stream.is_empty()).then_some(stream),
                group,
                subject,
                topic_number,
                lesson_type,
                teachers,
                location: (!location.is_empty()).then_some(location),
            });
        } else {
            parsed.skipped.push(ImportIssue {
                row: row + 1,
                message: format!("Ошибка в строке занятия: {}", errors.join("; ")),
            });
        }
    }

    Ok(parsed)
}

/// Строгое сравнение преподавателя из файла с записью справочника.
///
/// Сначала проверяется полное совпадение имени. Затем допускаются сокращения:
/// фамилия должна совпасть целиком, а имя и отчество могут быть заданы
/// инициалами. Если в файле указана только фамилия, подходят записи с этой
/// фамилией; выбор допустим только при единственном таком преподавателе.
pub fn teacher_names_match(source: &str, existing: &str) -> bool {
    let source = normalize_key(source).replace('.', " ");
    let existing = normalize_key(existing).replace('.', " ");
    let source_tokens: Vec<&str> = source.split_whitespace().collect();
    let existing_tokens: Vec<&str> = existing.split_whitespace().collect();
    if source_tokens.is_empty() || existing_tokens.is_empty() {
        return false;
    }
    if source_tokens.len() == 1 {
        return source_tokens[0] == existing_tokens[0];
    }
    if existing_tokens.len() < 2 {
        return false;
    }
    if source_tokens == existing_tokens {
        return true;
    }
    if source_tokens[0] != existing_tokens[0] {
        return false;
    }
    let source_rest = &source_tokens[1..];
    let existing_rest = &existing_tokens[1..];
    if source_rest.is_empty() || existing_rest.is_empty() {
        return false;
    }
    if source_rest.len() != existing_rest.len() {
        return false;
    }
    source_rest
        .iter()
        .zip(existing_rest)
        .all(|(source, existing)| {
            source == existing
                || (source.chars().count() == 1
                    && existing.starts_with(source.chars().next().unwrap_or_default()))
                || (existing.chars().count() == 1
                    && source.starts_with(existing.chars().next().unwrap_or_default()))
        })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn department_is_parsed_as_membership_not_substring() {
        assert_eq!(department_numbers("12, 15, 13"), vec![12, 15, 13]);
        assert_eq!(department_numbers("12\n15"), vec![12, 15]);
        assert!(!department_numbers("12, 15").contains(&1));
        assert!(!department_numbers("115").contains(&15));
        assert!(department_numbers("12, 13, 15").contains(&12));
        assert!(department_numbers("12, 13, 15").contains(&13));
        assert!(department_numbers("12, 13, 15").contains(&15));
        assert!(department_numbers("кафедра 12; 13; 15").contains(&13));
        assert!(department_numbers("«12», «13», «15»").contains(&12));
        assert!(!department_numbers("112, 13, 15").contains(&12));
        assert_eq!(department_numbers("12; кафедра"), vec![12]);
        assert_eq!(parse_department_number(" 015 ").unwrap(), 15);
        assert!(parse_department_number("15, 16").is_err());
    }

    #[test]
    fn teachers_are_split_into_people() {
        assert_eq!(
            split_teachers("Полевщиков И.В.,\nПашенко С.Р.; Петров С.Н."),
            vec!["Полевщиков И.В.", "Пашенко С.Р.", "Петров С.Н."]
        );
    }

    #[test]
    fn abbreviated_teacher_matches_only_by_surname_and_every_initial() {
        assert!(teacher_names_match(
            "Стрежнев Е.Г.",
            "Стрежнев Евгений Геннадьевич"
        ));
        assert!(teacher_names_match(
            "Стрежнев Евгений Геннадьевич",
            "Стрежнев Е.Г."
        ));
        assert!(teacher_names_match("Стрежнев Е.Г.", "стрежнев е. г."));
        assert!(teacher_names_match(
            "Емельянов",
            "Емельянов Александр Александрович"
        ));
        assert!(teacher_names_match("Емельянов", "Емельянов"));
        assert!(!teacher_names_match("Стрежнев Е.Г.", "Стрежнев"));
        assert!(!teacher_names_match("Стрежнев Е.Г.", "Стрежнев Е.П."));
        assert!(!teacher_names_match("Стрежнева Е.Г.", "Стрежнев Е.Г."));
    }

    #[test]
    fn reads_fixture_with_merged_date_and_exact_department_filter() {
        let path =
            Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/import-schedule.xlsx");
        let parsed = parse_import_sheet(&path, "Расписание", "15").unwrap();
        assert_eq!(parsed.matched_rows, 8);
        assert_eq!(parsed.lessons.len(), 8);
        assert!(parsed.skipped.is_empty());

        let first = parsed.lessons.iter().find(|row| row.row == 3).unwrap();
        assert_eq!(first.date, NaiveDate::from_ymd_opt(2026, 9, 1).unwrap());
        assert_eq!(first.order, 1);
        assert_eq!(first.group, "ПМО-111");
        assert_eq!(first.teachers.len(), 2);
        assert_eq!(first.teachers[1], "Петров П.П.");

        // Третья строка имеет кафедру 115: номер 15 не должен найтись подстрокой.
        assert!(!parsed.lessons.iter().any(|row| row.row == 5));
        // Строка 12 не имеет номера кафедры и молча пропускается.
        assert!(!parsed.lessons.iter().any(|row| row.row == 12));

        // Дата A6:A7 объединена и должна достаться обеим строкам.
        let merged = parsed.lessons.iter().find(|row| row.row == 7).unwrap();
        assert_eq!(merged.date, NaiveDate::from_ymd_opt(2026, 9, 3).unwrap());
        assert_eq!(merged.order, 4);
        assert_eq!(merged.group, "ПМО-112");

        let excel_date = parsed.lessons.iter().find(|row| row.row == 4).unwrap();
        assert_eq!(
            excel_date.date,
            NaiveDate::from_ymd_opt(2026, 9, 2).unwrap()
        );

        let other = parse_import_sheet(&path, "Другой лист", "15").unwrap();
        assert_eq!(other.lessons.len(), 1);
        assert_eq!(other.lessons[0].group, "ДРУГ-1");
        assert_eq!(
            import_sheet_names(&path).unwrap(),
            vec!["Расписание".to_string(), "Другой лист".to_string()]
        );
    }

    #[test]
    fn fixture_imports_multi_department_row_when_any_listed_number_is_selected() {
        let path =
            Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/import-schedule.xlsx");
        for department in ["12", "13", "15"] {
            let parsed = parse_import_sheet(&path, "Расписание", department).unwrap();
            assert!(parsed.lessons.iter().any(|lesson| lesson.row == 3));
        }
        let selected_12 = parse_import_sheet(&path, "Расписание", "12").unwrap();
        assert_eq!(selected_12.matched_rows, 1);
        assert_eq!(selected_12.lessons.len(), 1);
        assert_eq!(selected_12.lessons[0].row, 3);
    }

    #[test]
    fn reads_legacy_xls_with_merged_date_and_multiple_departments() {
        let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/import-schedule.xls");
        assert_eq!(
            import_sheet_names(&path).unwrap(),
            vec!["Расписание".to_string()]
        );
        let parsed = parse_import_sheet(&path, "Расписание", "12").unwrap();
        assert_eq!(parsed.matched_rows, 2);
        assert_eq!(parsed.lessons.len(), 2);
        assert!(
            parsed
                .lessons
                .iter()
                .all(|lesson| lesson.row == 2 || lesson.row == 3)
        );
        assert!(
            parsed
                .lessons
                .iter()
                .all(|lesson| lesson.date == NaiveDate::from_ymd_opt(2026, 9, 1).unwrap())
        );
        assert_eq!(parsed.lessons[0].group, "ПМО-111");
        assert_eq!(parsed.lessons[1].group, "ПМО-112");

        let selected_13 = parse_import_sheet(&path, "Расписание", "13").unwrap();
        assert_eq!(selected_13.lessons.len(), 2);
        let selected_15 = parse_import_sheet(&path, "Расписание", "15").unwrap();
        assert_eq!(selected_15.lessons.len(), 2);
        assert!(!selected_15.lessons.iter().any(|lesson| lesson.row == 4));
    }

    #[test]
    fn finds_header_row_below_title_and_approval_block() {
        let path =
            Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/import-header-below.xlsx");
        let parsed = parse_import_sheet(&path, "Расписание", "12").unwrap();
        assert_eq!(parsed.matched_rows, 1);
        assert_eq!(parsed.lessons.len(), 1);
        let lesson = &parsed.lessons[0];
        assert_eq!(lesson.row, 6);
        assert_eq!(lesson.date, NaiveDate::from_ymd_opt(2027, 1, 12).unwrap());
        assert_eq!(lesson.group, "ТЕСТ-1");
        assert_eq!(lesson.topic_number, "1.1");
        assert_eq!(lesson.lesson_type, "л");
        assert_eq!(lesson.location.as_deref(), Some("435"));
    }
}
