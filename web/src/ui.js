//! Отрисовка интерфейса: экраны и модальные окна (перенос каталога src/ui).
(function (global) {
  'use strict';

  const D = global.EDU_DATE;
  const V = global.EDU_VALIDATION;
  const W = global.EDU_WORKLOAD;

  function esc(value) {
    return String(value == null ? '' : value)
      .replace(/&/g, '&amp;')
      .replace(/</g, '&lt;')
      .replace(/>/g, '&gt;')
      .replace(/"/g, '&quot;');
  }

  function wordLessons(count) {
    const remainder100 = count % 100;
    const remainder10 = count % 10;
    if (remainder100 >= 11 && remainder100 <= 14) return 'занятий';
    if (remainder10 === 1) return 'занятие';
    if (remainder10 >= 2 && remainder10 <= 4) return 'занятия';
    return 'занятий';
  }

  function wordTeachers(count) {
    const remainder100 = count % 100;
    const remainder10 = count % 10;
    if (remainder100 >= 11 && remainder100 <= 14) return 'преподавателей';
    if (remainder10 === 1) return 'преподаватель';
    if (remainder10 >= 2 && remainder10 <= 4) return 'преподавателя';
    return 'преподавателей';
  }

  function formatAcademicHours(minutes) {
    const divisor = 45;
    const hours = Math.floor(minutes / divisor);
    const remainder = minutes % divisor;
    const hundredths = Math.round((remainder * 100) / divisor);
    if (hundredths === 0) return String(hours);
    if (hundredths === 100) return String(hours + 1);
    if (hundredths % 10 === 0) return `${hours},${hundredths / 10}`;
    return `${hours},${String(hundredths).padStart(2, '0')}`;
  }

  function formatSignedDuration(plan, fact) {
    const difference = fact - plan;
    const sign = difference > 0 ? '+' : difference < 0 ? '-' : '';
    return `${sign}${formatAcademicHours(Math.abs(difference))}`;
  }

  function teacherColor(hex) {
    const trimmed = String(hex || '').trim().replace('#', '');
    if (trimmed.length !== 6) return 'var(--muted)';
    const value = parseInt(trimmed, 16);
    if (Number.isNaN(value)) return 'var(--muted)';
    return `#${trimmed}`;
  }

  // --- Навигация ---

  const NAV_ITEMS = [
    ['calendar', 'Расписание'],
    ['workload', 'Нагрузка'],
    ['reports', 'Отчеты'],
    ['dictionaries', 'Справочники'],
  ];

  function renderNav(app) {
    const items = NAV_ITEMS.map(([key, label]) => {
      const active = app.screen === key ? ' active' : '';
      return `<button class="nav-button${active}" data-action="nav" data-target="${key}">${esc(label)}</button>`;
    }).join('');
    return `<div class="nav">
      <span class="nav-brand">Edu Scheduler</span>
      ${items}
      <span class="nav-spacer"></span>
      <button class="btn" data-action="open-db">Файл БД</button>
      <button class="btn" data-action="seed-demo">Демо-данные</button>
    </div>`;
  }

  function renderBanner(app) {
    if (!app.banner) return '';
    return `<div class="banner">
      <span class="grow">${esc(app.banner)}</span>
      <button data-action="dismiss-banner" title="Закрыть">×</button>
    </div>`;
  }

  // --- Расписание ---

  function renderSchedule(app) {
    const dates = app.calendarDates();
    const isWeek = app.view === 'week';
    const today = app.today();
    const todayIso = D.toIso(today);

    const headCells = dates
      .map((date) => {
        const iso = D.toIso(date);
        const isToday = iso === todayIso;
        const weekend = D.isWeekend(D.weekdayFromDate(date));
        const classes = ['date-head'];
        if (isToday) classes.push('today');
        const bg = isToday ? 'var(--today-bg)' : weekend ? 'var(--weekend-bg)' : 'var(--surface-muted)';
        return `<th class="${isWeek ? 'week' : ''}${isToday ? ' today' : ''}${weekend ? ' weekend' : ''}" style="background:${bg}">
          <div class="date-head">
            <span class="dow${isToday ? ' today' : ''}">${esc(D.weekdayShortLabel(D.weekdayFromDate(date)))}</span>
            <span class="day">${String(D.dayOf(date)).padStart(2, '0')}</span>
          </div>
        </th>`;
      })
      .join('');

    const rows = [];
    for (const teacher of app.teachers) {
      const slotCount = app.slotCountForTeacher(teacher.id);
      rows.push(`<tr>
        <td class="teacher-col">
          <div class="row-between" style="height:62px">
            <span class="swatch" style="background:${teacherColor(teacher.color)}"></span>
            <div class="grow">
              <div class="title-15">${esc(V.teacherDisplayName(teacher))}</div>
              <div class="muted">Занятий: ${slotCount}</div>
            </div>
          </div>
        </td>
        ${dates.map((date) => renderScheduleCell(app, teacher.id, date, todayIso)).join('')}
      </tr>`);
    }

    if (app.unassignedSlotCount() > 0) {
      rows.push(`<tr>
        <td class="teacher-col unassigned">
          <div class="row-between" style="height:62px">
            <span class="swatch" style="background:var(--warning)"></span>
            <div class="grow">
              <div class="title-15">Без преподавателя</div>
              <div class="muted">Занятий: ${app.unassignedSlotCount()}</div>
            </div>
          </div>
        </td>
        ${dates.map((date) => renderScheduleCell(app, null, date, todayIso)).join('')}
      </tr>`);
    }

    if (app.teachers.length === 0 && app.unassignedSlotCount() === 0) {
      return `${renderScheduleToolbar(app)}
        <div class="schedule-wrap">
          <div class="empty-state">
            <div class="title-17">Пока нет преподавателей</div>
            <div class="hint">Добавьте преподавателей в разделе «Справочники», чтобы построить расписание.</div>
            <button class="btn primary" data-action="nav" data-target="dictionaries" data-tab="teachers">Открыть преподавателей</button>
          </div>
        </div>`;
    }

    const period =
      app.view === 'week'
        ? D.formatWeekRange(D.weekStart(app.anchor))
        : D.formatMonth(app.anchor);

    return `${renderScheduleToolbar(app, period)}
      <div class="schedule-wrap">
        <table class="schedule-grid${isWeek ? ' week' : ''}">
          <thead><tr><th class="teacher-col">Преподаватель</th>${headCells}</tr></thead>
          <tbody>${rows.join('')}</tbody>
        </table>
      </div>`;
  }

  function renderScheduleCell(app, teacherId, date, todayIso) {
    const slots = teacherId == null
      ? app.unassignedDaySlots(date)
      : app.daySlots(teacherId, date);
    const iso = D.toIso(date);
    const isToday = iso === todayIso;
    const weekend = D.isWeekend(D.weekdayFromDate(date));
    const classes = ['cell'];
    if (isToday) classes.push('today');
    if (weekend) classes.push('weekend');

    const chips = slots
      .slice(0, 5)
      .map((slot) => {
        const counts = app.slotCountsAsLesson(slot);
        const label = app.slotCardLabel(slot);
        return `<div class="chip${counts ? '' : ' muted'}">${esc(label)}</div>`;
      })
      .join('');

    const body = slots.length ? chips : '<div class="empty-dot">·</div>';
    const teacher = teacherId == null ? '' : String(teacherId);
    return `<td class="${classes.join(' ')}" data-action="open-day" data-teacher="${teacher}" data-date="${iso}">${body}</td>`;
  }

  function renderScheduleToolbar(app, period) {
    const text =
      period ||
      (app.view === 'week'
        ? D.formatWeekRange(D.weekStart(app.anchor))
        : D.formatMonth(app.anchor));
    return `<div class="toolbar">
      <button class="btn" data-action="prev">←</button>
      <button class="btn" data-action="today">Сегодня</button>
      <button class="btn" data-action="next">→</button>
      <span class="period">${esc(text)}</span>
      <span class="nav-spacer"></span>
      <button class="btn toggle${app.view === 'week' ? ' active' : ''}" data-action="set-view" data-view="week">Неделя</button>
      <button class="btn toggle${app.view === 'month' ? ' active' : ''}" data-action="set-view" data-view="month">Месяц</button>
      <button class="btn" data-action="open-export">Экспорт XLSX</button>
      <button class="btn" data-action="open-import">Импорт Excel</button>
      <button class="btn primary" data-action="open-new-slot">+ Занятие</button>
    </div>`;
  }

  // --- Нагрузка ---

  function renderWorkload(app) {
    if (app.teachers.length === 0) {
      return `<div class="workload-body">
        <div class="empty-state">
          <div class="title-17">Пока нет преподавателей</div>
          <div class="hint">Добавьте преподавателей и назначьте им должности, чтобы увидеть нагрузку.</div>
          <button class="btn primary" data-action="open-new-teacher">+ Преподаватель</button>
        </div>
      </div>`;
    }

    const totals = app.workloadTotals();
    const weekendDays = app.teachers.reduce(
      (sum, teacher) => sum + app.teacherWorkload(teacher).weekendLessonDays,
      0
    );

    const summary = `<div class="metrics">
      ${metric('Преподавателей', String(app.teachers.length))}
      ${metric('Год', String(app.workloadYear))}
      ${metric('План за год', formatAcademicHours(totals.plan))}
      ${metric('Факт за год', formatAcademicHours(totals.fact))}
      ${metric('Отклонение', formatSignedDuration(totals.plan, totals.fact))}
      ${metric('Занятия в выходные, дней', String(weekendDays))}
    </div>`;

    const blocks = [];
    for (const position of app.positions) {
      const teachers = app.teachers.filter((teacher) => teacher.positionId === position.id);
      if (!teachers.length) continue;
      blocks.push(renderWorkloadGroup(app, position, teachers));
    }
    const withoutPosition = app.teachers.filter((teacher) => {
      if (teacher.positionId == null) return true;
      return !app.positions.some((position) => position.id === teacher.positionId);
    });
    if (withoutPosition.length) {
      blocks.push(renderWorkloadGroup(app, null, withoutPosition));
    }

    let note = '';
    if (app.positions.length === 0) {
      note = `<div class="muted-box row-between">
        <span>Должности не заданы — планы преподавателей не рассчитываются.</span>
        <button class="btn" data-action="nav" data-target="dictionaries" data-tab="positions">Должности</button>
      </div>`;
    }

    return `<div class="workload-body">
      <div class="stack">
        ${summary}
        ${blocks.join('')}
        ${note}
      </div>
    </div>`;
  }

  function renderWorkloadGroup(app, position, teachers) {
    let plan = 0;
    let fact = 0;
    for (const teacher of teachers) {
      const workload = app.teacherWorkload(teacher);
      plan += workload.targetMinutes || 0;
      fact += workload.annualMinutes;
    }
    const title = position ? position.name : 'Без должности';
    const subtitle = position
      ? `${position.annualHours} акад. ч/год · ${teachers.length} чел.`
      : 'План не задан';

    return `<div class="card">
      <div class="row-between" style="margin-bottom:8px">
        <div>
          <div class="title-17">${esc(title)}</div>
          <div class="muted">${esc(subtitle)}</div>
        </div>
        <div class="muted">План: ${formatAcademicHours(plan)} · Факт: ${formatAcademicHours(fact)}</div>
      </div>
      <div class="list">${teachers.map((teacher) => renderWorkloadCard(app, teacher)).join('')}</div>
    </div>`;
  }

  function renderWorkloadCard(app, teacher) {
    const workload = app.teacherWorkload(teacher);
    const position = teacher.positionId == null
      ? null
      : app.positions.find((item) => item.id === teacher.positionId) || null;
    const positionLabel = position ? position.name : 'Должность не указана';
    const meta = `${positionLabel} · ${V.rateLabel(teacher.rateBp)} · ${formatAcademicHours(workload.weeklyMinutes)} в неделю`;

    const status = (() => {
      if (workload.targetMinutes == null) return { text: 'Нет плана', className: 'muted' };
      if (workload.annualMinutes > workload.targetMinutes) return { text: 'Выше плана', className: 'danger' };
      if (workload.annualMinutes < workload.targetMinutes) return { text: 'Ниже плана', className: 'warning' };
      return { text: 'В норме', className: 'success' };
    })();

    const planText = workload.targetMinutes == null ? 'не задан' : formatAcademicHours(workload.targetMinutes);
    const delta =
      workload.targetMinutes == null ? '—' : formatSignedDuration(workload.targetMinutes, workload.annualMinutes);
    const percent =
      workload.targetMinutes && workload.targetMinutes > 0
        ? `${Math.round((workload.annualMinutes / workload.targetMinutes) * 100)}%`
        : '—';
    const progress =
      workload.targetMinutes && workload.targetMinutes > 0
        ? Math.min(1, workload.annualMinutes / workload.targetMinutes)
        : 0;
    const barColor = (() => {
      if (workload.targetMinutes == null) return 'var(--muted)';
      if (workload.annualMinutes > workload.targetMinutes) return 'var(--danger)';
      if (workload.annualMinutes < workload.targetMinutes) return 'var(--warning)';
      return 'var(--success)';
    })();

    return `<div class="card" style="box-shadow:none">
      <div class="row-between" style="margin-bottom:10px">
        <div class="row-between grow">
          <span class="swatch" style="background:${teacherColor(teacher.color)}"></span>
          <div class="grow">
            <div class="title-15">${esc(V.teacherDisplayName(teacher))}</div>
            <div class="muted">${esc(meta)}</div>
          </div>
        </div>
        <span class="badge ${status.className}">${esc(status.text)}</span>
      </div>
      <div class="progress"><span style="width:${Math.round(progress * 100)}%;background:${barColor}"></span></div>
      <div class="metrics" style="margin-top:10px">
        ${metric('План', planText)}
        ${metric('Факт', formatAcademicHours(workload.annualMinutes))}
        ${metric('Отклонение', delta)}
        ${metric('Выполнение', percent)}
        ${metric('Занятий', String(workload.annualLessons))}
        ${metric('Занятия в выходные, дней', String(workload.weekendLessonDays))}
      </div>
      ${
        workload.targetMinutes == null
          ? `<button class="btn" style="margin-top:10px" data-action="edit-teacher" data-id="${teacher.id}">Указать должность</button>`
          : ''
      }
    </div>`;
  }

  function metric(label, value) {
    return `<div class="metric"><span class="label">${esc(label)}</span><span class="value">${esc(value)}</span></div>`;
  }

  // --- Отчёты ---

  function renderReports(app) {
    const report = app.auditoriumReport();
    const teacherOptions = [
      '<option value="">Все преподаватели</option>',
      ...app.teachers.map(
        (teacher) =>
          `<option value="${teacher.id}"${app.report.teacherId === teacher.id ? ' selected' : ''}>${esc(V.teacherDisplayName(teacher))}</option>`
      ),
    ].join('');

    const filter = `<div class="card">
      <div class="stack">
        <div>
          <span class="section-label">Преподаватель</span>
          <select data-action="report-teacher">${teacherOptions}</select>
        </div>
        <div class="inline-form">
          <div style="width:150px">
            <span class="section-label">С даты</span>
            <input type="text" placeholder="ДД.ММ.ГГГГ" value="${esc(app.report.fromDate)}" data-field="report.fromDate" />
          </div>
          <div style="width:150px">
            <span class="section-label">По дату</span>
            <input type="text" placeholder="ДД.ММ.ГГГГ" value="${esc(app.report.toDate)}" data-field="report.toDate" />
          </div>
          <button class="btn primary" data-action="apply-report">Показать</button>
          <button class="btn" data-action="reset-report">Сбросить</button>
        </div>
        ${app.report.error ? `<div class="error-box">${esc(app.report.error)}</div>` : ''}
      </div>
    </div>`;

    const applied = app.report.applied;
    const appliedTeacher =
      applied.scope.mode === 'only'
        ? (() => {
            const teacher = app.teachers.find((item) => item.id === applied.scope.teacherId);
            return teacher ? V.teacherDisplayName(teacher) : 'Все преподаватели';
          })()
        : 'Все преподаватели';
    const summary = `<div class="muted-box row-between">
      <span class="section-label" style="margin:0">Применено</span>
      <span>${esc(app.report.applied.from)} — ${esc(app.report.applied.to)} · ${esc(appliedTeacher)}</span>
    </div>`;

    let body;
    if (app.teachers.length === 0) {
      body = `<div class="card">
        <div class="empty-state">
          <div class="title-17">Пока нет преподавателей</div>
          <div class="hint">Добавьте преподавателей и назначьте их на занятия, чтобы увидеть аудиторную нагрузку.</div>
          <button class="btn primary" data-action="open-new-teacher">Добавить преподавателя</button>
        </div>
      </div>`;
    } else if (!report.teachers.length) {
      body = `<div class="card">
        <div class="empty-state">
          <div class="title-17">За выбранный период занятий нет</div>
          <div class="hint">Измените период или выберите другого преподавателя. В отчет входят занятия с признаком «Учитывается в нагрузке».</div>
        </div>
      </div>`;
    } else {
      body = renderReportTable(app, report);
    }

    return `<div class="report-body">
      <div class="stack">
        <div class="title-24">Отчеты</div>
        <div>
          <div class="title-17">Аудиторная нагрузка</div>
          <div class="muted">Занятия из расписания за выбранный период.</div>
        </div>
        ${filter}
        ${summary}
        ${body}
        <div class="help-text">В расчет входят занятия, тип которых отмечен «Учитывается в нагрузке». Одно занятие полностью учитывается у каждого назначенного преподавателя независимо от числа групп. Один академический час равен 45 минутам. Отчет построен по текущему расписанию.</div>
      </div>
    </div>`;
  }

  function renderReportTable(app, report) {
    const header = `<tr>
      <th>Преподаватель</th>
      <th>Тип занятия</th>
      <th>Место проведения</th>
      <th class="end">Занятий</th>
      <th class="end">Акад. часов</th>
      <th class="end">Всего по преподавателю</th>
    </tr>`;

    const groups = report.teachers
      .map((load, index) => {
        const teacher = app.teachers.find((item) => item.id === load.teacherId);
        const name = teacher ? V.teacherDisplayName(teacher) : 'Преподаватель не найден';
        const total = `${load.totalLessons} ${wordLessons(load.totalLessons)} · ${formatAcademicHours(load.totalMinutes)} акад. ч`;
        const groupHeader = `<tr class="group${index % 2 ? ' alt' : ''}">
          <td>${esc(name)}</td><td>—</td><td>—</td><td class="end">—</td><td class="end">—</td>
          <td class="end">${esc(total)}</td>
        </tr>`;
        const details = load.details
          .map((detail) => {
            const slotType = app.slotTypes.find((item) => item.id === detail.slotTypeId);
            const typeName = slotType ? slotType.name : 'Неизвестный тип';
            let location = 'Место не указано';
            if (detail.locationId != null) {
              const found = app.locations.find((item) => item.id === detail.locationId);
              location = found ? found.name : 'Неизвестное место';
            }
            return `<tr>
              <td></td>
              <td>${esc(typeName)}</td>
              <td>${esc(location)}</td>
              <td class="end">${detail.lessons}</td>
              <td class="end">${formatAcademicHours(detail.minutes)}</td>
              <td class="end"></td>
            </tr>`;
          })
          .join('');
        return groupHeader + details;
      })
      .join('');

    return `<div class="card" style="padding:0;overflow-x:auto">
      <table class="report-table"><thead>${header}</thead><tbody>${groups}</tbody></table>
    </div>`;
  }

  // --- Справочники ---

  const DICT_TABS = [
    ['teachers', 'Преподаватели'],
    ['subjects', 'Предметы'],
    ['positions', 'Должности'],
    ['slotTypes', 'Типы занятий'],
    ['groups', 'Группы'],
    ['streams', 'Потоки'],
    ['locations', 'Места проведения'],
    ['slots', 'Занятия'],
  ];

  function renderDictionaries(app) {
    const tabs = DICT_TABS.map(([key, label]) => {
      const active = app.dictionaryTab === key ? ' active' : '';
      return `<button class="btn toggle${active}" data-action="dict-tab" data-tab="${key}">${esc(label)}</button>`;
    }).join('');

    const createAction = {
      teachers: 'open-new-teacher',
      subjects: 'open-new-subject',
      positions: 'open-new-position',
      slotTypes: 'open-new-slot-type',
      groups: 'open-new-group',
      streams: 'open-new-stream',
      locations: 'open-new-location',
      slots: 'open-new-slot',
    }[app.dictionaryTab];

    return `<div class="dict-head">
      <span class="title-20">Справочники</span>
      <span style="width:18px"></span>
      ${tabs}
      <span class="nav-spacer"></span>
      <button class="btn primary" data-action="${createAction}">Создать</button>
    </div>
    <div class="dict-body">${renderDictionaryBody(app)}</div>`;
  }

  function renderDictionaryBody(app) {
    switch (app.dictionaryTab) {
      case 'teachers':
        return renderTeachersList(app);
      case 'subjects':
        return renderSubjectsList(app);
      case 'positions':
        return renderPositionsList(app);
      case 'slotTypes':
        return renderSlotTypesList(app);
      case 'groups':
        return renderGroupsList(app);
      case 'streams':
        return renderStreamsList(app);
      case 'locations':
        return renderLocationsList(app);
      case 'slots':
        return renderLessonsList(app);
      default:
        return '';
    }
  }

  function emptyPanel(title, hint, action) {
    return `<div class="empty-state">
      <div class="title-17">${esc(title)}</div>
      <div class="hint">${esc(hint)}</div>
      ${action ? `<button class="btn primary" data-action="${action.action}">${esc(action.label)}</button>` : ''}
    </div>`;
  }

  function renderTeachersList(app) {
    const search = app.teacherSearch.trim().toLowerCase();
    const teachers = app.teachers.filter((teacher) => {
      if (search === '') return true;
      return (
        teacher.name.toLowerCase().includes(search) ||
        app.teacherSubjectNames(teacher).some((name) => name.toLowerCase().includes(search))
      );
    });

    if (app.teachers.length === 0) {
      return emptyPanel(
        'Пока нет преподавателей',
        'Добавьте первого преподавателя, чтобы назначать его на занятия.',
        null
      );
    }
    if (teachers.length === 0) {
      return emptyPanel('Ничего не найдено', 'Измените поисковый запрос.', null);
    }

    const rows = teachers
      .map((teacher) => {
        const slotCount = app.slotCountForTeacher(teacher.id);
        const subjectNames = app.teacherSubjectNames(teacher);
        const position = teacher.positionId == null
          ? null
          : app.positions.find((item) => item.id === teacher.positionId) || null;
        const positionLabel = position ? position.name : 'Должность не указана';
        const control = app.lastControlDate(teacher);
        const badge = control
          ? `<span class="badge success">Контроль: ${esc(D.formatDateInput(control))}</span>`
          : '<span class="badge warning">Требуется контроль</span>';
        return `<div class="card row-between">
          <span class="swatch" style="background:${teacherColor(teacher.color)}"></span>
          <div class="grow">
            <div class="title-15">${esc(V.teacherDisplayName(teacher))}</div>
            <div class="muted">${subjectNames.length ? esc(subjectNames.join(', ')) : 'Предметы не указаны'}</div>
            <div class="muted">${esc(positionLabel)} · ${esc(V.rateLabel(teacher.rateBp))}</div>
            ${teacher.note.trim() ? `<div class="muted">${esc(teacher.note)}</div>` : ''}
          </div>
          ${badge}
          <span class="badge muted">${slotCount} ${wordLessons(slotCount)}</span>
          <button class="btn" data-action="edit-teacher" data-id="${teacher.id}">Изменить</button>
          <button class="btn ghost" data-action="ask-delete-teacher" data-id="${teacher.id}">Удалить</button>
        </div>`;
      })
      .join('');

    return `<div class="stack">
      <input type="text" placeholder="Поиск по имени или предмету" value="${esc(app.teacherSearch)}" data-field="teacherSearch" />
      <div class="list">${rows}</div>
    </div>`;
  }

  function renderSubjectsList(app) {
    if (app.subjects.length === 0) {
      return emptyPanel('Пока нет предметов', 'Добавьте предмет, чтобы назначать его преподавателям.', null);
    }
    const rows = app.subjects
      .map((subject) => {
        const count = app.subjectTeacherCount(subject.id);
        const names = app.subjectTeacherNames(subject.id);
        const label = names.length ? names.join(', ') : 'Не назначен преподавателям';
        return `<div class="card row-between">
          <div class="grow">
            <div class="title-15">${esc(subject.name)}</div>
            <div class="muted">${esc(label)}</div>
            ${subject.alias ? `<div class="muted">Сокращение: ${esc(subject.alias)}</div>` : ''}
          </div>
          <span class="badge muted">${count} ${wordTeachers(count)}</span>
          <button class="btn" data-action="edit-subject" data-id="${subject.id}">Изменить</button>
          <button class="btn ghost" data-action="ask-delete-subject" data-id="${subject.id}">Удалить</button>
        </div>`;
      })
      .join('');
    return `<div class="stack">
      <input type="text" placeholder="Поиск по предмету" value="${esc(app.subjectSearch)}" data-field="subjectSearch" />
      <div class="list">${rows}</div>
    </div>`;
  }

  function renderPositionsList(app) {
    if (app.positions.length === 0) {
      return emptyPanel(
        'Пока нет должностей',
        'Добавьте должность и укажите годовую норму академических часов, чтобы рассчитывать план преподавателей.',
        null
      );
    }
    const rows = app.positions
      .map((position) => {
        const count = app.positionTeacherCount(position.id);
        const label = count === 0 ? 'Преподаватели не назначены' : `${count} ${wordTeachers(count)}`;
        return `<div class="card row-between">
          <div class="grow">
            <div class="title-15">${esc(position.name)}</div>
            <div class="muted">${esc(label)}</div>
          </div>
          <span class="badge muted">${position.annualHours} акад. ч/год</span>
          <button class="btn" data-action="edit-position" data-id="${position.id}">Изменить</button>
          <button class="btn ghost" data-action="ask-delete-position" data-id="${position.id}">Удалить</button>
        </div>`;
      })
      .join('');
    return `<div class="list">${rows}</div>`;
  }

  function renderSlotTypesList(app) {
    if (app.slotTypes.length === 0) {
      return emptyPanel('Пока нет типов занятий', 'Добавьте тип занятия, чтобы назначать его в расписании.', null);
    }
    const rows = app.slotTypes
      .map((slotType) => {
        const usage = app.slotTypeUsage(slotType.id);
        return `<div class="card row-between">
          <div class="grow">
            <div class="title-15">${esc(slotType.name)}</div>
            <div class="muted">Занятий с этим типом: ${usage}</div>
            ${slotType.alias ? `<div class="muted">Сокращение: ${esc(slotType.alias)}</div>` : ''}
          </div>
          <span class="badge ${slotType.countsAsLesson ? 'success' : 'muted'}">${slotType.countsAsLesson ? 'Учитывается в нагрузке' : 'Не учитывается в нагрузке'}</span>
          <button class="btn" data-action="edit-slot-type" data-id="${slotType.id}">Изменить</button>
          <button class="btn ghost" data-action="ask-delete-slot-type" data-id="${slotType.id}">Удалить</button>
        </div>`;
      })
      .join('');
    return `<div class="list">${rows}</div>`;
  }

  function renderGroupsList(app) {
    if (app.groups.length === 0) {
      return emptyPanel('Пока нет групп', 'Добавьте группу и при необходимости укажите поток.', null);
    }
    const rows = app.groups
      .map((group) => {
        const stream = group.streamId == null
          ? null
          : app.streams.find((item) => item.id === group.streamId) || null;
        return `<div class="card row-between">
          <div class="grow">
            <div class="title-15">${esc(group.name)}</div>
            <div class="muted">Поток: ${stream ? esc(stream.name) : 'Без потока'}</div>
          </div>
          <button class="btn" data-action="edit-group" data-id="${group.id}">Изменить</button>
          <button class="btn ghost" data-action="ask-delete-group" data-id="${group.id}">Удалить</button>
        </div>`;
      })
      .join('');
    return `<div class="list">${rows}</div>`;
  }

  function renderStreamsList(app) {
    if (app.streams.length === 0) {
      return emptyPanel('Пока нет потоков', 'Поток объединяет группы. Удаление потока не удаляет группы.', null);
    }
    const rows = app.streams
      .map((stream) => {
        const count = app.streamGroupCount(stream.id);
        return `<div class="card row-between">
          <div class="grow">
            <div class="title-15">${esc(stream.name)}</div>
            <div class="muted">Групп: ${count}</div>
          </div>
          <button class="btn" data-action="edit-stream" data-id="${stream.id}">Изменить</button>
          <button class="btn ghost" data-action="ask-delete-stream" data-id="${stream.id}">Удалить</button>
        </div>`;
      })
      .join('');
    return `<div class="list">${rows}</div>`;
  }

  function renderLocationsList(app) {
    if (app.locations.length === 0) {
      return emptyPanel('Пока нет мест проведения', 'Добавьте место проведения, чтобы указывать его в занятиях.', null);
    }
    const rows = app.locations
      .map((location) => {
        const usage = app.locationUsage(location.id);
        return `<div class="card row-between">
          <div class="grow">
            <div class="title-15">${esc(location.name)}</div>
            <div class="muted">Занятий в этом месте: ${usage}</div>
          </div>
          <button class="btn" data-action="edit-location" data-id="${location.id}">Изменить</button>
          <button class="btn ghost" data-action="ask-delete-location" data-id="${location.id}">Удалить</button>
        </div>`;
      })
      .join('');
    return `<div class="list">${rows}</div>`;
  }

  function renderLessonsList(app) {
    if (app.slots.length === 0) {
      return emptyPanel('Занятий пока нет', 'Добавьте занятие или импортируйте расписание из Excel.', {
        action: 'open-new-slot',
        label: 'Создать занятие',
      });
    }

    const slots = app.filteredSlots().slice().sort((a, b) => {
      const dateA = a.onceDate || '9999-12-31';
      const dateB = b.onceDate || '9999-12-31';
      if (dateA !== dateB) return dateA < dateB ? -1 : 1;
      if (a.orderIndex !== b.orderIndex) return a.orderIndex - b.orderIndex;
      return a.id - b.id;
    });

    const filterOptions = [
      `<option value="all"${app.lessonTeacherFilter.mode === 'all' ? ' selected' : ''}>Все преподаватели</option>`,
      `<option value="unassigned"${app.lessonTeacherFilter.mode === 'unassigned' ? ' selected' : ''}>Без преподавателя</option>`,
      ...app.teachers.map(
        (teacher) =>
          `<option value="teacher:${teacher.id}"${app.lessonTeacherFilter.mode === 'teacher' && app.lessonTeacherFilter.teacherId === teacher.id ? ' selected' : ''}>${esc(V.teacherDisplayName(teacher))}</option>`
      ),
    ].join('');

    const head = `<div class="row-between">
      <span class="section-label" style="margin:0">Преподаватель</span>
      <select style="width:300px" data-action="lesson-filter">${filterOptions}</select>
      <span class="nav-spacer"></span>
      <span class="muted">Показано занятий: ${slots.length} из ${app.slots.length}</span>
      <button class="btn danger" data-action="ask-delete-all-slots">Удалить все</button>
    </div>`;

    if (!slots.length) {
      return `${head}${emptyPanel('По фильтру занятий нет', 'Выберите другого преподавателя или вариант «Все преподаватели».', null)}`;
    }

    const rows = slots
      .map((slot) => {
        const date = slot.onceDate
          ? (() => {
              const parsed = D.fromIso(slot.onceDate);
              return `${D.formatDateInput(parsed)} · ${D.weekdayShortLabel(D.weekdayFromDate(parsed))}`;
            })()
          : 'Без даты';
        const subject = slot.subjectId == null
          ? 'Без дисциплины'
          : (() => {
              const found = app.subjects.find((item) => item.id === slot.subjectId);
              return found ? found.name : 'Без дисциплины';
            })();
        const slotType = app.slotTypes.find((item) => item.id === slot.typeId);
        const location = slot.locationId == null
          ? 'Без места'
          : (() => {
              const found = app.locations.find((item) => item.id === slot.locationId);
              return found ? found.name : 'Без места';
            })();
        const teachers = slot.teacherIds
          .map((id) => {
            const found = app.teachers.find((item) => item.id === id);
            return found ? V.teacherDisplayName(found) : null;
          })
          .filter(Boolean);
        const teacherLabel = teachers.length ? teachers.join(', ') : 'Без преподавателя';
        const hours = Math.max(1, Math.round(slot.durationMinutes / 45));

        return `<div class="card row-between">
          <div style="width:150px" class="title-15">${esc(date)}</div>
          <div class="grow">
            <div class="title-15">${esc(app.slotGroupLabel(slot))} · ${esc(subject)}</div>
            <div class="muted">Пара ${slot.orderIndex} · ${esc(slotType ? slotType.name : 'Без типа')} · ${hours} акад. ч · ${esc(location)}</div>
            <div class="muted"${slot.teacherIds.length ? '' : ' style="color:var(--warning)"'}>Преподаватели: ${esc(teacherLabel)}</div>
            ${slot.topicNumber.trim() ? `<div class="muted">Тема: ${esc(slot.topicNumber.trim())}</div>` : ''}
            ${slot.description.trim() ? `<div class="muted" style="color:var(--warning)">Комментарий: ${esc(slot.description.trim())}</div>` : ''}
          </div>
          <button class="btn" data-action="edit-slot" data-id="${slot.id}">Изменить</button>
        </div>`;
      })
      .join('');

    return `<div class="stack">${head}<div class="list">${rows}</div></div>`;
  }

  // --- Модальные окна ---

  function modalFrame(title, bodyHtml, actionsHtml, wide) {
    return `<div class="overlay" data-action="overlay">
      <div class="modal${wide ? ' wide' : ''}" data-modal>
        <div class="modal-head">
          <span class="title-20 grow">${esc(title)}</span>
          <button class="close" data-action="close-modal">×</button>
        </div>
        <div class="modal-body">${bodyHtml}</div>
        ${actionsHtml ? `<div class="modal-actions">${actionsHtml}</div>` : ''}
      </div>
    </div>`;
  }

  function deleteActions(confirmDelete, hasId) {
    if (confirmDelete) {
      return `<span style="color:var(--danger);font-size:12px">Удалить запись?</span>
        <span class="nav-spacer"></span>
        <button class="btn" data-action="cancel-delete">Отмена</button>
        <button class="btn danger" data-action="confirm-delete">Удалить</button>`;
    }
    return `${hasId ? '<button class="btn ghost" data-action="request-delete">Удалить</button>' : ''}
      <span class="nav-spacer"></span>
      <button class="btn" data-action="close-modal">Отмена</button>
      <button class="btn primary" data-action="save-modal">Сохранить</button>`;
  }

  function renderModal(app) {
    const modal = app.modal;
    if (!modal) return '';
    switch (modal.kind) {
      case 'slot':
        return renderSlotModal(app, modal);
      case 'teacher':
        return renderTeacherModal(app, modal);
      case 'subject':
        return renderSubjectModal(app, modal);
      case 'position':
        return renderPositionModal(app, modal);
      case 'slotType':
        return renderSlotTypeModal(app, modal);
      case 'group':
        return renderGroupModal(app, modal);
      case 'stream':
        return renderStreamModal(app, modal);
      case 'location':
        return renderLocationModal(app, modal);
      case 'day':
        return renderDayModal(app, modal);
      case 'export':
        return renderExportModal(app, modal);
      case 'import':
        return renderImportModal(app, modal);
      case 'confirmTeacher':
        return renderConfirmTeacher(app, modal);
      case 'confirmSubject':
        return renderConfirmSubject(app, modal);
      case 'confirmPosition':
        return renderConfirmPosition(app, modal);
      case 'confirmAllSlots':
        return renderConfirmAllSlots(app, modal);
      case 'db':
        return renderDbModal(app, modal);
      default:
        return '';
    }
  }

  function renderDbModal(app, modal) {
    const body = `<div class="help-text">
      Рабочая база данных хранится в браузере (IndexedDB) и сохраняется автоматически после каждого изменения.
      Файл <b>schedule.db</b> — это та же база в формате SQLite: его можно выгрузить, а затем открыть в десктоп-версии
      Edu Scheduler или вернуть обратно.
    </div>
    <div class="inline-form">
      <button class="btn" data-action="open-db-file">Открыть файл БД…</button>
      <button class="btn primary" data-action="save-db-file">Сохранить файл БД</button>
    </div>
    ${modal.error ? `<div class="error-box">${esc(modal.error)}</div>` : ''}
    ${modal.info ? `<div class="muted">${esc(modal.info)}</div>` : ''}`;
    const actions = `<span class="nav-spacer"></span>
      <button class="btn" data-action="close-modal">Закрыть</button>`;
    return modalFrame('Файл базы данных', body, actions);
  }

  function renderSlotModal(app, modal) {
    const editor = modal.editor;
    const typeOptions = [
      '<option value="" disabled>Выберите тип</option>',
      ...app.slotTypes.map(
        (slotType) =>
          `<option value="${slotType.id}"${editor.typeId === slotType.id ? ' selected' : ''}>${esc(slotType.name)}</option>`
      ),
    ].join('');

    const locationOptions = [
      '<option value="">Без места проведения</option>',
      ...app.locations.map(
        (location) =>
          `<option value="${location.id}"${editor.locationId === location.id ? ' selected' : ''}>${esc(location.name)}</option>`
      ),
    ].join('');

    const subjectOptions = [
      '<option value="">Без дисциплины</option>',
      ...app.subjects.map(
        (subject) =>
          `<option value="${subject.id}"${editor.subjectId === subject.id ? ' selected' : ''}>${esc(subject.name)}</option>`
      ),
    ].join('');

    const teacherChecks = app.teachers.length
      ? app.teachers
          .map(
            (teacher) => `<label class="check-row">
              <input type="checkbox" ${editor.teacherIds.includes(teacher.id) ? 'checked' : ''} data-action="toggle-teacher" data-id="${teacher.id}" />
              <span class="swatch" style="background:${teacherColor(teacher.color)}"></span>
              <span>${esc(app.teacherLabel(teacher))}</span>
            </label>`
          )
          .join('')
      : '<div class="muted">Преподаватели не заданы</div>';

    const groupChecks = app.groups.length
      ? app.groups
          .map(
            (group) => `<label class="check-row">
              <input type="checkbox" ${editor.groupIds.includes(group.id) ? 'checked' : ''} data-action="toggle-group" data-id="${group.id}" />
              <span>${esc(group.name)}</span>
            </label>`
          )
          .join('')
      : '<div class="muted">Группы не заданы</div>';

    const body = `<div class="two-col">
        <div>
          <span class="section-label">Дата занятия</span>
          <input type="text" placeholder="ДД.ММ.ГГГГ" value="${esc(editor.onceDate)}" data-field="slot.onceDate" />
          <div class="help-text" style="margin-top:4px">Занятие проводится только в указанную дату.</div>
        </div>
        <div>
          <span class="section-label">Порядок (1–5)</span>
          <select data-field="slot.order">
            ${['1', '2', '3', '4', '5']
              .map((value) => `<option value="${value}"${editor.order === value ? ' selected' : ''}>${value}</option>`)
              .join('')}
          </select>
        </div>
      </div>
      <div class="two-col">
        <div>
          <span class="section-label">Тип занятия</span>
          <select data-field="slot.typeId">${typeOptions}</select>
        </div>
        <div>
          <span class="section-label">Длительность, акад. ч</span>
          <input type="text" value="${esc(editor.duration)}" data-field="slot.duration" />
        </div>
      </div>
      <div class="two-col">
        <div>
          <span class="section-label">Рейтинг</span>
          <select data-field="slot.rating">
            <option value=""${editor.rating === '' ? ' selected' : ''}>Без рейтинга</option>
            ${['1', '2', '3', '4', '5']
              .map((value) => `<option value="${value}"${editor.rating === value ? ' selected' : ''}>${value}</option>`)
              .join('')}
          </select>
        </div>
        <div>
          <span class="section-label">Место проведения</span>
          <select data-field="slot.locationId">${locationOptions}</select>
        </div>
      </div>
      <div class="two-col">
        <div>
          <span class="section-label">Дисциплина</span>
          <select data-field="slot.subjectId">${subjectOptions}</select>
        </div>
        <div>
          <span class="section-label">Номер темы</span>
          <input type="text" placeholder="Например, 3.2" value="${esc(editor.topicNumber)}" data-field="slot.topicNumber" />
        </div>
      </div>
      <div>
        <span class="section-label">Описание</span>
        <input type="text" placeholder="Комментарий" value="${esc(editor.description)}" data-field="slot.description" />
        <div class="help-text" style="margin-top:4px">Время начала и конца не задаётся.</div>
      </div>
      <div>
        <span class="section-label">Преподаватели</span>
        <div class="check-list">${teacherChecks}</div>
      </div>
      <div>
        <span class="section-label">Группы</span>
        <div class="check-list">${groupChecks}</div>
      </div>
      ${editor.error ? `<div class="error-box">${esc(editor.error)}</div>` : ''}`;

    return modalFrame(
      editor.id == null ? 'Новое занятие' : 'Редактирование занятия',
      body,
      deleteActions(editor.confirmDelete, editor.id != null),
      true
    );
  }

  function renderTeacherModal(app, modal) {
    const editor = modal.editor;
    const positionOptions = [
      '<option value="">Должность не указана</option>',
      ...app.positions.map(
        (position) =>
          `<option value="${position.id}"${editor.positionId === position.id ? ' selected' : ''}>${esc(position.name)}</option>`
      ),
    ].join('');

    const subjectChecks = app.subjects.length
      ? app.subjects
          .map(
            (subject) => `<label class="check-row">
              <input type="checkbox" ${editor.subjectIds.includes(subject.id) ? 'checked' : ''} data-action="toggle-subject" data-id="${subject.id}" />
              <span>${esc(subject.name)}</span>
            </label>`
          )
          .join('')
      : '<div class="muted">Предметов пока нет. Добавьте их на экране «Предметы».</div>';

    const colors = global.EDU_TEACHER_COLORS.map(
      (color) =>
        `<button class="color-dot${editor.color === color ? ' selected' : ''}" style="background:${color}" data-action="set-color" data-color="${color}"></button>`
    ).join('');

    const body = `<div>
        <span class="section-label">Имя</span>
        <input type="text" placeholder="Иванов Иван Иванович" value="${esc(editor.name)}" data-field="teacher.name" />
      </div>
      <div>
        <span class="section-label">Должность</span>
        <select data-field="teacher.positionId">${positionOptions}</select>
        <div class="help-text" style="margin-top:4px">Выберите должность, чтобы рассчитать план.</div>
      </div>
      <div class="two-col">
        <div>
          <span class="section-label">Ставка</span>
          <input type="text" value="${esc(editor.rate)}" data-field="teacher.rate" />
          <div class="help-text" style="margin-top:4px">Например, 1 или 0,5</div>
        </div>
        <div>
          <span class="section-label">Цвет</span>
          <div class="color-row">${colors}</div>
        </div>
      </div>
      <div>
        <span class="section-label">Заметка</span>
        <input type="text" placeholder="Комментарий" value="${esc(editor.note)}" data-field="teacher.note" />
      </div>
      <div>
        <span class="section-label">Предметы</span>
        <div class="check-list">${subjectChecks}</div>
      </div>
      ${editor.error ? `<div class="error-box">${esc(editor.error)}</div>` : ''}`;

    return modalFrame(
      editor.id == null ? 'Новый преподаватель' : 'Редактирование преподавателя',
      body,
      deleteActions(editor.confirmDelete, editor.id != null)
    );
  }

  function renderSubjectModal(app, modal) {
    const editor = modal.editor;
    const body = `<div>
        <span class="section-label">Название</span>
        <input type="text" placeholder="Например, математика" value="${esc(editor.name)}" data-field="subject.name" />
      </div>
      <div>
        <span class="section-label">Сокращение для импорта (alias)</span>
        <input type="text" placeholder="Например, мат" value="${esc(editor.alias)}" data-field="subject.alias" />
        <div class="help-text" style="margin-top:4px">Необязательно. По этому сокращению дисциплина из XLSX сопоставляется с существующим предметом.</div>
      </div>
      ${editor.error ? `<div class="error-box">${esc(editor.error)}</div>` : ''}`;
    return modalFrame(
      editor.id == null ? 'Новый предмет' : 'Редактирование предмета',
      body,
      deleteActions(editor.confirmDelete, editor.id != null)
    );
  }

  function renderPositionModal(app, modal) {
    const editor = modal.editor;
    const body = `<div>
        <span class="section-label">Название</span>
        <input type="text" placeholder="Например, преподаватель" value="${esc(editor.name)}" data-field="position.name" />
      </div>
      <div>
        <span class="section-label">Норма академических часов в год</span>
        <input type="text" placeholder="Например, 720" value="${esc(editor.annualHours)}" data-field="position.annualHours" />
        <div class="help-text" style="margin-top:4px">Для преподавателя план = норма должности × ставка. 1 академический час = 45 минут.</div>
      </div>
      ${editor.error ? `<div class="error-box">${esc(editor.error)}</div>` : ''}`;
    return modalFrame(
      editor.id == null ? 'Новая должность' : 'Редактирование должности',
      body,
      deleteActions(editor.confirmDelete, editor.id != null)
    );
  }

  function renderSlotTypeModal(app, modal) {
    const editor = modal.editor;
    const body = `<div>
        <span class="section-label">Название</span>
        <input type="text" placeholder="Например, лекция" value="${esc(editor.name)}" data-field="slotType.name" />
      </div>
      <div>
        <span class="section-label">Сокращение для импорта (alias)</span>
        <input type="text" placeholder="Например, л" value="${esc(editor.alias)}" data-field="slotType.alias" />
        <div class="help-text" style="margin-top:4px">Необязательно. Например, alias «л» связывает колонку «Вид занятия» с лекцией.</div>
      </div>
      <label class="checkbox-inline">
        <input type="checkbox" ${editor.countsAsLesson ? 'checked' : ''} data-action="toggle-counts-as-lesson" />
        <span>Учитывать в нагрузке</span>
      </label>
      <div class="help-text">Занятия с выключенным признаком не входят в часы и дни нагрузки.</div>
      ${editor.error ? `<div class="error-box">${esc(editor.error)}</div>` : ''}`;
    return modalFrame(
      editor.id == null ? 'Новый тип занятия' : 'Редактирование типа занятия',
      body,
      deleteActions(editor.confirmDelete, editor.id != null)
    );
  }

  function renderGroupModal(app, modal) {
    const editor = modal.editor;
    const streamOptions = [
      '<option value="">Без потока</option>',
      ...app.streams.map(
        (stream) =>
          `<option value="${stream.id}"${editor.streamId === stream.id ? ' selected' : ''}>${esc(stream.name)}</option>`
      ),
    ].join('');
    const body = `<div>
        <span class="section-label">Название</span>
        <input type="text" placeholder="Например, ИС-21" value="${esc(editor.name)}" data-field="group.name" />
      </div>
      <div>
        <span class="section-label">Поток</span>
        <select data-field="group.streamId">${streamOptions}</select>
        <div class="help-text" style="margin-top:4px">Группу можно назначить в занятие в редакторе занятия.</div>
      </div>
      ${editor.error ? `<div class="error-box">${esc(editor.error)}</div>` : ''}`;
    return modalFrame(
      editor.id == null ? 'Новая группа' : 'Редактирование группы',
      body,
      deleteActions(editor.confirmDelete, editor.id != null)
    );
  }

  function renderStreamModal(app, modal) {
    const editor = modal.editor;
    const body = `<div>
        <span class="section-label">Название</span>
        <input type="text" placeholder="Например, ИТ-2026" value="${esc(editor.name)}" data-field="stream.name" />
      </div>
      ${editor.error ? `<div class="error-box">${esc(editor.error)}</div>` : ''}`;
    return modalFrame(
      editor.id == null ? 'Новый поток' : 'Редактирование потока',
      body,
      deleteActions(editor.confirmDelete, editor.id != null)
    );
  }

  function renderLocationModal(app, modal) {
    const editor = modal.editor;
    const body = `<div>
        <span class="section-label">Название</span>
        <input type="text" placeholder="Например, Аудитория 101" value="${esc(editor.name)}" data-field="location.name" />
        <div class="help-text" style="margin-top:4px">Место выбирается в форме занятия.</div>
      </div>
      ${editor.error ? `<div class="error-box">${esc(editor.error)}</div>` : ''}`;
    return modalFrame(
      editor.id == null ? 'Новое место проведения' : 'Редактирование места проведения',
      body,
      deleteActions(editor.confirmDelete, editor.id != null)
    );
  }

  function renderDayModal(app, modal) {
    const panel = modal.panel;
    const weekday = D.weekdayFromDate(panel.date);
    const dateLabel = `${D.weekdayLongLabel(weekday)}, ${D.dayOf(panel.date)} ${D.monthNameGenitive(D.monthOf(panel.date))} ${D.yearOf(panel.date)}`;
    const teacher =
      panel.teacherId == null
        ? null
        : app.teachers.find((item) => item.id === panel.teacherId) || null;
    const heading = teacher
      ? `${V.teacherDisplayName(teacher)} — ${dateLabel}`
      : `Без преподавателя — ${dateLabel}`;
    const slots = panel.teacherId == null
      ? app.unassignedDaySlots(panel.date)
      : app.daySlots(panel.teacherId, panel.date);

    const items = slots
      .map((slot) => {
        const completed = app.slotControlCompleted(slot.id, panel.date);
        const slotType = app.slotTypes.find((item) => item.id === slot.typeId);
        const location = slot.locationId == null
          ? 'Без места'
          : (() => {
              const found = app.locations.find((item) => item.id === slot.locationId);
              return found ? found.name : 'Без места';
            })();
        const subject = slot.subjectId == null
          ? ''
          : (() => {
              const found = app.subjects.find((item) => item.id === slot.subjectId);
              return found ? `${found.name} · ` : '';
            })();
        const rating = slot.rating == null ? '' : ` · рейтинг ${slot.rating}`;
        const topic = slot.topicNumber.trim() ? ` · тема ${slot.topicNumber.trim()}` : '';
        const hours = Math.max(1, Math.round(slot.durationMinutes / 45));

        const control = (() => {
          const input = `<label class="checkbox-inline">
            <input type="checkbox" ${completed ? 'checked' : ''} data-action="toggle-control" data-id="${slot.id}" />
            <span>Контроль</span>
          </label>`;
          if (panel.date > app.today()) {
            return `${input}<span class="muted">доступен в день занятия</span>`;
          }
          return input;
        })();

        return `<div class="slot-item">
          <span class="order-box">${slot.orderIndex}</span>
          <div class="grow">
            <div class="title-15">${esc(app.slotGroupLabel(slot))}</div>
            <div class="muted">${esc(subject)}${esc(slotType ? slotType.name : 'Без типа')} · ${hours} акад. ч${esc(rating)} · ${esc(location)}${esc(topic)}</div>
          </div>
          <button class="btn" data-action="edit-slot" data-id="${slot.id}">Изменить</button>
          ${control}
        </div>`;
      })
      .join('');

    const canAdd = slots.length < 5;
    const body = `<div class="row-between">
        <div>
          <div class="title-17">${esc(heading)}</div>
          <div class="muted">Занятий: ${slots.length}</div>
        </div>
      </div>
      <div class="day-panel-scroll">
        ${
          slots.length
            ? items
            : '<div class="muted-box">В этот день занятий нет</div>'
        }
      </div>
      ${
        canAdd
          ? `<button class="btn primary" data-action="open-new-slot-for" data-teacher="${panel.teacherId == null ? '' : panel.teacherId}" data-date="${D.toIso(panel.date)}">+ Занятие в этот день</button>`
          : '<div class="muted">Все пять порядков заняты</div>'
      }`;

    return modalFrame('Занятия дня', body, '', true);
  }

  function renderExportModal(app, modal) {
    const body = `<div>
        <span class="section-label">Куда сохранить</span>
        <input type="text" value="${esc(modal.path)}" data-field="export.path" />
        <div class="help-text" style="margin-top:4px">Будет выгружен месяц, открытый в расписании: в заголовках — дни месяца, в первом столбце — преподаватели, в остальных ячейках — их занятия с номером порядка и группой.</div>
      </div>
      ${modal.error ? `<div class="error-box">${esc(modal.error)}</div>` : ''}`;
    const actions = `<span class="nav-spacer"></span>
      <button class="btn" data-action="close-modal">Отмена</button>
      <button class="btn primary" data-action="save-export">Выгрузить</button>`;
    return modalFrame('Экспорт расписания в XLSX', body, actions);
  }

  function renderImportModal(app, modal) {
    const sheetOptions = modal.sheets.length
      ? modal.sheets
          .map(
            (sheet) =>
              `<option value="${esc(sheet)}"${modal.sheet === sheet ? ' selected' : ''}>${esc(sheet)}</option>`
          )
          .join('')
      : '<option value="">Сначала выберите книгу и прочитайте список листов</option>';

    const report = modal.report;
    const reportHtml = report
      ? `<div class="stack">
          <div class="muted">Найдено строк с выбранной кафедрой: ${modal.matchedRows}.</div>
          <div class="muted">Будет добавлено занятий: ${report.acceptedRows}.</div>
          <div class="muted">Уже было в расписании: ${report.existingRows}.</div>
          <div class="muted">Пропущено строк: ${report.skipped.length}.</div>
          <div class="muted">Будет создано: ${report.created.subjects.length ? `предметы: ${report.created.subjects.join(', ')}` : 'Новые справочные записи не требуются.'}</div>
          <div class="muted">Типы занятий: ${report.created.slotTypes.join(', ') || '—'}</div>
          <div class="muted">Потоки: ${report.created.streams.join(', ') || '—'}</div>
          <div class="muted">Группы: ${report.created.groups.join(', ') || '—'}</div>
          ${
            report.warnings.length
              ? `<div class="report-list">${report.warnings
                  .map((issue) => `Строка ${issue.row}: ${issue.message}`)
                  .join('\n')}</div>`
              : ''
          }
          ${
            report.skipped.length
              ? `<div class="report-list">${report.skipped
                  .map((issue) => `Строка ${issue.row}: ${issue.message}`)
                  .join('\n')}</div>`
              : ''
          }
        </div>`
      : '';

    const body = `<div>
        <span class="section-label">Путь к книге .xlsx или .xls</span>
        <div class="inline-form">
          <input type="text" style="flex:1" value="${esc(modal.fileName)}" readonly />
          <button class="btn" data-action="choose-import-file">Выбрать…</button>
          <button class="btn" data-action="read-import-file">Прочитать</button>
        </div>
      </div>
      <div class="two-col">
        <div>
          <span class="section-label">Лист книги</span>
          <select data-field="import.sheet">${sheetOptions}</select>
        </div>
        <div>
          <span class="section-label">Номер кафедры</span>
          <input type="text" placeholder="Например, 15" value="${esc(modal.department)}" data-field="import.department" />
        </div>
      </div>
      <div class="help-text">Импортируются только строки, где этот номер точно входит в список номеров в колонке «Кафедра». Это не поиск по подстроке. Импорт не изменяет существующие занятия.</div>
      ${modal.error ? `<div class="error-box">${esc(modal.error)}</div>` : ''}
      ${reportHtml}
      ${modal.imported ? '<div class="muted saved-flash">Импорт выполнен</div>' : ''}`;

    const actions = `<span class="nav-spacer"></span>
      <button class="btn" data-action="close-modal">Отмена</button>
      <button class="btn" data-action="check-import">Проверить</button>
      <button class="btn primary" data-action="run-import" ${report ? '' : 'disabled'}>Импортировать</button>`;

    return modalFrame('Импорт расписания из XLS/XLSX', body, actions);
  }

  function renderConfirmTeacher(app, modal) {
    const body = `<div>Преподаватель будет снят с занятий: ${modal.assignedSlots}. Сами занятия сохранятся.</div>`;
    const actions = `<span class="nav-spacer"></span>
      <button class="btn" data-action="close-modal">Отмена</button>
      <button class="btn danger" data-action="confirm-delete">Удалить</button>`;
    return modalFrame('Удалить преподавателя?', body, actions);
  }

  function renderConfirmSubject(app, modal) {
    const body = `<div>Предмет будет убран у преподавателей: ${modal.linkedTeachers}. Сами преподаватели сохранятся.</div>`;
    const actions = `<span class="nav-spacer"></span>
      <button class="btn" data-action="close-modal">Отмена</button>
      <button class="btn danger" data-action="confirm-delete">Удалить</button>`;
    return modalFrame('Удалить предмет?', body, actions);
  }

  function renderConfirmPosition(app, modal) {
    const body = `<div>Должность будет снята с преподавателей: ${modal.linkedTeachers}. Сами преподаватели сохранятся.</div>`;
    const actions = `<span class="nav-spacer"></span>
      <button class="btn" data-action="close-modal">Отмена</button>
      <button class="btn danger" data-action="confirm-delete">Удалить</button>`;
    return modalFrame('Удалить должность?', body, actions);
  }

  function renderConfirmAllSlots(app, modal) {
    const body = `<div>Будет удалено занятий: ${modal.count}.</div>
      <div class="help-text">Будут удалены записи расписания, их отметки контроля и связи с преподавателями и группами. Справочники и преподаватели сохранятся. Это действие нельзя отменить.</div>`;
    const actions = `<span class="nav-spacer"></span>
      <button class="btn" data-action="close-modal">Отмена</button>
      <button class="btn danger" data-action="confirm-delete">Удалить все</button>`;
    return modalFrame('Удалить все занятия?', body, actions);
  }

  global.EDU_UI = {
    esc,
    wordLessons,
    wordTeachers,
    formatAcademicHours,
    formatSignedDuration,
    teacherColor,
    renderNav,
    renderBanner,
    renderSchedule,
    renderWorkload,
    renderReports,
    renderDictionaries,
    renderModal,
  };
})(typeof window !== 'undefined' ? window : globalThis);
