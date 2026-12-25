//! Перенос domain/validation.rs: черновики форм, валидация, конфликты.
(function (global) {
  'use strict';

  const D = global.EDU_DATE;
  const T = global.EDU_TEXT;

  const TEACHER_NAME_MAX = 120;
  const SUBJECT_NAME_MAX = 120;
  const POSITION_NAME_MAX = 120;
  const POSITION_HOURS_MAX = 10000;
  const TEACHER_NOTE_MAX = 500;
  const SLOT_DESCRIPTION_MAX = 2000;
  const SLOT_TOPIC_NUMBER_MAX = 40;
  const DICTIONARY_NAME_MAX = 120;
  const ALIAS_MAX = 40;
  const SLOT_DURATION_HOURS_MAX = 32;
  const RATE_MAX_BP = 50000;

  function parseRateBp(value) {
    const normalized = String(value == null ? '' : value).trim().replace(',', '.');
    if (normalized === '') {
      return { ok: false, error: 'Укажите ставку числом, например 1 или 0,5' };
    }
    if (!/^[+-]?(\d+(\.\d+)?|\.\d+)$/.test(normalized)) {
      return { ok: false, error: 'Укажите ставку числом, например 1 или 0,5' };
    }
    const rate = Number(normalized);
    if (!Number.isFinite(rate) || rate <= 0) {
      return { ok: false, error: 'Ставка должна быть больше 0 и не больше 5' };
    }
    const scaled = Math.round(rate * 10000);
    if (scaled > RATE_MAX_BP) {
      return { ok: false, error: 'Ставка должна быть больше 0 и не больше 5' };
    }
    return { ok: true, value: Math.max(scaled, 1) };
  }

  function formatRateValue(rateBp) {
    const whole = Math.floor(rateBp / 10000);
    const fraction = rateBp % 10000;
    if (fraction === 0) return String(whole);
    let text = String(fraction).padStart(4, '0');
    while (text.endsWith('0')) text = text.slice(0, -1);
    return `${whole},${text}`;
  }

  function rateLabel(rateBp) {
    const value = formatRateValue(rateBp);
    const whole = Math.floor(rateBp / 10000);
    if (rateBp % 10000 === 0 && whole === 1) return '1 ставка';
    return `${value} ставки`;
  }

  function validateName(name, kind) {
    const trimmed = String(name == null ? '' : name).trim();
    if (trimmed === '') return { ok: false, error: `Название ${kind} не может быть пустым` };
    if (T.charCount(trimmed) > DICTIONARY_NAME_MAX) {
      return {
        ok: false,
        error: `Название ${kind} не должно быть длиннее ${DICTIONARY_NAME_MAX} символов`,
      };
    }
    return { ok: true, value: trimmed };
  }

  function validatedAlias(value, errors) {
    const alias = T.canonicalAlias(value);
    if (T.charCount(alias) > ALIAS_MAX) {
      errors.push(`Сокращение для импорта не должно быть длиннее ${ALIAS_MAX} символов`);
      return null;
    }
    return alias;
  }

  function isValidColor(color) {
    const trimmed = String(color == null ? '' : color).trim();
    return (
      trimmed.length === 7 &&
      trimmed.startsWith('#') &&
      /^#[0-9a-fA-F]{6}$/.test(trimmed)
    );
  }

  // --- Должности ---
  function validatePositionDraft(draft) {
    const errors = [];
    const name = String(draft.name || '').trim();
    const hours = String(draft.annualHours || '').trim();

    if (name === '') {
      errors.push('Название должности не может быть пустым');
    } else if (T.charCount(name) > POSITION_NAME_MAX) {
      errors.push(`Название должности не должно быть длиннее ${POSITION_NAME_MAX} символов`);
    }

    let annualHours = null;
    if (hours === '') {
      errors.push('Укажите норму академических часов в год');
    } else if (!/^\d+$/.test(hours)) {
      errors.push(`Норма академических часов должна быть целым числом от 1 до ${POSITION_HOURS_MAX}`);
    } else {
      const value = Number(hours);
      if (value < 1 || value > POSITION_HOURS_MAX) {
        errors.push(`Норма академических часов должна быть целым числом от 1 до ${POSITION_HOURS_MAX}`);
      } else {
        annualHours = value;
      }
    }

    if (errors.length) return { ok: false, errors };
    return { ok: true, value: { id: draft.id ?? null, name, annualHours } };
  }

  // --- Преподаватели ---
  function validateTeacherDraft(draft, subjects, positions) {
    const errors = [];
    const name = String(draft.name || '').trim();
    const note = String(draft.note || '').trim();

    if (name === '') {
      errors.push('Имя преподавателя не может быть пустым');
    } else if (T.charCount(name) > TEACHER_NAME_MAX) {
      errors.push(`Имя преподавателя не должно быть длиннее ${TEACHER_NAME_MAX} символов`);
    }

    if (T.charCount(note) > TEACHER_NOTE_MAX) {
      errors.push(`Заметка не должна быть длиннее ${TEACHER_NOTE_MAX} символов`);
    }

    if (!isValidColor(draft.color)) {
      errors.push('Выберите цвет преподавателя');
    }

    const knownSubjects = new Set(subjects.map((subject) => subject.id));
    const subjectIds = [];
    const seen = new Set();
    for (const subjectId of draft.subjectIds || []) {
      if (!knownSubjects.has(subjectId)) {
        errors.push('Выбран неизвестный предмет');
      } else if (!seen.has(subjectId)) {
        seen.add(subjectId);
        subjectIds.push(subjectId);
      }
    }
    subjectIds.sort((a, b) => a - b);

    if (draft.positionId != null && !positions.some((position) => position.id === draft.positionId)) {
      errors.push('Выбрана неизвестная должность');
    }

    const rate = parseRateBp(draft.rate);
    let rateBp = 10000;
    if (!rate.ok) {
      errors.push(`Ставка: ${rate.error}`);
    } else {
      rateBp = rate.value;
    }

    if (errors.length) return { ok: false, errors };
    return {
      ok: true,
      value: {
        id: draft.id ?? null,
        name,
        subjectIds,
        positionId: draft.positionId ?? null,
        rateBp,
        note,
        color: String(draft.color || '').trim(),
      },
    };
  }

  // --- Предметы ---
  function validateSubjectDraft(draft) {
    const errors = [];
    const name = String(draft.name || '').trim();
    if (name === '') {
      errors.push('Название предмета не может быть пустым');
    } else if (T.charCount(name) > SUBJECT_NAME_MAX) {
      errors.push(`Название предмета не должно быть длиннее ${SUBJECT_NAME_MAX} символов`);
    }
    const alias = validatedAlias(draft.alias, errors);
    if (errors.length) return { ok: false, errors };
    return { ok: true, value: { id: draft.id ?? null, name, alias: alias || '' } };
  }

  // --- Типы занятий ---
  function validateSlotTypeDraft(draft) {
    const errors = [];
    const nameResult = validateName(draft.name, 'типа занятия');
    if (!nameResult.ok) errors.push(nameResult.error);
    const alias = validatedAlias(draft.alias, errors);
    if (errors.length) return { ok: false, errors };
    return {
      ok: true,
      value: {
        id: draft.id ?? null,
        name: nameResult.value,
        alias: alias || '',
        countsAsLesson: Boolean(draft.countsAsLesson),
      },
    };
  }

  // --- Потоки / места / группы ---
  function validateStreamDraft(draft) {
    const result = validateName(draft.name, 'потока');
    if (!result.ok) return { ok: false, errors: [result.error] };
    return { ok: true, value: { id: draft.id ?? null, name: result.value } };
  }

  function validateLocationDraft(draft) {
    const result = validateName(draft.name, 'места проведения');
    if (!result.ok) return { ok: false, errors: [result.error] };
    return { ok: true, value: { id: draft.id ?? null, name: result.value } };
  }

  function validateGroupDraft(draft, streams) {
    const errors = [];
    const nameResult = validateName(draft.name, 'группы');
    if (!nameResult.ok) errors.push(nameResult.error);
    if (draft.streamId != null && !streams.some((stream) => stream.id === draft.streamId)) {
      errors.push('Выбран неизвестный поток');
    }
    if (errors.length) return { ok: false, errors };
    return {
      ok: true,
      value: { id: draft.id ?? null, name: nameResult.value, streamId: draft.streamId ?? null },
    };
  }

  // --- Занятие ---
  function defaultSlotDraft() {
    return {
      id: null,
      weekday: 1,
      onceDate: '',
      order: '1',
      typeId: null,
      duration: '2',
      rating: '',
      locationId: null,
      subjectId: null,
      topicNumber: '',
      description: '',
      teacherIds: [],
      groupIds: [],
    };
  }

  function validateSlotDraft(draft, teachers, groups, slotTypes, locations, subjects) {
    const errors = [];
    let weekday = draft.weekday;
    let onceDate = null;

    const parsed = D.parseDateInput(draft.onceDate);
    if (!parsed.ok) {
      errors.push(`Дата занятия: ${parsed.error}`);
    } else if (parsed.value == null) {
      errors.push('Укажите дату занятия');
    } else {
      onceDate = parsed.value;
      weekday = D.weekdayFromDate(parsed.value);
    }

    const orderText = String(draft.order || '').trim();
    let orderIndex = null;
    if (/^\d+$/.test(orderText)) {
      const value = Number(orderText);
      if (value >= 1 && value <= 5) orderIndex = value;
    }
    if (orderIndex == null) {
      errors.push('Порядок занятия должен быть числом от 1 до 5');
    }

    const durationText = String(draft.duration || '').trim();
    let durationMinutes = null;
    if (/^\d+$/.test(durationText)) {
      const hours = Number(durationText);
      if (hours >= 1 && hours <= SLOT_DURATION_HOURS_MAX) durationMinutes = hours * 45;
    }
    if (durationMinutes == null) {
      errors.push(
        `Длительность должна быть целым числом академических часов от 1 до ${SLOT_DURATION_HOURS_MAX}`
      );
    }

    const ratingText = String(draft.rating || '').trim();
    let rating = null; // null = не задан; undefined в массиве ошибок = ошибка
    let ratingValid = true;
    if (ratingText === '') {
      rating = null;
    } else if (/^\d+$/.test(ratingText)) {
      const value = Number(ratingText);
      if (value >= 1 && value <= 5) rating = value;
      else ratingValid = false;
    } else {
      ratingValid = false;
    }
    if (!ratingValid) {
      errors.push('Рейтинг должен быть числом от 1 до 5 или пустым');
    }

    let typeId = null;
    if (draft.typeId != null && slotTypes.some((slotType) => slotType.id === draft.typeId)) {
      typeId = draft.typeId;
    } else {
      errors.push('Выберите тип занятия');
    }

    const topicNumber = String(draft.topicNumber || '').trim();
    const description = String(draft.description || '').trim();

    if (T.charCount(topicNumber) > SLOT_TOPIC_NUMBER_MAX) {
      errors.push(`Номер темы не должен быть длиннее ${SLOT_TOPIC_NUMBER_MAX} символов`);
    }

    if (draft.locationId != null && !locations.some((location) => location.id === draft.locationId)) {
      errors.push('Выбрано неизвестное место проведения');
    }
    if (draft.subjectId != null && !subjects.some((subject) => subject.id === draft.subjectId)) {
      errors.push('Выбрана неизвестная дисциплина');
    }

    if (T.charCount(description) > SLOT_DESCRIPTION_MAX) {
      errors.push(`Описание не должно быть длиннее ${SLOT_DESCRIPTION_MAX} символов`);
    }

    const knownTeachers = new Set(teachers.map((teacher) => teacher.id));
    const teacherIds = [];
    const seenTeachers = new Set();
    for (const teacherId of draft.teacherIds || []) {
      if (!knownTeachers.has(teacherId)) {
        errors.push('Выбран неизвестный преподаватель');
      } else if (!seenTeachers.has(teacherId)) {
        seenTeachers.add(teacherId);
        teacherIds.push(teacherId);
      }
    }
    teacherIds.sort((a, b) => a - b);

    const knownGroups = new Set(groups.map((group) => group.id));
    const groupIds = [];
    const seenGroups = new Set();
    for (const groupId of draft.groupIds || []) {
      if (!knownGroups.has(groupId)) {
        errors.push('Выбрана неизвестная группа');
      } else if (!seenGroups.has(groupId)) {
        seenGroups.add(groupId);
        groupIds.push(groupId);
      }
    }
    groupIds.sort((a, b) => a - b);

    if (errors.length) return { ok: false, errors };
    return {
      ok: true,
      value: {
        id: draft.id ?? null,
        weekday,
        onceDate,
        orderIndex,
        typeId,
        durationMinutes,
        rating,
        locationId: draft.locationId ?? null,
        subjectId: draft.subjectId ?? null,
        topicNumber,
        description,
        teacherIds,
        groupIds,
      },
    };
  }

  function occurrencesCollide(candidate, existing) {
    const candidateDate = D.toIsoValue(candidate.onceDate);
    const existingDate = existing.onceDate ? D.toIsoValue(existing.onceDate) : null;
    if (candidateDate && existingDate) return candidateDate === existingDate;
    if (candidateDate && !existingDate) {
      return existing.weekday === D.weekdayFromDate(D.fromIso(candidateDate));
    }
    if (!candidateDate && existingDate) {
      return candidate.weekday === D.weekdayFromDate(D.fromIso(existingDate));
    }
    return candidate.weekday === existing.weekday;
  }

  function teacherDisplayName(teacher) {
    const trimmed = String(teacher.name || '').trim();
    return trimmed === '' ? 'Без имени' : trimmed;
  }

  function findConflicts(candidate, existing, teachers, groups) {
    const teacherNames = new Map(teachers.map((teacher) => [teacher.id, teacherDisplayName(teacher)]));
    const groupNames = new Map(groups.map((group) => [group.id, group.name]));
    const conflicts = [];
    const seen = new Set();

    for (const slot of existing) {
      if (
        (candidate.id != null && slot.id === candidate.id) ||
        slot.orderIndex !== candidate.orderIndex ||
        !occurrencesCollide(candidate, slot)
      ) {
        continue;
      }

      for (const teacherId of candidate.teacherIds) {
        if (
          slot.teacherIds.includes(teacherId) &&
          teacherNames.has(teacherId) &&
          !seen.has(`${teacherId}:${slot.id}`)
        ) {
          seen.add(`${teacherId}:${slot.id}`);
          conflicts.push({
            kind: 'teacher',
            teacherId,
            message: formatTeacherConflict(teacherNames.get(teacherId), candidate),
          });
        }
      }

      for (const groupId of candidate.groupIds) {
        if (
          slot.groupIds.includes(groupId) &&
          groupNames.has(groupId) &&
          !seen.has(`-${groupId}:${slot.id}`)
        ) {
          seen.add(`-${groupId}:${slot.id}`);
          conflicts.push({
            kind: 'group',
            groupId,
            message: formatGroupConflict(groupNames.get(groupId), candidate),
          });
        }
      }
    }

    return conflicts;
  }

  function formatTeacherConflict(name, candidate) {
    if (candidate.onceDate) {
      return `${name}: порядок ${candidate.orderIndex} на ${D.formatDateInput(candidate.onceDate)} уже занят другим занятием`;
    }
    return `${name}: порядок ${candidate.orderIndex} в повторяющемся дне недели «${D.weekdayShortLabel(candidate.weekday)}» уже занят другим занятием`;
  }

  function formatGroupConflict(name, candidate) {
    if (candidate.onceDate) {
      return `Группа ${name}: порядок ${candidate.orderIndex} на ${D.formatDateInput(candidate.onceDate)} уже занят другим занятием`;
    }
    return `Группа ${name}: порядок ${candidate.orderIndex} в повторяющемся дне недели «${D.weekdayShortLabel(candidate.weekday)}» уже занят другим занятием`;
  }

  function validationMessage(errors) {
    return errors.join('\n');
  }

  global.EDU_VALIDATION = {
    TEACHER_NAME_MAX,
    SUBJECT_NAME_MAX,
    POSITION_NAME_MAX,
    POSITION_HOURS_MAX,
    TEACHER_NOTE_MAX,
    SLOT_DESCRIPTION_MAX,
    SLOT_TOPIC_NUMBER_MAX,
    DICTIONARY_NAME_MAX,
    ALIAS_MAX,
    SLOT_DURATION_HOURS_MAX,
    RATE_MAX_BP,
    parseRateBp,
    formatRateValue,
    rateLabel,
    validateName,
    isValidColor,
    validatePositionDraft,
    validateTeacherDraft,
    validateSubjectDraft,
    validateSlotTypeDraft,
    validateStreamDraft,
    validateLocationDraft,
    validateGroupDraft,
    defaultSlotDraft,
    validateSlotDraft,
    findConflicts,
    teacherDisplayName,
    validationMessage,
  };
})(typeof window !== 'undefined' ? window : globalThis);