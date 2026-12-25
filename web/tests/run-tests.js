#!/usr/bin/env node
// Тесты доменной логики, портированные из набора Rust (src/domain/*, src/db/*).
'use strict';

const fs = require('fs');
const path = require('path');
const vm = require('vm');

const root = path.join(__dirname, '..');
const srcDir = path.join(root, 'src');
const fixtures = path.join(root, '..', 'tests', 'fixtures');

function load(file) {
  vm.runInThisContext(fs.readFileSync(file, 'utf8'), { filename: file });
}

load(path.join(root, 'xlsx.full.min.js'));
for (const name of [
  'date.js', 'text.js', 'validation.js', 'workload.js',
  'import-parse.js', 'text.js',
]) {
  load(path.join(srcDir, name));
}

const D = globalThis.EDU_DATE;
const T = globalThis.EDU_TEXT;
const V = globalThis.EDU_VALIDATION;
const W = globalThis.EDU_WORKLOAD;
const P = globalThis.EDU_IMPORT_PARSE;

let passed = 0;
const failures = [];

function check(name, condition, detail) {
  if (condition) {
    passed += 1;
  } else {
    failures.push(`${name}${detail ? `: ${detail}` : ''}`);
  }
}

function eq(name, actual, expected) {
  const same = JSON.stringify(actual) === JSON.stringify(expected);
  check(name, same, same ? '' : `ожидалось ${JSON.stringify(expected)}, получено ${JSON.stringify(actual)}`);
}

function date(year, month, day) {
  return D.makeDate(year, month, day);
}

function iso(year, month, day) {
  return D.toIso(date(year, month, day));
}

// --- Даты ---

check('week_starts_on_monday', D.toIso(D.weekStart(date(2026, 11, 18))) === iso(2026, 11, 16));
eq(
  'week_dates',
  D.weekDates(date(2026, 11, 18)).map(D.toIso),
  ['2026-11-16', '2026-11-17', '2026-11-18', '2026-11-19', '2026-11-20', '2026-11-21', '2026-11-22']
);

const grid = D.monthGrid(date(2026, 11, 18));
check(
  'month_grid_has_six_full_weeks',
  D.toIso(grid[0][0]) === iso(2026, 10, 26) && D.toIso(grid[5][6]) === iso(2026, 12, 6)
);
const leap = D.monthGrid(date(2024, 2, 10));
check(
  'month_grid_leap_february',
  D.toIso(leap[0][0]) === iso(2024, 1, 29) &&
    leap.flat().some((day) => D.toIso(day) === iso(2024, 2, 29))
);

check('format_week_range_same_month', D.formatWeekRange(date(2026, 11, 16)) === '16 – 22 ноября 2026');
check(
  'format_week_range_cross_month',
  D.formatWeekRange(date(2026, 11, 30)) === '30 ноября – 6 декабря 2026'
);
check(
  'format_week_range_cross_year',
  D.formatWeekRange(date(2025, 12, 29)) === '29 декабря 2025 – 4 января 2026'
);

check('shift_month_clamp', D.toIso(D.shiftMonth(date(2026, 1, 31), 1)) === iso(2026, 2, 28));
check('shift_month_leap', D.toIso(D.shiftMonth(date(2024, 2, 29), 1)) === iso(2024, 3, 29));
check('shift_month_back', D.toIso(D.shiftMonth(date(2026, 1, 15), -1)) === iso(2025, 12, 15));
check('shift_month_forward', D.toIso(D.shiftMonth(date(2026, 12, 15), 1)) === iso(2027, 1, 15));

eq(
  'month_bounds',
  D.monthBounds(date(2026, 12, 15)).map(D.toIso),
  [iso(2026, 12, 1), iso(2026, 12, 31)]
);
eq(
  'month_bounds_leap',
  D.monthBounds(date(2024, 2, 10)).map(D.toIso),
  [iso(2024, 2, 1), iso(2024, 2, 29)]
);

check('parse_date_input_empty', D.parseDateInput('').ok && D.parseDateInput('   ').value === null);
check(
  'parse_date_input_valid',
  D.toIso(D.parseDateInput('31.12.2026').value) === iso(2026, 12, 31)
);
check('parse_date_input_wrong_format', !D.parseDateInput('2026-12-31').ok);
check('parse_date_input_invalid', !D.parseDateInput('29.02.2025').ok);
check('format_date_input', D.formatDateInput(date(2026, 1, 5)) === '05.01.2026');
check('format_db_date', D.formatDbDate(date(2026, 1, 5)) === '2026-01-05');
check('parse_db_date', D.toIso(D.parseDbDate('2026-01-05')) === iso(2026, 1, 5));
check('parse_db_date_invalid', D.parseDbDate('05.01.2026') === null);
check('format_month', D.formatMonth(date(2026, 11, 18)) === 'Ноябрь 2026');
check('format_duration', D.formatDuration(10) === '10 мин');
check('format_duration_hour', D.formatDuration(60) === '1 ч');
check('format_duration_hour_min', D.formatDuration(90) === '1 ч 30 мин');

// --- Валидация ---

const teacher = (id, name) => ({
  id,
  name,
  subjectIds: [],
  positionId: null,
  rateBp: 10000,
  note: '',
  color: '#2563EB',
});
const group = (id, name) => ({ id, name, streamId: null });
const slotType = (id) => ({ id, name: 'Занятие', alias: '', countsAsLesson: true });
const location = (id) => ({ id, name: 'Аудитория 101' });

function slot(id, weekday, order, teacherIds) {
  return {
    id,
    weekday,
    onceDate: null,
    orderIndex: order,
    typeId: 1,
    durationMinutes: 90,
    rating: null,
    locationId: 1,
    subjectId: null,
    topicNumber: '',
    description: '',
    teacherIds,
    groupIds: [],
  };
}

{
  const types = [slotType(1)];
  const draft = Object.assign(V.defaultSlotDraft(), {
    typeId: 1,
    order: '6',
    duration: '0',
    rating: '9',
  });
  const result = V.validateSlotDraft(draft, [], [], types, [], []);
  check('slot_validation_rejects', !result.ok);
  if (!result.ok) {
    check('slot_order_error', result.errors.some((error) => error.includes('Порядок')));
    check('slot_duration_error', result.errors.some((error) => error.includes('Длительность')));
    check('slot_rating_error', result.errors.some((error) => error.includes('Рейтинг')));
  }

  const valid = Object.assign(V.defaultSlotDraft(), {
    typeId: 1,
    rating: '5',
    onceDate: '01.12.2026',
  });
  const ok = V.validateSlotDraft(valid, [], [], types, [], []);
  check('slot_validation_accepts', ok.ok);
  if (ok.ok) {
    check('slot_order_value', ok.value.orderIndex === 1);
    check('slot_rating_value', ok.value.rating === 5);
    check('slot_duration_value', ok.value.durationMinutes === 90);
  }
}

{
  const draft = Object.assign(V.defaultSlotDraft(), {
    typeId: 1,
    locationId: 9,
    onceDate: '01.12.2026',
  });
  const result = V.validateSlotDraft(draft, [], [], [slotType(1)], [location(1)], []);
  check('slot_unknown_location', !result.ok && result.errors.some((error) => error.includes('место')));
}

{
  const teachers = [teacher(1, 'Иванов'), teacher(2, 'Петров')];
  const groups = [group(5, 'ИС-1')];
  const first = slot(10, 1, 1, [1]);
  first.groupIds = [5];
  const existing = [first, slot(11, 1, 2, [1]), slot(12, 2, 1, [2])];
  const draft = Object.assign(V.defaultSlotDraft(), {
    typeId: 1,
    weekday: 1,
    onceDate: '07.12.2026',
    order: '1',
    teacherIds: [1, 2],
    groupIds: [5],
  });
  const candidate = V.validateSlotDraft(draft, teachers, groups, [slotType(1)], [], []).value;
  const conflicts = V.findConflicts(candidate, existing, teachers, groups);
  check('conflicts_count', conflicts.length === 2, `получено ${conflicts.length}`);
  check('conflict_teacher', conflicts.some((conflict) => conflict.message.includes('Иванов')));
  check('conflict_group', conflicts.some((conflict) => conflict.message.includes('ИС-1')));
  check(
    'conflict_has_date',
    conflicts.every((conflict) => conflict.message.includes('07.12.2026'))
  );
  check(
    'conflict_has_no_weekday',
    conflicts.every((conflict) => !conflict.message.includes('день «'))
  );
}

{
  const teachers = [teacher(1, 'Иванов')];
  const groups = [group(5, 'ИС-1')];
  const existing = [slot(10, 1, 1, [1])];
  const draft = Object.assign(V.defaultSlotDraft(), {
    id: 10,
    typeId: 1,
    onceDate: '07.12.2026',
    teacherIds: [1],
  });
  const candidate = V.validateSlotDraft(draft, teachers, groups, [slotType(1)], [], []).value;
  check('edit_ignores_itself', V.findConflicts(candidate, existing, teachers, groups).length === 0);
}

{
  const teachers = [teacher(1, 'Иванов')];
  const groups = [group(5, 'ИС-1')];
  const types = [slotType(1)];
  const recurring = slot(10, 6, 1, [1]);
  const draft = Object.assign(V.defaultSlotDraft(), {
    typeId: 1,
    weekday: 1,
    onceDate: '19.12.2026',
    teacherIds: [1],
  });
  const candidate = V.validateSlotDraft(draft, teachers, groups, types, [location(1)], []).value;
  check('one_off_weekday', candidate.weekday === 6);
  check(
    'one_off_conflicts_only_same_date',
    V.findConflicts(candidate, [recurring], teachers, groups).length === 1
  );

  const anotherDraft = Object.assign({}, draft, { id: 11, onceDate: '26.12.2026' });
  const another = V.validateSlotDraft(anotherDraft, teachers, groups, types, [location(1)], []).value;
  const firstOneOff = Object.assign(slot(11, 6, 1, [1]), { onceDate: iso(2026, 12, 19) });
  check(
    'one_off_other_date_no_conflict',
    V.findConflicts(another, [firstOneOff], teachers, groups).length === 0
  );
}

{
  const result = V.validateSlotTypeDraft({ name: '  Лекция ', alias: '', countsAsLesson: true });
  check('slot_type_trimmed', result.ok && result.value.name === 'Лекция');
  check('slot_type_requires_name', !V.validateSlotTypeDraft({ name: '', alias: '', countsAsLesson: true }).ok);
  check(
    'group_unknown_stream',
    !V.validateGroupDraft({ name: 'ИС-1', streamId: 3 }, []).ok
  );
}

check('rate_parse', V.parseRateBp('0,5').value === 5000);
check('rate_parse_int', V.parseRateBp('1').value === 10000);
check('rate_parse_error', !V.parseRateBp('abc').ok);
check('rate_parse_range', !V.parseRateBp('9').ok);
check('rate_format', V.formatRateValue(10000) === '1');
check('rate_format_fraction', V.formatRateValue(5000) === '0,5');
check('rate_label', V.rateLabel(10000) === '1 ставка');

// --- Нагрузка ---

const workloadTeacher = (id) => ({
  id,
  name: `Преподаватель ${id}`,
  subjectIds: [],
  positionId: null,
  rateBp: 10000,
  note: '',
  color: '#2563EB',
});
const workloadPosition = (annualHours) => ({ id: 1, name: 'Преподаватель', annualHours });
const workloadType = (id, counts) => ({ id, name: 'Тип', alias: '', countsAsLesson: counts });
const workloadSlot = (id, when, order, teacherIds, typeId) => ({
  id,
  weekday: D.weekdayFromDate(when),
  onceDate: D.toIso(when),
  orderIndex: order,
  typeId,
  durationMinutes: 90,
  rating: null,
  locationId: null,
  subjectId: null,
  topicNumber: '',
  description: '',
  teacherIds,
  groupIds: [],
});

{
  const t = Object.assign(workloadTeacher(1), { rateBp: 5000 });
  check(
    'annual_target_uses_position_and_rate',
    W.annualTargetMinutes(t, workloadPosition(720)) === 16200
  );
  check('annual_target_without_position', W.annualTargetMinutes(t, null) === null);
}

{
  const types = [workloadType(1, true), workloadType(2, false)];
  const t = workloadTeacher(1);
  const slots = [
    workloadSlot(1, date(2026, 12, 19), 1, [1], 1),
    workloadSlot(2, date(2026, 12, 19), 2, [1], 1),
    workloadSlot(3, date(2026, 12, 20), 1, [1], 1),
    workloadSlot(4, date(2026, 12, 21), 1, [1], 1),
    workloadSlot(5, date(2026, 12, 19), 3, [1], 2),
    workloadSlot(6, date(2026, 12, 26), 1, [1], 1),
  ];
  const workload = W.teacherWorkload(t, null, slots, types, 2026, date(2026, 12, 16));
  check('workload_annual_lessons', workload.annualLessons === 5, String(workload.annualLessons));
  check('workload_annual_minutes', workload.annualMinutes === 450);
  check('workload_weekend_days', workload.weekendLessonDays === 3);
  check('workload_weekly', workload.weeklyMinutes === 270);

  const nextWeek = W.teacherWorkload(t, null, slots, types, 2026, date(2026, 12, 24));
  check('workload_next_week', nextWeek.weeklyMinutes === 180);
  check('workload_next_week_annual', nextWeek.annualLessons === 5);

  const otherYear = W.teacherWorkload(t, null, slots, types, 2025, date(2026, 1, 1));
  check('workload_other_year_lessons', otherYear.annualLessons === 0);
  check('workload_other_year_weekend', otherYear.weekendLessonDays === 0);
}

{
  const t = workloadTeacher(1);
  const slots = [workloadSlot(1, date(2026, 11, 9), 1, [1], 1)];
  const controls = [
    { slotId: 1, date: iso(2026, 11, 2) },
    { slotId: 1, date: iso(2026, 11, 9) },
  ];
  check(
    'last_control_date',
    W.lastControlDate(t, slots, controls, date(2026, 11, 16)) === iso(2026, 11, 9)
  );
  check(
    'last_control_date_future',
    W.lastControlDate(t, slots, controls, date(2026, 11, 6)) === null
  );
}

// --- Отчёт ---

{
  const teachers = [teacher(1, 'Иванов')];
  const types = [
    { id: 1, name: 'Лекция', alias: '', countsAsLesson: true },
    { id: 2, name: 'Практика', alias: '', countsAsLesson: true },
    { id: 3, name: 'Перемена', alias: '', countsAsLesson: false },
  ];
  const locations = [
    { id: 10, name: 'Аудитория 101' },
    { id: 11, name: 'Аудитория 202' },
  ];
  const reportSlot = (id, when, typeId, locationId, minutes, teacherIds) => ({
    id,
    weekday: D.weekdayFromDate(when),
    onceDate: D.toIso(when),
    orderIndex: 1,
    typeId,
    durationMinutes: minutes,
    rating: null,
    locationId,
    subjectId: null,
    topicNumber: '',
    description: '',
    teacherIds,
    groupIds: [1, 2],
  });
  const period = W.reportPeriod(iso(2026, 12, 1), iso(2026, 12, 31));
  const slots = [
    reportSlot(1, date(2026, 12, 1), 1, 10, 90, [1]),
    reportSlot(2, date(2026, 12, 2), 1, 10, 45, [1]),
    reportSlot(3, date(2026, 12, 3), 1, null, 90, [1]),
    reportSlot(4, date(2026, 12, 4), 2, 10, 45, [1]),
    reportSlot(5, date(2026, 12, 5), 3, 11, 90, [1]),
    reportSlot(6, date(2026, 12, 6), 2, 11, 90, [1]),
  ];
  const report = W.auditoriumReport(period, { mode: 'all', teacherId: null }, teachers, slots, types, locations);
  check('report_teacher_rows', report.teachers.length === 1);
  const row = report.teachers[0];
  check('report_total_lessons', row.totalLessons === 5);
  check('report_total_minutes', row.totalMinutes === 360);
  eq(
    'report_details',
    row.details,
    [
      { slotTypeId: 1, locationId: 10, lessons: 2, minutes: 135 },
      { slotTypeId: 1, locationId: null, lessons: 1, minutes: 90 },
      { slotTypeId: 2, locationId: 10, lessons: 1, minutes: 45 },
      { slotTypeId: 2, locationId: 11, lessons: 1, minutes: 90 },
    ]
  );

  const boundaries = W.auditoriumReport(
    period,
    { mode: 'all', teacherId: null },
    teachers,
    [
      reportSlot(1, date(2026, 11, 30), 1, null, 45, [1]),
      reportSlot(2, date(2026, 12, 1), 1, null, 45, [1]),
      reportSlot(3, date(2026, 12, 31), 1, null, 45, [1]),
      reportSlot(4, date(2027, 1, 1), 1, null, 45, [1]),
    ],
    types,
    locations
  );
  check('report_period_boundaries', boundaries.teachers[0].totalLessons === 2);
  check('report_period_minutes', boundaries.teachers[0].totalMinutes === 90);

  const shared = [reportSlot(1, date(2026, 12, 1), 1, null, 90, [1, 2])];
  const all = W.auditoriumReport(
    period,
    { mode: 'all', teacherId: null },
    [teacher(1, 'Иванов'), teacher(2, 'Петров')],
    shared,
    types,
    locations
  );
  check('report_shared_teachers', all.teachers.length === 2);
  check(
    'report_shared_values',
    all.teachers.every(
      (item) => item.totalLessons === 1 && item.totalMinutes === 90 && item.details.length === 1
    )
  );
  const onlySecond = W.auditoriumReport(
    period,
    { mode: 'only', teacherId: 2 },
    [teacher(1, 'Иванов'), teacher(2, 'Петров')],
    shared,
    types,
    locations
  );
  check('report_scope_only', onlySecond.teachers.length === 1 && onlySecond.teachers[0].teacherId === 2);

  const empty = W.auditoriumReport(
    period,
    { mode: 'all', teacherId: null },
    teachers,
    [reportSlot(1, date(2026, 12, 1), 3, null, 45, [1])],
    types,
    locations
  );
  check('report_empty', empty.teachers.length === 0);

  const ordered = W.auditoriumReport(
    period,
    { mode: 'all', teacherId: null },
    [teacher(2, 'яковлев'), teacher(1, 'Анна')],
    [
      reportSlot(1, date(2026, 12, 1), 1, 11, 45, [1]),
      reportSlot(2, date(2026, 12, 1), 1, 10, 45, [1]),
      reportSlot(3, date(2026, 12, 1), 1, null, 45, [1]),
      reportSlot(4, date(2026, 12, 1), 2, 10, 45, [1]),
      reportSlot(5, date(2026, 12, 1), 1, 10, 45, [2]),
    ],
    types,
    locations
  );
  check('report_order_by_name', ordered.teachers[0].teacherId === 1 && ordered.teachers[1].teacherId === 2);
  const details = ordered.teachers[0].details;
  check(
    'report_order_details',
    details[0].slotTypeId === 1 &&
      details[0].locationId === 10 &&
      details[1].locationId === 11 &&
      details[2].locationId === null &&
      details[3].slotTypeId === 2
  );
}

// --- Импорт: разбор файлов ---

eq('department_numbers', P.departmentNumbers('12, 15, 13'), [12, 15, 13]);
eq('department_numbers_newline', P.departmentNumbers('12\n15'), [12, 15]);
check('department_numbers_not_substring', !P.departmentNumbers('12, 15').includes(1));
check('department_numbers_exact', !P.departmentNumbers('115').includes(15));
check('department_numbers_membership', P.departmentNumbers('12, 13, 15').includes(12));
check('department_numbers_with_text', P.departmentNumbers('кафедра 12; 13; 15').includes(13));
check('department_numbers_quotes', P.departmentNumbers('«12», «13», «15»').includes(12));
check('department_numbers_no_partial', !P.departmentNumbers('112, 13, 15').includes(12));
eq('department_numbers_trailing_text', P.departmentNumbers('12; кафедра'), [12]);
check('parse_department_number', P.parseDepartmentNumber(' 015 ') === 15);
check('parse_department_number_error', (() => {
  try {
    P.parseDepartmentNumber('15, 16');
    return false;
  } catch (error) {
    return true;
  }
})());

eq(
  'split_teachers',
  P.splitTeachers('Полевщиков И.В.,\nПашенко С.Р.; Петров С.Н.'),
  ['Полевщиков И.В.', 'Пашенко С.Р.', 'Петров С.Н.']
);

check(
  'teacher_match_initials',
  P.teacherNamesMatch('Стрежнев Е.Г.', 'Стрежнев Евгений Геннадьевич')
);
check(
  'teacher_match_full',
  P.teacherNamesMatch('Стрежнев Евгений Геннадьевич', 'Стрежнев Е.Г.')
);
check(
  'teacher_match_case',
  P.teacherNamesMatch('Стрежнев Е.Г.', 'стрежнев е. г.')
);
check('teacher_match_surname', P.teacherNamesMatch('Емельянов', 'Емельянов Александр Александрович'));
check('teacher_match_same', P.teacherNamesMatch('Емельянов', 'Емельянов'));
check('teacher_match_no', !P.teacherNamesMatch('Стрежнев Е.Г.', 'Стрежнев'));
check('teacher_match_other_initial', !P.teacherNamesMatch('Стрежнев Е.Г.', 'Стрежнев Е.П.'));
check('teacher_match_gender', !P.teacherNamesMatch('Стрежнева Е.Г.', 'Стрежнев Е.Г.'));

function fixture(name) {
  return fs.readFileSync(path.join(fixtures, name));
}

{
  const parsed = P.parseImportSheet(fixture('import-schedule.xlsx'), 'Расписание', '15');
  check('fixture_matched_rows', parsed.matchedRows === 8, String(parsed.matchedRows));
  check('fixture_lessons', parsed.lessons.length === 8);
  check('fixture_skipped_empty', parsed.skipped.length === 0);

  const first = parsed.lessons.find((row) => row.row === 3);
  check('fixture_first_date', D.toIso(first.date) === iso(2026, 9, 1));
  check('fixture_first_order', first.order === 1);
  check('fixture_first_group', first.group === 'ПМО-111');
  check('fixture_first_teachers', first.teachers.length === 2);
  check('fixture_first_teacher_name', first.teachers[1] === 'Петров П.П.');

  check('fixture_department_exact', !parsed.lessons.some((row) => row.row === 5));
  check('fixture_empty_department_skipped', !parsed.lessons.some((row) => row.row === 12));

  const merged = parsed.lessons.find((row) => row.row === 7);
  check('fixture_merged_date', D.toIso(merged.date) === iso(2026, 9, 3));
  check('fixture_merged_order', merged.order === 4);
  check('fixture_merged_group', merged.group === 'ПМО-112');

  const excelDate = parsed.lessons.find((row) => row.row === 4);
  check('fixture_excel_date', D.toIso(excelDate.date) === iso(2026, 9, 2));

  const other = P.parseImportSheet(fixture('import-schedule.xlsx'), 'Другой лист', '15');
  check('fixture_other_sheet', other.lessons.length === 1);
  check('fixture_other_sheet_group', other.lessons[0].group === 'ДРУГ-1');

  const sheetNames = P.importSheetNames(fixture('import-schedule.xlsx'));
  eq('fixture_sheet_names', sheetNames, ['Расписание', 'Другой лист']);
}

{
  for (const department of ['12', '13', '15']) {
    const parsed = P.parseImportSheet(fixture('import-schedule.xlsx'), 'Расписание', department);
    check(`fixture_multi_department_${department}`, parsed.lessons.some((lesson) => lesson.row === 3));
  }
  const selected12 = P.parseImportSheet(fixture('import-schedule.xlsx'), 'Расписание', '12');
  check('fixture_selected_12_rows', selected12.matchedRows === 1);
  check('fixture_selected_12_lessons', selected12.lessons.length === 1);
  check('fixture_selected_12_row', selected12.lessons[0].row === 3);
}

{
  const names = P.importSheetNames(fixture('import-schedule.xls'));
  eq('xls_sheet_names', names, ['Расписание']);
  const parsed = P.parseImportSheet(fixture('import-schedule.xls'), 'Расписание', '12');
  check('xls_matched_rows', parsed.matchedRows === 2, String(parsed.matchedRows));
  check('xls_lessons', parsed.lessons.length === 2);
  check(
    'xls_rows',
    parsed.lessons.every((lesson) => lesson.row === 2 || lesson.row === 3)
  );
  check(
    'xls_dates',
    parsed.lessons.every((lesson) => D.toIso(lesson.date) === iso(2026, 9, 1))
  );
  check('xls_first_group', parsed.lessons[0].group === 'ПМО-111');
  check('xls_second_group', parsed.lessons[1].group === 'ПМО-112');

  const selected13 = P.parseImportSheet(fixture('import-schedule.xls'), 'Расписание', '13');
  check('xls_department_13', selected13.lessons.length === 2);
  const selected15 = P.parseImportSheet(fixture('import-schedule.xls'), 'Расписание', '15');
  check('xls_department_15', selected15.lessons.length === 2);
  check('xls_department_15_excludes_row', !selected15.lessons.some((lesson) => lesson.row === 4));
}

{
  const parsed = P.parseImportSheet(fixture('import-header-below.xlsx'), 'Расписание', '12');
  check('header_below_matched', parsed.matchedRows === 1);
  check('header_below_lessons', parsed.lessons.length === 1);
  const lesson = parsed.lessons[0];
  check('header_below_row', lesson.row === 6);
  check('header_below_date', D.toIso(lesson.date) === iso(2027, 1, 12));
  check('header_below_group', lesson.group === 'ТЕСТ-1');
  check('header_below_topic', lesson.topicNumber === '1.1');
  check('header_below_type', lesson.lessonType === 'л');
  check('header_below_location', lesson.location === '435');
}

{
  const parsed = P.parseImportSheet(fixture('import-snippet.xlsx'), 'Расписание', '21');
  check('snippet_lessons', parsed.lessons.length === 5, String(parsed.lessons.length));
}

// --- Итог ---

console.log(`Пройдено проверок: ${passed}`);
if (failures.length) {
  console.error(`Провалено: ${failures.length}`);
  for (const failure of failures) console.error(`  ✗ ${failure}`);
  process.exit(1);
}
console.log('Все проверки пройдены.');
