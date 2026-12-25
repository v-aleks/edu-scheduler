#!/usr/bin/env node
// Проверка веб-приложения через Chrome DevTools Protocol: ошибки консоли, снимки экрана.
'use strict';

const { spawn } = require('child_process');
const fs = require('fs');
const path = require('path');

const CHROME = '/Applications/Google Chrome.app/Contents/MacOS/Google Chrome';
const PROFILE = '/tmp/eduport/cdp-profile';
const PORT = 9333;

function sleep(ms) {
  return new Promise((resolve) => setTimeout(resolve, ms));
}

async function getJson(url) {
  const response = await fetch(url);
  return response.json();
}

class Cdp {
  constructor(socket) {
    this.socket = socket;
    this.id = 0;
    this.pending = new Map();
    this.events = [];
    socket.addEventListener('message', (event) => {
      const message = JSON.parse(event.data);
      if (message.id && this.pending.has(message.id)) {
        const { resolve, reject } = this.pending.get(message.id);
        this.pending.delete(message.id);
        if (message.error) reject(new Error(JSON.stringify(message.error)));
        else resolve(message.result);
      } else if (message.method) {
        this.events.push(message);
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
  const url = process.argv[2] || 'file:///Users/vladislavaleksandrov/Documents/Projects/edu-scheduler/web/index.html';
  const outDir = process.argv[3] || '/tmp/eduport';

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
      targets = await getJson(`http://127.0.0.1:${PORT}/json/list`);
      if (targets.length) break;
    } catch (error) {
      // браузер ещё не поднялся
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
  await cdp.send('Log.enable');
  await cdp.send('Network.enable');

  const logs = [];
  cdp.socket.addEventListener('message', (event) => {
    const message = JSON.parse(event.data);
    if (message.method === 'Runtime.consoleAPICalled') {
      logs.push({
        type: message.params.type,
        text: message.params.args
          .map((arg) => (arg.value !== undefined ? arg.value : arg.description || ''))
          .join(' '),
      });
    }
    if (message.method === 'Runtime.exceptionThrown') {
      const details = message.params.exceptionDetails;
      logs.push({
        type: 'exception',
        text: `${details.text} ${details.exception ? details.exception.description : ''}`,
      });
    }
    if (message.method === 'Log.entryAdded') {
      logs.push({ type: message.params.entry.level, text: message.params.entry.text });
    }
  });

  await cdp.send('Page.navigate', { url });
  await sleep(3500);

  const evaluate = async (expression) => {
    const result = await cdp.send('Runtime.evaluate', {
      expression,
      returnByValue: true,
      awaitPromise: true,
    });
    if (result.exceptionDetails) {
      throw new Error(result.exceptionDetails.text + ' ' + JSON.stringify(result.exceptionDetails.exception));
    }
    return result.result.value;
  };

  const state = await evaluate(`(() => {
    const app = window.EDU_APP && window.EDU_APP.app;
    return JSON.stringify({
      hasApp: Boolean(app),
      screen: app && app.screen,
      teachers: app && app.teachers.length,
      slots: app && app.slots.length,
      banner: app && app.banner,
      navPresent: Boolean(document.querySelector('.nav')),
      loadingVisible: Boolean(document.querySelector('.loading')),
    });
  })()`);
  console.log('Состояние после загрузки:', state);

  const shot = async (name) => {
    const result = await cdp.send('Page.captureScreenshot', { format: 'png' });
    const file = path.join(outDir, `${name}.png`);
    fs.writeFileSync(file, Buffer.from(result.data, 'base64'));
    console.log(`Снимок: ${file}`);
  };

  await shot('ui-start');

  // Демо-данные и проверка экранов.
  const steps = [
    ['seed', `window.EDU_APP.app.screen = 'calendar'; document.querySelector('[data-action="seed-demo"]').click(); 'ok'`],
    ['calendar', `window.EDU_APP.app.screen='calendar'; window.EDU_APP.render(); 'ok'`],
    ['workload', `window.EDU_APP.app.screen='workload'; window.EDU_APP.render(); 'ok'`],
    ['reports', `window.EDU_APP.app.screen='reports'; window.EDU_APP.render(); 'ok'`],
    ['dictionaries', `window.EDU_APP.app.screen='dictionaries'; window.EDU_APP.app.dictionaryTab='teachers'; window.EDU_APP.render(); 'ok'`],
    ['lessons', `window.EDU_APP.app.dictionaryTab='slots'; window.EDU_APP.render(); 'ok'`],
    ['back', `window.EDU_APP.app.screen='calendar'; window.EDU_APP.render(); 'ok'`],
  ];

  for (const [name, expression] of steps) {
    await evaluate(expression);
    await sleep(350);
    await shot(`ui-${name}`);
  }

  // Проверка сохранения в IndexedDB и повторной загрузки.
  const persisted = await evaluate(`(async () => {
    const bytes = await window.EDU_STORE.loadBytes();
    return bytes ? bytes.length : 0;
  })()`);
  console.log('Сохранено в IndexedDB, байт:', persisted);

  const errors = logs.filter(
    (log) =>
      log.type === 'error' ||
      log.type === 'exception' ||
      (log.type === 'severe') ||
      log.type === 'SEVERE'
  );
  if (errors.length) {
    console.log('Ошибки консоли:');
    for (const log of errors) console.log('  ✗', log.text.slice(0, 500));
  } else {
    console.log('Ошибок консоли нет.');
  }

  socket.close();
  chrome.kill();
}

main().catch((error) => {
  console.error(error);
  process.exit(1);
});
