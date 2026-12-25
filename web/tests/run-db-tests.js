#!/usr/bin/env node
// Тесты слоя данных: sql.js + repo.js + importer.js + seed.js (перенос тестов db/*).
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
const initSqlJs = require(path.join(root, 'sql-wasm.js'));
for (const name of ['date.js', 'text.js', 'validation.js', 'workload.js', 'repo.js', 'import-parse.js', 'importer.js', 'seed.js']) {
  load(path.join(srcDir, name));
}

const D = globalThis.EDU_DATE;
const R = globalThis.EDU_REPO;
const IP = globalThis.EDU_IMPORT_PARSE;
const IMPORTER = globalThis.EDU_IMPORTER;
const SEED = globalThis.EDU_SEED;

let passed = 0;
const failures = [];

function check(name, condition, detail) {
  if (condition) passed += 1;
  else failures.push(`${name}${detail ? `: ${detail}` : ''}`);
}

function eq(name, actual, expected) {
  const same = JSON.stringify(actual) === JSON.stringify(expected);
  check(name, same, same ? '' : `ожидалось ${JSON.stringify(expected)}, получено ${JSON.stringify(actual)}`);
}

async function main() {
  const wasm = fs.readFileSync(path.join(root, 'sql-wasm.wasm'));
  const SQL = await initSqlJs({ wasmBinary: new Uint8Array(wasm) });
  globalThis.EDU_SQL = SQL;

  const db = R.Database.createEmpty(SQL);
  const today = D.today();

  // --- Базовый CRUD и правила удаления ---

  const teacherId = db.saveTeacher({
    id: null,
    name: 'Иванов',
    subjectIds: [],
    positionId: null,
    rateBp: 10000,
    note: '',
    color: '#2563EB',
  });
  check('teacher_saved', teacherId > 0);
  check('teacher_count', db.teachers().length === 1);

  const secondTeacher = db.saveTeacher({
    id: null,
    name: 'Петров',
    subjectIds: [],
    positionId: null,
    rateBp: 10000,
    note: '',
    color: '#2563EB',
  });

  const groupId = db.saveGroup({ id: null, name: 'ИС-1', streamId: null });
  const streamId = db.saveStream({ id: null, name: 'ИТ' });
  check('group_created', db.groups().length === 1);

  const slotTypeId = db.saveSlotType({
    id: null,
    name: 'Лекция',
    alias: 'л',
    countsAsLesson: true,
  });
  const locationId = db.saveLocation({ id: null, name: 'Аудитория 101' });

  const slotId = db.saveSlot({
    id: null,
    weekday: 1,
    onceDate: D.makeDate(2026, 11, 2),
    orderIndex: 1,
    typeId: slotTypeId,
    durationMinutes: 90,
    rating: 4,
    locationId,
    subjectId: null,
    topicNumber: '',
    description: 'Алгебра',
    teacherIds: [teacherId, secondTeacher],
    groupIds: [groupId],
  });
  check('slot_saved', slotId > 0);

  let slots = db.slots();
  eq('slot_teachers', slots[0].teacherIds, [teacherId, secondTeacher]);
  eq('slot_groups', slots[0].groupIds, [groupId]);
  check('slot_rating', slots[0].rating === 4);
  check('slot_duration', slots[0].durationMinutes === 90);

  db.setSlotControl(slotId, '2026-11-02', true);
  check('control_saved', db.slotControls().length === 1);

  // Смена даты занятия удаляет отметки контроля.
  db.saveSlot({
    id: slotId,
    weekday: 2,
    onceDate: D.makeDate(2026, 11, 3),
    orderIndex: 1,
    typeId: slotTypeId,
    durationMinutes: 90,
    rating: 4,
    locationId,
    subjectId: null,
    topicNumber: '',
    description: 'Алгебра',
    teacherIds: [teacherId, secondTeacher],
    groupIds: [groupId],
  });
  check('controls_cleared_on_date_change', db.slotControls().length === 0);

  // Удаление потока снимает связь с группами.
  db.deleteStream(streamId);
  check('stream_delete_clears_group', db.groups()[0].streamId === null);

  // Используемый тип занятия удалить нельзя.
  let slotTypeError = null;
  try {
    db.deleteSlotType(slotTypeId);
  } catch (error) {
    slotTypeError = error.message;
  }
  check('slot_type_in_use', slotTypeError && slotTypeError.includes('не может быть удалён'));

  // Удаление места оставляет слот без места.
  db.deleteLocation(locationId);
  check('location_delete_clears_slot', db.slots()[0].locationId === null);

  db.deleteGroup(groupId);
  check('group_deleted', db.groups().length === 0);

  // --- Очистка расписания ---

  const fresh = R.Database.createEmpty(SQL);
  const teacher = fresh.saveTeacher({
    id: null,
    name: 'Иванов',
    subjectIds: [],
    positionId: null,
    rateBp: 10000,
    note: '',
    color: '#2563EB',
  });
  const group = fresh.saveGroup({ id: null, name: 'ИС-1', streamId: null });
  const slotA = fresh.saveSlot({
    id: null,
    weekday: 1,
    onceDate: D.makeDate(2026, 12, 7),
    orderIndex: 1,
    typeId: 1,
    durationMinutes: 90,
    rating: null,
    locationId: null,
    subjectId: null,
    topicNumber: '',
    description: '',
    teacherIds: [teacher],
    groupIds: [group],
  });
  fresh.setSlotControl(slotA, '2026-12-07', true);
  fresh.saveSlot({
    id: null,
    weekday: 1,
    onceDate: D.makeDate(2026, 12, 8),
    orderIndex: 1,
    typeId: 1,
    durationMinutes: 90,
    rating: null,
    locationId: null,
    subjectId: null,
    topicNumber: '',
    description: '',
    teacherIds: [],
    groupIds: [],
  });
  check('slots_before_clear', fresh.slots().length === 2);
  check('controls_before_clear', fresh.slotControls().length === 1);
  const deleted = fresh.deleteAllSlots();
  check('delete_all_count', deleted === 2, String(deleted));
  check('slots_after_clear', fresh.slots().length === 0);
  check('controls_after_clear', fresh.slotControls().length === 0);
  check('teachers_kept', fresh.teachers().length === 1);
  check('groups_kept', fresh.groups().length === 1);
  check('slot_types_kept', fresh.slotTypes().length === 2);
  check('delete_all_twice', fresh.deleteAllSlots() === 0);

  // --- Демо-данные ---

  const seedDb = R.Database.createEmpty(SQL);
  const report = SEED.seedDemo(seedDb, today);
  check('seed_teachers', report.teachers === 3, String(report.teachers));
  check('seed_slots', report.slots === 7, String(report.slots));
  check('seed_positions', report.positions === 2);
  check('seed_subjects', report.subjects === 3);
  check('seed_locations', report.locations === 4);
  check('seed_groups', report.groups === 3);
  const seedAgain = SEED.seedDemo(seedDb, today);
  check('seed_idempotent', seedAgain.teachers === 0 && seedAgain.slots === 0);

  // --- Импорт: предпросмотр и выполнение ---

  const importDb = R.Database.createEmpty(SQL);
  importDb.saveTeacher({
    id: null,
    name: 'Иванов Иван Иванович',
    subjectIds: [],
    positionId: null,
    rateBp: 10000,
    note: '',
    color: '#2563EB',
  });
  importDb.saveTeacher({
    id: null,
    name: 'Петров Пётр Петрович',
    subjectIds: [],
    positionId: null,
    rateBp: 10000,
    note: '',
    color: '#2563EB',
  });
  importDb.saveTeacher({
    id: null,
    name: 'Сидоров Сергей Сергеевич',
    subjectIds: [],
    positionId: null,
    rateBp: 10000,
    note: '',
    color: '#2563EB',
  });
  importDb.saveSubject({ id: null, name: 'Теория проектирования', alias: 'тпд' });
  importDb.saveSlotType({ id: null, name: 'Лекция', alias: 'л', countsAsLesson: true });

  const parsed = IP.parseImportSheet(
    fs.readFileSync(path.join(fixtures, 'import-schedule.xlsx')),
    'Расписание',
    '15'
  );

  const catalog = IMPORTER.loadCatalog(importDb);
  const preview = IMPORTER.runImport(importDb, catalog, false, parsed.lessons);
  check('preview_accepted', preview.acceptedRows === 5, String(preview.acceptedRows));
  check('preview_existing', preview.existingRows === 1, String(preview.existingRows));
  check('preview_skipped', preview.skipped.length === 2, String(preview.skipped.length));
  eq('preview_created_subjects', preview.created.subjects, ['МТО']);
  eq('preview_created_types', preview.created.slotTypes, ['с']);
  eq('preview_created_streams', preview.created.streams, ['10070']);
  eq('preview_created_groups', preview.created.groups, ['ПМО-111', 'ПМО-112']);
  check('preview_no_locations', importDb.locations().length === 0);
  check('preview_no_slots', importDb.slots().length === 0);
  check('preview_warnings', preview.warnings.length === 7, String(preview.warnings.length));
  check(
    'preview_missing_location_warnings',
    preview.warnings.filter((issue) => issue.message.includes('импортируется без места')).length === 5
  );
  check(
    'preview_multi_department_warning',
    preview.warnings.some((issue) => issue.row === 3 && issue.message.includes('в строке несколько кафедр'))
  );

  const executed = importDb.transaction(() => {
    const cat = IMPORTER.loadCatalog(importDb);
    return IMPORTER.runImport(importDb, cat, true, parsed.lessons);
  });
  check('import_accepted', executed.acceptedRows === 5, String(executed.acceptedRows));
  check('import_skipped', executed.skipped.length === 2);
  check(
    'import_skipped_unknown_teacher',
    executed.skipped.some((issue) => issue.message.includes('не найден в справочнике'))
  );
  check('import_slots', importDb.slots().length === 5, String(importDb.slots().length));
  check('import_no_locations_created', importDb.locations().length === 0);
  check(
    'import_duration',
    importDb.slots().every((slot) => slot.durationMinutes === 90)
  );
  check(
    'import_subject_linked',
    importDb.slots().every((slot) => slot.subjectId != null)
  );
  check(
    'import_single_group',
    importDb.slots().every((slot) => slot.groupIds.length === 1)
  );

  const firstRow = parsed.lessons.find((lesson) => lesson.row === 3);
  const firstSlot = importDb.slots().find((slot) => slot.onceDate === D.toIso(firstRow.date));
  check('import_no_teacher_on_multi_department', firstSlot.teacherIds.length === 0);
  check(
    'import_comment_has_teachers',
    firstSlot.description.includes('Иванов Иван Иванович, Петров П.П.')
  );

  // Повторный импорт не создаёт дублей.
  const repeated = importDb.transaction(() => {
    const cat = IMPORTER.loadCatalog(importDb);
    return IMPORTER.runImport(importDb, cat, true, parsed.lessons);
  });
  check('repeat_accepted_zero', repeated.acceptedRows === 0, String(repeated.acceptedRows));
  check('repeat_existing', repeated.existingRows === 6, String(repeated.existingRows));
  check('repeat_no_new_dictionaries', repeated.created.subjects.length === 0);
  check('repeat_slots_same', importDb.slots().length === 5);

  // --- Файл БД: выгрузка и повторное открытие ---

  const bytes = db.exportBytes();
  check('db_export_bytes', bytes && bytes.length > 0);
  const reopened = R.Database.fromBytes(SQL, bytes);
  check('db_reopen_teachers', reopened.teachers().length === 2, String(reopened.teachers().length));
  check('db_reopen_slots', reopened.slots().length === 1);
  check('db_version', R.userVersion(reopened.db) === 10);

  // --- Итог ---

  console.log(`Пройдено проверок: ${passed}`);
  if (failures.length) {
    console.error(`Провалено: ${failures.length}`);
    for (const failure of failures) console.error(`  ✗ ${failure}`);
    process.exit(1);
  }
  console.log('Все проверки пройдены.');
}

main().catch((error) => {
  console.error(error);
  process.exit(1);
});
