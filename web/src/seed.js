//! Перенос db/seed.rs: демонстрационный набор данных.
(function (global) {
  'use strict';

  const D = global.EDU_DATE;

  function seedDemo(database, today) {
    const report = { positions: 0, subjects: 0, teachers: 0, locations: 0, groups: 0, slots: 0 };

    let positions = database.positions();
    let subjects = database.subjects();
    let teachers = database.teachers();
    let locations = database.locations();
    let groups = database.groups();
    const slotTypes = database.slotTypes();
    let slots = database.slots();

    const lessonType =
      (slotTypes.find((slotType) => slotType.countsAsLesson) || {}).id ?? 1;
    const breakType =
      (slotTypes.find((slotType) => !slotType.countsAsLesson) || {}).id ?? lessonType;

    const ignoreCase = (a, b) => String(a).toLowerCase() === String(b).toLowerCase();

    const ensurePosition = (name, annualHours) => {
      const existing = positions.find((position) => ignoreCase(position.name, name));
      if (existing) return existing.id;
      const id = database.savePosition({ id: null, name, annualHours });
      positions.push({ id, name, annualHours, createdAt: '', updatedAt: '' });
      report.positions += 1;
      return id;
    };

    const ensureSubject = (name) => {
      const existing = subjects.find((subject) => ignoreCase(subject.name, name));
      if (existing) return existing.id;
      const id = database.saveSubject({ id: null, name, alias: '' });
      subjects.push({ id, name, alias: '', createdAt: '', updatedAt: '' });
      report.subjects += 1;
      return id;
    };

    const ensureLocation = (name) => {
      const existing = locations.find((location) => ignoreCase(location.name, name));
      if (existing) return existing.id;
      const id = database.saveLocation({ id: null, name });
      locations.push({ id, name, createdAt: '', updatedAt: '' });
      report.locations += 1;
      return id;
    };

    const ensureGroup = (name) => {
      const existing = groups.find((group) => ignoreCase(group.name, name));
      if (existing) return existing.id;
      const id = database.saveGroup({ id: null, name, streamId: null });
      groups.push({ id, name, streamId: null, createdAt: '', updatedAt: '' });
      report.groups += 1;
      return id;
    };

    const ensureTeacher = (demo) => {
      const existing = teachers.find((teacher) => ignoreCase(teacher.name, demo.name));
      if (existing) return existing.id;
      const id = database.saveTeacher(demo);
      teachers.push({
        id,
        name: demo.name,
        subjectIds: demo.subjectIds,
        positionId: demo.positionId,
        rateBp: demo.rateBp,
        note: demo.note,
        color: demo.color,
        createdAt: '',
        updatedAt: '',
      });
      report.teachers += 1;
      return id;
    };

    const ensureSlot = (candidate) => {
      const exists = slots.some(
        (slot) =>
          slot.weekday === candidate.weekday &&
          slot.orderIndex === candidate.orderIndex &&
          slot.typeId === candidate.typeId &&
          slot.locationId === candidate.locationId
      );
      if (exists) return;
      const id = database.saveSlot(candidate);
      slots.push({ id, ...candidate, createdAt: '', updatedAt: '' });
      report.slots += 1;
    };

    const docent = ensurePosition('Доцент', 720);
    const senior = ensurePosition('Старший преподаватель', 900);
    const math = ensureSubject('Математика');
    const physics = ensureSubject('Физика');
    const informatics = ensureSubject('Информатика');
    const room101 = ensureLocation('Аудитория 101');
    const room102 = ensureLocation('Аудитория 102');
    const lab204 = ensureLocation('Лаборатория 204');
    const class305 = ensureLocation('Компьютерный класс 305');
    const groupIs21 = ensureGroup('ИС-21');
    const groupIs22 = ensureGroup('ИС-22');
    const groupPm21 = ensureGroup('ПМ-21');

    const ivanov = ensureTeacher({
      id: null,
      name: 'Иванов Иван Иванович',
      subjectIds: [math, physics],
      positionId: docent,
      rateBp: 10000,
      note: 'Куратор направления',
      color: '#2563EB',
    });
    const petrova = ensureTeacher({
      id: null,
      name: 'Петрова Анна Сергеевна',
      subjectIds: [informatics],
      positionId: docent,
      rateBp: 5000,
      note: 'Ведёт профильные группы',
      color: '#059669',
    });
    const sidorov = ensureTeacher({
      id: null,
      name: 'Сидоров Пётр Алексеевич',
      subjectIds: [math, informatics],
      positionId: senior,
      rateBp: 12500,
      note: 'Совмещает преподавание и методическую работу',
      color: '#D97706',
    });

    const ensure = (weekday, order, locationId, description, teacherIds, groupIds, typeId) => {
      const date = D.addDays(D.weekStart(today), weekday - 1);
      const topicNumber =
        typeId === lessonType ? `${weekday}.${order}` : '';
      ensureSlot({
        id: null,
        weekday,
        onceDate: D.toIso(date),
        orderIndex: order,
        typeId,
        durationMinutes: 90,
        rating: null,
        locationId,
        subjectId: null,
        topicNumber,
        description,
        teacherIds,
        groupIds,
      });
    };

    ensure(1, 1, room101, 'Практическое занятие', [ivanov], [groupIs21], lessonType);
    ensure(1, 2, lab204, 'Лабораторная работа', [ivanov], [groupIs22], lessonType);
    ensure(2, 1, class305, 'Компьютерный практикум', [petrova], [groupIs21], lessonType);
    ensure(3, 1, room102, 'Лекция', [sidorov], [groupPm21], lessonType);
    ensure(4, 1, class305, 'Практикум', [petrova], [groupIs22], lessonType);
    ensure(5, 1, lab204, 'Лабораторная работа', [sidorov], [groupPm21], lessonType);
    ensure(5, 2, null, '', [], [], breakType);

    return report;
  }

  global.EDU_SEED = { seedDemo };
})(typeof window !== 'undefined' ? window : globalThis);