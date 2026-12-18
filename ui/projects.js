'use strict';
const projectPane = (() => {
  const $ = (id) => document.getElementById('project-' + id);
  const t = (k) => projectMessages[k]?.[zh() ? 0 : 1] ?? k;
  const rpc = (op, data = {}) => invoke('project_action', { op, data });
  let started = false;
  let rows = [],
    selected = 0,
    busy = false,
    details = null;
  const active = () => rows[selected];
  function make(tag, text, cls) {
    const e = document.createElement(tag);
    if (text != null) e.textContent = text;
    if (cls) e.className = cls;
    return e;
  }
  function btn(key, fn, cls) {
    const e = make('button', key ? t(key) : '', cls || 'plain');
    e.type = 'button';
    e.onclick = fn;
    e.dataset.key = key;
    return e;
  }
  function notify(key, bad = false, count = '') {
    $('notice').dataset.count = count;
    $('notice').dataset.message = key;
    $('notice').textContent = t(key).replace('{count}', count);
    $('notice').className = bad ? 'error' : '';
  }
  function ask(title, text) {
    const modal = $('modal');
    $('question').textContent = t(title);
    $('form').replaceChildren(make('p', t(text)));
    return new Promise((resolve) => {
      const finish = (yes) => { modal.close(); resolve(yes); };
      const cancel = btn('cancel', () => finish(false));
      $('choices').replaceChildren(cancel, btn('ok', () => finish(true), 'primary'));
      modal.oncancel = () => resolve(false);
      modal.showModal();
      cancel.focus();
    });
  }
  async function task(fn) {
    if (busy) return;
    busy = true;
    notify('working');
    $('view').inert = true;
    $('nav').inert = true;
    toolbar();
    try {
      const msg = await fn();
      notify(typeof msg === 'string' ? msg : '');
    } catch (e) {
      notify(Object.hasOwn(projectMessages, e) ? e : 'failed', true);
    } finally {
      busy = false;
      $('view').inert = false;
      $('nav').inert = false;
      render();
    }
  }
  function update(list) {
    if (!list) return;
    rows = list;
    selected = Math.min(selected, Math.max(0, rows.length - 1));
  }
  async function refresh() {
    const prev = active();
    update(await rpc('list'));
    const index = rows.findIndex(r => r.path === prev?.path && r.wsl === prev.wsl);
    if(index >= 0) selected = index;
  }
  function reload() {
    return task(async () => {
      details = null;
      await refresh();
    });
  }
  function change(i) {
    selected = i;
    details = null;
    notify('');
    render();
    $('view').scrollTop = 0;
    $('nav')
      .children.namedItem('project-item' + i)
      ?.focus();
  }
  function nav() {
    const n = $('nav');
    n.replaceChildren();
    rows.forEach((r, i) => {
      if (
        ![r.name, r.path, r.branch]
          .join(' ')
          .toLowerCase()
          .includes($('search').value.toLowerCase())
      )
        return;
      const b = btn('', () => change(i), 'projectItem');
      b.id = 'project-item' + i;
      b.setAttribute('aria-current', String(i === selected));
      b.title = r.name;
      const icon = document.createElementNS('http://www.w3.org/2000/svg', 'svg');
      icon.setAttribute('viewBox', '0 0 24 24');
      icon.setAttribute('aria-hidden', 'true');
      const path = document.createElementNS(icon.namespaceURI, 'path');
      path.setAttribute('d', 'M2 19V6Q2 4 4 4H9L12 7H20Q22 7 22 9V18Q22 20 20 20H3ZM7 12H17M7 16H13');
      icon.append(path);
      const text = make('span');
      text.append(make('b', r.name), make('small', subtitle(r)));
      b.append(icon, text);
      n.append(b);
    });
    if (!n.children.length) n.append(make('p', t(rows.length ? 'nothing' : 'none'), 'meta'));
  }
  function toolbar() {
    const bar = $('bar');
    bar.replaceChildren(btn('list', reload), ...tools(), btn('add', add, 'primary'));
    for (const el of bar.children) el.disabled = busy;
  }
  async function add() {
    task(async () => {
      const list = await rpc('add');
      if (list) {
        update(list);
        $('search').value = '';
        change(Math.max(0, rows.length - 1));
      }
    });
  }
  const send = (op) => rpc(op, { id: selected, path: active().path, wsl: active().wsl });
  const simple = (key) => btn(key, () => task(() => send(key)));
  function section(title, ...items) {
    const box = make('div', null, 'group');
    box.append(...items);
    if (title) $('view').append(make('h2', t(title)));
    $('view').append(box);
  }
  function row(a, b, cls) {
    const e = make('div', null, 'row');
    e.append(make('span', a, b != null ? 'dim' : ''));
    if (b != null) e.append(make('span', b, cls));
    return e;
  }
  function actions(...buttons) {
    const div = make('div', null, 'actions');
    div.append(...buttons);
    $('view').append(div);
  }
  function render() {
    $('title').textContent = t('title');
    $('notice').textContent = t($('notice').dataset.message || '').replace('{count}', $('notice').dataset.count || '');
    $('search').placeholder = t('search');
    $('search').setAttribute('aria-label', t('search'));
    $('listTitle').textContent = t('library') + '   ·   ' + rows.length;
    nav();
    toolbar();
    const r = active(),
      v = $('view');
    v.replaceChildren(
      make('h2', r ? r.name : t('subtitle'), 'projectName'),
      make('p', r ? r.path : t('empty'), 'dim'),
    );
    detail(r);
    if (r)
      actions(
        btn(
          'forget',
          async () => {
            if (await ask('forget', 'forgetAsk'))
              task(async () => {
                await send('forget');
                details = null;
                await refresh();
              });
          },
          'danger',
        ),
      );
  }
  $('search').oninput = nav;
  const subtitle = (r) =>
    r.error
      ? t(r.error)
      : (r.wsl ? 'WSL' : 'Git') +
        '  ·  ' +
        r.branch.split('...')[0] +
        '  ·  ' +
        (r.count || t('clean'));
  const tools = () => navigator.userAgent.includes('Windows') ? [btn('wsl', importWsl)] : [];

  function importWsl() {
    const modal = $('modal');
    const field = make('input');
    field.id = 'project-wslRoot';
    field.placeholder = '/home/alex/code';
    field.spellcheck = false;
    field.autocomplete = 'off';
    field.value = localStorage.getItem('project.wslRoot') || '/root/workspace';
    const label = make('label', t('wslFolder'));
    label.htmlFor = field.id;
    const hint = make('p', t('wslHint'), 'wslHint');
    hint.id = 'project-wslHint';
    const status = make('p');
    status.id = 'project-wslStatus';
    status.setAttribute('role', 'status');
    field.setAttribute('aria-describedby', hint.id + ' ' + status.id);
    const cancel = btn('cancel', () => modal.close());
    const submit = btn('wslImport', scan, 'primary');
    field.oninput = () => {
      status.textContent = '';
      field.removeAttribute('aria-invalid');
      submit.disabled = !field.value.trim();
    };
    field.onkeydown = (e) => {
      if (e.key === 'Enter' && !e.isComposing) {
        e.preventDefault();
        submit.click();
      }
    };
    $('question').textContent = t('wsl');
    $('form').replaceChildren(make('p', t('wslAsk')), label, field, hint, status);
    $('choices').replaceChildren(cancel, submit);
    modal.oncancel = (event) => { if (busy) event.preventDefault(); };
    modal.showModal();
    field.focus();
    field.select();

    async function scan() {
      if (busy || !field.value.trim()) return;
      busy = field.readOnly = cancel.disabled = submit.disabled = true;
      status.className = '';
      status.textContent = t('wslScanning');
      try {
        const result = await rpc('wsl', {root: field.value});
        try { localStorage.setItem('project.wslRoot', result.root); } catch {}
        update(result.rows);
        details = null;
        if (result.added) {
          $('search').value = '';
          selected = rows.length - result.added;
        }
        notify(result.added ? 'wslAdded' : result.matched ? 'wslKnown' : 'wslEmpty', false, result.added);
        modal.close();
      } catch (e) {
        status.className = 'error';
        status.textContent = t(Object.hasOwn(projectMessages, e) ? e : 'failed');
        field.setAttribute('aria-invalid', 'true');
      } finally {
        busy = field.readOnly = cancel.disabled = submit.disabled = false;
        if (modal.open) field.focus();
        else {
          render();
          $('bar').querySelector('[data-key="wsl"]')?.focus();
        }
      }
    }
  }
  function detail(r) {
    if (!r) return;
    if (r.error) {
      $('view').append(make('p', t(r.error), 'meta danger'));
      return;
    }
    actions(
      simple('open'),
      simple('terminal'),
      simple('editor'),
      btn(r.wsl ? 'ubuntuTarget' : 'localTarget', () => openProjectEnvironment(r.wsl)),
      ...(r.slug
        ? [
            simple('repo'),
            btn(
              'cloud',
              () =>
                task(async () => {
                  details = await send('cloud');
                }),
              'primary',
            ),
          ]
        : []),
    );
    section(
      '',
      row(t('branch'), r.branch, 'accent'),
      row(t('stack'), r.stack || '—'),
      ...(details
        ? [row(t('cloudTitle'), t(details.status || 'none') + '  ·  ' + (details.version || '—'))]
        : []),
    );
    section(
      t('changes') + '  ·  ' + r.count,
      ...(r.count ? r.changes.map((x) => row(x)) : [row(t('clean'))]),
    );
    section('log', ...(r.log.length ? r.log : [t('none')]).map((x) => row(x)));
  }

  return {
    show() {
      render();
      if (!started) {
        started = true;
        reload();
      }
    },
    reload,
    search() { $('search').focus(); $('search').select(); },
  };
})();
