//! Состояние приложения, действия и связка с БД (перенос src/app).
(function (global) {
  'use strict';

  const D = global.EDU_DATE;
  const V = global.EDU_VALIDATION;
  const W = global.EDU_WORKLOAD;
  const R = global.EDU_REPO;
  const UI = global.EDU_UI;
  const STORE = global.EDU_STORE;
  const IP = global.EDU_IMPORT_PARSE;
  const IMPORTER = global.EDU_IMPORTER;

  global.EDU_TEACHER_COLORS = [
    '#2563EB', '#0891B2', '#059669', '#D97706', '#EA580C',
    '#DC2626', '#DB2777', '#7C3AED', '#4F46E5', '#475569',
  ];

  const app = {
    SQL: null,
    db: null,
    screen: 'calendar',
    dictionaryTab: 'teachers',
    view: 'month',
    anchor: D.today(),
    teachers: [],
    subjects: [],
    positions: [],
    slotTypes: [],
    streams: [],
    groups: [],
    locations: [],
    slots: [],
    controls: [],
    banner: null,
    modal: null,
    teacherSearch: '',
    subjectSearch: '',
    lessonTeacherFilter: { mode: 'all', teacherId: null },
    workloadYear: D.yearOf(D.today()),
    report: {
      teacherId: null,
      fromDate: '',
      toDate: '',
      error: null,
      applied: { from: '', to: '', fromIso: '', toIso: '', scope: { mode: 'all', teacherId: null } },
    },
    persistTimer: null,
    pendingSave: false,
  };

  // --- Загрузка данных из БД ---

  app.reload = function reload() {
    app.teachers = app.db.teachers();
    app.subjects = app.db.subjects();
    app.positions = app.db.positions();
    app.slotTypes = app.db.slotTypes();
    app.streams = app.db.streams();
    app.groups = app.db.groups();
    app.locations = app.db.locations();
    app.slots = app.db.slots();
    app.controls = app.db.slotControls();
  };

  app.today = function today() {
    return D.today();
  };

  app.calendarDates = function calendarDates() {
    if (app.view === 'week') return D.weekDates(app.anchor);
    const grid = D.monthGrid(app.anchor);
    const month = D.monthOf(app.anchor);
    const dates = [];
    for (const week of grid) {
      for (const date of week) {
        if (D.monthOf(date) === month) dates.push(date);
      }
    }
    return dates;
  };

  app.slotGroupLabel = function slotGroupLabel(slot) {
    const names = slot.groupIds
      .map((id) => {
        const group = app.groups.find((item) => item.id === id);
        return group ? group.name : null;
      })
      .filter(Boolean);
    return names.length ? names.join(', ') : 'Без группы';
  };

  app.slotCardLabel = function slotCardLabel(slot) {
    let label = `${slot.orderIndex} · ${app.slotGroupLabel(slot)}`;
    const topic = String(slot.topicNumber || '').trim();
    if (topic) label += ` · тема ${topic}`;
    const comment = String(slot.description || '').trim();
    if (comment) label += `\n${comment}`;
    return label;
  };

  app.slotCountsAsLesson = function slotCountsAsLesson(slot) {
    const slotType = app.slotTypes.find((item) => item.id === slot.typeId);
    return slotType ? slotType.countsAsLesson : true;
  };

  app.daySlots = function daySlots(teacherId, date) {
    if (!app.teachers.some((teacher) => teacher.id === teacherId)) return [];
    const iso = D.toIso(date);
    return app.slots
      .filter((slot) => slot.onceDate === iso && slot.teacherIds.includes(teacherId))
      .sort((a, b) => a.orderIndex - b.orderIndex || a.id - b.id);
  };

  app.unassignedDaySlots = function unassignedDaySlots(date) {
    const iso = D.toIso(date);
    return app.slots
      .filter((slot) => slot.onceDate === iso && slot.teacherIds.length === 0)
      .sort((a, b) => a.orderIndex - b.orderIndex || a.id - b.id);
  };

  app.unassignedSlotCount = function unassignedSlotCount() {
    return app.slots.filter((slot) => slot.teacherIds.length === 0).length;
  };

  app.slotCountForTeacher = function slotCountForTeacher(id) {
    return app.slots.filter((slot) => slot.teacherIds.includes(id)).length;
  };

  app.teacherSubjectNames = function teacherSubjectNames(teacher) {
    return teacher.subjectIds
      .map((id) => {
        const subject = app.subjects.find((item) => item.id === id);
        return subject ? subject.name : null;
      })
      .filter(Boolean);
  };

  app.teacherLabel = function teacherLabel(teacher) {
    const subjects = app.teacherSubjectNames(teacher);
    if (!subjects.length) return V.teacherDisplayName(teacher);
    return `${V.teacherDisplayName(teacher)} · ${subjects.join(', ')}`;
  };

  app.subjectTeacherCount = function subjectTeacherCount(id) {
    return app.teachers.filter((teacher) => teacher.subjectIds.includes(id)).length;
  };

  app.subjectTeacherNames = function subjectTeacherNames(id) {
    return app.teachers
      .filter((teacher) => teacher.subjectIds.includes(id))
      .map((teacher) => V.teacherDisplayName(teacher));
  };

  app.positionTeacherCount = function positionTeacherCount(id) {
    return app.teachers.filter((teacher) => teacher.positionId === id).length;
  };

  app.streamGroupCount = function streamGroupCount(id) {
    return app.groups.filter((group) => group.streamId === id).length;
  };

  app.slotTypeUsage = function slotTypeUsage(id) {
    return app.slots.filter((slot) => slot.typeId === id).length;
  };

  app.locationUsage = function locationUsage(id) {
    return app.slots.filter((slot) => slot.locationId === id).length;
  };

  app.teacherWorkload = function teacherWorkload(teacher) {
    const position =
      teacher.positionId == null
        ? null
        : app.positions.find((item) => item.id === teacher.positionId) || null;
    return W.teacherWorkload(
      teacher,
      position,
      app.slots,
      app.slotTypes,
      app.workloadYear,
      app.today()
    );
  };

  app.workloadTotals = function workloadTotals() {
    let plan = 0;
    let fact = 0;
    for (const teacher of app.teachers) {
      const workload = app.teacherWorkload(teacher);
      plan += workload.targetMinutes || 0;
      fact += workload.annualMinutes;
    }
    return { plan, fact };
  };

  app.lastControlDate = function lastControlDate(teacher) {
    return W.lastControlDate(teacher, app.slots, app.controls, app.today());
  };

  app.slotControlCompleted = function slotControlCompleted(slotId, date) {
    const iso = D.toIso(date);
    return app.controls.some((control) => control.slotId === slotId && control.date === iso);
  };

  app.filteredSlots = function filteredSlots() {
    const filter = app.lessonTeacherFilter;
    if (filter.mode === 'unassigned') {
      return app.slots.filter((slot) => slot.teacherIds.length === 0);
    }
    if (filter.mode === 'teacher') {
      return app.slots.filter((slot) => slot.teacherIds.includes(filter.teacherId));
    }
    return app.slots.slice();
  };

  app.auditoriumReport = function auditoriumReport() {
    const applied = app.report.applied;
    const period = W.reportPeriod(applied.fromIso, applied.toIso);
    if (!period) return { teachers: [] };
    return W.auditoriumReport(
      period,
      applied.scope,
      app.teachers,
      app.slots,
      app.slotTypes,
      app.locations
    );
  };

  // --- Баннеры ---

  app.setBanner = function setBanner(text) {
    app.banner = text;
    render();
  };

  // --- Сохранение в IndexedDB ---

  function persist() {
    if (!app.db) return;
    const bytes = app.db.exportBytes();
    STORE.saveBytes(bytes)
      .then(() => {
        app.pendingSave = false;
      })
      .catch((error) => {
        app.pendingSave = true;
        app.banner = `Не удалось сохранить данные в браузере: ${error.message || error}`;
        render();
      });
  }

  function schedulePersist() {
    app.pendingSave = true;
    if (app.persistTimer) clearTimeout(app.persistTimer);
    app.persistTimer = setTimeout(persist, 400);
  }

  function afterDbChange() {
    app.reload();
    schedulePersist();
    render();
  }

  // --- Рендер ---

  function renderScreen() {
    switch (app.screen) {
      case 'calendar':
        return UI.renderSchedule(app);
      case 'workload':
        return UI.renderWorkload(app);
      case 'reports':
        return UI.renderReports(app);
      case 'dictionaries':
        return UI.renderDictionaries(app);
      default:
        return '';
    }
  }

  function render() {
    const root = document.getElementById('app');
    if (!root) return;
    root.innerHTML = `${UI.renderNav(app)}${UI.renderBanner(app)}<div class="screen">${renderScreen()}</div>`;
    const modalHost = document.getElementById('modal-host');
    if (modalHost) modalHost.innerHTML = UI.renderModal(app);
  }

  // --- Открытие модальных окон ---

  function openNewSlot(prefill) {
    const explicitDate = !!(prefill && prefill.date);
    const teacherId = prefill ? prefill.teacherId : null;
    const orderDate = prefill && prefill.date ? prefill.date : app.anchor;
    const weekday = D.weekdayFromDate(orderDate);
    let order = '1';
    if (teacherId != null) {
      const free = firstFreeOrderOn(orderDate, teacherId);
      if (free == null) {
        app.setBanner('У преподавателя уже заняты все пять порядков в этот день');
        return;
      }
      order = String(free);
    } else if (explicitDate) {
      const free = firstFreeUnassignedOrderOn(orderDate);
      if (free == null) {
        app.setBanner('Все пять порядков занятий без преподавателя уже заняты');
        return;
      }
      order = String(free);
    }

    const typeId =
      (app.slotTypes.find((slotType) => slotType.countsAsLesson) || app.slotTypes[0] || {}).id ??
      null;

    app.modal = {
      kind: 'slot',
      editor: {
        id: null,
        weekday,
        onceDate: D.formatDateInput(orderDate),
        order,
        typeId,
        duration: '2',
        rating: '',
        locationId: null,
        subjectId: null,
        topicNumber: '',
        description: '',
        teacherIds: teacherId != null ? [teacherId] : [],
        groupIds: [],
        error: null,
        confirmDelete: false,
      },
    };
    render();
  }

  function firstFreeOrderOn(date, teacherId) {
    const iso = D.toIso(date);
    for (let order = 1; order <= 5; order += 1) {
      const taken = app.slots.some(
        (slot) => slot.onceDate === iso && slot.orderIndex === order && slot.teacherIds.includes(teacherId)
      );
      if (!taken) return order;
    }
    return null;
  }

  function firstFreeUnassignedOrderOn(date) {
    const iso = D.toIso(date);
    for (let order = 1; order <= 5; order += 1) {
      const taken = app.slots.some(
        (slot) => slot.onceDate === iso && slot.orderIndex === order && slot.teacherIds.length === 0
      );
      if (!taken) return order;
    }
    return null;
  }

  function openSlot(id) {
    const slot = app.slots.find((item) => item.id === id);
    if (!slot) {
      app.setBanner('Занятие больше не существует');
      return;
    }
    app.modal = {
      kind: 'slot',
      editor: {
        id: slot.id,
        weekday: slot.weekday,
        onceDate: slot.onceDate ? D.formatDateInput(D.fromIso(slot.onceDate)) : D.formatDateInput(app.anchor),
        order: String(slot.orderIndex),
        typeId: slot.typeId,
        duration: String(Math.max(1, Math.round(slot.durationMinutes / 45))),
        rating: slot.rating == null ? '' : String(slot.rating),
        locationId: slot.locationId,
        subjectId: slot.subjectId,
        topicNumber: slot.topicNumber,
        description: slot.description,
        teacherIds: slot.teacherIds.slice(),
        groupIds: slot.groupIds.slice(),
        error: null,
        confirmDelete: false,
      },
    };
    render();
  }

  function openDay(teacherId, date) {
    app.modal = { kind: 'day', panel: { teacherId, date } };
    render();
  }

  function openTeacher(id) {
    if (id == null) {
      const color =
        global.EDU_TEACHER_COLORS.find(
          (item) => !app.teachers.some((teacher) => teacher.color.toLowerCase() === item.toLowerCase())
        ) || global.EDU_TEACHER_COLORS[0];
      app.modal = {
        kind: 'teacher',
        editor: {
          id: null,
          name: '',
          subjectIds: [],
          positionId: null,
          rate: '1',
          note: '',
          color,
          error: null,
          confirmDelete: false,
        },
      };
      render();
      return;
    }
    const teacher = app.teachers.find((item) => item.id === id);
    if (!teacher) {
      app.setBanner('Преподаватель больше не существует');
      return;
    }
    app.modal = {
      kind: 'teacher',
      editor: {
        id: teacher.id,
        name: teacher.name,
        subjectIds: teacher.subjectIds.slice(),
        positionId: teacher.positionId,
        rate: V.formatRateValue(teacher.rateBp),
        note: teacher.note,
        color: teacher.color,
        error: null,
        confirmDelete: false,
      },
    };
    render();
  }

  function openSimpleModal(kind, id, fields) {
    const editor = Object.assign({ id: null, error: null, confirmDelete: false }, fields);
    if (id != null) {
      const record = {
        subject: app.subjects,
        position: app.positions,
        slotType: app.slotTypes,
        group: app.groups,
        stream: app.streams,
        location: app.locations,
      }[kind];
      const found = record ? record.find((item) => item.id === id) : null;
      if (!found) {
        app.setBanner('Запись больше не существует');
        return;
      }
      editor.id = found.id;
      Object.assign(editor, {
        subject: { name: found.name, alias: found.alias },
        position: { name: found.name, annualHours: String(found.annualHours) },
        slotType: { name: found.name, alias: found.alias, countsAsLesson: found.countsAsLesson },
        group: { name: found.name, streamId: found.streamId },
        stream: { name: found.name },
        location: { name: found.name },
      }[kind]);
    }
    app.modal = { kind, editor };
    render();
  }

  function openExport() {
    const now = app.today();
    const filename = `raspisanie-${D.formatDbDate(now)}.xlsx`;
    app.modal = { kind: 'export', path: filename, error: null };
    render();
  }

  function openImport() {
    app.modal = {
      kind: 'import',
      fileName: '',
      fileBytes: null,
      sheets: [],
      sheet: '',
      department: '',
      matchedRows: 0,
      report: null,
      error: null,
      imported: false,
    };
    render();
  }

  function openDbModal() {
    app.modal = { kind: 'db', error: null, info: '' };
    render();
  }

  // --- Сохранение форм ---

  function saveSlotModal() {
    const editor = app.modal.editor;
    const result = V.validateSlotDraft(
      {
        id: editor.id,
        weekday: editor.weekday,
        onceDate: editor.onceDate,
        order: editor.order,
        typeId: editor.typeId,
        duration: editor.duration,
        rating: editor.rating,
        locationId: editor.locationId,
        subjectId: editor.subjectId,
        topicNumber: editor.topicNumber,
        description: editor.description,
        teacherIds: editor.teacherIds,
        groupIds: editor.groupIds,
      },
      app.teachers,
      app.groups,
      app.slotTypes,
      app.locations,
      app.subjects
    );
    if (!result.ok) {
      editor.error = V.validationMessage(result.errors);
      render();
      return;
    }
    const candidate = result.value;
    const conflicts = V.findConflicts(candidate, app.slots, app.teachers, app.groups);
    if (conflicts.length) {
      editor.error = conflicts.map((conflict) => conflict.message).join('\n');
      render();
      return;
    }
    try {
      app.db.saveSlot(candidate);
      app.modal = null;
      afterDbChange();
    } catch (error) {
      editor.error = error.message;
      render();
    }
  }

  function saveTeacherModal() {
    const editor = app.modal.editor;
    const result = V.validateTeacherDraft(
      {
        id: editor.id,
        name: editor.name,
        subjectIds: editor.subjectIds,
        positionId: editor.positionId,
        rate: editor.rate,
        note: editor.note,
        color: editor.color,
      },
      app.subjects,
      app.positions
    );
    if (!result.ok) {
      editor.error = V.validationMessage(result.errors);
      render();
      return;
    }
    try {
      app.db.saveTeacher(result.value);
      app.modal = null;
      afterDbChange();
    } catch (error) {
      editor.error = error.message;
      render();
    }
  }

  function saveSimpleModal() {
    const kind = app.modal.kind;
    const editor = app.modal.editor;
    let result;
    if (kind === 'subject') {
      result = V.validateSubjectDraft({ id: editor.id, name: editor.name, alias: editor.alias });
    } else if (kind === 'position') {
      result = V.validatePositionDraft({
        id: editor.id,
        name: editor.name,
        annualHours: editor.annualHours,
      });
    } else if (kind === 'slotType') {
      result = V.validateSlotTypeDraft({
        id: editor.id,
        name: editor.name,
        alias: editor.alias,
        countsAsLesson: editor.countsAsLesson,
      });
    } else if (kind === 'group') {
      result = V.validateGroupDraft(
        { id: editor.id, name: editor.name, streamId: editor.streamId },
        app.streams
      );
    } else if (kind === 'stream') {
      result = V.validateStreamDraft({ id: editor.id, name: editor.name });
    } else if (kind === 'location') {
      result = V.validateLocationDraft({ id: editor.id, name: editor.name });
    } else {
      return;
    }

    if (!result.ok) {
      editor.error = V.validationMessage(result.errors);
      render();
      return;
    }

    try {
      if (kind === 'subject') app.db.saveSubject(result.value);
      else if (kind === 'position') app.db.savePosition(result.value);
      else if (kind === 'slotType') app.db.saveSlotType(result.value);
      else if (kind === 'group') app.db.saveGroup(result.value);
      else if (kind === 'stream') app.db.saveStream(result.value);
      else if (kind === 'location') app.db.saveLocation(result.value);
      app.modal = null;
      afterDbChange();
    } catch (error) {
      editor.error = error.message;
      render();
    }
  }

  function deleteFromModal() {
    const modal = app.modal;
    if (!modal) return;
    if (modal.kind === 'slot') {
      try {
        app.db.deleteSlot(modal.editor.id);
        app.modal = null;
        afterDbChange();
      } catch (error) {
        modal.editor.error = error.message;
        modal.editor.confirmDelete = false;
        render();
      }
      return;
    }
    if (modal.kind === 'teacher') {
      try {
        app.db.deleteTeacher(modal.editor.id);
        app.modal = null;
        afterDbChange();
      } catch (error) {
        modal.editor.error = error.message;
        modal.editor.confirmDelete = false;
        render();
      }
      return;
    }
    const mapping = {
      subject: 'deleteSubject',
      position: 'deletePosition',
      slotType: 'deleteSlotType',
      group: 'deleteGroup',
      stream: 'deleteStream',
      location: 'deleteLocation',
    };
    const method = mapping[modal.kind];
    if (!method) return;
    try {
      app.db[method](modal.editor.id);
      app.modal = null;
      afterDbChange();
    } catch (error) {
      modal.editor.error = error.message;
      modal.editor.confirmDelete = false;
      render();
    }
  }

  function confirmDelete() {
    const modal = app.modal;
    if (!modal) return;
    if (modal.kind === 'confirmTeacher') {
      try {
        app.db.deleteTeacher(modal.id);
        app.modal = null;
        afterDbChange();
      } catch (error) {
        app.setBanner(error.message);
      }
      return;
    }
    if (modal.kind === 'confirmSubject') {
      try {
        app.db.deleteSubject(modal.id);
        app.modal = null;
        afterDbChange();
      } catch (error) {
        app.setBanner(error.message);
      }
      return;
    }
    if (modal.kind === 'confirmPosition') {
      try {
        app.db.deletePosition(modal.id);
        app.modal = null;
        afterDbChange();
      } catch (error) {
        app.setBanner(error.message);
      }
      return;
    }
    if (modal.kind === 'confirmAllSlots') {
      try {
        app.db.deleteAllSlots();
        app.modal = null;
        afterDbChange();
      } catch (error) {
        app.setBanner(error.message);
      }
      return;
    }
    deleteFromModal();
  }

  // --- Отчёт: применение фильтра ---

  function applyReportFilter() {
    const errors = [];
    const fromParsed = D.parseDateInput(app.report.fromDate);
    const toParsed = D.parseDateInput(app.report.toDate);
    let from = null;
    let to = null;

    if (fromParsed.ok) {
      if (fromParsed.value == null) errors.push('Укажите дату начала периода.');
      else from = fromParsed.value;
    } else {
      errors.push(`Дата начала: ${fromParsed.error}.`);
    }

    if (toParsed.ok) {
      if (toParsed.value == null) errors.push('Укажите дату окончания периода.');
      else to = toParsed.value;
    } else {
      errors.push(`Дата окончания: ${toParsed.error}.`);
    }

    if (from && to && from > to) {
      errors.push('Дата начала не может быть позже даты окончания.');
    }
    if (app.report.teacherId != null && !app.teachers.some((teacher) => teacher.id === app.report.teacherId)) {
      errors.push('Выбранный преподаватель больше не существует.');
    }

    if (errors.length) {
      app.report.error = errors.join(' ');
      render();
      return;
    }

    app.report.error = null;
    app.report.applied = {
      from: D.formatDateInput(from),
      to: D.formatDateInput(to),
      fromIso: D.toIso(from),
      toIso: D.toIso(to),
      scope:
        app.report.teacherId == null
          ? { mode: 'all', teacherId: null }
          : { mode: 'only', teacherId: app.report.teacherId },
    };
    render();
  }

  function resetReportFilter() {
    const [from, to] = D.monthBounds(app.today());
    app.report.teacherId = null;
    app.report.fromDate = D.formatDateInput(from);
    app.report.toDate = D.formatDateInput(to);
    app.report.error = null;
    app.report.applied = {
      from: D.formatDateInput(from),
      to: D.formatDateInput(to),
      fromIso: D.toIso(from),
      toIso: D.toIso(to),
      scope: { mode: 'all', teacherId: null },
    };
    render();
  }

  // --- Импорт из Excel ---

  function checkImport() {
    const modal = app.modal;
    if (!modal.fileBytes) {
      modal.error = 'Сначала выберите книгу и прочитайте список листов.';
      render();
      return;
    }
    let parsed;
    try {
      parsed = IP.parseImportSheet(modal.fileBytes, modal.sheet, modal.department);
    } catch (error) {
      modal.error = error.message;
      modal.report = null;
      render();
      return;
    }
    modal.error = null;
    modal.matchedRows = parsed.matchedRows;
    modal.parsed = parsed;
    try {
      const catalog = IMPORTER.loadCatalog(app.db);
      modal.report = IMPORTER.runImport(app.db, catalog, false, parsed.lessons);
    } catch (error) {
      modal.error = error.message;
      render();
      return;
    }
    render();
  }

  function runImport() {
    const modal = app.modal;
    if (!modal.report || !modal.parsed) {
      modal.error = 'Сначала проверьте файл.';
      render();
      return;
    }
    try {
      const report = app.db.transaction(() => {
        const catalog = IMPORTER.loadCatalog(app.db);
        return IMPORTER.runImport(app.db, catalog, true, modal.parsed.lessons);
      });
      modal.report = report;
      modal.imported = true;
      app.modal = null;
      afterDbChange();
      app.setBanner(
        `Импорт выполнен: добавлено занятий — ${report.acceptedRows}, пропущено — ${report.skipped.length}.`
      );
    } catch (error) {
      modal.error = error.message;
      render();
    }
  }

  // --- Экспорт в XLSX ---

  function saveExport() {
    const modal = app.modal;
    let filename = String(modal.path || '').trim();
    if (!filename) {
      modal.error = 'Укажите имя файла для сохранения';
      render();
      return;
    }
    if (!/\.xlsx$/i.test(filename)) filename = `${filename}.xlsx`;
    try {
      const table = global.EDU_EXPORT.buildTable(app);
      const bytes = global.EDU_EXPORT.scheduleWorkbookBytes(table);
      STORE.downloadBlob(bytes, filename);
      app.modal = null;
      app.setBanner(`Расписание выгружено: ${filename}`);
    } catch (error) {
      modal.error = `Не удалось сохранить файл: ${error.message || error}`;
      render();
    }
  }

  // --- Файл БД ---

  function saveDbFile() {
    if (!app.db) return;
    try {
      const bytes = app.db.exportBytes();
      STORE.downloadBlob(bytes, 'schedule.db');
      app.modal = null;
      app.setBanner('Файл базы данных сохранён: schedule.db');
    } catch (error) {
      app.modal.error = `Не удалось сохранить файл: ${error.message || error}`;
      render();
    }
  }

  function openDbFile(file) {
    const reader = new FileReader();
    reader.onload = () => {
      try {
        const bytes = new Uint8Array(reader.result);
        const database = R.Database.fromBytes(app.SQL, bytes);
        if (app.db) app.db.close();
        app.db = database;
        app.modal = null;
        app.reload();
        schedulePersist();
        app.setBanner('Файл базы данных открыт');
      } catch (error) {
        if (app.modal) {
          app.modal.error = error.message;
          render();
        } else {
          app.setBanner(error.message);
        }
      }
    };
    reader.readAsArrayBuffer(file);
  }

  function seedDemoData() {
    if (!app.db) return;
    try {
      const report = global.EDU_SEED.seedDemo(app.db, app.today());
      afterDbChange();
      app.setBanner(
        `Демо-данные добавлены: преподавателей — ${report.teachers}, занятий — ${report.slots}.`
      );
    } catch (error) {
      app.setBanner(error.message);
    }
  }

  // --- Обработчики событий ---

  function handleField(name, value) {
    switch (name) {
      case 'teacherSearch':
        app.teacherSearch = value;
        render();
        break;
      case 'subjectSearch':
        app.subjectSearch = value;
        render();
        break;
      case 'report.fromDate':
        app.report.fromDate = value;
        break;
      case 'report.toDate':
        app.report.toDate = value;
        break;
      case 'import.sheet':
        if (app.modal) app.modal.sheet = value;
        break;
      case 'import.department':
        if (app.modal) app.modal.department = value;
        break;
      case 'export.path':
        if (app.modal) app.modal.path = value;
        break;
      case 'slot.onceDate': {
        if (!app.modal) break;
        const editor = app.modal.editor;
        editor.onceDate = value;
        const parsed = D.parseDateInput(value);
        if (parsed.ok && parsed.value) editor.weekday = D.weekdayFromDate(parsed.value);
        editor.error = null;
        break;
      }
      case 'slot.order':
      case 'slot.duration':
      case 'slot.rating':
      case 'slot.topicNumber':
      case 'slot.description':
      case 'teacher.name':
      case 'teacher.rate':
      case 'teacher.note':
      case 'subject.name':
      case 'subject.alias':
      case 'position.name':
      case 'position.annualHours':
      case 'slotType.name':
      case 'slotType.alias':
      case 'group.name':
      case 'stream.name':
      case 'location.name': {
        if (!app.modal) break;
        const [scope, field] = name.split('.');
        app.modal.editor[field] = value;
        app.modal.editor.error = null;
        break;
      }
      case 'slot.typeId':
      case 'slot.locationId':
      case 'slot.subjectId':
      case 'teacher.positionId':
      case 'group.streamId': {
        if (!app.modal) break;
        const [scope, field] = name.split('.');
        const parsed = value === '' ? null : Number(value);
        app.modal.editor[field] = parsed;
        app.modal.editor.error = null;
        break;
      }
      default:
        break;
    }
  }

  function handleAction(element, event) {
    const action = element.getAttribute('data-action');
    if (!action) return;
    const idAttr = element.getAttribute('data-id');

    switch (action) {
      case 'nav': {
        const target = element.getAttribute('data-target');
        const tab = element.getAttribute('data-tab');
        app.screen = target;
        if (tab) app.dictionaryTab = tab;
        render();
        break;
      }
      case 'dict-tab':
        app.dictionaryTab = element.getAttribute('data-tab');
        render();
        break;
      case 'prev':
      case 'next': {
        const delta = action === 'prev' ? -1 : 1;
        if (app.view === 'week') {
          app.anchor = D.addDays(app.anchor, delta * 7);
        } else {
          app.anchor = D.shiftMonth(app.anchor, delta);
        }
        render();
        break;
      }
      case 'today':
        app.anchor = app.today();
        render();
        break;
      case 'set-view':
        app.view = element.getAttribute('data-view');
        render();
        break;
      case 'dismiss-banner':
        app.banner = null;
        render();
        break;
      case 'open-day': {
        const teacher = element.getAttribute('data-teacher');
        const date = D.fromIso(element.getAttribute('data-date'));
        openDay(teacher === '' ? null : Number(teacher), date);
        break;
      }
      case 'open-new-slot':
        openNewSlot(null);
        break;
      case 'open-new-slot-for': {
        const teacher = element.getAttribute('data-teacher');
        const date = D.fromIso(element.getAttribute('data-date'));
        openNewSlot({ teacherId: teacher === '' ? null : Number(teacher), date });
        break;
      }
      case 'edit-slot':
        openSlot(Number(idAttr));
        break;
      case 'toggle-control': {
        const slotId = Number(idAttr);
        const date = app.modal.panel.date;
        const iso = D.toIso(date);
        const slot = app.slots.find((item) => item.id === slotId);
        if (!slot) {
          app.setBanner('Занятие больше не существует');
          break;
        }
        if (slot.onceDate !== iso) {
          app.setBanner('Занятие не проводится в выбранный день');
          break;
        }
        if (date > app.today()) {
          app.setBanner('Нельзя отметить контроль будущей датой');
          break;
        }
        try {
          app.db.setSlotControl(slotId, iso, !app.slotControlCompleted(slotId, date));
          afterDbChange();
          app.modal = { kind: 'day', panel: { teacherId: app.modal.panel.teacherId, date } };
          render();
        } catch (error) {
          app.setBanner(error.message);
        }
        break;
      }
      case 'open-new-teacher':
        openTeacher(null);
        break;
      case 'edit-teacher':
        openTeacher(Number(idAttr));
        break;
      case 'ask-delete-teacher': {
        const teacher = app.teachers.find((item) => item.id === Number(idAttr));
        if (!teacher) {
          app.setBanner('Преподаватель больше не существует');
          break;
        }
        app.modal = {
          kind: 'confirmTeacher',
          id: teacher.id,
          name: V.teacherDisplayName(teacher),
          assignedSlots: app.slotCountForTeacher(teacher.id),
        };
        render();
        break;
      }
      case 'open-new-subject':
        openSimpleModal('subject', null, { name: '', alias: '' });
        break;
      case 'edit-subject':
        openSimpleModal('subject', Number(idAttr), { name: '', alias: '' });
        break;
      case 'ask-delete-subject': {
        const subject = app.subjects.find((item) => item.id === Number(idAttr));
        if (!subject) {
          app.setBanner('Предмет больше не существует');
          break;
        }
        app.modal = {
          kind: 'confirmSubject',
          id: subject.id,
          name: subject.name,
          linkedTeachers: app.subjectTeacherCount(subject.id),
        };
        render();
        break;
      }
      case 'open-new-position':
        openSimpleModal('position', null, { name: '', annualHours: '' });
        break;
      case 'edit-position':
        openSimpleModal('position', Number(idAttr), { name: '', annualHours: '' });
        break;
      case 'ask-delete-position': {
        const position = app.positions.find((item) => item.id === Number(idAttr));
        if (!position) {
          app.setBanner('Должность больше не существует');
          break;
        }
        app.modal = {
          kind: 'confirmPosition',
          id: position.id,
          name: position.name,
          linkedTeachers: app.positionTeacherCount(position.id),
        };
        render();
        break;
      }
      case 'open-new-slot-type':
        openSimpleModal('slotType', null, { name: '', alias: '', countsAsLesson: true });
        break;
      case 'edit-slot-type':
        openSimpleModal('slotType', Number(idAttr), { name: '', alias: '', countsAsLesson: true });
        break;
      case 'ask-delete-slot-type': {
        const slotType = app.slotTypes.find((item) => item.id === Number(idAttr));
        if (!slotType) {
          app.setBanner('Тип занятия больше не существует');
          break;
        }
        if (app.slotTypeUsage(slotType.id) > 0) {
          app.setBanner(`Тип «${slotType.name}» используется в расписании и не может быть удалён`);
          break;
        }
        openSimpleModal('slotType', slotType.id, { name: '', alias: '', countsAsLesson: true });
        if (app.modal) app.modal.editor.confirmDelete = true;
        render();
        break;
      }
      case 'open-new-group':
        openSimpleModal('group', null, { name: '', streamId: null });
        break;
      case 'edit-group':
        openSimpleModal('group', Number(idAttr), { name: '', streamId: null });
        break;
      case 'ask-delete-group': {
        const group = app.groups.find((item) => item.id === Number(idAttr));
        if (!group) {
          app.setBanner('Группа больше не существует');
          break;
        }
        const usage = app.slots.filter((slot) => slot.groupIds.includes(group.id)).length;
        openSimpleModal('group', group.id, { name: '', streamId: null });
        if (app.modal) {
          app.modal.editor.confirmDelete = true;
          app.modal.editor.error = `Удалить группу «${group.name}»? Она будет снята с занятий (всего ${usage}).`;
        }
        render();
        break;
      }
      case 'open-new-stream':
        openSimpleModal('stream', null, { name: '' });
        break;
      case 'edit-stream':
        openSimpleModal('stream', Number(idAttr), { name: '' });
        break;
      case 'ask-delete-stream': {
        const stream = app.streams.find((item) => item.id === Number(idAttr));
        if (!stream) {
          app.setBanner('Поток больше не существует');
          break;
        }
        const count = app.streamGroupCount(stream.id);
        openSimpleModal('stream', stream.id, { name: '' });
        if (app.modal) {
          app.modal.editor.confirmDelete = true;
          app.modal.editor.error = `Удалить поток «${stream.name}»? ${count} групп(ы) останутся без потока.`;
        }
        render();
        break;
      }
      case 'open-new-location':
        openSimpleModal('location', null, { name: '' });
        break;
      case 'edit-location':
        openSimpleModal('location', Number(idAttr), { name: '' });
        break;
      case 'ask-delete-location': {
        const location = app.locations.find((item) => item.id === Number(idAttr));
        if (!location) {
          app.setBanner('Место проведения больше не существует');
          break;
        }
        const usage = app.locationUsage(location.id);
        openSimpleModal('location', location.id, { name: '' });
        if (app.modal) {
          app.modal.editor.confirmDelete = true;
          app.modal.editor.error = `Удалить место «${location.name}»? Оно будет снято с занятий (всего ${usage}).`;
        }
        render();
        break;
      }
      case 'ask-delete-all-slots':
        if (!app.slots.length) {
          app.setBanner('В расписании нет занятий для удаления');
          break;
        }
        app.modal = { kind: 'confirmAllSlots', count: app.slots.length };
        render();
        break;
      case 'lesson-filter': {
        const value = element.value;
        if (value === 'all') app.lessonTeacherFilter = { mode: 'all', teacherId: null };
        else if (value === 'unassigned') app.lessonTeacherFilter = { mode: 'unassigned', teacherId: null };
        else app.lessonTeacherFilter = { mode: 'teacher', teacherId: Number(value.split(':')[1]) };
        render();
        break;
      }
      case 'report-teacher': {
        const value = element.value;
        app.report.teacherId = value === '' ? null : Number(value);
        render();
        break;
      }
      case 'apply-report':
        applyReportFilter();
        break;
      case 'reset-report':
        resetReportFilter();
        break;
      case 'toggle-teacher': {
        if (!app.modal) break;
        const teacherId = Number(idAttr);
        const list = app.modal.editor.teacherIds;
        const index = list.indexOf(teacherId);
        if (index >= 0) list.splice(index, 1);
        else list.push(teacherId);
        app.modal.editor.error = null;
        render();
        break;
      }
      case 'toggle-group': {
        if (!app.modal) break;
        const groupId = Number(idAttr);
        const list = app.modal.editor.groupIds;
        const index = list.indexOf(groupId);
        if (index >= 0) list.splice(index, 1);
        else list.push(groupId);
        app.modal.editor.error = null;
        render();
        break;
      }
      case 'toggle-subject': {
        if (!app.modal) break;
        const subjectId = Number(idAttr);
        const list = app.modal.editor.subjectIds;
        const index = list.indexOf(subjectId);
        if (index >= 0) list.splice(index, 1);
        else list.push(subjectId);
        app.modal.editor.error = null;
        render();
        break;
      }
      case 'toggle-counts-as-lesson': {
        if (!app.modal) break;
        app.modal.editor.countsAsLesson = element.checked;
        render();
        break;
      }
      case 'set-color': {
        if (!app.modal) break;
        app.modal.editor.color = element.getAttribute('data-color');
        render();
        break;
      }
      case 'request-delete':
        if (app.modal && app.modal.editor) {
          app.modal.editor.confirmDelete = true;
          app.modal.editor.error = null;
          render();
        }
        break;
      case 'cancel-delete':
        if (app.modal && app.modal.editor) {
          app.modal.editor.confirmDelete = false;
          app.modal.editor.error = null;
          render();
        }
        break;
      case 'confirm-delete':
        confirmDelete();
        break;
      case 'save-modal':
        if (!app.modal) break;
        if (app.modal.kind === 'slot') saveSlotModal();
        else if (app.modal.kind === 'teacher') saveTeacherModal();
        else saveSimpleModal();
        break;
      case 'close-modal':
        app.modal = null;
        render();
        break;
      case 'overlay':
        if (event.target === element) {
          app.modal = null;
          render();
        }
        break;
      case 'open-export':
        openExport();
        break;
      case 'open-import':
        openImport();
        break;
      case 'choose-import-file':
        pickImportFile();
        break;
      case 'read-import-file':
        readImportFile();
        break;
      case 'check-import':
        checkImport();
        break;
      case 'run-import':
        runImport();
        break;
      case 'save-export':
        saveExport();
        break;
      case 'open-db':
        openDbModal();
        break;
      case 'open-db-file':
        pickFile('.db,.sqlite,.sqlite3', (file) => openDbFile(file));
        break;
      case 'save-db-file':
        saveDbFile();
        break;
      case 'seed-demo':
        seedDemoData();
        break;
      default:
        break;
    }
  }

  function pickFile(accept, onLoad) {
    const input = document.createElement('input');
    input.type = 'file';
    input.className = 'file-input';
    input.accept = accept;
    input.addEventListener('change', () => {
      const file = input.files && input.files[0];
      if (file) onLoad(file);
      input.remove();
    });
    document.body.appendChild(input);
    input.click();
  }

  function pickImportFile() {
    pickFile('.xlsx,.xls', (file) => {
      const reader = new FileReader();
      reader.onload = () => {
        try {
          const bytes = new Uint8Array(reader.result);
          const names = IP.importSheetNames(bytes);
          app.modal.fileName = file.name;
          app.modal.fileBytes = bytes;
          app.modal.sheets = names;
          app.modal.sheet = names.length ? names[0] : '';
          app.modal.error = null;
          app.modal.report = null;
          app.modal.parsed = null;
          render();
        } catch (error) {
          app.modal.error = error.message;
          render();
        }
      };
      reader.readAsArrayBuffer(file);
    });
  }

  function readImportFile() {
    if (!app.modal.fileBytes) {
      app.modal.error = 'Сначала выберите книгу.';
      render();
      return;
    }
    try {
      const names = IP.importSheetNames(app.modal.fileBytes);
      app.modal.sheets = names;
      if (!names.includes(app.modal.sheet)) app.modal.sheet = names[0] || '';
      app.modal.error = null;
      render();
    } catch (error) {
      app.modal.error = error.message;
      render();
    }
  }

  // --- Инициализация ---

  function base64ToBytes(base64) {
    const binary = atob(base64);
    const bytes = new Uint8Array(binary.length);
    for (let index = 0; index < binary.length; index += 1) bytes[index] = binary.charCodeAt(index);
    return bytes;
  }

  async function init() {
    const root = document.getElementById('app');
    root.innerHTML = '<div class="loading">Загрузка базы данных…</div>';

    app.SQL = await global.initSqlJs({ wasmBinary: base64ToBytes(global.EDU_WASM_BASE64) });

    let bytes = null;
    try {
      bytes = await STORE.loadBytes();
    } catch (error) {
      app.banner = `Не удалось прочитать сохранённые данные из браузера: ${error.message || error}`;
    }

    if (bytes && bytes.length) {
      try {
        app.db = R.Database.fromBytes(app.SQL, bytes);
      } catch (error) {
        app.banner = error.message;
        app.db = R.Database.createEmpty(app.SQL);
      }
    } else {
      app.db = R.Database.createEmpty(app.SQL);
    }

    app.reload();
    resetReportFilter();

    // Проверка сохранённого состояния: IndexedDB может быть недоступен.
    try {
      await STORE.saveBytes(app.db.exportBytes());
    } catch (error) {
      app.banner = `Данные не сохраняются в браузере: ${error.message || error}. Сохраняйте файл БД вручную.`;
    }

    render();
  }

  function bindEvents() {
    document.addEventListener('click', (event) => {
      const element = event.target.closest('[data-action]');
      if (!element) return;
      if (element.tagName === 'INPUT' || element.tagName === 'SELECT') return;
      handleAction(element, event);
    });

    document.addEventListener('input', (event) => {
      const element = event.target;
      if (element.tagName === 'INPUT' || element.tagName === 'TEXTAREA') {
        const field = element.getAttribute('data-field');
        if (field) handleField(field, element.value);
      }
    });

    document.addEventListener('change', (event) => {
      const element = event.target;
      if (element.tagName === 'SELECT') {
        const field = element.getAttribute('data-field');
        if (field) {
          handleField(field, element.value);
          return;
        }
        const action = element.getAttribute('data-action');
        if (action) handleAction(element, event);
        return;
      }
      if (element.tagName === 'INPUT' && element.type === 'checkbox') {
        const action = element.getAttribute('data-action');
        if (action) handleAction(element, event);
        return;
      }
      if (element.tagName === 'INPUT') {
        const field = element.getAttribute('data-field');
        if (field) handleField(field, element.value);
      }
    });

    document.addEventListener('keydown', (event) => {
      if (event.key === 'Escape' && app.modal) {
        app.modal = null;
        render();
        return;
      }
      if ((event.metaKey || event.ctrlKey) && event.key.toLowerCase() === 'n') {
        event.preventDefault();
        openNewSlot(null);
      }
    });

    window.addEventListener('beforeunload', (event) => {
      if (app.pendingSave) {
        event.preventDefault();
        event.returnValue = '';
      }
    });
  }

  global.EDU_APP = {
    app,
    render,
    init,
    bindEvents,
    openDbFile,
    pickFile,
  };
})(typeof window !== 'undefined' ? window : globalThis);