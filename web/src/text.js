//! Текстовые утилиты сопоставления (перенос domain/import.rs: normalize_key и др.).
(function (global) {
  'use strict';

  function normalizeKey(value) {
    const lowered = String(value == null ? '' : value)
      .trim()
      .toLowerCase()
      .replace(/ё/g, 'е');
    return lowered.split(/\s+/).filter(Boolean).join(' ');
  }

  function cleanText(value) {
    return String(value == null ? '' : value)
      .split(/\s+/)
      .filter(Boolean)
      .join(' ');
  }

  function canonicalAlias(value) {
    return normalizeKey(value);
  }

  // Ключ заголовка не зависит от регистра, пробелов, переносов строк и двоеточий.
  function headerKey(value) {
    return normalizeKey(value)
      .split('')
      .filter((character) => /[\p{L}\p{N}]/u.test(character))
      .join('');
  }

  function charCount(value) {
    return Array.from(String(value == null ? '' : value)).length;
  }

  global.EDU_TEXT = { normalizeKey, cleanText, canonicalAlias, headerKey, charCount };
})(typeof window !== 'undefined' ? window : globalThis);