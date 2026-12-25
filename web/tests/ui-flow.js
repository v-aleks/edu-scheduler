#!/usr/bin/env node
// Интерактивная проверка веб-приложения: модальные окна, создание занятия, отметка контроля.
'use strict';

const { spawn } = require('child_process');
const fs = require('fs');
const path = require('path');

const CHROME = '/Applications/Google Chrome.app/Contents/MacOS/Google Chrome';
const PROFILE = '/tmp/eduport/cdp-profile2';
const PORT = 9334;
const OUT = '/tmp/eduport';

const sleep = (ms) => new Promise((resolve) => setTimeout(resolve, ms));

let passed = 0;
const failures = [];

function check(name, condition, detail) {
  if (condition) {
    passed += 1;
    console.log('  ✓', name);
  } else {
    failures.push(`${name}${detail ? `: ${detail}` : ''}`);
    console.log('  ✗', name, detail || '');
  }
}

class Cdp {
  constructor(socket) {
    this.socket = socket;
    this.id = 0;
    this.pending = new Map();
    socket.addEventListener('message', (event) => {
      const message = JSON.parse(event.data);
      if (message.id && this.pending.has(message.id)) {
        const { resolve, reject } = this.pending.get(message.id);
        this.pending.delete(message.id);
        if (message.error) reject(new Error(JSON.stringify(message.error)));
        else resolve(message.result);
      } else if (message.method === 'Runtime.exceptionThrown') {
        const details = message.params.exceptionDetails;
        failures.push(`Исключение: ${details.text}`);
      } else if (message.method === 'Runtime.consoleAPICalled' && message.params.type === 'error') {
        failures.push(
          `Ошибка консоли: ${message.params.args.map((arg) => arg.value || arg.description).join(' ')}`
        );
      }
    });
  }

  send(method, params) {
    const id = ++this.id;
    return new Promise((resolve, reject) => {
      this.pending.set(id, { resolve, reject });
      this.socket.send(JSON.stringify({ id, method, params: params || {} }));
    });
  }
}

async function main() {
  const url =
    process.argv[2] || 'file:///Users/vladislavaleksandrov/Documents/Projects/edu-scheduler/web/index.html';

  const chrome = spawn(
    CHROME,
    [
      '--headless=new',
      '--disable-gpu',
      '--no-sandbox',
      '--no-first-run',
      '--user-data-dir=' + PROFILE,
      '--allow-file-access-from-files',
      '--window-size=1440,900',
      '--remote-debugging-port=' + PORT,
      'about:blank',
    ],
    { stdio: 'ignore' }
  );

  let targets = null;
  for (let attempt = 0; attempt < 40; attempt += 1) {
    try {
      const response = await fetch(`http://127.0.0.1:${PORT}/json/list`);
      targets = await response.json();
      if (targets.length) break;
    } catch (error) {
      // ждём запуска браузера
    }
    await sleep(250);
  }
  if (!targets || !targets.length) throw new Error('Не удалось подключиться к Chrome');

  const page = targets.find((target) => target.type === 'page');
  const socket = new WebSocket(page.webSocketDebuggerUrl);
  await new Promise((resolve, reject) => {
    socket.addEventListener('open', resolve);
    socket.addEventListener('error', reject);
  });
  const cdp = new Cdp(socket);
  await cdp.send('Page.enable');
  await cdp.send('Runtime.enable');

  const evaluate = async (expression) => {
    const result = await cdp.send('Runtime.evaluate', {
      expression,
      returnByValue: true,
      awaitPromise: true,
    });
    if (result.exceptionDetails) {
      throw new Error(
        `${result.exceptionDetails.text} ${JSON.stringify(result.exceptionDetails.exception || '')}`
      );
    }
    return result.result.value;
  };

  const shot = async (name) => {
    const result = await cdp.send('Page.captureScreenshot', { format: 'png' });
    fs.writeFileSync(path.join(OUT, `${name}.png`), Buffer.from(result.data, 'base64'));
  };

  await cdp.send('Page.navigate', { url });
  await sleep(3000);

  // Демо-данные.
  await evaluate(`document.querySelector('[data-action="seed-demo"]').click(); 'ok'`);
  await sleep(400);

  const initialSlots = await evaluate(`window.EDU_APP.app.slots.length`);
  check('демо-данные загружены', initialSlots === 7, String(initialSlots));

  // 1. Панель дня по клику на ячейку.
  await evaluate(`
    (() => {
      const app = window.EDU_APP.app;
      const teacher = app.teachers[0].id;
      const cell = document.querySelector('[data-action="open-day"][data-teacher="' + teacher + '"][data-date="2026-12-21"]');
      if (!cell) throw new Error('ячейка не найдена');
      cell.click();
      return 'ok';
    })()
  `);
  await sleep(300);
  const dayPanel = await evaluate(`document.querySelector('.modal.wide .day-panel-scroll') !== null`);
  check('панель дня открывается', dayPanel);
  await shot('flow-day-panel');

  // 2. Редактор занятия из панели дня.
  await evaluate(`document.querySelector('[data-action="edit-slot"]').click(); 'ok'`);
  await sleep(300);
  const slotModal = await evaluate(`document.querySelector('.modal [data-field="slot.onceDate"]') !== null`);
  check('редактор занятия открывается', slotModal);
  await shot('flow-slot-modal');

  // 3. Закрытие по Escape.
  await evaluate(`document.dispatchEvent(new KeyboardEvent('keydown', {key: 'Escape', bubbles: true})); 'ok'`);
  await sleep(200);
  const closed = await evaluate(`document.querySelector('#modal-host').innerHTML.trim() === ''`);
  check('Escape закрывает окно', closed);

  // 4. Создание нового занятия через форму.
  const before = await evaluate(`window.EDU_APP.app.slots.length`);
  await evaluate(`
    (() => {
      document.querySelector('[data-action="open-new-slot"]').click();
      const set = (field, value) => {
        const input = document.querySelector('[data-field="' + field + '"]');
        input.value = value;
        input.dispatchEvent(new Event(input.tagName === 'SELECT' ? 'change' : 'input', { bubbles: true }));
      };
      set('slot.onceDate', '26.12.2026');
      set('slot.order', '3');
      set('slot.duration', '2');
      set('slot.topicNumber', '9.9');
      const typeSelect = document.querySelector('[data-field="slot.typeId"]');
      typeSelect.value = typeSelect.options[1].value;
      typeSelect.dispatchEvent(new Event('change', { bubbles: true }));
      const teacherBox = document.querySelector('[data-action="toggle-teacher"]');
      teacherBox.click();
      return 'ok';
    })()
  `);
  await sleep(200);
  await evaluate(`document.querySelector('[data-action="save-modal"]').click(); 'ok'`);
  await sleep(500);
  const after = await evaluate(`window.EDU_APP.app.slots.length`);
  check('занятие создаётся', after === before + 1, `${before} → ${after}`);
  const created = await evaluate(`(() => {
    const slot = window.EDU_APP.app.slots.find((item) => item.onceDate === '2026-12-26');
    return slot ? JSON.stringify({order: slot.orderIndex, topic: slot.topicNumber, duration: slot.durationMinutes, teachers: slot.teacherIds.length}) : 'нет';
  })()`);
  check('параметры нового занятия', created.includes('"order":3') && created.includes('9.9') && created.includes('"teachers":1'), created);
  await shot('flow-after-create');

  // 5. Конфликт: тот же преподаватель, та же дата и порядок.
  await evaluate(`
    (() => {
      document.querySelector('[data-action="open-new-slot"]').click();
      const set = (field, value) => {
        const input = document.querySelector('[data-field="' + field + '"]');
        input.value = value;
        input.dispatchEvent(new Event(input.tagName === 'SELECT' ? 'change' : 'input', { bubbles: true }));
      };
      set('slot.onceDate', '26.12.2026');
      set('slot.order', '3');
      document.querySelector('[data-action="toggle-teacher"]').click();
      return 'ok';
    })()
  `);
  await sleep(200);
  await evaluate(`document.querySelector('[data-action="save-modal"]').click(); 'ok'`);
  await sleep(300);
  const conflict = await evaluate(`(() => {
    const modal = document.querySelector('#modal-host');
    const box = modal && modal.querySelector('.error-box');
    return box ? box.textContent.trim() : 'нет ошибки';
  })()`);
  check('конфликт показывается', conflict.includes('уже занят'), conflict);
  await shot('flow-conflict');
  await evaluate(`document.dispatchEvent(new KeyboardEvent('keydown', {key: 'Escape', bubbles: true})); 'ok'`);

  // 6. Отметка контроля в панели дня.
  await evaluate(`
    (() => {
      const app = window.EDU_APP.app;
      const teacher = app.teachers[0].id;
      const cell = document.querySelector('[data-action="open-day"][data-teacher="' + teacher + '"][data-date="2026-12-21"]');
      cell.click();
      return 'ok';
    })()
  `);
  await sleep(250);
  await evaluate(`document.querySelector('[data-action="toggle-control"]').click(); 'ok'`);
  await sleep(350);
  const controlCount = await evaluate(`window.EDU_APP.app.controls.length`);
  check('отметка контроля сохраняется', controlCount === 1, String(controlCount));
  await shot('flow-control');

  // 7. Удаление занятия через редактор.
  await evaluate(`document.dispatchEvent(new KeyboardEvent('keydown', {key: 'Escape', bubbles: true})); 'ok'`);
  await sleep(150);
  await evaluate(`
    (() => {
      const slot = window.EDU_APP.app.slots.find((item) => item.onceDate === '2026-12-26');
      document.querySelector('[data-action="edit-slot"][data-id="' + slot.id + '"]') ||
        (window.EDU_APP.app.screen = 'dictionaries', window.EDU_APP.app.dictionaryTab = 'slots', window.EDU_APP.render());
      return 'ok';
    })()
  `);
  await sleep(150);
  await evaluate(`
    (() => {
      const slot = window.EDU_APP.app.slots.find((item) => item.onceDate === '2026-12-26');
      const button = document.querySelector('[data-action="edit-slot"][data-id="' + slot.id + '"]');
      button.click();
      return 'ok';
    })()
  `);
  await sleep(250);
  await evaluate(`document.querySelector('[data-action="request-delete"]').click(); 'ok'`);
  await sleep(150);
  await evaluate(`document.querySelector('[data-action="confirm-delete"]').click(); 'ok'`);
  await sleep(350);
  const afterDelete = await evaluate(`window.EDU_APP.app.slots.length`);
  check('занятие удаляется', afterDelete === before, `${afterDelete} вместо ${before}`);

  // 8. Создание преподавателя.
  const teacherCount = await evaluate(`window.EDU_APP.app.teachers.length`);
  await evaluate(`document.querySelector('[data-action="nav"][data-target="dictionaries"]').click(); 'ok'`);
  await sleep(150);
  await evaluate(`document.querySelector('[data-action="dict-tab"][data-tab="teachers"]').click(); 'ok'`);
  await sleep(200);
  await evaluate(`document.querySelector('[data-action="open-new-teacher"]').click(); 'ok'`);
  await sleep(200);
  await evaluate(`
    (() => {
      const input = document.querySelector('[data-field="teacher.name"]');
      input.value = 'Новый Преподаватель';
      input.dispatchEvent(new Event('input', { bubbles: true }));
      const rate = document.querySelector('[data-field="teacher.rate"]');
      rate.value = '1,5';
      rate.dispatchEvent(new Event('input', { bubbles: true }));
      return 'ok';
    })()
  `);
  await sleep(150);
  await evaluate(`document.querySelector('[data-action="save-modal"]').click(); 'ok'`);
  await sleep(350);
  const teacherCountAfter = await evaluate(`window.EDU_APP.app.teachers.length`);
  check('преподаватель создаётся', teacherCountAfter === teacherCount + 1, `${teacherCount} → ${teacherCountAfter}`);
  const rate = await evaluate(`(() => {
    const teacher = window.EDU_APP.app.teachers.find((item) => item.name === 'Новый Преподаватель');
    return teacher ? teacher.rateBp : 0;
  })()`);
  check('ставка 1,5 сохранена', rate === 15000, String(rate));
  await shot('flow-teachers');

  // 9. Экспорт XLSX (сборка байтов без скачивания).
  const exportBytes = await evaluate(`(() => {
    const table = window.EDU_EXPORT.buildTable(window.EDU_APP.app);
    const bytes = window.EDU_EXPORT.scheduleWorkbookBytes(table);
    return bytes.byteLength;
  })()`);
  check('экспорт XLSX собирается', exportBytes > 1000, String(exportBytes));

  const exportContent = await evaluate(`(() => {
    const table = window.EDU_EXPORT.buildTable(window.EDU_APP.app);
    const bytes = window.EDU_EXPORT.scheduleWorkbookBytes(table);
    const book = window.XLSX.read(new Uint8Array(bytes), { type: 'array' });
    const sheet = book.Sheets['Расписание'];
    const rows = window.XLSX.utils.sheet_to_json(sheet, { header: 1 });
    return JSON.stringify({ sheets: book.SheetNames, header: rows[0].slice(0, 3), first: rows[1] ? rows[1].slice(0, 2) : null });
  })()`);
  check(
    'экспорт содержит лист «Расписание» с шапкой',
    exportContent.includes('Расписание') && exportContent.includes('Преподаватель'),
    exportContent.slice(0, 200)
  );

  // 10. Импорт Excel: разбор книги и предпросмотр.
  await evaluate(`document.querySelector('[data-action="open-import"]') ? 'ok' : 'nav'`);
  await evaluate(`window.EDU_APP.app.screen = 'calendar'; window.EDU_APP.render(); 'ok'`);
  await sleep(150);
  await evaluate(`document.querySelector('[data-action="open-import"]').click(); 'ok'`);
  await sleep(200);
  const importModal = await evaluate(`document.querySelector('[data-field="import.department"]') !== null`);
  check('окно импорта открывается', importModal);
  await shot('flow-import');

  // 11. Недельный вид и переключение периода.
  await evaluate(`document.querySelector('[data-action="close-modal"]').click(); 'ok'`);
  await sleep(150);
  await evaluate(`document.querySelector('[data-action="set-view"][data-view="week"]').click(); 'ok'`);
  await sleep(250);
  const weekColumns = await evaluate(`document.querySelectorAll('.schedule-grid thead th').length`);
  check('недельный вид: 7 дней + преподаватели', weekColumns === 8, String(weekColumns));
  await shot('flow-week');

  // 12. Фильтр занятий.
  await evaluate(`document.querySelector('[data-action="nav"][data-target="dictionaries"]').click(); 'ok'`);
  await sleep(150);
  await evaluate(`document.querySelector('[data-action="dict-tab"][data-tab="slots"]').click(); 'ok'`);
  await sleep(200);
  const filter = await evaluate(`(() => {
    const select = document.querySelector('[data-action="lesson-filter"]');
    select.value = 'unassigned';
    select.dispatchEvent(new Event('change', { bubbles: true }));
    return 'ok';
  })()`);
  await sleep(250);
  const unassignedCount = await evaluate(`document.querySelectorAll('[data-action="edit-slot"]').length`);
  check('фильтр «Без преподавателя» работает', unassignedCount === 1, String(unassignedCount));

  // 13. Перезагрузка страницы: данные сохранились в IndexedDB.
  const beforeReload = await evaluate(`JSON.stringify({
    teachers: window.EDU_APP.app.teachers.length,
    slots: window.EDU_APP.app.slots.length,
    controls: window.EDU_APP.app.controls.length
  })`);
  await cdp.send('Page.reload');
  await sleep(3000);
  const reloaded = await evaluate(`JSON.stringify({
    teachers: window.EDU_APP.app.teachers.length,
    slots: window.EDU_APP.app.slots.length,
    controls: window.EDU_APP.app.controls.length
  })`);
  check('данные переживают перезагрузку', reloaded === beforeReload, `${reloaded} вместо ${beforeReload}`);
  await shot('flow-reload');

  console.log(`\nПройдено проверок: ${passed}`);
  if (failures.length) {
    console.error(`Провалено: ${failures.length}`);
    for (const failure of failures) console.error('  ✗', failure);
    socket.close();
    chrome.kill();
    process.exit(1);
  }
  console.log('Все интерактивные проверки пройдены.');
  socket.close();
  chrome.kill();
}

main().catch((error) => {
  console.error(error);
  process.exit(1);
});
