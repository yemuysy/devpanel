'use strict';
(() => {
  const box = $('settings');
  const root = $('root');
  const vt = key => versionMessages[key][zh() ? 0 : 1];
  let previous, retry, result, release, windows = false, generation = 0;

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
  function feedback(key, again) {
    retry = again;
    $('retrySave').hidden = !again;
    $('saveStatus').dataset.key = key || '';
    $('saveStatus').className = key && key !== 'saved' ? 'error' : '';
    $('saveStatus').textContent = key ? t(key) : '';
  }
  function saveLanguage(value) {
    try { localStorage.setItem('lang', value); }
    catch {
      $('lang').value = pref;
      feedback('writeFailed', () => saveLanguage(value));
      return;
    }
    pref = value;
    translate();
    feedback('saved');
  }
  async function saveRoot() {
    const raw = root.value;
    const id = ++generation;
    let normalized = '';
    if (raw) {
      try { normalized = await invoke('project_action', {op:'validateRoot', data:{root:raw}}); }
      catch {
        if (generation !== id) return;
        root.setAttribute('aria-invalid', 'true');
        feedback('invalidRoot');
        return;
      }
    }
    if (generation !== id) return;
    try {
      if (normalized) localStorage.setItem('project.wslRoot', normalized);
      else localStorage.removeItem('project.wslRoot');
    } catch {
      feedback('writeFailed', saveRoot);
      return;
    }
    root.value = normalized;
    root.removeAttribute('aria-invalid');
    feedback('saved');
  }
  $('retrySave').onclick = () => retry?.();
  root.oninput = () => { ++generation;root.removeAttribute('aria-invalid');feedback(); };
  let saving;
  root.onchange = () => { saving = saveRoot(); };
  root.onkeydown = e => {
    if (e.key === 'Enter' && !e.isComposing) {e.preventDefault();root.blur();}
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
    root.value = readPreference('project.wslRoot');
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
    if (settingsWindow) invoke('dismiss_settings').catch(open);
    else previous?.();
  };
  $('settingsClose').onclick = async () => {
    await saving;
    if (root.hasAttribute('aria-invalid')) { root.focus();return; }
    if (retry) { $('retrySave').focus();return; }
    box.close();
  };
  $('settingsEntry').hidden = isMac;
  $('settingsEntry').onclick = open;
  window.showLocalSettings = open;
  window.addEventListener('keydown', e => {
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
