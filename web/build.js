#!/usr/bin/env node
// Сборка одного самодостаточного HTML-файла из исходников web/src и библиотек.
'use strict';

const fs = require('fs');
const path = require('path');

const root = __dirname;
const srcDir = path.join(root, 'src');
const outFile = path.join(root, 'index.html');

const APP_SOURCES = [
  'date.js',
  'text.js',
  'validation.js',
  'workload.js',
  'repo.js',
  'import-parse.js',
  'importer.js',
  'seed.js',
  'store.js',
  'export.js',
  'ui.js',
  'app.js',
];

function read(file) {
  return fs.readFileSync(file, 'utf8');
}

const css = read(path.join(srcDir, 'styles.css'));
const sheetjs = read(path.join(root, 'xlsx.full.min.js'));
const sqljs = read(path.join(root, 'sql-wasm.js'));
const wasm = fs.readFileSync(path.join(root, 'sql-wasm.wasm'));
const wasmBase64 = wasm.toString('base64');

const appScripts = APP_SOURCES.map((name) => {
  const code = read(path.join(srcDir, name));
  return `/* ==== ${name} ==== */\n${code}`;
}).join('\n');

const html = `<!DOCTYPE html>
<html lang="ru">
<head>
<meta charset="utf-8" />
<meta name="viewport" content="width=device-width, initial-scale=1" />
<title>Edu Scheduler — расписание преподавателей</title>
<style>
${css}
</style>
</head>
<body>
<div id="app"></div>
<div id="modal-host"></div>
<script>
${sheetjs}
</script>
<script>
${sqljs}
</script>
<script>
globalThis.EDU_WASM_BASE64 = "${wasmBase64}";
</script>
<script>
${appScripts}
</script>
<script>
globalThis.EDU_APP.bindEvents();
globalThis.EDU_APP.init().catch(function (error) {
  document.getElementById('app').innerHTML =
    '<div class="loading">Не удалось запустить приложение: ' + (error && error.message ? error.message : error) + '</div>';
});
</script>
</body>
</html>
`;

fs.writeFileSync(outFile, html);
const size = (fs.statSync(outFile).size / 1024 / 1024).toFixed(2);
console.log(`Собрано: ${outFile} (${size} МБ)`);
