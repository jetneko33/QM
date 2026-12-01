/* QuoteMap front-end. Talks to the Rust server at /api/*. */
(() => {
  'use strict';

  // ------------------------------------------------------------------ helpers
  const $ = (s, r = document) => r.querySelector(s);
  const $$ = (s, r = document) => Array.from(r.querySelectorAll(s));
  const reduced = () => window.matchMedia('(prefers-reduced-motion: reduce)').matches;
  const isMobile = () => window.matchMedia('(max-width: 959px)').matches;
  const esc = (s) => String(s).replace(/[&<>"']/g, (c) => ({ '&': '&amp;', '<': '&lt;', '>': '&gt;', '"': '&quot;', "'": '&#39;' }[c]));
  const peso = (n) => (n < 0 ? '-' : '') + '₱' + Math.round(Math.abs(n)).toLocaleString('en-PH');
  const fmt = (n) => Number(n).toLocaleString('en-PH', { maximumFractionDigits: 2 });
  const clamp = (v, lo, hi) => Math.min(hi, Math.max(lo, v));
  const letter = (i) => (i >= 0 && i < 26 ? String.fromCharCode(65 + i) : '?');
  const round6 = (v) => Math.round(v * 1e6) / 1e6;
  const parseNum = (s) => {
    const t = String(s).trim().replace(/,/g, '');
    return t === '' ? NaN : Number(t);
  };
  const debounce = (fn, ms) => {
    let t;
    const d = (...a) => { clearTimeout(t); t = setTimeout(() => fn(...a), ms); };
    d.now = (...a) => { clearTimeout(t); fn(...a); };
    return d;
  };

  const GROUPS = { cement: 'Cement', steel: 'Steel', masonry: 'Masonry', aggregates: 'Sand and gravel', timber: 'Timber', fasteners: 'Fasteners' };
  const PRIORITY_HELP = {
    cost: 'Cheapest total, hauling included.',
    balanced: 'Low total, with a small penalty for distance and extra stops.',
    nearest: 'Shortest trip first, even when it costs more.',
  };
  const RADII = [5, 10, 20, 40];
  const PRIORITIES = ['cost', 'balanced', 'nearest'];
  const DELIVERIES = ['deliver', 'pickup', 'either'];
  const KEY = 'quotemap.v1';

  // ------------------------------------------------------------------ state
  const state = {
    catalog: [], qty: {}, on: {},
    site: null, radius: 10,
    pro: true, split: true, priority: 'cost', delivery: 'either',
    assume: { road_factor: 1.35, own_cost_per_km: 15, own_capacity_kg: 1500 },
    browse: true, rings: true,
    near: [], nearTotal: 0, nearState: 'idle', nearError: '',
    quote: null, quoteState: 'idle', quoteError: '', selId: null,
    open: new Set(), seenOptions: new Set(),
    step: 'site',
    revealed: false, headingInView: false, totalShown: 0,
  };
  state.step = ''; // the first scroll measurement announces step 1

  function save() {
    try {
      localStorage.setItem(KEY, JSON.stringify({
        site: state.site, radius: state.radius, qty: state.qty, on: state.on,
        pro: state.pro, split: state.split, priority: state.priority, delivery: state.delivery, assume: state.assume,
      }));
    } catch (_) { /* storage can be unavailable */ }
  }

  function load() {
    let d = null;
    try { d = JSON.parse(localStorage.getItem(KEY) || 'null'); } catch (_) { return; }
    if (!d || typeof d !== 'object') return;
    const num = (v, lo, hi) => typeof v === 'number' && Number.isFinite(v) && v >= lo && v <= hi;
    if (d.site && num(d.site.lat, -90, 90) && num(d.site.lng, -180, 180)) state.site = { lat: d.site.lat, lng: d.site.lng };
    if (RADII.includes(d.radius)) state.radius = d.radius;
    if (typeof d.pro === 'boolean') state.pro = d.pro;
    if (typeof d.split === 'boolean') state.split = d.split;
    if (PRIORITIES.includes(d.priority)) state.priority = d.priority;
    if (DELIVERIES.includes(d.delivery)) state.delivery = d.delivery;
    if (d.qty && typeof d.qty === 'object') for (const [k, v] of Object.entries(d.qty)) if (num(v, 0.01, 1e6)) state.qty[k] = v;
    if (d.on && typeof d.on === 'object') for (const [k, v] of Object.entries(d.on)) if (typeof v === 'boolean') state.on[k] = v;
    if (d.assume && typeof d.assume === 'object') {
      if (num(d.assume.road_factor, 1, 2.5)) state.assume.road_factor = d.assume.road_factor;
      if (num(d.assume.own_cost_per_km, 0, 200)) state.assume.own_cost_per_km = d.assume.own_cost_per_km;
      if (num(d.assume.own_capacity_kg, 100, 20000)) state.assume.own_capacity_kg = d.assume.own_capacity_kg;
    }
  }

  // ------------------------------------------------------------------ api
  async function api(path, opts) {
    let res;
    try { res = await fetch(path, opts); }
    catch (e) { if (e.name === 'AbortError') throw e; throw new Error('Could not reach the QuoteMap server. Check that it is still running.'); }
    let body = null;
    try { body = await res.json(); } catch (_) { /* non-JSON body */ }
    if (!res.ok) throw new Error((body && body.error) || `The server returned an error (${res.status}).`);
    return body;
  }

  // ------------------------------------------------------------------ reusable controls
  function initSeg(el, get, set) {
    const btns = $$('[role="radio"]', el);
    const sync = () => {
      const v = String(get());
      let idx = 0;
      btns.forEach((b, i) => {
        const on = b.dataset.value === v;
        b.setAttribute('aria-checked', String(on));
        b.tabIndex = on ? 0 : -1;
        if (on) idx = i;
      });
      el.style.setProperty('--idx', idx);
    };
    el.addEventListener('click', (e) => {
      const b = e.target.closest('[role="radio"]');
      if (!b || !el.contains(b)) return;
      set(b.dataset.value);
      sync();
    });
    el.addEventListener('keydown', (e) => {
      const i = btns.indexOf(document.activeElement);
      if (i < 0) return;
      let j = i;
      if (e.key === 'ArrowRight' || e.key === 'ArrowDown') j = (i + 1) % btns.length;
      else if (e.key === 'ArrowLeft' || e.key === 'ArrowUp') j = (i - 1 + btns.length) % btns.length;
      else if (e.key === 'Home') j = 0;
      else if (e.key === 'End') j = btns.length - 1;
      else return;
      e.preventDefault();
      btns[j].focus();
      btns[j].click();
    });
    sync();
    return sync;
  }

  function initSwitch(el, get, set) {
    const sync = () => el.setAttribute('aria-checked', String(!!get()));
    el.addEventListener('click', () => { set(!get()); sync(); });
    sync();
    return sync;
  }

  // Accordions: one delegated handler for static and rendered ones.
  document.addEventListener('click', (e) => {
    const head = e.target.closest('.acc-head');
    if (!head) return;
    const acc = head.closest('.acc');
    const open = !acc.classList.contains('open');
    acc.classList.toggle('open', open);
    head.setAttribute('aria-expanded', String(open));
    const key = acc.dataset.key;
    if (key) { if (open) state.open.add(key); else state.open.delete(key); }
  });

  function accHTML({ key, id, head, body, extraClass = '' }) {
    const open = state.open.has(key);
    return `<div class="acc ${extraClass}${open ? ' open' : ''}" data-key="${esc(key)}"${extraClass.includes('store') ? ` data-store="${esc(id)}"` : ''}>
      <button type="button" class="acc-head" aria-expanded="${open}" aria-controls="b-${esc(id)}">${head}<span class="chev" aria-hidden="true"></span></button>
      <div class="acc-body" id="b-${esc(id)}" role="region"><div class="acc-inner">${body}</div></div>
    </div>`;
  }

  // ------------------------------------------------------------------ count-up
  let countRaf = 0;
  function runCount(el, from, to) {
    cancelAnimationFrame(countRaf);
    state.totalShown = to;
    if (!el) return;
    if (reduced() || from === to) { el.textContent = peso(to); return; }
    const t0 = performance.now();
    const dur = 750;
    const tick = (now) => {
      const k = clamp((now - t0) / dur, 0, 1);
      const e = 1 - Math.pow(1 - k, 3);
      el.textContent = peso(from + (to - from) * e);
      if (k < 1) countRaf = requestAnimationFrame(tick); else el.textContent = peso(to);
    };
    countRaf = requestAnimationFrame(tick);
  }

  // ------------------------------------------------------------------ map
  const map = L.map('map', { zoomControl: false, zoomSnap: 0.5, minZoom: 4, maxZoom: 18 });
  map.setView([14.5995, 120.9842], 12);
  L.control.zoom({ position: 'bottomleft' }).addTo(map);
  map.attributionControl.setPrefix(false);
  L.tileLayer('https://tile.openstreetmap.org/{z}/{x}/{y}.png', {
    maxZoom: 19,
    attribution: '&copy; <a href="https://www.openstreetmap.org/copyright" target="_blank" rel="noopener">OpenStreetMap</a> contributors',
  }).addTo(map);

  const dotRenderer = L.canvas({ padding: 0.4 });
  const browseGroup = L.layerGroup().addTo(map);
  const nearGroup = L.layerGroup().addTo(map);
  const routeGroup = L.layerGroup().addTo(map);
  const ringGroup = L.layerGroup();
  let siteMarker = null;
  let ringOuter = null;
  let ringInner = null;
  let ringRadius = 0;
  const nearMarkers = new Map();

  const SITE_SVG = `<svg width="40" height="52" viewBox="0 0 40 52" aria-hidden="true">
    <ellipse cx="12" cy="50" rx="8" ry="2.6" fill="#15302E" opacity=".25"/>
    <rect x="10" y="3" width="4" height="47" rx="1" fill="#15302E" stroke="#F3F4F0" stroke-width="1.5"/>
    <path d="M14 5 L36 14 L14 23 Z" fill="#FF3E86" stroke="#15302E" stroke-width="2.2" stroke-linejoin="round"/></svg>`;
  const siteIcon = (drop) => L.divIcon({
    className: '', iconSize: [40, 52], iconAnchor: [12, 50],
    html: `<div class="site-pin${drop ? ' drop' : ''}"><span class="ping"></span>${SITE_SVG}</div>`,
  });

  function placeSiteMarker() {
    const ll = [state.site.lat, state.site.lng];
    if (siteMarker) { siteMarker.setLatLng(ll); return; }
    siteMarker = L.marker(ll, { icon: siteIcon(true), draggable: true, keyboard: false, zIndexOffset: 1000, title: 'Your site. Drag to move.' }).addTo(map);
    siteMarker.on('drag', () => {
      const p = siteMarker.getLatLng();
      if (ringOuter) { ringOuter.setLatLng(p); ringInner.setLatLng(p); }
    });
    siteMarker.on('dragend', () => setSite(siteMarker.getLatLng(), { pan: false, fromMarker: true }));
  }

  function ensureRings() {
    if (ringOuter || !state.site) return;
    const c = [state.site.lat, state.site.lng];
    ringOuter = L.circle(c, { radius: ringRadius, className: 'ring', interactive: false });
    ringInner = L.circle(c, { radius: ringRadius / 2, className: 'ring inner', interactive: false });
    ringGroup.addLayer(ringOuter).addLayer(ringInner);
  }

  let ringRaf = 0;
  function updateRings() {
    if (!state.site) return;
    ensureRings();
    const c = [state.site.lat, state.site.lng];
    ringOuter.setLatLng(c);
    ringInner.setLatLng(c);
    const to = state.radius * 1000;
    const from = ringRadius || to * 0.4;
    cancelAnimationFrame(ringRaf);
    const apply = (r) => { ringRadius = r; ringOuter.setRadius(r); ringInner.setRadius(r / 2); };
    if (reduced()) apply(to);
    else {
      const t0 = performance.now();
      const tick = (now) => {
        const k = clamp((now - t0) / 450, 0, 1);
        apply(from + (to - from) * (1 - Math.pow(1 - k, 3)));
        if (k < 1) ringRaf = requestAnimationFrame(tick);
      };
      ringRaf = requestAnimationFrame(tick);
    }
    if (state.rings && !map.hasLayer(ringGroup)) map.addLayer(ringGroup);
  }

  function popupEl(s, withButton) {
    const d = document.createElement('div');
    d.className = 'pop';
    const h = document.createElement('strong'); h.textContent = s.name;
    const k = document.createElement('span'); k.textContent = s.kind_label;
    const t = document.createElement('span');
    t.textContent = (s.road_km != null ? `${s.road_km} km by road. ` : '') + (s.delivers ? 'Delivers.' : 'Pick-up only.');
    d.append(h, k, t);
    if (withButton) {
      const b = document.createElement('button');
      b.type = 'button'; b.className = 'btn small ghost'; b.textContent = 'See listed prices';
      b.addEventListener('click', () => focusStore(s.id));
      d.append(b);
    }
    return d;
  }

  function note(text) {
    const el = $('#map-note');
    el.textContent = text || '';
    el.hidden = !text;
  }

  // ---- browse layer (free browsing of every store in view)
  let viewCtl = null;
  let viewSeq = 0;
  let browseStores = [];

  // Stores that already have a lettered tag are not drawn a second time as a dot.
  function renderBrowse() {
    browseGroup.clearLayers();
    if (!state.browse) return;
    for (const s of browseStores) {
      if (nearMarkers.has(s.id)) continue;
      const m = L.circleMarker([s.lat, s.lng], { renderer: dotRenderer, radius: 5, color: '#15302E', weight: 2, fillColor: '#F3F4F0', fillOpacity: 1 });
      m.on('click', () => L.popup({ offset: [0, -2] }).setLatLng([s.lat, s.lng]).setContent(popupEl(s, false)).openOn(map));
      browseGroup.addLayer(m);
    }
  }

  const loadView = debounce(async () => {
    if (!state.browse) return;
    if (map.getZoom() < 11) { browseStores = []; browseGroup.clearLayers(); note('Zoom in to browse all stores.'); return; }
    const b = map.getBounds();
    const qs = new URLSearchParams({ south: b.getSouth(), west: b.getWest(), north: b.getNorth(), east: b.getEast() });
    const seq = ++viewSeq;
    if (viewCtl) viewCtl.abort();
    viewCtl = new AbortController();
    try {
      const d = await api('/api/stores?' + qs, { signal: viewCtl.signal });
      if (seq !== viewSeq || !state.browse) return;
      browseStores = d.stores;
      renderBrowse();
      note(d.truncated ? 'Showing the first 600 stores in view. Zoom in to see the rest.' : '');
    } catch (e) {
      if (e.name === 'AbortError' || seq !== viewSeq) return;
      browseStores = [];
      browseGroup.clearLayers();
      note(e.message);
    }
  }, 250);
  map.on('moveend', loadView);

  function setBrowse(on) {
    state.browse = on;
    if (on) { map.addLayer(browseGroup); loadView.now(); }
    else { viewSeq++; if (viewCtl) viewCtl.abort(); map.removeLayer(browseGroup); browseGroup.clearLayers(); browseStores = []; note(''); }
  }

  function setRings(on) {
    state.rings = on;
    if (!ringOuter) return;
    if (on) map.addLayer(ringGroup); else map.removeLayer(ringGroup);
  }

  // ---- nearby store tags
  function drawNear() {
    nearGroup.clearLayers();
    nearMarkers.clear();
    state.near.forEach((s, i) => {
      const icon = L.divIcon({ className: '', iconSize: [28, 28], iconAnchor: [14, 14], html: `<div class="tag-m" data-id="${esc(s.id)}">${letter(i)}</div>` });
      const m = L.marker([s.lat, s.lng], { icon, title: s.name, keyboard: false, zIndexOffset: 500 });
      const info = { id: s.id, name: s.name, kind_label: s.kind_label, delivers: s.delivery.delivers, road_km: s.road_km };
      m.on('click', () => L.popup({ offset: [0, -10] }).setLatLng([s.lat, s.lng]).setContent(popupEl(info, true)).openOn(map));
      nearGroup.addLayer(m);
      nearMarkers.set(s.id, m);
    });
    renderBrowse();
    styleNear();
  }

  function usedStoreIds() {
    const o = currentOption();
    return o ? new Set(o.stops.map((s) => s.store_id)) : new Set();
  }

  function styleNear() {
    const quoting = state.step === 'quote' && !!currentOption();
    const used = usedStoreIds();
    nearMarkers.forEach((m, id) => {
      const el = m.getElement();
      const tag = el && el.querySelector('.tag-m');
      if (!tag) return;
      tag.classList.toggle('used', quoting && used.has(id));
      tag.classList.toggle('dim', quoting && !used.has(id));
    });
    $$('.tag-s[data-sid]').forEach((t) => t.classList.toggle('used', quoting && used.has(t.dataset.sid)));
  }

  // ---- routes from the site to the stores in the chosen option
  let routeKey = '';
  function clearRoutes() { routeGroup.clearLayers(); routeKey = ''; }

  function showRoutes() {
    const o = currentOption();
    if (state.step !== 'quote' || !o || !state.site) { clearRoutes(); styleNear(); return; }
    const key = o.id + '|' + state.site.lat + ',' + state.site.lng;
    const same = key === routeKey;
    if (!same) {
      routeGroup.clearLayers();
      const from = [state.site.lat, state.site.lng];
      const pts = [from];
      for (const s of o.stops) {
        const to = [s.lat, s.lng];
        pts.push(to);
        for (const cls of ['casing', 'line']) {
          const weight = cls === 'casing' ? 7 : 3.5;
          const line = L.polyline([from, to], { className: `route ${cls}`, weight, interactive: false, opacity: 1 });
          routeGroup.addLayer(line);
          const p = line.getElement();
          if (p) p.setAttribute('pathLength', '1');
        }
      }
      routeKey = key;
      // Keep routes clear of the layer switches (top) and the attribution (bottom).
      const mob = isMobile();
      map.fitBounds(L.latLngBounds(pts), {
        paddingTopLeft: mob ? [30, 74] : [70, 80], paddingBottomRight: mob ? [30, 40] : [70, 60],
        maxZoom: 14, animate: !reduced(),
      });
    }
    styleNear();
  }

  // ------------------------------------------------------------------ site
  function setSite(pt, { pan = true, fromMarker = false } = {}) {
    const ll = L.latLng(pt.lat, pt.lng).wrap();
    if (!Number.isFinite(ll.lat) || Math.abs(ll.lat) > 90) return;
    state.site = { lat: round6(ll.lat), lng: round6(ll.lng) };
    state.selId = null;
    if (!fromMarker) placeSiteMarker();
    updateRings();
    syncCoordInputs();
    coordMsg('');
    $('#map-hint').classList.add('gone');
    if (pan) {
      const z = Math.max(map.getZoom(), 13);
      if (reduced()) map.setView(ll, z, { animate: false }); else map.flyTo(ll, z, { duration: 0.9 });
    }
    save();
    refreshNear();
    scheduleQuote();
  }

  function coordMsg(text) {
    const el = $('#coord-msg');
    el.textContent = text || '';
    el.hidden = !text;
  }

  function syncCoordInputs() {
    if (!state.site) return;
    $('#in-lat').value = state.site.lat.toFixed(5);
    $('#in-lng').value = state.site.lng.toFixed(5);
  }

  function setPinFromInputs() {
    const lat = parseNum($('#in-lat').value);
    const lng = parseNum($('#in-lng').value);
    if (!Number.isFinite(lat) || lat < -90 || lat > 90) { coordMsg('Latitude must be a number between -90 and 90. Example: 14.5995'); $('#in-lat').focus(); return; }
    if (!Number.isFinite(lng) || lng < -180 || lng > 180) { coordMsg('Longitude must be a number between -180 and 180. Example: 120.9842'); $('#in-lng').focus(); return; }
    setSite({ lat, lng }, { pan: true });
  }

  function locate() {
    if (!navigator.geolocation) { coordMsg('This browser cannot share your location. Click the map or enter coordinates.'); return; }
    coordMsg('Finding your location…');
    navigator.geolocation.getCurrentPosition(
      (pos) => { coordMsg(''); setSite({ lat: pos.coords.latitude, lng: pos.coords.longitude }, { pan: true }); },
      () => coordMsg('Location is blocked or unavailable. Click the map or enter coordinates instead.'),
      { timeout: 9000, maximumAge: 60000 }
    );
  }

  // ------------------------------------------------------------------ nearby stores
  let nearCtl = null;
  let nearSeq = 0;
  async function refreshNear() {
    if (!state.site) { state.nearState = 'idle'; state.near = []; renderStores(); drawNear(); updateHints(); return; }
    const seq = ++nearSeq;
    if (nearCtl) nearCtl.abort();
    nearCtl = new AbortController();
    state.nearState = 'loading';
    renderStores();
    const qs = new URLSearchParams({ lat: state.site.lat, lng: state.site.lng, radius_km: state.radius, limit: 12, road_factor: state.assume.road_factor });
    try {
      const d = await api('/api/stores/near?' + qs, { signal: nearCtl.signal });
      if (seq !== nearSeq) return;
      state.near = d.stores; state.nearTotal = d.total_in_radius; state.nearState = 'ready';
    } catch (e) {
      if (e.name === 'AbortError' || seq !== nearSeq) return;
      state.nearState = 'error'; state.nearError = e.message; state.near = [];
    }
    renderStores(); drawNear(); updateHints();
  }

  function terms(p) {
    if (!p.delivers) return 'Pick-up only.';
    const bits = [`Delivers up to ${fmt(p.max_km)} km.`];
    if (p.surcharge > 0) bits.push(`Adds ${Math.round(p.surcharge * 100)}% to the hauling fee.`);
    if (p.free_min) bits.push(`Free delivery on orders from ${peso(p.free_min)} within ${fmt(p.free_within_km)} km and up to ${fmt(p.free_max_kg)} kg.`);
    return bits.join(' ');
  }

  function nearestMin() {
    const min = {};
    for (const s of state.near) for (const [id, price] of Object.entries(s.prices)) {
      const m = min[id] || (min[id] = { price, count: 0 });
      m.count++;
      if (price < m.price) m.price = price;
    }
    return min;
  }

  function renderStores() {
    const el = $('#stores-body');
    if (!state.site) {
      el.innerHTML = `<div class="empty"><p><strong>No site yet.</strong></p><p>Pin your site on the map and the nearest stores appear here, nearest first.</p>
        <button type="button" class="btn ghost small" data-sample="14.6760,121.0437">Try Quezon City</button></div>`;
      return;
    }
    if (state.nearState === 'loading' && !state.near.length) { el.innerHTML = '<p class="summary">Finding stores…</p>'; return; }
    if (state.nearState === 'error') {
      el.innerHTML = `<div class="empty"><p><strong>Could not load stores.</strong></p><p>${esc(state.nearError)}</p><button type="button" class="btn ghost small" data-retry="near">Try again</button></div>`;
      return;
    }
    if (!state.near.length) {
      const next = RADII.find((r) => r > state.radius);
      el.innerHTML = `<div class="empty"><p><strong>No sample stores within ${state.radius} km.</strong></p>
        <p>The placeholder stores are generated everywhere, but they are sparse in open country.</p>
        ${next ? `<button type="button" class="btn ghost small" data-radius="${next}">Search ${next} km</button>` : '<p>Move the pin closer to a town.</p>'}</div>`;
      return;
    }
    const min = nearestMin();
    const head = `<p class="summary">${state.near.length === state.nearTotal
      ? `${state.nearTotal} sample ${state.nearTotal === 1 ? 'store' : 'stores'} within ${state.radius} km, nearest first.`
      : `The ${state.near.length} nearest of ${state.nearTotal} sample stores within ${state.radius} km.`}</p>`;
    const accs = state.near.map((s, i) => {
      const rows = state.catalog.filter((m) => s.prices[m.id] != null).map((m) => {
        const low = min[m.id] && min[m.id].count > 1 && s.prices[m.id] === min[m.id].price;
        return `<tr><th scope="row">${esc(m.name)} <span class="sp">${esc(m.spec)}</span></th>
          <td>${low ? '<span class="low" aria-hidden="true"></span><span class="vh">Lowest nearby. </span>' : ''}${peso(s.prices[m.id])} per ${esc(m.unit)}</td></tr>`;
      }).join('');
      return accHTML({
        key: 'store:' + s.id, id: s.id, extraClass: 'store',
        head: `<span class="tag-s" data-sid="${esc(s.id)}">${letter(i)}</span>
          <span class="acc-title"><span class="s-name">${esc(s.name)}</span><span class="s-meta">${esc(s.kind_label)}, ${fmt(s.road_km)} km by road</span></span>
          <span class="s-chip${s.delivery.delivers ? ' yes' : ''}">${s.delivery.delivers ? 'Delivers' : 'Pick-up only'}</span>`,
        body: `<p class="terms">${esc(terms(s.delivery))}</p>
          <table class="prices"><tbody>${rows}</tbody></table>`,
      });
    }).join('');
    el.innerHTML = head + accs;
    styleNear();
  }

  function focusStore(id) {
    map.closePopup();
    state.open.add('store:' + id);
    renderStores();
    const target = $(`[data-store="${CSS.escape(id)}"]`);
    if (target) target.scrollIntoView({ behavior: reduced() ? 'auto' : 'smooth', block: 'center' });
  }

  // ------------------------------------------------------------------ materials
  function defaultQty(m) { return m.sample_qty > 0 ? m.sample_qty : m.step * 2; }

  function initMaterialDefaults() {
    for (const m of state.catalog) {
      if (!(m.id in state.qty)) state.qty[m.id] = defaultQty(m);
      if (!(m.id in state.on)) state.on[m.id] = m.sample_qty > 0;
    }
  }

  function renderList() {
    const el = $('#list-body');
    const groups = [];
    for (const m of state.catalog) {
      let g = groups.find((x) => x.id === m.group);
      if (!g) groups.push((g = { id: m.group, items: [] }));
      g.items.push(m);
    }
    el.innerHTML = groups.map((g) => `<div class="group"><h3>${esc(GROUPS[g.id] || g.id)}</h3>${g.items.map((m) => `
      <div class="mrow" data-id="${esc(m.id)}">
        <button type="button" class="switch" role="switch" data-act="toggle" aria-checked="false" aria-label="Include ${esc(m.name)}, ${esc(m.spec)}"><span class="knob"></span></button>
        <div><div class="m-name">${esc(m.name)}</div><div class="m-spec">${esc(m.spec)}<span class="m-hint"></span></div></div>
        <div class="stepper" role="group" aria-label="${esc(m.name)} quantity in ${esc(m.unit)}">
          <button type="button" data-act="dec" aria-label="Fewer ${esc(m.name)}">−</button>
          <input type="text" inputmode="decimal" autocomplete="off" aria-label="${esc(m.name)}, ${esc(m.unit)}" value="">
          <button type="button" data-act="inc" aria-label="More ${esc(m.name)}">+</button>
        </div>
      </div>`).join('')}</div>`).join('');
    state.catalog.forEach((m) => syncRow(m.id));
    updateHints();
  }

  function syncRow(id) {
    const row = $(`.mrow[data-id="${CSS.escape(id)}"]`);
    if (!row) return;
    const on = !!state.on[id];
    row.classList.toggle('off', !on);
    row.querySelector('.switch').setAttribute('aria-checked', String(on));
    const input = row.querySelector('input');
    if (document.activeElement !== input) input.value = fmt(state.qty[id]);
    row.querySelector('.stepper').inert = !on;
  }

  function updateHints() {
    const min = nearestMin();
    $$('.mrow').forEach((row) => {
      const h = row.querySelector('.m-hint');
      const m = min[row.dataset.id];
      h.textContent = m ? `, from ${peso(m.price)} nearby` : (state.near.length ? ', not listed nearby' : '');
    });
  }

  function listChanged() { save(); scheduleQuote(); }

  $('#list-body').addEventListener('click', (e) => {
    const btn = e.target.closest('[data-act]');
    if (!btn) return;
    const row = btn.closest('.mrow');
    const id = row.dataset.id;
    const m = state.catalog.find((x) => x.id === id);
    if (!m) return;
    const act = btn.dataset.act;
    if (act === 'toggle') state.on[id] = !state.on[id];
    else if (act === 'inc') {
      if (!state.on[id]) state.on[id] = true; else state.qty[id] = Math.round((state.qty[id] + m.step) * 100) / 100;
    } else if (act === 'dec') {
      const q = Math.round((state.qty[id] - m.step) * 100) / 100;
      if (q <= 0) state.on[id] = false; else state.qty[id] = q;
    }
    syncRow(id);
    listChanged();
  });
  $('#list-body').addEventListener('input', (e) => {
    const input = e.target.closest('input');
    if (!input) return;
    const id = input.closest('.mrow').dataset.id;
    const v = parseNum(input.value);
    if (!Number.isFinite(v) || v < 0 || v > 1e6) return;
    if (v === 0) state.on[id] = false; else { state.qty[id] = v; state.on[id] = true; }
    const row = input.closest('.mrow');
    row.classList.toggle('off', !state.on[id]);
    row.querySelector('.switch').setAttribute('aria-checked', String(!!state.on[id]));
    row.querySelector('.stepper').inert = false;
    listChanged();
  });
  $('#list-body').addEventListener('focusout', (e) => {
    const input = e.target.closest('input');
    if (input) syncRow(input.closest('.mrow').dataset.id);
  });

  $('#btn-sample-list').addEventListener('click', () => {
    for (const m of state.catalog) { state.qty[m.id] = defaultQty(m); state.on[m.id] = m.sample_qty > 0; syncRow(m.id); }
    listChanged();
  });
  $('#btn-clear-list').addEventListener('click', () => {
    for (const m of state.catalog) { state.on[m.id] = false; syncRow(m.id); }
    listChanged();
  });

  // ------------------------------------------------------------------ quotation
  let quoteCtl = null;
  let quoteSeq = 0;

  function items() {
    return state.catalog.filter((m) => state.on[m.id] && state.qty[m.id] > 0).map((m) => ({ id: m.id, qty: state.qty[m.id] }));
  }

  const scheduleQuote = debounce(() => runQuote(), 240);

  async function runQuote() {
    const list = items();
    if (!state.site || !list.length) {
      quoteSeq++; if (quoteCtl) quoteCtl.abort();
      state.quote = null; state.quoteState = 'idle';
      renderQuote(); updatePeek(); showRoutes();
      return;
    }
    const seq = ++quoteSeq;
    if (quoteCtl) quoteCtl.abort();
    quoteCtl = new AbortController();
    $('#quote-body').classList.add('stale');
    if (!state.quote) { state.quoteState = 'loading'; renderQuote(); }
    const body = {
      site: state.site, radius_km: state.radius, items: list,
      priority: state.pro ? state.priority : 'nearest',
      delivery: state.delivery,
      allow_split: state.pro && state.split,
      max_stops: 3,
      assumptions: state.assume,
    };
    try {
      const q = await api('/api/quote', { method: 'POST', headers: { 'Content-Type': 'application/json' }, body: JSON.stringify(body), signal: quoteCtl.signal });
      if (seq !== quoteSeq) return;
      state.quote = q; state.quoteState = 'ready';
    } catch (e) {
      if (e.name === 'AbortError' || seq !== quoteSeq) return;
      state.quoteState = 'error'; state.quoteError = e.message; state.quote = null;
    }
    $('#quote-body').classList.remove('stale');
    renderQuote(); updatePeek(); showRoutes();
  }

  function visibleOptions() {
    if (!state.quote) return [];
    return state.pro ? state.quote.options : state.quote.options.slice(0, 1);
  }

  function currentOption() {
    const opts = visibleOptions();
    if (!opts.length) return null;
    return opts.find((o) => o.id === state.selId) || opts[0];
  }

  function quoteText() {
    const q = state.quote; const o = currentOption();
    if (!q || !o) return '';
    const lines = [
      'QuoteMap quotation (sample stores and prices, not a supplier quotation)',
      `Site: ${state.site.lat.toFixed(5)}, ${state.site.lng.toFixed(5)}`,
      `Option ${o.rank}: ${o.stops.length} ${o.stops.length === 1 ? 'store' : 'stores'}`,
      '',
    ];
    for (const s of o.stops) {
      lines.push(`${s.store_name} (${fmt(s.road_km)} km by road)`);
      for (const l of s.lines) lines.push(`  ${l.name}, ${l.spec}: ${fmt(l.qty)} ${l.unit} x ${peso(l.unit_price)} = ${peso(l.line_total)}`);
      lines.push(`  Materials: ${peso(s.materials)}`);
      lines.push(`  ${s.fulfilment.method === 'delivery' ? 'Delivery' : 'Pick-up'}: ${peso(s.fulfilment.fee)} (${s.fulfilment.note})`);
      lines.push(`  Store total: ${peso(s.total)}`, '');
    }
    lines.push(`Materials: ${peso(o.materials_total)}`, `Getting it to site: ${peso(o.delivery_total)}`, `Landed total: ${peso(o.landed_total)}`);
    return lines.join('\n');
  }

  function renderQuote() {
    const el = $('#quote-body');
    const list = items();
    if (!state.site) {
      el.innerHTML = `<div class="empty"><p><strong>Pin your site first.</strong></p><p>The quotation compares the stores around it.</p>
        <button type="button" class="btn ghost small" data-scroll="site">Go to step 1</button></div>`;
      return;
    }
    if (!list.length) {
      el.innerHTML = `<div class="empty"><p><strong>Your list is empty.</strong></p><p>Switch on at least one material.</p>
        <button type="button" class="btn ghost small" data-sample-list="1">Load sample list</button></div>`;
      return;
    }
    if (state.quoteState === 'error') {
      el.innerHTML = `<div class="empty"><p><strong>Could not build the quotation.</strong></p><p>${esc(state.quoteError)}</p><button type="button" class="btn ghost small" data-retry="quote">Try again</button></div>`;
      return;
    }
    const q = state.quote;
    if (!q) { el.innerHTML = '<p class="summary">Calculating…</p>'; return; }
    const opts = visibleOptions();

    const extras = [];
    if (q.unavailable.length) {
      extras.push(`<p class="note"><strong>Not listed by any nearby store:</strong> ${q.unavailable.map((u) => `${esc(u.name)} (${esc(u.spec)})`).join(', ')}. ${q.unavailable.length === 1 ? 'It is' : 'They are'} left out of this quotation.</p>`);
    }
    for (const n of q.notes) extras.push(`<p class="note">${esc(n)}</p>`);

    if (!opts.length) {
      const radiusNext = RADII.find((r) => r > state.radius);
      el.innerHTML = `<div class="empty"><p><strong>No single store or group of stores can supply this list.</strong></p>
        <p>${state.delivery === 'deliver' ? 'Stores that do not deliver this far are left out. ' : ''}Try a wider radius${state.delivery === 'deliver' ? ', pick-up, or "Either"' : ''}, or remove items nobody lists.</p>
        ${radiusNext ? `<button type="button" class="btn ghost small" data-radius="${radiusNext}">Search ${radiusNext} km</button>` : ''}
        ${state.delivery === 'deliver' ? '<button type="button" class="btn ghost small" data-delivery="either">Allow pick-up</button>' : ''}</div>${extras.join('')}`;
      return;
    }

    const o = currentOption();
    state.selId = o.id;
    if (!state.seenOptions.has(o.id)) { state.seenOptions.add(o.id); o.stops.forEach((s) => state.open.add('stop:' + s.store_id)); }

    const bestSingle = visibleOptions().find((x) => x.kind === 'single');
    const saving = bestSingle && bestSingle.id !== o.id ? bestSingle.landed_total - o.landed_total : 0;

    const tabs = state.pro && opts.length > 1 ? `<div class="opts" role="tablist" aria-label="Quotation options">${opts.map((x, i) => `
      <button type="button" class="opt" role="tab" id="opt-${i}" aria-selected="${x.id === o.id}" tabindex="${x.id === o.id ? 0 : -1}" data-id="${esc(x.id)}">
        <span class="o-rank">Option ${x.rank}</span><span class="o-total">${peso(x.landed_total)}</span>
        <span class="o-sub">${x.stops.length} ${x.stops.length === 1 ? 'store' : 'stores'}, ${fmt(x.road_km_total)} km</span></button>`).join('')}</div>` : '';

    const stops = o.stops.map((s) => {
      const idx = state.near.findIndex((n) => n.id === s.store_id);
      const fl = s.fulfilment;
      const rows = s.lines.map((l) => `<tr><th scope="row">${esc(l.name)}<span class="sp">${esc(l.spec)}: ${fmt(l.qty)} ${esc(l.unit)} × ${peso(l.unit_price)}</span></th><td>${peso(l.line_total)}</td></tr>`).join('');
      return accHTML({
        key: 'stop:' + s.store_id, id: 'q' + s.store_id,
        head: `<span class="tag-s used" data-sid="${esc(s.store_id)}">${letter(idx)}</span>
          <span class="acc-title"><span class="s-name">${esc(s.store_name)}</span>
          <span class="s-meta">${s.lines.length} ${s.lines.length === 1 ? 'item' : 'items'}, ${fl.method === 'delivery' ? 'delivered' : 'you collect'}</span></span>
          <span class="stop-total">${peso(s.total)}</span>`,
        body: `<table class="lines"><tbody>${rows}
          <tr class="sum"><th scope="row">Materials</th><td>${peso(s.materials)}</td></tr>
          <tr><th scope="row">${fl.method === 'delivery' ? 'Delivery' : 'Your trips'}</th><td>${fl.fee === 0 ? 'Free' : peso(fl.fee)}</td></tr></tbody></table>
          <p class="fulfil">${esc(fl.note)} Load about ${fmt(s.weight_kg)} kg.</p>`,
      });
    }).join('');

    const a = q.assumptions;
    const floor = q.cheapest_listed_total;
    const math = `<div class="prose">
      <p><strong>Landed cost</strong> is the price of the materials plus what it costs to get them to your site.</p>
      <p>Delivery follows each store's own terms: its range, any surcharge, and free delivery above its minimum. Otherwise it uses the cheapest mix of trucks from the sample rates below. Pick-up counts round trips in your vehicle at ${peso(a.own_cost_per_km)} per km, ${fmt(a.own_capacity_kg)} kg per trip.</p>
      <p>Distance is straight-line distance times ${fmt(a.road_factor)}. It is not a routed road distance.</p>
      ${floor != null ? `<p>If every item came from its cheapest listing and hauling were free, the materials would cost <strong>${peso(floor)}</strong>. This option is ${peso(o.landed_total - floor)} above that floor.</p>` : ''}
      <table class="rates"><tbody>${a.trucks.map((t) => `<tr><th scope="row">${esc(t.name)}, up to ${fmt(t.capacity_kg)} kg</th><td>${peso(t.base)} + ${peso(t.per_km)}/km</td></tr>`).join('')}</tbody></table>
    </div>`;

    el.innerHTML = `
      <div class="q-total" id="q-total" aria-label="Landed total ${peso(o.landed_total)}">${peso(o.landed_total)}</div>
      <p class="q-sentence">${o.kind === 'single' ? 'From one store' : `Split across ${o.stops.length} stores`}: ${peso(o.materials_total)} of materials${o.delivery_total ? ` plus ${peso(o.delivery_total)} to get them to site` : ', with no hauling cost'}.</p>
      <p class="note">Built from sample store prices. This is not a supplier quotation.</p>
      ${saving > 0 ? `<p class="saving"><span class="low" aria-hidden="true"></span><span>${peso(saving)} less than the best single-store option.</span></p>` : ''}
      ${!state.pro ? '<p class="note">This is the nearest store that has everything. Canvassing in step 4 compares up to five options and can split the order across stores.</p>' : ''}
      ${tabs}
      <div class="stops">${stops}</div>
      ${extras.join('')}
      <div class="acc${state.open.has('math') ? ' open' : ''}" data-key="math">
        <button type="button" class="acc-head" aria-expanded="${state.open.has('math')}" aria-controls="b-math"><span class="acc-title">How this was calculated</span><span class="chev" aria-hidden="true"></span></button>
        <div class="acc-body" id="b-math" role="region"><div class="acc-inner">${math}</div></div>
      </div>
      <div class="q-actions"><button type="button" class="btn" id="btn-copy">Copy quotation</button><span class="copied" id="copied" role="status"></span></div>`;

    animateTotal(o.landed_total);
    styleNear();
  }

  function animateTotal(target) {
    const el = $('#q-total');
    if (!el) return;
    if (!state.revealed) {
      if (state.headingInView) { state.revealed = true; el.textContent = peso(0); runCount(el, 0, target); }
      else { el.textContent = peso(target); state.totalShown = target; }
      return;
    }
    runCount(el, state.totalShown, target);
  }

  // Option tabs, copy and other actions inside the quotation
  $('#quote-body').addEventListener('click', async (e) => {
    const tab = e.target.closest('.opt');
    if (tab) { state.selId = tab.dataset.id; renderQuote(); showRoutes(); updatePeek(); const t = $(`.opt[data-id="${CSS.escape(state.selId)}"]`); if (t) t.focus({ preventScroll: true }); return; }
    if (e.target.closest('#btn-copy')) {
      const text = quoteText();
      const out = $('#copied');
      try { await navigator.clipboard.writeText(text); out.textContent = 'Copied to the clipboard.'; }
      catch (_) {
        const ta = document.createElement('textarea');
        ta.value = text; ta.style.position = 'fixed'; ta.style.opacity = '0';
        document.body.appendChild(ta); ta.select();
        let ok = false;
        try { ok = document.execCommand('copy'); } catch (_e) { ok = false; }
        ta.remove();
        out.textContent = ok ? 'Copied to the clipboard.' : 'Your browser blocked copying. Select the quotation text and copy it yourself.';
      }
      setTimeout(() => { const o2 = $('#copied'); if (o2) o2.textContent = ''; }, 3000);
    }
  });
  $('#quote-body').addEventListener('keydown', (e) => {
    const tab = e.target.closest('.opt');
    if (!tab) return;
    const tabs = $$('.opt');
    const i = tabs.indexOf(tab);
    let j = i;
    if (e.key === 'ArrowRight') j = Math.min(tabs.length - 1, i + 1);
    else if (e.key === 'ArrowLeft') j = Math.max(0, i - 1);
    else if (e.key === 'Home') j = 0;
    else if (e.key === 'End') j = tabs.length - 1;
    else return;
    e.preventDefault();
    tabs[j].click();
  });

  // Shared empty-state and retry buttons anywhere in the panel
  document.addEventListener('click', (e) => {
    const b = e.target.closest('[data-sample],[data-retry],[data-radius],[data-delivery],[data-scroll],[data-sample-list]');
    if (!b) return;
    if (b.dataset.sample) { const [lat, lng] = b.dataset.sample.split(',').map(Number); setSite({ lat, lng }); }
    else if (b.dataset.retry === 'near') refreshNear();
    else if (b.dataset.retry === 'quote') runQuote();
    else if (b.dataset.radius) { state.radius = Number(b.dataset.radius); syncRadius(); onRadiusChanged(); }
    else if (b.dataset.delivery) { state.delivery = b.dataset.delivery; state.selId = null; syncDelivery(); save(); scheduleQuote(); }
    else if (b.dataset.scroll) goStep(b.dataset.scroll);
    else if (b.dataset.sampleList) $('#btn-sample-list').click();
  });

  // ------------------------------------------------------------------ peek
  function updatePeek() {
    const peek = $('#peek');
    const o = currentOption();
    const show = !!o && state.step !== 'quote';
    peek.classList.toggle('show', show);
    peek.setAttribute('aria-hidden', String(!show));
    peek.tabIndex = show ? 0 : -1;
    if (o) $('#peek-total').textContent = peso(o.landed_total);
  }
  $('#peek').addEventListener('click', () => goStep('quote'));

  // ------------------------------------------------------------------ steps and scroll
  const stepEls = $$('.step');
  const stepIds = stepEls.map((s) => s.dataset.step);
  const staff = $('#staff');
  const marks = $$('.mark', staff);

  function goStep(id) {
    const el = $(`#step-${id}`);
    if (!el) return;
    el.scrollIntoView({ behavior: reduced() ? 'auto' : 'smooth', block: 'start' });
    const h = el.querySelector('h2');
    if (h) { h.tabIndex = -1; h.focus({ preventScroll: true }); }
  }
  marks.forEach((m) => m.addEventListener('click', () => goStep(m.dataset.go)));

  function onStepChange(id) {
    state.step = id;
    document.body.dataset.step = id;
    marks.forEach((m) => m.classList.toggle('on', m.dataset.go === id));
    if (id === 'stores' && state.site) {
      const b = L.latLng(state.site.lat, state.site.lng).toBounds(state.radius * 2000);
      map.fitBounds(b, { padding: isMobile() ? [16, 16] : [40, 40], animate: !reduced() });
    } else if (id === 'site' && state.site && !map.getBounds().contains([state.site.lat, state.site.lng])) {
      map.panTo([state.site.lat, state.site.lng], { animate: !reduced() });
    }
    showRoutes();
    updatePeek();
  }

  let ticking = false;
  function measure() {
    ticking = false;
    const n = stepEls.length;
    const mobile = isMobile();
    const line = mobile ? $('.map-wrap').offsetHeight + staff.offsetHeight + 24 : window.innerHeight * 0.38;
    const tops = stepEls.map((s) => s.getBoundingClientRect().top);
    let active = 0;
    for (let i = 0; i < n; i++) if (tops[i] <= line) active = i;
    const atBottom = window.innerHeight + window.scrollY >= document.documentElement.scrollHeight - 2;
    if (atBottom && window.scrollY > 0) active = n - 1;
    let frac = 0;
    if (active < n - 1) frac = clamp((line - tops[active]) / Math.max(1, tops[active + 1] - tops[active]), 0, 1);
    const p = atBottom && window.scrollY > 0 ? 1 : (active + frac) / (n - 1);
    staff.style.setProperty('--p', p.toFixed(4));
    marks.forEach((m, i) => m.classList.toggle('done', i < active));
    marks.forEach((m, i) => { if (i === active) m.setAttribute('aria-current', 'step'); else m.removeAttribute('aria-current'); });
    const id = stepIds[active];
    if (id !== state.step) onStepChange(id);
  }
  const onScroll = () => { if (!ticking) { ticking = true; requestAnimationFrame(measure); } };
  window.addEventListener('scroll', onScroll, { passive: true });
  window.addEventListener('resize', () => { map.invalidateSize(); onScroll(); });

  // Reveal the total the first time the quotation heading scrolls into view.
  new IntersectionObserver((entries) => {
    for (const en of entries) {
      state.headingInView = en.isIntersecting;
      if (en.isIntersecting && !state.revealed) {
        const el = $('#q-total');
        if (el && state.quote) { state.revealed = true; el.textContent = peso(0); runCount(el, 0, state.totalShown || currentOption().landed_total); }
      }
    }
  }, { threshold: 0 }).observe($('#h-quote'));

  // ------------------------------------------------------------------ wiring
  let syncRadius = () => {};
  let syncDelivery = () => {};
  function onRadiusChanged() {
    state.selId = null;
    updateRings();
    save();
    refreshNear();
    scheduleQuote();
    if (state.step === 'stores' && state.site) onStepChange('stores');
  }

  function applyPro() {
    const extras = $('#pro-extras');
    extras.classList.toggle('open', state.pro);
    extras.inert = !state.pro;
  }

  function initControls() {
    syncRadius = initSeg($('#seg-radius'), () => state.radius, (v) => { state.radius = Number(v); onRadiusChanged(); });
    initSeg($('#seg-priority'), () => state.priority, (v) => {
      state.priority = v; state.selId = null; $('#priority-help').textContent = PRIORITY_HELP[v]; save(); scheduleQuote();
    });
    syncDelivery = initSeg($('#seg-delivery'), () => state.delivery, (v) => { state.delivery = v; state.selId = null; save(); scheduleQuote(); });
    $('#priority-help').textContent = PRIORITY_HELP[state.priority];

    initSwitch($('#sw-browse'), () => state.browse, (v) => setBrowse(v));
    initSwitch($('#sw-rings'), () => state.rings, (v) => setRings(v));
    initSwitch($('#sw-pro'), () => state.pro, (v) => { state.pro = v; state.selId = null; applyPro(); save(); scheduleQuote(); });
    initSwitch($('#sw-split'), () => state.split, (v) => { state.split = v; state.selId = null; save(); scheduleQuote(); });
    applyPro();

    $('#sample-sites').addEventListener('click', (e) => {
      const c = e.target.closest('.chip[data-lat]');
      if (c) setSite({ lat: Number(c.dataset.lat), lng: Number(c.dataset.lng) });
    });
    $('#btn-locate').addEventListener('click', locate);
    $('#btn-setpin').addEventListener('click', setPinFromInputs);
    for (const id of ['#in-lat', '#in-lng']) $(id).addEventListener('keydown', (e) => { if (e.key === 'Enter') { e.preventDefault(); setPinFromInputs(); } });

    const bindAssume = (sel, key, lo, hi) => {
      const input = $(sel);
      input.value = fmt(state.assume[key]);
      const commit = () => {
        const v = parseNum(input.value);
        if (Number.isFinite(v)) {
          state.assume[key] = clamp(v, lo, hi);
          save();
          if (key === 'road_factor') refreshNear();
          scheduleQuote();
        }
      };
      input.addEventListener('input', commit);
      input.addEventListener('blur', () => { input.value = fmt(state.assume[key]); });
    };
    bindAssume('#as-road', 'road_factor', 1, 2.5);
    bindAssume('#as-cost', 'own_cost_per_km', 0, 200);
    bindAssume('#as-cap', 'own_capacity_kg', 100, 20000);

    map.on('click', (e) => setSite(e.latlng, { pan: false }));
  }

  // ------------------------------------------------------------------ boot
  async function boot() {
    load();
    const coarse = window.matchMedia('(pointer: coarse)').matches;
    $('#map-hint-text').textContent = coarse ? 'Tap the map to pin your site' : 'Click the map to pin your site';
    try {
      const d = await api('/api/catalog');
      state.catalog = d.materials;
      initMaterialDefaults();
    } catch (e) {
      $('#list-body').innerHTML = `<div class="empty"><p><strong>Could not load the materials.</strong></p><p>${esc(e.message)}</p><button type="button" class="btn ghost small" onclick="location.reload()">Reload</button></div>`;
    }
    initControls();
    renderList();
    renderStores();
    renderQuote();
    if (state.site) {
      placeSiteMarker();
      syncCoordInputs();
      $('#map-hint').classList.add('gone');
      map.setView([state.site.lat, state.site.lng], 13, { animate: false });
      updateRings();
      refreshNear();
      scheduleQuote();
    }
    if (!state.browse) { $('#sw-browse').setAttribute('aria-checked', 'false'); map.removeLayer(browseGroup); }
    else loadView.now();
    measure();
  }
  boot();
})();
