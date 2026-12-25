//! Перенос domain/workload.rs и domain/report.rs.
(function (global) {
  'use strict';

  const D = global.EDU_DATE;
  const V = global.EDU_VALIDATION;

  const ACADEMIC_HOUR_MINUTES = 45;

  function annualTargetMinutes(teacher, position) {
    if (!position) return null;
    const minutes = position.annualHours * ACADEMIC_HOUR_MINUTES * teacher.rateBp;
    return Math.floor((minutes + 5000) / 10000);
  }

  function slotCountsAsLesson(slot, slotTypes) {
    const slotType = slotTypes.find((item) => item.id === slot.typeId);
    return slotType ? slotType.countsAsLesson : true;
  }

  function teacherWorkload(teacher, position, slots, slotTypes, year, today) {
    const yearStart = D.makeDate(year, 1, 1);
    const yearEnd = D.makeDate(year, 12, 31);
    const week = D.weekStart(today);
    const weekEnd = D.addDays(week, 6);

    let weeklyMinutes = 0;
    let annualMinutes = 0;
    let annualLessons = 0;
    const weekendDates = new Set();

    for (const slot of slots) {
      if (!slotCountsAsLesson(slot, slotTypes) || !slot.teacherIds.includes(teacher.id)) continue;
      if (!slot.onceDate) continue;
      const date = D.fromIso(slot.onceDate);

      if (date >= week && date <= weekEnd) {
        weeklyMinutes += slot.durationMinutes;
      }

      if (date >= yearStart && date <= yearEnd) {
        annualLessons += 1;
        annualMinutes += slot.durationMinutes;
        if (D.isWeekend(D.weekdayFromDate(date))) {
          weekendDates.add(slot.onceDate);
        }
      }
    }

    return {
      teacherId: teacher.id,
      weeklyMinutes,
      annualMinutes,
      annualLessons,
      weekendLessonDays: weekendDates.size,
      targetMinutes: annualTargetMinutes(teacher, position),
    };
  }

  function lastControlDate(teacher, slots, controls, today) {
    let result = null;
    for (const control of controls) {
      if (control.date > D.toIso(today)) continue;
      const matches = slots.some(
        (slot) =>
          slot.id === control.slotId &&
          slot.teacherIds.includes(teacher.id) &&
          slot.onceDate === control.date
      );
      if (matches && (result == null || control.date > result)) {
        result = control.date;
      }
    }
    return result;
  }

  // --- Отчёт «Аудиторная нагрузка» ---
  function reportPeriod(from, to) {
    if (from > to) return null;
    return { from, to, contains: (date) => from <= date && date <= to };
  }

  function auditoriumReport(period, scope, teachers, slots, slotTypes, locations) {
    const teachersById = new Map(teachers.map((teacher) => [teacher.id, teacher]));
    const totals = new Map(); // key: teacherId|typeId|locationId -> {lessons, minutes}

    for (const slot of slots) {
      if (!slot.onceDate) continue;
      if (!period.contains(slot.onceDate) || !slotCountsAsLesson(slot, slotTypes)) continue;

      for (const teacherId of slot.teacherIds) {
        if (!teachersById.has(teacherId)) continue;
        if (scope.mode === 'only' && scope.teacherId !== teacherId) continue;

        const key = `${teacherId}|${slot.typeId}|${slot.locationId == null ? '' : slot.locationId}`;
        const entry = totals.get(key) || { lessons: 0, minutes: 0 };
        entry.lessons += 1;
        entry.minutes += slot.durationMinutes;
        totals.set(key, entry);
      }
    }

    const typeNames = new Map(
      slotTypes.map((slotType) => [slotType.id, String(slotType.name).toLowerCase()])
    );
    const locationNames = new Map(
      locations.map((location) => [location.id, String(location.name).toLowerCase()])
    );

    const byTeacher = new Map();
    for (const [key, entry] of totals) {
      const [teacherIdRaw, typeIdRaw, locationRaw] = key.split('|');
      const teacherId = Number(teacherIdRaw);
      const typeId = Number(typeIdRaw);
      const locationId = locationRaw === '' ? null : Number(locationRaw);
      if (!byTeacher.has(teacherId)) byTeacher.set(teacherId, []);
      byTeacher.get(teacherId).push({
        slotTypeId: typeId,
        locationId,
        lessons: entry.lessons,
        minutes: entry.minutes,
      });
    }

    const rows = [];
    for (const [teacherId, details] of byTeacher) {
      details.sort((left, right) => {
        const leftType = typeNames.get(left.slotTypeId) || '';
        const rightType = typeNames.get(right.slotTypeId) || '';
        const byType = leftType < rightType ? -1 : leftType > rightType ? 1 : 0;
        if (byType !== 0) return byType;

        if (left.locationId != null && right.locationId != null) {
          const leftLocation = locationNames.get(left.locationId) || '';
          const rightLocation = locationNames.get(right.locationId) || '';
          if (leftLocation < rightLocation) return -1;
          if (leftLocation > rightLocation) return 1;
        } else if (left.locationId != null) {
          return -1;
        } else if (right.locationId != null) {
          return 1;
        }

        if (left.slotTypeId !== right.slotTypeId) {
          return left.slotTypeId - right.slotTypeId;
        }
        const leftLocation = left.locationId == null ? 0 : left.locationId;
        const rightLocation = right.locationId == null ? 0 : right.locationId;
        return leftLocation - rightLocation;
      });

      const totalLessons = details.reduce((sum, detail) => sum + detail.lessons, 0);
      const totalMinutes = details.reduce((sum, detail) => sum + detail.minutes, 0);

      if (teachersById.has(teacherId)) {
        rows.push({ teacherId, details, totalLessons, totalMinutes });
      }
    }

    rows.sort((left, right) => {
      const leftName = (teachersById.get(left.teacherId)
        ? V.teacherDisplayName(teachersById.get(left.teacherId)).toLowerCase()
        : '');
      const rightName = (teachersById.get(right.teacherId)
        ? V.teacherDisplayName(teachersById.get(right.teacherId)).toLowerCase()
        : '');
      if (leftName < rightName) return -1;
      if (leftName > rightName) return 1;
      return left.teacherId - right.teacherId;
    });

    return { teachers: rows };
  }

  global.EDU_WORKLOAD = {
    ACADEMIC_HOUR_MINUTES,
    annualTargetMinutes,
    slotCountsAsLesson,
    teacherWorkload,
    lastControlDate,
    reportPeriod,
    auditoriumReport,
  };
})(typeof window !== 'undefined' ? window : globalThis);