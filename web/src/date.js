//! Перенос domain/date.rs и модели дней недели. Даты — ISO-строки «ГГГГ-ММ-ДД»,
//! внутри считается через Date в UTC, чтобы исключить сдвиги часовых поясов.
(function (global) {
  'use strict';

  const MS_DAY = 86400000;

  function makeDate(year, month, day) {
    return new Date(Date.UTC(year, month - 1, day));
  }

  function toIso(date) {
    return date.toISOString().slice(0, 10);
  }

  function fromIso(value) {
    const match = /^(\d{4})-(\d{2})-(\d{2})$/.exec(String(value).trim());
    if (!match) return null;
    const year = Number(match[1]);
    const month = Number(match[2]);
    const day = Number(match[3]);
    const date = makeDate(year, month, day);
    if (
      date.getUTCFullYear() !== year ||
      date.getUTCMonth() !== month - 1 ||
      date.getUTCDate() !== day
    ) {
      return null;
    }
    return date;
  }

  // Принимает и объект Date, и строку ISO — дата может приходить из любого слоя.
  function toIsoValue(value) {
    if (value == null) return null;
    if (typeof value === 'string') {
      const trimmed = value.trim();
      return trimmed === '' ? null : trimmed.slice(0, 10);
    }
    return toIso(value);
  }

  function addDays(date, days) {
    return new Date(date.getTime() + days * MS_DAY);
  }

  function daysBetween(a, b) {
    return Math.round((b.getTime() - a.getTime()) / MS_DAY);
  }

  function today() {
    const now = new Date();
    return makeDate(now.getFullYear(), now.getMonth() + 1, now.getDate());
  }

  const yearOf = (date) => date.getUTCFullYear();
  const monthOf = (date) => date.getUTCMonth() + 1;
  const dayOf = (date) => date.getUTCDate();

  // 1 = понедельник … 7 = воскресенье
  function weekdayNumber(date) {
    const dow = date.getUTCDay();
    return dow === 0 ? 7 : dow;
  }

  function weekdayFromDate(date) {
    return weekdayNumber(date);
  }

  const WEEKDAY_SHORT = ['', 'Пн', 'Вт', 'Ср', 'Чт', 'Пт', 'Сб', 'Вс'];
  const WEEKDAY_LONG = [
    '',
    'Понедельник',
    'Вторник',
    'Среда',
    'Четверг',
    'Пятница',
    'Суббота',
    'Воскресенье',
  ];

  function weekdayShortLabel(number) {
    return WEEKDAY_SHORT[number] || '';
  }

  function weekdayLongLabel(number) {
    return WEEKDAY_LONG[number] || '';
  }

  function isWeekend(number) {
    return number === 6 || number === 7;
  }

  const MONTHS_NOMINATIVE = [
    'Январь', 'Февраль', 'Март', 'Апрель', 'Май', 'Июнь',
    'Июль', 'Август', 'Сентябрь', 'Октябрь', 'Ноябрь', 'Декабрь',
  ];
  const MONTHS_GENITIVE = [
    'января', 'февраля', 'марта', 'апреля', 'мая', 'июня',
    'июля', 'августа', 'сентября', 'октября', 'ноября', 'декабря',
  ];

  function monthNameNominative(month) {
    return MONTHS_NOMINATIVE[month - 1] || '';
  }

  function monthNameGenitive(month) {
    return MONTHS_GENITIVE[month - 1] || '';
  }

  function daysInMonth(year, month) {
    return new Date(Date.UTC(year, month, 0)).getUTCDate();
  }

  function weekStart(date) {
    return addDays(date, -(weekdayNumber(date) - 1));
  }

  function weekDates(date) {
    const start = weekStart(date);
    const result = [];
    for (let index = 0; index < 7; index += 1) result.push(addDays(start, index));
    return result;
  }

  function monthGrid(anchor) {
    const first = makeDate(yearOf(anchor), monthOf(anchor), 1);
    const start = weekStart(first);
    const grid = [];
    for (let week = 0; week < 6; week += 1) {
      const row = [];
      for (let day = 0; day < 7; day += 1) {
        row.push(addDays(start, week * 7 + day));
      }
      grid.push(row);
    }
    return grid;
  }

  function shiftMonth(date, delta) {
    const zeroBased = yearOf(date) * 12 + (monthOf(date) - 1) + delta;
    const year = Math.floor(zeroBased / 12);
    const month = (((zeroBased % 12) + 12) % 12) + 1;
    const lastDay = daysInMonth(year, month);
    return makeDate(year, month, Math.min(dayOf(date), lastDay));
  }

  function monthBounds(date) {
    const first = makeDate(yearOf(date), monthOf(date), 1);
    const last = addDays(first, daysInMonth(yearOf(date), monthOf(date)) - 1);
    return [first, last];
  }

  function pad2(value) {
    return String(value).padStart(2, '0');
  }

  function formatDateInput(date) {
    const value = typeof date === 'string' ? fromIso(date) : date;
    if (!value) return '';
    return `${pad2(dayOf(value))}.${pad2(monthOf(value))}.${yearOf(value)}`;
  }

  function formatDbDate(date) {
    const value = typeof date === 'string' ? fromIso(date) : date;
    if (!value) return '';
    return toIso(value);
  }

  // Возвращает { ok: true, value: Date|null } либо { ok: false, error: строка }.
  function parseDateInput(value) {
    const trimmed = String(value == null ? '' : value).trim();
    if (trimmed === '') return { ok: true, value: null };
    if (
      trimmed.length !== 10 ||
      trimmed[2] !== '.' ||
      trimmed[5] !== '.'
    ) {
      return {
        ok: false,
        error: 'Укажите дату в формате ДД.ММ.ГГГГ, например 31.12.2026',
      };
    }
    const day = Number(trimmed.slice(0, 2));
    const month = Number(trimmed.slice(3, 5));
    const year = Number(trimmed.slice(6, 10));
    if (!/^\d{2}$/.test(trimmed.slice(0, 2)) || !/^\d{2}$/.test(trimmed.slice(3, 5)) ||
        !/^\d{4}$/.test(trimmed.slice(6, 10))) {
      return { ok: false, error: 'Некорректная дата' };
    }
    const date = makeDate(year, month, day);
    if (
      date.getUTCFullYear() !== year ||
      date.getUTCMonth() !== month - 1 ||
      date.getUTCDate() !== day
    ) {
      return { ok: false, error: 'Некорректная дата' };
    }
    return { ok: true, value: date };
  }

  function parseDbDate(value) {
    return fromIso(String(value == null ? '' : value).trim());
  }

  function formatMonth(date) {
    return `${monthNameNominative(monthOf(date))} ${yearOf(date)}`;
  }

  function formatWeekRange(start) {
    const end = addDays(start, 6);
    const startMonth = monthNameGenitive(monthOf(start));
    if (yearOf(start) === yearOf(end) && monthOf(start) === monthOf(end)) {
      return `${dayOf(start)} – ${dayOf(end)} ${startMonth} ${yearOf(start)}`;
    }
    if (yearOf(start) === yearOf(end)) {
      return `${dayOf(start)} ${startMonth} – ${dayOf(end)} ${monthNameGenitive(monthOf(end))} ${yearOf(start)}`;
    }
    return `${dayOf(start)} ${startMonth} ${yearOf(start)} – ${dayOf(end)} ${monthNameGenitive(monthOf(end))} ${yearOf(end)}`;
  }

  function formatDayShort(date) {
    return `${pad2(dayOf(date))}.${pad2(monthOf(date))}`;
  }

  function formatDayLong(date) {
    return `${dayOf(date)} ${monthNameGenitive(monthOf(date))} ${yearOf(date)}`;
  }

  function formatDuration(minutes) {
    const hours = Math.floor(minutes / 60);
    const rest = minutes % 60;
    if (hours === 0 && rest === 0) return '0 мин';
    if (hours === 0) return `${rest} мин`;
    if (rest === 0) return `${hours} ч`;
    return `${hours} ч ${rest} мин`;
  }

  // Академические часы в минуты и обратно (для карточок нагрузки).
  function formatAcademicMinutes(minutes) {
    const hours = Math.floor(minutes / 45);
    const rest = minutes % 45;
    if (hours === 0) return `${rest} акад. мин`;
    if (rest === 0) return `${hours} акад. ч`;
    return `${hours} акад. ч ${rest} акад. мин`;
  }

  function sameMonth(a, b) {
    return yearOf(a) === yearOf(b) && monthOf(a) === monthOf(b);
  }

  function compareIso(a, b) {
    return a < b ? -1 : a > b ? 1 : 0;
  }

  global.EDU_DATE = {
    MS_DAY,
    makeDate,
    toIso,
    toIsoValue,
    fromIso,
    addDays,
    daysBetween,
    today,
    yearOf,
    monthOf,
    dayOf,
    weekdayNumber,
    weekdayFromDate,
    weekdayShortLabel,
    weekdayLongLabel,
    isWeekend,
    monthNameNominative,
    monthNameGenitive,
    daysInMonth,
    weekStart,
    weekDates,
    monthGrid,
    shiftMonth,
    monthBounds,
    formatDateInput,
    formatDbDate,
    parseDateInput,
    parseDbDate,
    formatMonth,
    formatWeekRange,
    formatDayShort,
    formatDayLong,
    formatDuration,
    formatAcademicMinutes,
    sameMonth,
    compareIso,
  };
})(typeof window !== 'undefined' ? window : globalThis);