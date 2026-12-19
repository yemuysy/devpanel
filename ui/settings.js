'use strict';
(() => {
  const box = $('settings');
  const root = $('root');
  const vt = key => versionMessages[key][zh() ? 0 : 1];
  let previous, result, release, windows = false, generation = 0;

  function renderUpdates() {
    box.querySelectorAll('[data-v]').forEach(el => el.textContent = vt(el.dataset.v));
    $('rollback').hidden = !windows;
    $('download').hidden = !(windows && release?.newer && release.bytes);
    const size = windows && release?.bytes ? ' · ' + (release.bytes / 1048576).toFixed(1) + ' MiB' : '';
    const notes = release ? '  ' + release.latest + size + '\n' + release.notes : '';
    $('releaseResult').className = result === 'error' ? 'error' : '';
    $('releaseResult').textContent = result ? vt(result) + notes : '';
  }
  function translate() {
    const scroll = ['scroll','hosts','project-view','project-nav'].map(id => [$(id), $(id).scrollTop]);
    render();
    if (showingProjects) projectPane.translate();
    for (const [el, top] of scroll) el.scrollTop = top;
    root.placeholder = t('rootExample');
    if ($('saveStatus').dataset.key) $('saveStatus').textContent = t($('saveStatus').dataset.key);
    renderUpdates();
    if (isMac) invoke('settings_language', {zh:zh()}).catch(() => {});
  }
  let savedRoot, draft, pending, rootError, failedLanguage;
  let composing = false, imeEscape = false;

  // Keep a pending path validation separate from immediate language changes.
  // 路径异步校验与语言即时保存各自保留失败状态。
  function feedback(key = '') {
    const problem = rootError || (failedLanguage ? 'writeFailed' : '');
    key = problem || (pending ? 'checkingRoot' : key);
    $('retrySave').hidden = problem !== 'writeFailed';
    $('discardSettings').hidden = !problem && !pending;
    $('saveStatus').dataset.key = key;
    $('saveStatus').className = problem ? 'error' : '';
    $('saveStatus').textContent = key ? t(key) : '';
  }
  function saveLanguage(value) {
    try { localStorage.setItem('lang', value); }
    catch {
      $('lang').value = pref;
      failedLanguage = value;
      feedback();
      return;
    }
    failedLanguage = null;
    pref = value;
    translate();
    feedback('saved');
  }
  function edited() {
    if (draft === root.value) return;
    ++generation;
    draft = root.value;
    pending = rootError = null;
    root.removeAttribute('aria-invalid');
    feedback();
  }
  async function saveRoot(raw, id) {
    let normalized = '';
    if (raw) {
      try { normalized = await invoke('project_action', {op:'validateRoot', data:{root:raw}}); }
      catch {
        if (generation !== id || !box.open) return;
        pending = null;
        rootError = 'invalidRoot';
        root.setAttribute('aria-invalid', 'true');
        feedback();
        return;
      }
    }
    if (generation !== id || !box.open) return;
    pending = null;
    try {
      if (normalized) localStorage.setItem('project.wslRoot', normalized);
      else localStorage.removeItem('project.wslRoot');
    } catch {
      rootError = 'writeFailed';
      feedback();
      return;
    }
    savedRoot = draft = root.value = normalized;
    root.removeAttribute('aria-invalid');
    feedback('saved');
  }
  function flushRoot() {
    if (!isWin || composing || !box.open) return;
    edited();
    if (draft === savedRoot || rootError) return;
    if (pending) return pending.task;
    const request = pending = {};
    feedback();
    request.task = saveRoot(draft, generation);
    return request.task;
  }
  $('retrySave').onclick = () => {
    if (rootError === 'writeFailed') {
      rootError = null;
      return flushRoot();
    }
    if (failedLanguage) saveLanguage(failedLanguage);
  };
  root.oninput = edited;
  root.onchange = flushRoot;
  const ime = e => composing || e.isComposing || e.keyCode === 229;
  root.addEventListener('compositionstart', () => {
    composing = true;
    ++generation;
    pending = null;
    feedback();
  });
  root.addEventListener('compositionend', () => { composing = false; edited(); });
  root.onkeydown = e => {
    if (e.key === 'Enter' && !ime(e) && !e.defaultPrevented && !e.repeat) {
      e.preventDefault();root.blur();
    }
  };
  $('lang').onchange = e => saveLanguage(e.target.value);
  window.addEventListener('storage', e => {
    if (e.key === 'lang') {pref = e.newValue || 'auto';translate();}
  });
  window.addEventListener('languagechange', () => { if(pref === 'auto') translate(); });
  $('check').onclick = async () => {
    $('check').disabled = true;
    result = 'checking';
    release = null;
    renderUpdates();
    try {
      release = await invoke('release_info', {check:true});
      result = release.newer ? 'latest' : 'none';
    } catch { result = 'error'; }
    finally { $('check').disabled = false;renderUpdates(); }
  };
  async function manage(rollback) {
    if (!confirm(vt('confirm') + '\n' + vt('tip'))) return;
    try {
      await invoke('release_task', {rollback, zh:zh(), version:rollback ? '' : release.latest});
      result = 'started';
    } catch { result = 'error'; }
    release = null;
    renderUpdates();
  }
  $('download').onclick = () => manage(false);
  $('rollback').onclick = () => manage(true);
  function open() {
    if (box.open || document.querySelector('dialog[open]')) return;
    const entry = document.activeElement;
    const selector = entry.id ? '#' + entry.id :
      entry.dataset.key ? '[data-key="'+entry.dataset.key+'"]' :
      entry.matches('.host') ? '.host.selected' :
      entry.closest('#tabs') ? '#tabs .active' : null;
    previous = () => (entry.isConnected ? entry : selector && document.querySelector(selector))?.focus({preventScroll:true});
    if (result === 'error') {result = '';release = null;renderUpdates();}
    ++generation;
    $('importDefault').hidden = !isWin;
    pending = rootError = failedLanguage = null;
    composing = imeEscape = false;
    savedRoot = draft = root.value = readPreference('project.wslRoot');
    root.removeAttribute('aria-invalid');
    feedback();
    box.showModal();
    box.scrollTop = 0;
    $('lang').focus();
    invoke('release_info', {check:false}).then(meta => {
      windows = meta.windows;
      renderUpdates();
    }).catch(() => { result = 'error';renderUpdates(); });
  }
  box.onclose = () => {
    if (box.open) return; // Ignore a queued close after reopening. 忽略重开前排队的关闭事件。
    if (settingsWindow) invoke('dismiss_settings').catch(open);
    else previous?.();
  };
  // Both paths wait for the same save, even if the input has not blurred.
  // 完成与 Esc 等待同一轮保存。输入未失焦时也要提交，不关闭新草稿。
  async function requestClose() {
    if (!box.open || composing) return;
    const task = flushRoot();
    const id = generation;
    if (task) await task;
    if (!box.open || composing || id !== generation) return;
    if (rootError === 'invalidRoot') { root.focus();return; }
    if (rootError || failedLanguage) { $('retrySave').focus();return; }
    box.close();
  }
  $('settingsClose').onclick = requestClose;
  $('discardSettings').onclick = () => {
    if (composing || !box.open) return;
    ++generation;
    pending = null;
    box.close();
  };
  box.addEventListener('keydown', e => {
    if (e.key === 'Escape' || e.code === 'Escape') imeEscape = ime(e) || e.repeat;
  }, true);
  box.addEventListener('keyup', () => { imeEscape = false; }, true);
  box.addEventListener('cancel', e => {
    e.preventDefault();
    if (!imeEscape && !composing) void requestClose();
  });
  $('settingsEntry').hidden = isMac;
  $('settingsEntry').onclick = open;
  window.showLocalSettings = open;
  window.addEventListener('keydown', e => {
    if (e.defaultPrevented || ime(e) || e.repeat || e.metaKey) return;
    if (!isMac && e.ctrlKey && !e.altKey && !e.shiftKey && e.key === ',') {
      e.preventDefault(); open();
    }
  });
  translate();
  if (settingsWindow) {
    document.body.classList.add('nativeSettings');
    open();
  }
})();
