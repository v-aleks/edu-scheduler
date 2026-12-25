//! Перенос db/importer.rs: планирование и транзакционное выполнение импорта.
(function (global) {
  'use strict';

  const D = global.EDU_DATE;
  const T = global.EDU_TEXT;
  const V = global.EDU_VALIDATION;
  const P = global.EDU_IMPORT_PARSE;
  const R = global.EDU_REPO;

  function loadCatalog(database) {
    return {
      teachers: database.teachers(),
      subjects: database.subjects(),
      slotTypes: database.slotTypes(),
      streams: database.streams(),
      groups: database.groups(),
      locations: database.locations(),
      slots: database.slots(),
    };
  }

  function normalizedMatches(items, nameOf, aliasOf, key) {
    return items.filter(
      (item) =>
        T.normalizeKey(nameOf(item)) === key ||
        (String(aliasOf(item) || '').trim() !== '' && T.normalizeKey(aliasOf(item)) === key)
    );
  }

  function resolveTeachers(names, teachers) {
    const resolved = [];
    for (const name of names) {
      const key = T.normalizeKey(name);
      const exact = teachers.filter((teacher) => T.normalizeKey(teacher.name) === key);
      const candidates = exact.length ? exact : teachers.filter((teacher) => P.teacherNamesMatch(name, teacher.name));
      if (candidates.length === 1) {
        resolved.push(candidates[0].id);
      } else if (!candidates.length) {
        throw new Error(`преподаватель «${name}» не найден в справочнике`);
      } else {
        throw new Error(`преподаватель «${name}» найден несколько раз`);
      }
    }
    resolved.sort((a, b) => a - b);
    return [...new Set(resolved)];
  }

  function alreadyImported(slot, candidate) {
    return (
      (slot.onceDate || null) === D.toIsoValue(candidate.onceDate) &&
      slot.orderIndex === candidate.orderIndex &&
      slot.typeId === candidate.typeId &&
      slot.subjectId === candidate.subjectId &&
      slot.locationId === candidate.locationId &&
      slot.topicNumber === candidate.topicNumber &&
      JSON.stringify(slot.groupIds) === JSON.stringify(candidate.groupIds) &&
      slot.teacherIds.every((teacherId) => candidate.teacherIds.includes(teacherId))
    );
  }

  function issue(row, message) {
    return { row, message };
  }

  function runImport(database, catalog, execute, rows) {
    const report = {
      acceptedRows: 0,
      existingRows: 0,
      skipped: [],
      warnings: [],
      created: { subjects: [], slotTypes: [], streams: [], groups: [] },
    };
    let nextTemp = -1;

    const write = (work) => {
      if (!execute) return;
      work();
    };

    const insertSubject = (name, alias) => {
      R.runSql(database.db, 'INSERT INTO subjects (name, alias) VALUES (?1, ?2)', [name, alias]);
      return R.lastInsertId(database.db);
    };
    const insertSlotType = (name, alias) => {
      R.runSql(database.db, 'INSERT INTO slot_types (name, alias, counts_as_lesson) VALUES (?1, ?2, 1)', [name, alias]);
      return R.lastInsertId(database.db);
    };
    const insertStream = (name) => {
      R.runSql(database.db, 'INSERT INTO streams (name) VALUES (?1)', [name]);
      return R.lastInsertId(database.db);
    };
    const insertGroup = (name, streamId) => {
      R.runSql(database.db, 'INSERT INTO groups (name, stream_id) VALUES (?1, ?2)', [name, streamId]);
      return R.lastInsertId(database.db);
    };

    for (const row of rows) {
      const pending = { subjects: [], slotTypes: [], streams: [], groups: [] };
      const rowWarnings = [];
      let departmentComment = null;

      let teacherIds;
      if (row.departments.length > 1) {
        const departments = row.departments.join(', ');
        const teachers = row.teachers.join(', ');
        const comment = teachers
          ? `В строке несколько кафедр: ${departments}. Не назначены преподаватели: ${teachers}.`
          : `В строке несколько кафедр: ${departments}. Преподаватели не назначены.`;
        const warning = teachers
          ? `в строке несколько кафедр (${departments}); преподаватели не назначены, все преподаватели из ячейки записаны в комментарий: ${teachers}`
          : `в строке несколько кафедр (${departments}); преподаватели не назначены`;
        departmentComment = comment;
        rowWarnings.push(issue(row.row, warning));
        teacherIds = [];
      } else {
        try {
          teacherIds = resolveTeachers(row.teachers, catalog.teachers);
        } catch (error) {
          report.skipped.push(issue(row.row, error.message));
          continue;
        }
      }

      const subjectKey = T.normalizeKey(row.subject);
      const subjectMatches = normalizedMatches(
        catalog.subjects,
        (item) => item.name,
        (item) => item.alias,
        subjectKey
      );
      let subjectId;
      if (subjectMatches.length === 1) {
        subjectId = subjectMatches[0].id;
      } else if (!subjectMatches.length) {
        const alias = T.canonicalAlias(row.subject);
        subjectId = nextTemp;
        nextTemp -= 1;
        pending.subjects.push([subjectId, row.subject, alias]);
      } else {
        report.skipped.push(issue(row.row, `дисциплина «${row.subject}» найдена несколько раз`));
        continue;
      }

      const typeKey = T.normalizeKey(row.lessonType);
      const typeMatches = normalizedMatches(
        catalog.slotTypes,
        (item) => item.name,
        (item) => item.alias,
        typeKey
      );
      let typeId;
      if (typeMatches.length === 1) {
        typeId = typeMatches[0].id;
      } else if (!typeMatches.length) {
        const alias = T.canonicalAlias(row.lessonType);
        typeId = nextTemp;
        nextTemp -= 1;
        pending.slotTypes.push([typeId, row.lessonType, alias]);
      } else {
        report.skipped.push(issue(row.row, `вид занятия «${row.lessonType}» найден несколько раз`));
        continue;
      }

      const streamKey = row.stream != null ? T.normalizeKey(row.stream) : null;
      const groupKey = T.normalizeKey(row.group);
      const groupMatches = normalizedMatches(
        catalog.groups,
        (item) => item.name,
        () => '',
        groupKey
      );
      let groupId;
      if (groupMatches.length === 1) {
        const group = groupMatches[0];
        if (streamKey != null) {
          const existingStream =
            group.streamId != null
              ? catalog.streams.find((stream) => stream.id === group.streamId)
              : null;
          const existingKey = existingStream ? T.normalizeKey(existingStream.name) : null;
          if (existingKey !== streamKey) {
            rowWarnings.push(
              issue(
                row.row,
                `группа «${group.name}» уже относится к другому потоку; связь группы не изменена`
              )
            );
          }
        }
        groupId = group.id;
      } else if (!groupMatches.length) {
        let streamId = null;
        if (row.stream != null) {
          const key = T.normalizeKey(row.stream);
          const matches = normalizedMatches(
            catalog.streams,
            (item) => item.name,
            () => '',
            key
          );
          if (matches.length === 1) {
            streamId = matches[0].id;
          } else if (!matches.length) {
            streamId = nextTemp;
            nextTemp -= 1;
            pending.streams.push([streamId, row.stream]);
          } else {
            report.skipped.push(issue(row.row, `поток «${row.stream}» найден несколько раз`));
            continue;
          }
        }
        groupId = nextTemp;
        nextTemp -= 1;
        pending.groups.push([groupId, row.group, streamId]);
      } else {
        report.skipped.push(issue(row.row, `группа «${row.group}» найдена несколько раз`));
        continue;
      }

      let locationId = null;
      if (row.location != null) {
        const key = T.normalizeKey(row.location);
        const matches = normalizedMatches(
          catalog.locations,
          (item) => item.name,
          () => '',
          key
        );
        if (matches.length === 1) {
          locationId = matches[0].id;
        } else if (!matches.length) {
          rowWarnings.push(
            issue(
              row.row,
              `место проведения «${row.location}» не найдено — занятие импортируется без места`
            )
          );
        } else {
          report.skipped.push(issue(row.row, `аудитория «${row.location}» найдена несколько раз`));
          continue;
        }
      }

      let candidate = {
        id: null,
        weekday: D.weekdayFromDate(row.date),
        onceDate: D.toIso(row.date),
        orderIndex: row.order,
        typeId,
        durationMinutes: 90,
        rating: null,
        locationId,
        subjectId,
        topicNumber: row.topicNumber,
        description: departmentComment || '',
        teacherIds,
        groupIds: [groupId],
      };

      if (catalog.slots.some((slot) => alreadyImported(slot, candidate))) {
        report.existingRows += 1;
        continue;
      }

      const conflicts = V.findConflicts(candidate, catalog.slots, catalog.teachers, catalog.groups);
      if (conflicts.some((conflict) => conflict.kind === 'group')) {
        report.skipped.push(
          issue(row.row, conflicts.map((conflict) => conflict.message).join('; '))
        );
        continue;
      }
      if (conflicts.length) {
        const conflicting = new Set(
          conflicts.filter((conflict) => conflict.kind === 'teacher').map((conflict) => conflict.teacherId)
        );
        const names = [...conflicting]
          .map((teacherId) => catalog.teachers.find((teacher) => teacher.id === teacherId))
          .filter(Boolean)
          .map((teacher) => V.teacherDisplayName(teacher));
        const namesText = names.join(', ');
        const date = D.formatDateInput(row.date);
        candidate = {
          ...candidate,
          teacherIds: candidate.teacherIds.filter((teacherId) => !conflicting.has(teacherId)),
          description:
            conflicting.size === 1
              ? `Не назначен преподаватель: ${namesText} (уже занят на ${date}, пара ${row.order}).`
              : `Не назначены преподаватели: ${namesText} (уже заняты на ${date}, пара ${row.order}).`,
        };
        rowWarnings.push(
          issue(
            row.row,
            conflicting.size === 1
              ? `конфликт по дате: преподаватель ${namesText} уже занят на ${date}, пара ${row.order}; занятие импортировано без преподавателя, имя добавлено в комментарий`
              : `конфликт по дате: преподаватели ${namesText} уже заняты на ${date}, пара ${row.order}; занятие импортировано без них, имена добавлены в комментарий`
          )
        );
      }

      const idMap = new Map();
      const remap = (id) => (idMap.has(id) ? idMap.get(id) : id);

      for (const [id, name, alias] of pending.subjects) {
        const actual = execute ? insertSubject(name, alias) : id;
        idMap.set(id, actual);
        catalog.subjects.push({ id: actual, name, alias, createdAt: '', updatedAt: '' });
        report.created.subjects.push(name);
      }
      for (const [id, name, alias] of pending.slotTypes) {
        const actual = execute ? insertSlotType(name, alias) : id;
        idMap.set(id, actual);
        catalog.slotTypes.push({
          id: actual,
          name,
          alias,
          countsAsLesson: true,
          createdAt: '',
          updatedAt: '',
        });
        report.created.slotTypes.push(name);
      }
      for (const [id, name] of pending.streams) {
        const actual = execute ? insertStream(name) : id;
        idMap.set(id, actual);
        catalog.streams.push({ id: actual, name, createdAt: '', updatedAt: '' });
        report.created.streams.push(name);
      }
      for (const [id, name, streamId] of pending.groups) {
        const mappedStreamId = streamId == null ? null : remap(streamId);
        const actual = execute ? insertGroup(name, mappedStreamId) : id;
        idMap.set(id, actual);
        catalog.groups.push({
          id: actual,
          name,
          streamId: mappedStreamId,
          createdAt: '',
          updatedAt: '',
        });
        report.created.groups.push(name);
      }

      const finalTypeId = remap(typeId);
      const finalSubjectId = subjectId == null ? null : remap(subjectId);
      const finalLocationId = locationId == null ? null : remap(locationId);
      const finalGroupId = remap(groupId);
      const finalCandidate = {
        ...candidate,
        typeId: finalTypeId,
        subjectId: finalSubjectId,
        locationId: finalLocationId,
        groupIds: [finalGroupId],
      };

      let slotId;
      if (execute) {
        R.runSql(
          database.db,
          `INSERT INTO slots
             (weekday, order_index, type_id, duration_minutes, rating, location_id,
              description, once_date, topic_number, subject_id)
           VALUES (?1, ?2, ?3, ?4, NULL, ?5, ?6, ?7, ?8, ?9)`,
          [
            D.weekdayFromDate(row.date),
            row.order,
            finalTypeId,
            finalCandidate.durationMinutes,
            finalLocationId,
            finalCandidate.description,
            D.toIso(row.date),
            row.topicNumber,
            finalSubjectId,
          ]
        );
        slotId = R.lastInsertId(database.db);
        for (const teacherId of finalCandidate.teacherIds) {
          R.runSql(database.db, 'INSERT INTO slot_teachers (slot_id, teacher_id) VALUES (?1, ?2)', [
            slotId,
            teacherId,
          ]);
        }
        R.runSql(database.db, 'INSERT INTO slot_groups (slot_id, group_id) VALUES (?1, ?2)', [
          slotId,
          finalGroupId,
        ]);
      } else {
        slotId = nextTemp;
        nextTemp -= 1;
      }

      catalog.slots.push({
        id: slotId,
        weekday: finalCandidate.weekday,
        onceDate: finalCandidate.onceDate,
        orderIndex: finalCandidate.orderIndex,
        typeId: finalTypeId,
        durationMinutes: finalCandidate.durationMinutes,
        rating: null,
        locationId: finalLocationId,
        subjectId: finalSubjectId,
        topicNumber: finalCandidate.topicNumber,
        description: finalCandidate.description,
        teacherIds: finalCandidate.teacherIds,
        groupIds: finalCandidate.groupIds,
        createdAt: '',
        updatedAt: '',
      });
      report.acceptedRows += 1;
      report.warnings.push(...rowWarnings);
    }

    return report;
  }

  global.EDU_IMPORTER = { loadCatalog, runImport };
})(typeof window !== 'undefined' ? window : globalThis);