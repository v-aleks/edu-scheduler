#!/usr/bin/env node
// Проверка импорта Excel через файловый диалог и работы IndexedDB на file://.
'use strict';

const { spawn } = require('child_process');
const fs = require('fs');
const path = require('path');

const CHROME = '/Applications/Google Chrome.app/Contents/MacOS/Google Chrome';
const PORT = 9335;
const OUT = '/tmp/eduport';
const FIXTURE = path.join(__dirname, '..', '..', 'tests', 'fixtures', 'import-schedule.xlsx');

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

async function connect(profile, port, extraArgs) {
  const chrome = spawn(
    CHROME,
    [
      '--headless=new',
      '--disable-gpu',
      '--no-sandbox',
      '--no-first-run',
      `--user-data-dir=${profile}`,
      `--remote-debugging-port=${port}`,
      '--window-size=1440,900',
      ...extraArgs,
      'about:blank',
    ],
    { stdio: 'ignore' }
  );

  let targets = null;
  for (let attempt = 0; attempt < 40; attempt += 1) {
    try {
      const response = await fetch(`http://127.0.0.1:${port}/json/list`);
      targets = await response.json();
      if (targets.length) break;
    } catch (error) {
      // ждём браузер
    }
    await sleep(250);
  }
  if (!targets || !targets.length) throw new Error('Chrome не запустился');

  const page = targets.find((target) => target.type === 'page');
  const socket = new WebSocket(page.webSocketDebuggerUrl);
  await new Promise((resolve, reject) => {
    socket.addEventListener('open', resolve);
    socket.addEventListener('error', reject);
  });
  const cdp = new Cdp(socket);
  await cdp.send('Page.enable');
  await cdp.send('Runtime.enable');
  await cdp.send('DOM.enable');
  return { chrome, socket, cdp };
}

async function main() {
  const url =
    process.argv[2] || 'file:///Users/vladislavaleksandrov/Documents/Projects/edu-scheduler/web/index.html';

  // --- Часть 1: обычный режим (как при двойном клике, без флагов) ---
  console.log('Проверка file:// без специальных флагов:');
  {
    const profile = '/tmp/eduport/cdp-profile3';
    fs.rmSync(profile, { recursive: true, force: true });
    const { chrome, socket, cdp } = await connect(profile, PORT, []);

    const evaluate = async (expression) => {
      const result = await cdp.send('Runtime.evaluate', {
        expression,
        returnByValue: true,
        awaitPromise: true,
      });
      if (result.exceptionDetails) {
        throw new Error(`${result.exceptionDetails.text}`);
      }
      return result.result.value;
    };

    await cdp.send('Page.navigate', { url });
    await sleep(3000);

    const indexedDb = await evaluate(`(async () => {
      try {
        const bytes = await window.EDU_STORE.loadBytes();
        return 'ok:' + (bytes ? bytes.length : 0);
      } catch (error) {
        return 'error:' + (error && error.message ? error.message : error);
      }
    })()`);
    console.log('  IndexedDB на file://:', indexedDb);

    const stored = await evaluate(`(async () => {
      try {
        await window.EDU_STORE.saveBytes(new Uint8Array([1,2,3]));
        return 'saved';
      } catch (error) {
        return 'error:' + (error && error.message ? error.message : error);
      }
    })()`);
    console.log('  Запись в IndexedDB:', stored);

    check('IndexedDB доступен на file://', String(indexedDb).startsWith('ok:'), String(indexedDb));
    check('запись в IndexedDB на file://', stored === 'saved', String(stored));

    socket.close();
    chrome.kill();
    await sleep(500);
  }

  // --- Часть 2: импорт Excel из файла ---
  console.log('\nПроверка импорта Excel:');
  {
    const profile = '/tmp/eduport/cdp-profile4';
    fs.rmSync(profile, { recursive: true, force: true });
    const { chrome, socket, cdp } = await connect(profile, PORT + 1, [
      '--allow-file-access-from-files',
    ]);

    const evaluate = async (expression) => {
      const result = await cdp.send('Runtime.evaluate', {
        expression,
        returnByValue: true,
        awaitPromise: true,
      });
      if (result.exceptionDetails) throw new Error(`${result.exceptionDetails.text}`);
      return result.result.value;
    };

    const shot = async (name) => {
      const result = await cdp.send('Page.captureScreenshot', { format: 'png' });
      fs.writeFileSync(path.join(OUT, `${name}.png`), Buffer.from(result.data, 'base64'));
    };

    await cdp.send('Page.navigate', { url });
    await sleep(3000);

    // Преподаватели для сопоставления.
    await evaluate(`
      (() => {
        const app = window.EDU_APP.app;
        const db = app.db;
        db.saveTeacher({id: null, name: 'Иванов Иван Иванович', subjectIds: [], positionId: null, rateBp: 10000, note: '', color: '#2563EB'});
        db.saveTeacher({id: null, name: 'Петров Пётр Петрович', subjectIds: [], positionId: null, rateBp: 10000, note: '', color: '#2563EB'});
        db.saveSubject({id: null, name: 'Теория проектирования', alias: 'тпд'});
        db.saveSlotType({id: null, name: 'Лекция', alias: 'л', countsAsLesson: true});
        app.reload();
        window.EDU_APP.render();
        return 'ok';
      })()
    `);

    // Открываем окно импорта и запускаем выбор файла.
    await evaluate(`document.querySelector('[data-action="open-import"]').click(); 'ok'`);
    await sleep(250);
    await evaluate(`document.querySelector('[data-action="choose-import-file"]').click(); 'ok'`);
    await sleep(250);

    const document_ = await cdp.send('DOM.getDocument', { depth: -1 });
    const node = await cdp.send('DOM.querySelector', {
      nodeId: document_.root.nodeId,
      selector: 'input.file-input',
    });
    check('поле выбора файла создано', node.nodeId > 0, String(node.nodeId));

    await cdp.send('DOM.setFileInputFiles', {
      files: [FIXTURE],
      nodeId: node.nodeId,
    });
    await sleep(700);

    const fileState = await evaluate(`JSON.stringify({
      name: window.EDU_APP.app.modal && window.EDU_APP.app.modal.fileName,
      sheets: window.EDU_APP.app.modal && window.EDU_APP.app.modal.sheets
    })`);
    check(
      'книга прочитана, листы получены',
      fileState.includes('import-schedule.xlsx') && fileState.includes('Расписание'),
      fileState
    );

    // Номер кафедры и проверка.
    await evaluate(`
      (() => {
        const input = document.querySelector('[data-field="import.department"]');
        input.value = '15';
        input.dispatchEvent(new Event('input', { bubbles: true }));
        return 'ok';
      })()
    `);
    await sleep(150);
    await evaluate(`document.querySelector('[data-action="check-import"]').click(); 'ok'`);
    await sleep(700);

    const preview = await evaluate(`JSON.stringify({
      accepted: window.EDU_APP.app.modal.report && window.EDU_APP.app.modal.report.acceptedRows,
      existing: window.EDU_APP.app.modal.report && window.EDU_APP.app.modal.report.existingRows,
      skipped: window.EDU_APP.app.modal.report && window.EDU_APP.app.modal.report.skipped.length,
      warnings: window.EDU_APP.app.modal.report && window.EDU_APP.app.modal.report.warnings.length,
      subjects: window.EDU_APP.app.modal.report && window.EDU_APP.app.modal.report.created.subjects,
      slots: window.EDU_APP.app.slots.length
    })`);
    check(
      'предпросмотр импорта: 5 занятий, 1 существующее, 2 пропущено',
      preview.includes('"accepted":5') &&
        preview.includes('"existing":1') &&
        preview.includes('"skipped":2') &&
        preview.includes('"slots":0'),
      preview
    );
    await shot('flow-import-preview');

    // Выполнение импорта.
    await evaluate(`document.querySelector('[data-action="run-import"]').click(); 'ok'`);
    await sleep(900);
    const executed = await evaluate(`JSON.stringify({
      slots: window.EDU_APP.app.slots.length,
      subjects: window.EDU_APP.app.subjects.length,
      groups: window.EDU_APP.app.groups.length,
      types: window.EDU_APP.app.slotTypes.length
    })`);
    check(
      'импорт выполнен: 5 занятий, создан справочник',
      executed.includes('"slots":5') &&
        executed.includes('"subjects":2') &&
        executed.includes('"groups":2'),
      executed
    );
    await shot('flow-import-done');

    // Повторный импорт не создаёт дублей.
    await evaluate(`document.querySelector('[data-action="open-import"]').click(); 'ok'`);
    await sleep(200);
    await evaluate(`document.querySelector('[data-action="choose-import-file"]').click(); 'ok'`);
    await sleep(200);
    const document2 = await cdp.send('DOM.getDocument', { depth: -1 });
    const node2 = await cdp.send('DOM.querySelector', {
      nodeId: document2.root.nodeId,
      selector: 'input.file-input',
    });
    await cdp.send('DOM.setFileInputFiles', { files: [FIXTURE], nodeId: node2.nodeId });
    await sleep(600);
    await evaluate(`
      (() => {
        const input = document.querySelector('[data-field="import.department"]');
        input.value = '15';
        input.dispatchEvent(new Event('input', { bubbles: true }));
        return 'ok';
      })()
    `);
    await evaluate(`document.querySelector('[data-action="check-import"]').click(); 'ok'`);
    await sleep(600);
    await evaluate(`document.querySelector('[data-action="run-import"]').click(); 'ok'`);
    await sleep(800);
    const repeated = await evaluate(`window.EDU_APP.app.slots.length`);
    check('повторный импорт не создаёт дублей', repeated === 5, String(repeated));

    // --- Открытие файла БД, созданного десктоп-версией ---
    const desktopDb = path.join(OUT, 'schedule-demo.db');
    if (fs.existsSync(desktopDb)) {
      await evaluate(`document.querySelector('[data-action="open-db"]').click(); 'ok'`);
      await sleep(200);
      await evaluate(`document.querySelector('[data-action="open-db-file"]').click(); 'ok'`);
      await sleep(200);
      const document3 = await cdp.send('DOM.getDocument', { depth: -1 });
      const node3 = await cdp.send('DOM.querySelector', {
        nodeId: document3.root.nodeId,
        selector: 'input.file-input',
      });
      await cdp.send('DOM.setFileInputFiles', { files: [desktopDb], nodeId: node3.nodeId });
      await sleep(900);
      const opened = await evaluate(`JSON.stringify({
        teachers: window.EDU_APP.app.teachers.length,
        slots: window.EDU_APP.app.slots.length,
        groups: window.EDU_APP.app.groups.length,
        error: window.EDU_APP.app.modal ? window.EDU_APP.app.modal.error : null
      })`);
      check(
        'файл БД десктоп-версии открывается в веб-версии',
        opened.includes('"teachers":3') && opened.includes('"slots":7'),
        opened
      );
      await shot('flow-open-db');
    } else {
      console.log('  (файл БД десктоп-версии не найден — проверка пропущена)');
    }

    socket.close();
    chrome.kill();
  }

  console.log(`\nПройдено проверок: ${passed}`);
  if (failures.length) {
    console.error(`Провалено: ${failures.length}`);
    for (const failure of failures) console.error('  ✗', failure);
    process.exit(1);
  }
  console.log('Все проверки пройдены.');
}

main().catch((error) => {
  console.error(error);
  process.exit(1);
});
