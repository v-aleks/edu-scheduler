//! Перенос domain/import.rs: разбор XLS/XLSX-выгрузки поверх SheetJS.
(function (global) {
  'use strict';

  const D = global.EDU_DATE;
  const T = global.EDU_TEXT;
  const V = global.EDU_VALIDATION;

  const IMPORT_HEADERS = [
    'Дата',
    'Пара',
    'Поток',
    'Группа',
    'Дисциплина',
    'Номер темы',
    'Вид занятия',
    'Кафедра',
    'Преподаватели',
    'Аудитории',
  ];

  class ImportError extends Error {}

  function parseDepartmentNumber(value) {
    const trimmed = String(value == null ? '' : value).trim();
    if (trimmed === '' || !/^\d+$/.test(trimmed)) {
      throw new ImportError('Укажите номер кафедры одним целым числом');
    }
    return Number(trimmed);
  }

  function departmentNumbers(value) {
    const numbers = [];
    let digits = '';
    const text = String(value == null ? '' : value) + ' ';
    for (const character of text) {
      if (character >= '0' && character <= '9') {
        digits += character;
      } else if (digits !== '') {
        const number = Number(digits);
        if (!numbers.includes(number)) numbers.push(number);
        digits = '';
      }
    }
    return numbers;
  }

  function splitTeachers(value) {
    return String(value == null ? '' : value)
      .split(/[,;\n\r]/)
      .map(T.cleanText)
      .filter((name) => name !== '');
  }

  function headerMatches(expected, cellKey) {
    return (
      T.headerKey(expected) === cellKey ||
      (expected === 'Аудитории' && cellKey === T.headerKey('Аудитория'))
    );
  }

  function teacherNamesMatch(source, existing) {
    const normalize = (value) =>
      T.normalizeKey(value).replace(/\./g, ' ').split(/\s+/).filter(Boolean);
    const sourceTokens = normalize(source);
    const existingTokens = normalize(existing);
    if (!sourceTokens.length || !existingTokens.length) return false;
    if (sourceTokens.length === 1) return sourceTokens[0] === existingTokens[0];
    if (existingTokens.length < 2) return false;

    const arraysEqual = (a, b) => a.length === b.length && a.every((item, index) => item === b[index]);
    if (arraysEqual(sourceTokens, existingTokens)) return true;
    if (sourceTokens[0] !== existingTokens[0]) return false;

    const sourceRest = sourceTokens.slice(1);
    const existingRest = existingTokens.slice(1);
    if (!sourceRest.length || !existingRest.length) return false;
    if (sourceRest.length !== existingRest.length) return false;

    return sourceRest.every((sourceToken, index) => {
      const existingToken = existingRest[index];
      if (sourceToken === existingToken) return true;
      if (Array.from(sourceToken).length === 1) {
        return existingToken.startsWith(Array.from(sourceToken)[0]);
      }
      if (Array.from(existingToken).length === 1) {
        return sourceToken.startsWith(Array.from(existingToken)[0]);
      }
      return false;
    });
  }

  // --- Доступ к ячейкам листа ---

  function parseRef(ref) {
    if (!ref) return null;
    const match = /^([A-Z]+)(\d+)(?::([A-Z]+)(\d+))?$/.exec(ref);
    if (!match) return null;
    const columnOf = (letters) => {
      let result = 0;
      for (const character of letters) result = result * 26 + (character.charCodeAt(0) - 64);
      return result - 1;
    };
    return {
      firstRow: Number(match[2]) - 1,
      firstColumn: columnOf(match[1]),
      lastRow: match[4] ? Number(match[4]) - 1 : Number(match[2]) - 1,
      lastColumn: match[3] ? columnOf(match[3]) : columnOf(match[1]),
    };
  }

  function cellAddress(row, column) {
    let letters = '';
    let value = column + 1;
    while (value > 0) {
      const remainder = (value - 1) % 26;
      letters = String.fromCharCode(65 + remainder) + letters;
      value = Math.floor((value - 1) / 26);
    }
    return `${letters}${row + 1}`;
  }

  function makeSheetReader(worksheet) {
    const bounds = parseRef(worksheet['!ref']);
    const cellValue = (row, column) => {
      const cell = worksheet[cellAddress(row, column)];
      return cell ? cell.v : undefined;
    };

    // Значения объединённых диапазонов применяются ко всем ячейкам диапазона.
    const mergedValues = new Map();
    for (const region of worksheet['!merges'] || []) {
      const value = cellValue(region.s.r, region.s.c);
      if (value === undefined) continue;
      for (let row = region.s.r; row <= region.e.r; row += 1) {
        for (let column = region.s.c; column <= region.e.c; column += 1) {
          mergedValues.set(`${row}:${column}`, value);
        }
      }
    }

    function raw(row, column) {
      const key = `${row}:${column}`;
      if (mergedValues.has(key)) return mergedValues.get(key);
      return cellValue(row, column);
    }

    function text(row, column) {
      const value = raw(row, column);
      if (value == null) return '';
      if (value instanceof Date) {
        return `${String(value.getDate()).padStart(2, '0')}.${String(value.getMonth() + 1).padStart(2, '0')}.${value.getFullYear()}`;
      }
      if (typeof value === 'number') {
        if (Number.isFinite(value)) {
          return Number.isInteger(value) ? String(value) : String(value);
        }
        return '';
      }
      if (typeof value === 'boolean') return String(value);
      return String(value);
    }

    function date(row, column) {
      const value = raw(row, column);
      if (value instanceof Date) {
        return D.makeDate(value.getFullYear(), value.getMonth() + 1, value.getDate());
      }
      return parseTextDate(text(row, column));
    }

    return { bounds, text, date, raw };
  }

  function parseTextDate(value) {
    const trimmed = String(value == null ? '' : value).trim();
    let match = /^(\d{2})\.(\d{2})\.(\d{4})$/.exec(trimmed);
    if (!match) match = /^(\d{2})\/(\d{2})\/(\d{4})$/.exec(trimmed);
    if (!match) return null;
    const day = Number(match[1]);
    const month = Number(match[2]);
    const year = Number(match[3]);
    const date = D.makeDate(year, month, day);
    if (
      date.getUTCFullYear() !== year ||
      date.getUTCMonth() !== month - 1 ||
      date.getUTCDate() !== day
    ) {
      return null;
    }
    return date;
  }

  function findHeaderRow(reader) {
    if (!reader.bounds) return null;
    const { firstRow, lastRow, firstColumn, lastColumn } = reader.bounds;
    let best = null;
    let bestCount = 0;

    for (let row = firstRow; row <= lastRow; row += 1) {
      const columns = new Map();
      for (let column = firstColumn; column <= lastColumn; column += 1) {
        const key = T.headerKey(reader.text(row, column));
        if (key === '') continue;
        for (const header of IMPORT_HEADERS) {
          if (headerMatches(header, key) && !columns.has(header)) {
            columns.set(header, column);
            break;
          }
        }
      }
      if (columns.size === IMPORT_HEADERS.length) {
        return { row, columns };
      }
      if (columns.size > bestCount) {
        bestCount = columns.size;
        best = { row, columns };
      }
    }
    return best;
  }

  function openWorkbook(data) {
    // data: ArrayBuffer или Uint8Array
    const XLSX = global.XLSX;
    let workbook;
    try {
      workbook = XLSX.read(data, { type: 'array', cellDates: true, cellNF: false, cellText: false });
    } catch (error) {
      throw new ImportError(`Не удалось открыть книгу: ${error.message || error}`);
    }
    return workbook;
  }

  function importSheetNames(data) {
    const workbook = openWorkbook(data);
    return workbook.SheetNames.slice();
  }

  function readSheet(workbook, sheet) {
    const worksheet = workbook.Sheets[sheet];
    if (!worksheet) throw new ImportError(`В книге нет листа «${sheet}»`);
    return makeSheetReader(worksheet);
  }

  /// Читает выбранный лист и отбирает строки по точному вхождению номера кафедры.
  function parseImportSheet(data, sheet, department) {
    const departmentNumber = parseDepartmentNumber(department);
    const workbook = openWorkbook(data);
    if (!workbook.SheetNames.includes(sheet)) {
      throw new ImportError(`В книге нет листа «${sheet}»`);
    }
    const reader = readSheet(workbook, sheet);
    if (!reader.bounds) {
      throw new ImportError(`На листе «${sheet}» не найдены обязательные заголовки: ${IMPORT_HEADERS.join(', ')}`);
    }

    const found = findHeaderRow(reader);
    if (!found) {
      throw new ImportError(`На листе «${sheet}» не найдены обязательные заголовки: ${IMPORT_HEADERS.join(', ')}`);
    }
    if (found.columns.size !== IMPORT_HEADERS.length) {
      const missing = IMPORT_HEADERS.filter((header) => !found.columns.has(header)).join(', ');
      throw new ImportError(`На листе «${sheet}» не найдены обязательные заголовки: ${missing}`);
    }

    const { firstRow, lastRow } = reader.bounds;
    const headerRow = found.row;
    const columnOf = (header) => (found.columns.has(header) ? found.columns.get(header) : 0);
    const textOf = (row, header) => reader.text(row, columnOf(header));

    const parsed = { matchedRows: 0, lessons: [], skipped: [] };

    for (let row = headerRow + 1; row <= lastRow; row += 1) {
      const isHeaderRepeat = IMPORT_HEADERS.every((header) =>
        headerMatches(header, T.headerKey(textOf(row, header)))
      );
      if (isHeaderRepeat) continue;

      const lessonPresent = ['Поток', 'Группа', 'Дисциплина', 'Вид занятия', 'Преподаватели'].some(
        (header) => textOf(row, header).trim() !== ''
      );
      if (!lessonPresent) continue;

      const departmentText = textOf(row, 'Кафедра');
      if (departmentText.trim() === '') continue;

      const departments = departmentNumbers(departmentText);
      if (!departments.length) {
        parsed.skipped.push({
          row: row + 1,
          message: `Не удалось разобрать номера кафедр: «${T.cleanText(departmentText)}»`,
        });
        continue;
      }
      if (!departments.includes(departmentNumber)) continue;
      parsed.matchedRows += 1;

      const errors = [];
      const date = reader.date(row, columnOf('Дата'));
      if (!date) errors.push('не удалось прочитать дату');

      const orderText = textOf(row, 'Пара').trim();
      let order = null;
      if (/^\d+$/.test(orderText)) {
        const value = Number(orderText);
        if (value >= 1 && value <= 5) order = value;
      }
      if (order == null) errors.push('«Пара» должна быть целым числом от 1 до 5');

      const group = T.cleanText(textOf(row, 'Группа'));
      if (!group) errors.push('не указана группа');
      const subject = T.cleanText(textOf(row, 'Дисциплина'));
      if (!subject) errors.push('не указана дисциплина');
      const lessonType = T.cleanText(textOf(row, 'Вид занятия'));
      if (!lessonType) errors.push('не указан вид занятия');
      const teachers = splitTeachers(textOf(row, 'Преподаватели'));
      if (!teachers.length && departments.length === 1) errors.push('не указаны преподаватели');
      const topicNumber = T.cleanText(textOf(row, 'Номер темы'));
      const stream = T.cleanText(textOf(row, 'Поток'));
      const location = T.cleanText(textOf(row, 'Аудитории'));

      for (const [value, limit, label] of [
        [group, V.DICTIONARY_NAME_MAX, 'название группы'],
        [subject, V.DICTIONARY_NAME_MAX, 'название дисциплины'],
        [lessonType, V.DICTIONARY_NAME_MAX, 'название вида занятия'],
        [stream, V.DICTIONARY_NAME_MAX, 'название потока'],
        [location, V.DICTIONARY_NAME_MAX, 'название аудитории'],
        [topicNumber, V.SLOT_TOPIC_NUMBER_MAX, 'номер темы'],
      ]) {
        if (T.charCount(value) > limit) errors.push(`${label} длиннее ${limit} символов`);
      }
      for (const teacher of teachers) {
        if (T.charCount(teacher) > V.TEACHER_NAME_MAX) {
          errors.push(`ФИО преподавателя длиннее ${V.TEACHER_NAME_MAX} символов`);
        }
      }

      if (!errors.length) {
        parsed.lessons.push({
          row: row + 1,
          date,
          order,
          departments,
          stream: stream !== '' ? stream : null,
          group,
          subject,
          topicNumber,
          lessonType,
          teachers,
          location: location !== '' ? location : null,
        });
      } else {
        parsed.skipped.push({
          row: row + 1,
          message: `Ошибка в строке занятия: ${errors.join('; ')}`,
        });
      }
    }

    return parsed;
  }

  global.EDU_IMPORT_PARSE = {
    IMPORT_HEADERS,
    ImportError,
    parseDepartmentNumber,
    departmentNumbers,
    splitTeachers,
    teacherNamesMatch,
    parseTextDate,
    openWorkbook,
    importSheetNames,
    parseImportSheet,
  };
})(typeof window !== 'undefined' ? window : globalThis);