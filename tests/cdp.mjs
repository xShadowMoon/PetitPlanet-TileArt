// 用本机 Chrome 无头模式打开页面，不需要装任何依赖。Chrome 不在默认位置时设环境变量 CHROME_PATH。
import {spawn} from 'node:child_process';
import fs from 'node:fs';
import os from 'node:os';
import path from 'node:path';

const CHROME = process.env.CHROME_PATH || {
  win32: 'C:/Program Files/Google/Chrome/Application/chrome.exe',
  darwin: '/Applications/Google Chrome.app/Contents/MacOS/Google Chrome',
}[process.platform] || 'google-chrome';

export async function open({w = 1400, h = 1000} = {}) {
  const dir = fs.mkdtempSync(path.join(os.tmpdir(), 'tileart-')), port = 9333 + Math.floor(Math.random() * 500);
  const args = ['--headless=new', `--remote-debugging-port=${port}`, `--user-data-dir=${dir}`, `--window-size=${w},${h}`, '--hide-scrollbars', '--no-first-run', '--lang=zh-CN'];
  if (process.env.CI) args.push('--no-sandbox');
  const chrome = spawn(CHROME, [...args, 'about:blank'], {stdio: 'ignore'});
  const wait = ms => new Promise(r => setTimeout(r, ms));
  let target;
  for (let i = 0; i < 80 && !target; i++) {
    try { target = (await (await fetch(`http://127.0.0.1:${port}/json`)).json()).find(t => t.type === 'page'); } catch {}
    if (!target) await wait(250);
  }
  if (!target) { chrome.kill(); throw new Error('Chrome 没有启动'); }
  const ws = new WebSocket(target.webSocketDebuggerUrl), pending = new Map(), errors = [];
  let id = 0;
  await new Promise(r => ws.onopen = r);
  ws.onmessage = e => {
    const m = JSON.parse(e.data);
    if (m.method === 'Runtime.exceptionThrown') errors.push(m.params.exceptionDetails.exception?.description || m.params.exceptionDetails.text);
    if (pending.has(m.id)) { pending.get(m.id)(m); pending.delete(m.id); }
  };
  const send = (method, params = {}) => new Promise((ok, no) => {
    pending.set(++id, m => m.error ? no(new Error(`${method}: ${m.error.message}`)) : ok(m.result));
    ws.send(JSON.stringify({id, method, params}));
  });
  const ev = async code => {
    const r = await send('Runtime.evaluate', {expression: `(async()=>{${code}})()`, awaitPromise: true, returnByValue: true});
    if (r.exceptionDetails) throw new Error(r.exceptionDetails.exception?.description || r.exceptionDetails.text);
    return r.result.value;
  };
  const mouse = (type, x, y, o = {}) => send('Input.dispatchMouseEvent', {type, x, y, button: 'left', clickCount: 1, ...o});
  const shot = async (file, clip) => {
    const r = await send('Page.captureScreenshot', {format: 'png', ...(clip ? {clip: {scale: 1, ...clip}, captureBeyondViewport: true} : {})});
    fs.writeFileSync(file, Buffer.from(r.data, 'base64'));
  };
  const upload = async (selector, file) => {
    const {root} = await send('DOM.getDocument'), {nodeId} = await send('DOM.querySelector', {nodeId: root.nodeId, selector});
    await send('DOM.setFileInputFiles', {nodeId, files: [file]});
  };
  const close = async () => { try { ws.send(JSON.stringify({id: ++id, method: 'Browser.close'})); } catch {} await wait(800); chrome.kill(); try { fs.rmSync(dir, {recursive: true, force: true}); } catch {} };
  await send('Page.enable'); await send('Runtime.enable'); await send('DOM.enable');
  await send('Emulation.setDeviceMetricsOverride', {width: w, height: h, deviceScaleFactor: 1, mobile: false});
  return {send, ev, wait, mouse, shot, upload, close, errors};
}
