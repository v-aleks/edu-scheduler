//! Перенос export.rs: таблица месяца для выгрузки в XLSX (пишет SheetJS).
(function (global) {
  'use strict';

  const D = global.EDU_DATE;

  function monthDates(anchor) {
    const grid = D.monthGrid(anchor);
    const month = D.monthOf(anchor);
    const dates = [];
    for (const week of grid) {
      for (const date of week) {
        if (D.monthOf(date) === month) dates.push(date);
      }
    }
    return dates;
  }

  /// app: { anchor, teachers, daySlots(teacherId, date), slotGroupLabel(slot) }
  function buildTable(app) {
    const dates = monthDates(app.anchor);
    const dateHeaders = dates.map(
      (date) =>
        `${String(D.dayOf(date)).padStart(2, '0')}.${String(D.monthOf(date)).padStart(2, '0')} ${D.weekdayShortLabel(D.weekdayFromDate(date))}`
    );

    const rows = app.teachers.map((teacher) => ({
      teacher: global.EDU_VALIDATION.teacherDisplayName(teacher),
      cells: dates.map((date) =>
        app
          .daySlots(teacher.id, date)
          .map((slot) => `${slot.orderIndex} · ${app.slotGroupLabel(slot)}`)
          .join('\n')
      ),
    }));

    return { dateHeaders, rows };
  }

  function scheduleWorkbookBytes(table) {
    const XLSX = global.XLSX;
    const header = ['Преподаватель', ...table.dateHeaders];
    const sheetRows = [header];
    for (const row of table.rows) {
      sheetRows.push([row.teacher, ...row.cells]);
    }

    const worksheet = XLSX.utils.aoa_to_sheet(sheetRows, { cellDates: false });
    worksheet['!cols'] = [
      { wch: 36 },
      ...table.dateHeaders.map(() => ({ wch: 22 })),
    ];
    // Переносы строк внутри ячеек.
    const range = XLSX.utils.decode_range(worksheet['!ref']);
    for (let rowIndex = range.s.r; rowIndex <= range.e.r; rowIndex += 1) {
      for (let columnIndex = range.s.c; columnIndex <= range.e.c; columnIndex += 1) {
        const address = XLSX.utils.encode_cell({ r: rowIndex, c: columnIndex });
        if (worksheet[address]) worksheet[address].s = { alignment: { wrapText: true, vertical: 'top' } };
      }
    }

    const workbook = XLSX.utils.book_new();
    XLSX.utils.book_append_sheet(workbook, worksheet, 'Расписание');
    return XLSX.write(workbook, { type: 'array', bookType: 'xlsx' });
  }

  global.EDU_EXPORT = { monthDates, buildTable, scheduleWorkbookBytes };
})(typeof window !== 'undefined' ? window : globalThis);