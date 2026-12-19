'use strict';
// Headless settings unit tests. No browser, system keyboard, real preferences or WSL calls.
// 纯内存设置单元测试，不访问真实窗口、系统键盘、用户偏好或 WSL。
const {readFileSync} = require('node:fs');
const {runInNewContext} = require('node:vm');
const assert = require('node:assert/strict');
const {test} = require('node:test');
const source = name => readFileSync('ui/' + name + '.js', 'utf8');
const {messages, versionMessages} = runInNewContext(source('messages') + '\n({messages, versionMessages})');
const tick = () => new Promise(resolve => setImmediate(resolve));
const key = (name, props={}) => Object.assign(new Event('keydown', {cancelable:true}), {key:name}, props);

function fixture(lang, isWin=true) {
  const nodes = new Map(), document = {};
  const values = new Map([['project.wslRoot', '/sample/old'], ['lang', lang]]);
  const waiting = [], blocked = new Set();
  class Node extends EventTarget {
    constructor(id) {
      super();
      this.id = id;
      this.open = false;
      this.attrs = new Map();
      this.dataset = {};
      this.isConnected = true;
    }
    querySelectorAll() {return [];}
    setAttribute(k,v) {this.attrs.set(k,v);}
    removeAttribute(k) {this.attrs.delete(k);}
    hasAttribute(k) {return this.attrs.has(k);}
    showModal() {this.open = true;}
    close() {this.open = false;this.onclose?.();this.dispatchEvent(new Event('close'));}
    focus() {document.activeElement = this;}
    blur() {document.activeElement = null;}
  }
  const $ = id => {
    if (!nodes.has(id)) nodes.set(id, new Node(id));
    return nodes.get(id);
  };
  const box = $('settings'), root = $('root'), trigger = $('settingsEntry');
  document.activeElement = trigger;
  document.querySelector = () => box.open ? box : null;
  const window = new EventTarget();
  const storage = (name, value) => {
    if (blocked.has(name)) throw Error('Fixture storage failure');
    if (value === undefined) values.delete(name);
    else values.set(name, value);
  };
  const context = {
    document, window, $, versionMessages, pref:lang, isWin,
    t:k => messages[k][lang==='zh'?0:1], zh:() => lang==='zh',
    isMac:false, showingProjects:false, settingsWindow:false, render() {},
    readPreference:k => values.get(k) || '',
    localStorage:{setItem:storage, removeItem:key=>storage(key)},
    invoke(op, args={}) {
      if (op === 'release_info') return Promise.resolve({windows:isWin});
      assert.equal(op,'project_action');
      assert.equal(args.op,'validateRoot');
      return new Promise((resolve,reject) => waiting.push({raw:args.data.root,resolve,reject}));
    }
  };
  runInNewContext(source('settings'), context);
  function edit(value, change=true) {
    root.value = value;
    root.oninput();
    if (change) root.onchange();
  }
  function cancel() {
    const ev = new Event('cancel', {cancelable:true});
    if (box.dispatchEvent(ev)) box.close();
  }
  return {box,root,$,cancel,edit,waiting,values,blocked,document,trigger,window,
    open:window.showLocalSettings,done:()=>$('settingsClose').onclick(),
    persisted:()=>values.get('project.wslRoot'), text:context.t};
}

for (const language of ['zh','en']) {
  const check = (name, run) => test(language + ' ' + name, async () => {
    const f = fixture(language);
    f.open();
    assert.equal(f.document.activeElement,f.$('lang'));
    await run(f);
  });
  check('Escape waits for invalid path / Esc 等待路径校验', async f => {
    f.edit('bad');f.cancel();
    assert.ok(f.box.open);
    f.waiting[0].reject('wslInvalid');await tick();
    assert.ok(f.box.open);
    assert.equal(f.document.activeElement,f.root);
    assert.equal(f.$('saveStatus').textContent,f.text('invalidRoot'));
    assert.equal(f.persisted(),'/sample/old');
  });
  check('unblurred value and duplicate close / 未失焦和重复关闭', async f => {
    f.edit('/sample//next', false);
    f.cancel();const close = f.done();
    assert.equal(f.waiting.length,1);
    assert.equal(f.waiting[0].raw,'/sample//next');
    assert.equal(f.$('saveStatus').textContent,f.text('checkingRoot'));
    f.waiting[0].resolve('/sample/next');await close;
    assert.equal(f.persisted(),'/sample/next');
    assert.ok(!f.box.open);
    assert.equal(f.document.activeElement,f.trigger);
  });
  check('later edits cancel a pending close / 新草稿取代原关闭请求', async f => {
    f.edit('/sample/a');f.cancel();f.edit('/sample/b',false);
    f.waiting[0].resolve('/sample/a');await tick();
    assert.ok(f.box.open);
    assert.equal(f.persisted(),'/sample/old');
    const close = f.done();
    f.waiting[1].resolve('/sample/b');await close;
    assert.equal(f.persisted(),'/sample/b');
    assert.ok(!f.box.open);
  });
  check('discard and reopen / 放弃后重开', async f => {
    f.edit('/sample/a');f.cancel();
    assert.ok(!f.$('discardSettings').hidden);
    f.$('discardSettings').onclick();
    assert.ok(!f.box.open);
    f.open();f.waiting[0].resolve('/sample/a');await tick();
    assert.equal(f.root.value,'/sample/old');
    assert.equal(f.persisted(),'/sample/old');
    assert.ok(f.box.open);
  });
  check('save failure waits for retry / 保存失败后重试', async f => {
    f.blocked.add('project.wslRoot');
    f.edit('/sample/new');const close = f.done();
    f.waiting[0].resolve('/sample/new');await close;
    assert.ok(f.box.open);
    assert.equal(f.document.activeElement,f.$('retrySave'));
    assert.equal(f.persisted(),'/sample/old');
    f.blocked.clear();
    f.$('retrySave').onclick();f.cancel();
    assert.equal(f.waiting.length,2);
    f.waiting[1].resolve('/sample/new');await tick();
    assert.equal(f.persisted(),'/sample/new');
    assert.ok(!f.box.open);
  });
  check('IME, ProcessKey and Enter / 输入法组合与回车',async f=>{
    f.root.focus();
    f.root.dispatchEvent(new Event('compositionstart'));
    f.edit('中文',false);
    f.root.onkeydown(key('Enter'));
    f.box.dispatchEvent(key('Escape',{isComposing:true}));
    await f.done();f.cancel();
    assert.equal(f.document.activeElement,f.root);
    assert.equal(f.waiting.length,0);
    f.root.dispatchEvent(new Event('compositionend'));
    f.cancel();
    assert.equal(f.waiting.length,0);
    assert.ok(f.box.open);
    f.box.dispatchEvent(new Event('keyup'));
    f.root.onkeydown(key('Enter',{keyCode:229}));
    f.root.onkeydown(key('Enter',{isComposing:true}));
    assert.equal(f.document.activeElement,f.root);
    f.root.onkeydown(key('Enter'));
    assert.notEqual(f.document.activeElement,f.root);
    f.cancel();
    assert.equal(f.waiting.length,1);
    f.waiting[0].resolve('/sample/中文');await tick();
    assert.equal(f.persisted(),'/sample/中文');
    assert.ok(!f.box.open);
  });
  test(language+' Ctrl+, ignores IME and held keys / 组合和长按不触发快捷键',async()=>{
    const f=fixture(language);
    for(const props of [{isComposing:true},{keyCode:229},{repeat:true},{altKey:true},{metaKey:true}]) {
      f.window.dispatchEvent(key(',',{ctrlKey:true,...props}));
      assert.ok(!f.box.open);
    }
    f.window.dispatchEvent(key(',',{ctrlKey:true}));
    assert.ok(f.box.open);
    f.cancel();await tick();
    assert.ok(!f.box.open);
    assert.equal(f.waiting.length,0);
  });
  check('late failed validation after newer success / 后发先至',async f=>{
    f.edit('/sample/a');f.edit('/sample/b');
    assert.equal(f.waiting.length,2);
    f.waiting[1].resolve('/sample/b');await tick();
    f.waiting[0].reject('invalid');await tick();
    assert.equal(f.persisted(),'/sample/b');
    assert.equal(f.$('saveStatus').textContent,f.text('saved'));
    assert.ok(!f.root.hasAttribute('aria-invalid'));
    await f.done();
    assert.ok(!f.box.open);
  });
  check('language and path errors are independent / 语言和路径错误分别保留',async f=>{
    const next=language==='zh'?'en':'zh';
    f.blocked.add('lang');
    f.edit('/sample/b');f.cancel();
    f.$('lang').onchange({target:{value:next}});
    f.waiting[0].resolve('/sample/b');await tick();
    assert.equal(f.persisted(),'/sample/b');
    assert.equal(f.values.get('lang'),language);
    assert.equal(f.$('saveStatus').textContent,f.text('writeFailed'));
    assert.ok(f.box.open);
    f.blocked.clear();f.$('retrySave').onclick();await f.done();
    assert.equal(f.values.get('lang'),next);
    assert.ok(!f.box.open);
  });
  check('reset path on clear / 清空路径使用默认值',async f=>{
    f.edit('/sample/old');
    assert.equal(f.waiting.length,0);
    f.edit('',false);await f.done();
    assert.equal(f.persisted(),undefined);
    assert.equal(f.waiting.length,0);
    assert.ok(!f.box.open);
  });
  check('validation during composition / 组合开始后忽略旧校验',async f=>{
    f.edit('/sample/a');f.cancel();
    f.root.dispatchEvent(new Event('compositionstart'));
    f.waiting[0].resolve('/sample/a');await tick();
    assert.ok(f.box.open);
    assert.equal(f.persisted(),'/sample/old');
    f.root.dispatchEvent(new Event('compositionend'));f.cancel();
    assert.equal(f.waiting.length,2);
    f.waiting[1].resolve('/sample/a');await tick();
    assert.ok(!f.box.open);
  });
  test(language+' non-Windows skips WSL validation / 非 Windows 跳过 WSL',async()=>{
    const f=fixture(language,false);
    f.open();
    assert.ok(f.$('importDefault').hidden);
    f.edit('unused',false);await f.done();
    assert.ok(!f.box.open);
    assert.equal(f.waiting.length,0);
    assert.equal(f.persisted(),'/sample/old');
  });
  check('queued close after reopen / 重开后忽略延迟的关闭事件', async f => {
    await f.done();f.open();f.box.onclose();
    assert.ok(f.box.open);
    assert.equal(f.document.activeElement,f.$('lang'));
  });
  check('IME Process key does not close / 输入法进程键不会关闭设置', async f => {
    f.box.dispatchEvent(key('Process',{code:'Escape',keyCode:229}));
    f.cancel();await tick();
    assert.ok(f.box.open);
    f.box.dispatchEvent(new Event('keyup'));
    f.cancel();await tick();
    assert.ok(!f.box.open);
  });
}
