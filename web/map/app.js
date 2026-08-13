(() => {
  const shell = document.querySelector('#map-shell');
  const canvas = document.querySelector('#paper');
  const ctx = canvas.getContext('2d', { alpha: true, desynchronized: true });
  const blot = document.querySelector('#blot');
  const toast = document.querySelector('#toast');
  const spellError = document.querySelector('#spell-error');
  const fs = document.querySelector('#fullscreen');
  const setup = document.querySelector('#setup');
  const setupForm = document.querySelector('#setup-form');
  const apiKey = document.querySelector('#api-key');
  const setupError = document.querySelector('#setup-error');
  const openHint = document.querySelector('#hint-open');
  const openLayer = document.querySelector('#open-layer');
  const footprintTrack = document.querySelector('#footprint-track');
  const buildingDetail = document.querySelector('#building-detail');
  const buildingDetailTitle = document.querySelector('#building-detail-title');
  const buildingDetailMap = document.querySelector('#building-detail-map');
  const buildingDetailShape = document.querySelector('#building-detail-shape');
  const buildingDetailClose = document.querySelector('#building-detail-close');
  const selfLocation = document.querySelector('#self-location');
  const selfAccuracy = document.querySelector('#self-accuracy');
  const selfMark = document.querySelector('#self-mark');
  const fellowLocations = document.querySelector('#fellow-locations');

  const campus = window.MARAUDER_CAMPUS;
  const BUILDING_TITLES = {
    clock: '钟楼',
    admin: '行政楼',
    two: '二号楼',
    three: '三号楼',
  };
  const BUILDINGS = Object.fromEntries(
    Object.entries(campus.named).map(([key, building]) => [
      key,
      { ...building, title: BUILDING_TITLES[key], hit: [building.points] },
    ]),
  );
  const SVG_NS = 'http://www.w3.org/2000/svg';

  const pathData = points => points.map(([x, y], index) => `${index ? 'L' : 'M'}${x} ${y}`).join('') + 'Z';
  const lineData = points => points.map(([x, y], index) => `${index ? 'L' : 'M'}${x} ${y}`).join('');
  const svgElement = (name, attributes = {}) => {
    const element = document.createElementNS(SVG_NS, name);
    Object.entries(attributes).forEach(([key, value]) => element.setAttribute(key, value));
    return element;
  };
  const centerOf = points => ({
    x: points.reduce((sum, point) => sum + point[0], 0) / points.length,
    y: points.reduce((sum, point) => sum + point[1], 0) / points.length,
  });

  function renderCampus() {
    const boundary = document.querySelector('#campus-boundary');
    const grounds = document.querySelector('#campus-grounds');
    const paths = document.querySelector('#campus-paths');
    const buildings = document.querySelector('#campus-buildings');
    const namedBuildings = document.querySelector('#campus-named-buildings');
    const labels = document.querySelector('#campus-labels');
    boundary.setAttribute('d', pathData(campus.boundary));

    campus.grounds.forEach(ground => {
      const kind = ground.tags.leisure === 'sports_centre'
        ? 'sports-centre'
        : ground.tags.leisure === 'pitch'
          ? `pitch pitch-${ground.tags.sport || 'general'}`
          : `ground ground-${ground.tags.landuse || 'general'}`;
      grounds.appendChild(svgElement('path', { d: pathData(ground.points), class: kind }));
    });

    campus.roads
      .filter(road => road.tags.highway === 'service')
      .forEach(road => paths.appendChild(svgElement('path', { d: lineData(road.points) })));

    const namedIds = new Set(Object.values(campus.named).map(building => building.id));
    campus.buildings
      .filter(building => !namedIds.has(building.id))
      .forEach(building => buildings.appendChild(svgElement('path', {
        d: pathData(building.points),
        'data-osm-id': building.id,
      })));

    Object.entries(BUILDINGS).forEach(([key, building]) => {
      const group = svgElement('g', {
        id: `building-${key}`,
        class: `building-link building-${key}`,
        'data-building': key,
      });
      group.appendChild(svgElement('path', {
        d: pathData(building.points),
        class: 'building-shape',
      }));
      if (key === 'three') {
        const points = building.points;
        [
          [points[1], points[6], points[10]],
          [points[7], points[13], points[17]],
          [points[14], points[19], points[22]],
        ].forEach(triangle => group.appendChild(svgElement('path', {
          d: pathData(triangle),
          class: 'building-detail-line roof-triangle',
        })));
      }
      namedBuildings.appendChild(group);

      const center = centerOf(building.points);
      const label = svgElement('text', {
        x: center.x,
        y: center.y + 7,
        class: 'building-label',
        'text-anchor': 'middle',
      });
      label.textContent = building.title;
      labels.appendChild(label);
    });

    const field = campus.grounds.find(ground => ground.tags.leisure === 'sports_centre');
    if (field) {
      const center = centerOf(field.points);
      const label = svgElement('text', {
        x: center.x + 42,
        y: center.y - 10,
        class: 'field-label',
        'text-anchor': 'middle',
      });
      label.textContent = '操场';
      labels.appendChild(label);
    }

    const school = svgElement('text', {
      x: 780,
      y: 592,
      class: 'school-label',
      'text-anchor': 'middle',
    });
    school.textContent = '武汉市第六中学';
    labels.appendChild(school);
  }
  renderCampus();

  const METERS_PER_DEG_LAT = 111320;
  const CAMPUS_REACH_M = 220;
  const WANDERER_KEY = 'marauder-wanderer';
  let geoWatch = 0;
  let locationHinted = false;
  let pendingLocationHint = '';
  let lastFix = null;
  let presenceTimer = 0;
  let fellowHinted = false;

  function projectWgs84(lat, lon) {
    const p = campus.projection;
    return {
      x: p.offsetX + (lon - p.minLon) * p.lonScale * p.scale,
      y: p.offsetY + (p.maxLat - lat) * p.scale,
    };
  }

  function unproject(x, y) {
    const p = campus.projection;
    return {
      lon: p.minLon + (x - p.offsetX) / (p.lonScale * p.scale),
      lat: p.maxLat - (y - p.offsetY) / p.scale,
    };
  }

  function metersToMap(meters) {
    return meters * campus.projection.scale / METERS_PER_DEG_LAT;
  }

  function distanceOutsideCampusM(lat, lon) {
    const p = campus.projection;
    const clampLon = Math.min(Math.max(lon, p.minLon), p.maxLon);
    const clampLat = Math.min(Math.max(lat, p.minLat), p.maxLat);
    const dLonM = (lon - clampLon) * p.lonScale * METERS_PER_DEG_LAT;
    const dLatM = (lat - clampLat) * METERS_PER_DEG_LAT;
    return Math.hypot(dLonM, dLatM);
  }

  function readDevHere() {
    const params = new URLSearchParams(location.search);
    const here = params.get('here');
    if (!here || !campus.projection) return null;
    const acc = Number(params.get('acc'));
    const accuracy = Number.isFinite(acc) && acc > 0 ? acc : 28;
    if (here === 'campus') {
      const p = campus.projection;
      return {
        lat: (p.minLat + p.maxLat) / 2,
        lon: (p.minLon + p.maxLon) / 2,
        accuracy,
      };
    }
    if (here === 'clock' && BUILDINGS.clock) {
      const center = centerOf(BUILDINGS.clock.points);
      return { ...unproject(center.x, center.y), accuracy };
    }
    if (here === 'off') {
      return { lat: 30.5928, lon: 114.3055, accuracy };
    }
    const parts = here.split(',').map(Number);
    if (parts.length >= 2 && parts.every(Number.isFinite)) {
      return { lat: parts[0], lon: parts[1], accuracy };
    }
    return null;
  }

  function readDevFellows() {
    const raw = new URLSearchParams(location.search).get('fellows');
    if (!raw || !campus.projection) return [];
    return raw.split(',').flatMap(token => {
      const key = token.trim();
      if (!key) return [];
      if (key === 'campus') {
        const p = campus.projection;
        return [{
          alias: 'A sketch',
          lat: (p.minLat + p.maxLat) / 2,
          lon: (p.minLon + p.maxLon) / 2,
          accuracy: 32,
        }];
      }
      if (BUILDINGS[key]) {
        const center = centerOf(BUILDINGS[key].points);
        return [{
          alias: BUILDING_TITLES[key],
          ...unproject(center.x, center.y),
          accuracy: 24,
        }];
      }
      return [];
    });
  }

  function wandererId() {
    try {
      let id = sessionStorage.getItem(WANDERER_KEY);
      if (id && /^[a-zA-Z0-9_-]{8,40}$/.test(id)) return id;
      const bytes = new Uint8Array(12);
      crypto.getRandomValues(bytes);
      id = [...bytes].map(b => b.toString(16).padStart(2, '0')).join('');
      sessionStorage.setItem(WANDERER_KEY, id);
      return id;
    } catch (_) {
      return `ink${Math.floor(Math.random() * 1e9)}`.slice(0, 16);
    }
  }

  function hideSelfLocation() {
    selfLocation.hidden = true;
  }

  function hintLocation(text) {
    if (locationHinted) return;
    locationHinted = true;
    if (state !== 'open') {
      pendingLocationHint = text;
      return;
    }
    showToast(text);
  }

  function flushLocationHint() {
    if (!pendingLocationHint || state !== 'open') return;
    const text = pendingLocationHint;
    pendingLocationHint = '';
    setTimeout(() => {
      if (state === 'open') showToast(text);
    }, 3400);
  }

  function applySelfFix(lat, lon, accuracy) {
    if (!campus.projection) return;
    if (distanceOutsideCampusM(lat, lon) > CAMPUS_REACH_M) {
      lastFix = null;
      hideSelfLocation();
      leavePresence();
      hintLocation('You stand beyond these grounds.');
      renderFellows(readDevFellows());
      return;
    }
    const firstFix = !lastFix;
    lastFix = { lat, lon, accuracy };
    const { x, y } = projectWgs84(lat, lon);
    const radius = Math.max(14, metersToMap(accuracy || 35));
    selfAccuracy.setAttribute('cx', x.toFixed(1));
    selfAccuracy.setAttribute('cy', y.toFixed(1));
    selfAccuracy.setAttribute('r', radius.toFixed(1));
    selfMark.setAttribute('transform', `translate(${x.toFixed(1)} ${y.toFixed(1)})`);
    selfLocation.hidden = false;
    if (firstFix) sharePresence();
  }

  function renderFellows(fellows) {
    fellowLocations.replaceChildren();
    fellows.forEach(fellow => {
      if (!Number.isFinite(fellow.lat) || !Number.isFinite(fellow.lon)) return;
      if (distanceOutsideCampusM(fellow.lat, fellow.lon) > CAMPUS_REACH_M) return;
      const { x, y } = projectWgs84(fellow.lat, fellow.lon);
      const group = svgElement('g', {
        class: 'fellow-mark',
        transform: `translate(${x.toFixed(1)} ${y.toFixed(1)})`,
      });
      const radius = Math.max(12, metersToMap(fellow.accuracy || 40));
      group.appendChild(svgElement('circle', {
        class: 'fellow-accuracy',
        r: radius.toFixed(1),
      }));
      group.appendChild(svgElement('ellipse', {
        class: 'fellow-print',
        cx: '-4.2',
        cy: '3.4',
        rx: '3.1',
        ry: '6.6',
        transform: 'rotate(-18 -4.2 3.4)',
      }));
      group.appendChild(svgElement('ellipse', {
        class: 'fellow-print',
        cx: '4.8',
        cy: '-3.6',
        rx: '3.1',
        ry: '6.6',
        transform: 'rotate(14 4.8 -3.6)',
      }));
      if (fellow.alias) {
        const label = svgElement('text', {
          class: 'fellow-label',
          x: '0',
          y: '20',
          'text-anchor': 'middle',
        });
        label.textContent = String(fellow.alias).slice(0, 18);
        group.appendChild(label);
      }
      fellowLocations.appendChild(group);
    });
  }

  async function sharePresence() {
    const sketched = readDevFellows();
    if (!lastFix) {
      renderFellows(sketched);
      return;
    }
    try {
      const res = await fetch('/api/map/presence', {
        method: 'POST',
        headers: { 'Content-Type': 'application/json' },
        body: JSON.stringify({
          id: wandererId(),
          lat: lastFix.lat,
          lon: lastFix.lon,
          accuracy: lastFix.accuracy,
        }),
      });
      const data = await res.json().catch(() => ({}));
      const fellows = Array.isArray(data.fellows) ? data.fellows : [];
      renderFellows(sketched.concat(fellows));
      if (fellows.length && !fellowHinted && state === 'open') {
        fellowHinted = true;
        showToast('Other footsteps join the ink.');
      }
    } catch (_) {
      renderFellows(sketched);
    }
  }

  function leavePresence() {
    const id = (() => {
      try { return sessionStorage.getItem(WANDERER_KEY); } catch (_) { return null; }
    })();
    if (!id) return;
    try {
      fetch('/api/map/presence', {
        method: 'POST',
        headers: { 'Content-Type': 'application/json' },
        keepalive: true,
        body: JSON.stringify({ id, leave: true }),
      }).catch(() => {});
    } catch (_) {}
  }

  function beginPresence() {
    clearInterval(presenceTimer);
    sharePresence();
    presenceTimer = setInterval(() => {
      if (state === 'opening' || state === 'open') sharePresence();
    }, 4000);
  }

  function stopPresence() {
    clearInterval(presenceTimer);
    presenceTimer = 0;
    leavePresence();
    fellowLocations.replaceChildren();
    lastFix = null;
    fellowHinted = false;
  }

  function beginSelfLocation() {
    hideSelfLocation();
    locationHinted = false;
    pendingLocationHint = '';
    lastFix = null;
    const mock = readDevHere();
    if (mock) {
      applySelfFix(mock.lat, mock.lon, mock.accuracy);
      beginPresence();
      return;
    }
    beginPresence();
    if (!campus.projection) {
      hintLocation('The parchment has forgotten how these grounds were drawn.');
      return;
    }
    if (!window.isSecureContext) {
      hintLocation('This charm needs a sealed passage — open the map through HTTPS, or from this same device.');
      return;
    }
    if (!navigator.geolocation) {
      hintLocation('This parchment cannot sense footsteps here.');
      return;
    }
    geoWatch = navigator.geolocation.watchPosition(
      pos => applySelfFix(pos.coords.latitude, pos.coords.longitude, pos.coords.accuracy),
      err => {
        hideSelfLocation();
        lastFix = null;
        if (err && err.code === 1) {
          hintLocation('The map will not pry. It cannot see you unless you allow it.');
        } else {
          hintLocation('The ink cannot find your steps just now.');
        }
      },
      { enableHighAccuracy: true, maximumAge: 4000, timeout: 12000 },
    );
  }

  function stopSelfLocation() {
    if (geoWatch && navigator.geolocation) {
      navigator.geolocation.clearWatch(geoWatch);
    }
    geoWatch = 0;
    pendingLocationHint = '';
    stopPresence();
    hideSelfLocation();
  }

  let strokes = [];
  let current = null;
  let timer = 0;
  let busy = false;
  let dpr = 1;
  let last = null;
  let toastTimer = 0;
  let errorTimer = 0;
  let state = 'sealed';
  let gesture = null;

  function size() {
    const old = document.createElement('canvas');
    old.width = canvas.width;
    old.height = canvas.height;
    if (canvas.width) old.getContext('2d').drawImage(canvas, 0, 0);
    dpr = Math.min(devicePixelRatio || 1, 2);
    canvas.width = Math.round(innerWidth * dpr);
    canvas.height = Math.round(innerHeight * dpr);
    ctx.setTransform(dpr, 0, 0, dpr, 0, 0);
    ctx.lineCap = 'round';
    ctx.lineJoin = 'round';
    if (old.width) {
      ctx.drawImage(old, 0, 0, old.width, old.height, 0, 0, innerWidth, innerHeight);
    }
  }
  addEventListener('resize', size);
  size();

  function setState(next) {
    state = next;
    shell.dataset.state = next;
    if (next === 'opening' || next === 'open' || next === 'closing') {
      openLayer.hidden = false;
    }
    openHint.style.opacity = next === 'open' ? '1' : '0';
    if (next !== 'open') closeBuilding();
    if (next === 'open') flushLocationHint();
  }

  function openBuilding(key) {
    if (state !== 'open' || !BUILDINGS[key]) return;
    clearTimeout(timer);
    clearInk();
    const selected = BUILDINGS[key];
    buildingDetailTitle.textContent = selected.title;
    const xs = selected.points.map(point => point[0]);
    const ys = selected.points.map(point => point[1]);
    const minX = Math.min(...xs);
    const maxX = Math.max(...xs);
    const minY = Math.min(...ys);
    const maxY = Math.max(...ys);
    const pad = Math.max(maxX - minX, maxY - minY) * 0.22;
    buildingDetailMap.setAttribute(
      'viewBox',
      `${minX - pad} ${minY - pad} ${maxX - minX + pad * 2} ${maxY - minY + pad * 2}`,
    );
    buildingDetailShape.replaceChildren(
      svgElement('path', { d: pathData(selected.points), class: 'building-shape' }),
    );
    if (key === 'three') {
      const points = selected.points;
      [
        [points[1], points[6], points[10]],
        [points[7], points[13], points[17]],
        [points[14], points[19], points[22]],
      ].forEach(triangle => buildingDetailShape.appendChild(svgElement('path', {
        d: pathData(triangle),
        class: 'building-detail-line roof-triangle',
      })));
    }
    buildingDetail.hidden = false;
    shell.dataset.building = key;
    openHint.style.opacity = '0';
  }

  function closeBuilding() {
    buildingDetail.hidden = true;
    delete shell.dataset.building;
    if (state === 'open') openHint.style.opacity = '1';
  }

  buildingDetailClose.addEventListener('click', closeBuilding);
  buildingDetail.addEventListener('click', event => {
    if (event.target === buildingDetail) closeBuilding();
  });

  function showToast(text) {
    toast.textContent = text;
    toast.classList.add('show');
    clearTimeout(toastTimer);
    toastTimer = setTimeout(() => toast.classList.remove('show'), 3200);
  }

  function showSpellError() {
    clearTimeout(errorTimer);
    spellError.classList.remove('show');
    void spellError.offsetWidth;
    spellError.classList.add('show');
    errorTimer = setTimeout(() => spellError.classList.remove('show'), 1900);
  }

  async function configure(force = false) {
    if (!force) {
      try {
        const status = await fetch('/api/map/config').then(r => r.json());
        if (status.ready) {
          return;
        }
      } catch (_) {}
    }
    setup.hidden = false;
    setTimeout(() => apiKey.focus(), 80);
  }
  configure();

  setupForm.addEventListener('submit', async e => {
    e.preventDefault();
    setupError.textContent = '';
    const button = document.querySelector('#save-key');
    button.disabled = true;
    try {
      const payload = {
        kimi: apiKey.value.trim(),
      };
      const res = await fetch('/api/map/config', {
        method: 'POST',
        headers: { 'Content-Type': 'application/json', 'X-Marauder-Setup': '1' },
        body: JSON.stringify(payload),
      });
      const data = await res.json().catch(() => ({}));
      if (!res.ok) throw new Error(data.error || 'The keys do not look right.');
      setup.hidden = true;
      apiKey.value = '';
    } catch (err) {
      setupError.textContent = err.message || 'The secrets could not be kept.';
    } finally {
      button.disabled = false;
    }
  });

  const point = e => ({ x: e.clientX, y: e.clientY, p: e.pressure || 0.38 });

  function pointInPolygon(point, polygon) {
    let inside = false;
    for (let i = 0, j = polygon.length - 1; i < polygon.length; j = i++) {
      const [xi, yi] = polygon[i];
      const [xj, yj] = polygon[j];
      const crosses = ((yi > point.y) !== (yj > point.y))
        && point.x < ((xj - xi) * (point.y - yi)) / (yj - yi) + xi;
      if (crosses) inside = !inside;
    }
    return inside;
  }

  function mapPoint(clientX, clientY) {
    const svg = document.querySelector('#campus-map');
    const rect = svg.getBoundingClientRect();
    const style = getComputedStyle(svg);
    const padLeft = parseFloat(style.paddingLeft) || 0;
    const padRight = parseFloat(style.paddingRight) || 0;
    const padTop = parseFloat(style.paddingTop) || 0;
    const padBottom = parseFloat(style.paddingBottom) || 0;
    const contentWidth = rect.width - padLeft - padRight;
    const contentHeight = rect.height - padTop - padBottom;
    const scale = Math.min(contentWidth / 1200, contentHeight / 680);
    if (!Number.isFinite(scale) || scale <= 0) return null;
    const originX = rect.left + padLeft + (contentWidth - 1200 * scale) / 2;
    const originY = rect.top + padTop + (contentHeight - 680 * scale) / 2;
    return {
      x: (clientX - originX) / scale,
      y: (clientY - originY) / scale,
    };
  }

  function buildingAt(clientX, clientY) {
    const point = mapPoint(clientX, clientY);
    if (!point) return null;
    for (const [key, building] of Object.entries(BUILDINGS)) {
      if (building.hit.some(polygon => pointInPolygon(point, polygon))) return key;
    }
    return null;
  }

  canvas.addEventListener('pointerdown', e => {
    if (busy || state === 'opening' || state === 'closing') return;
    if (e.pointerType === 'mouse' && e.button !== 0) return;
    e.preventDefault();
    canvas.setPointerCapture(e.pointerId);
    clearTimeout(timer);
    if (state === 'open') openHint.style.opacity = '0';
    gesture = { x: e.clientX, y: e.clientY, started: performance.now(), moved: false };
    current = [];
    strokes.push(current);
    last = point(e);
    current.push(last);
    ctx.fillStyle = '#2a2418';
    ctx.beginPath();
    ctx.arc(last.x, last.y, 1.4 + last.p * 2.8, 0, Math.PI * 2);
    ctx.fill();
  });

  canvas.addEventListener('pointermove', e => {
    if (!current || busy) {
      if (!busy && state === 'open') {
        canvas.style.cursor = buildingAt(e.clientX, e.clientY) ? 'zoom-in' : 'crosshair';
      }
      return;
    }
    e.preventDefault();
    const events = e.getCoalescedEvents ? e.getCoalescedEvents() : [e];
    for (const ev of events) {
      const p = point(ev);
      if (gesture && Math.hypot(p.x - gesture.x, p.y - gesture.y) > 16) {
        gesture.moved = true;
      }
      ctx.strokeStyle = '#2a2418';
      ctx.lineWidth = 2.1 + p.p * 4.4;
      ctx.beginPath();
      ctx.moveTo(last.x, last.y);
      ctx.lineTo(p.x, p.y);
      ctx.stroke();
      current.push(p);
      last = p;
    }
  });

  const up = e => {
    if (!current) return;
    e.preventDefault();
    const wasTap = e.type === 'pointerup'
      && state === 'open'
      && gesture
      && !gesture.moved
      && performance.now() - gesture.started < 750;
    if (wasTap) {
      const building = buildingAt(e.clientX, e.clientY);
      current = null;
      last = null;
      gesture = null;
      clearInk();
      if (building) openBuilding(building);
      else restoreHint();
      return;
    }
    current = null;
    last = null;
    gesture = null;
    timer = setTimeout(commit, 2800);
  };
  canvas.addEventListener('pointerup', up);
  canvas.addEventListener('pointercancel', up);

  async function commit() {
    if (busy || !strokes.length || (state !== 'sealed' && state !== 'open')) return;
    busy = true;
    const expect = state === 'sealed' ? 'open' : 'close';
    const png = await makePageBlob();
    const drinking = drinkInk();
    try {
      const request = fetch('/api/map/incantation', {
        method: 'POST',
        headers: {
          'Content-Type': 'image/png',
          'X-Marauder-Expect': expect,
        },
        body: png,
      });
      await drinking;
      blot.classList.add('thinking');
      const res = await request;
      const data = await res.json().catch(() => ({}));
      blot.classList.remove('thinking');
      if (!res.ok) throw new Error(data.error || `HTTP ${res.status}`);

      if (data.matched && data.action === 'open' && expect === 'open') {
        await revealMap();
      } else if (data.matched && data.action === 'close' && expect === 'close') {
        await sealMap();
      } else {
        showSpellError();
        restoreHint();
      }
    } catch (err) {
      blot.classList.remove('thinking');
      console.error(err);
      showSpellError();
      restoreHint();
    } finally {
      clearInk();
      busy = false;
    }
  }

  function restoreHint() {
    if (state === 'open') openHint.style.opacity = '1';
  }

  async function revealMap() {
    setState('opening');
    createFootprints();
    beginSelfLocation();
    await delay(2250);
    setState('open');
    showToast('The map awakens.');
  }

  async function sealMap() {
    setState('closing');
    showToast('Mischief managed.');
    stopSelfLocation();
    await delay(950);
    footprintTrack.replaceChildren();
    setState('sealed');
    openLayer.hidden = true;
  }

  function createFootprints() {
    footprintTrack.replaceChildren();
    const route = [
      [8, 84, -24], [15, 77, -18], [23, 70, -10], [31, 63, -3],
      [40, 58, 8], [49, 51, -4], [58, 44, -14], [67, 37, -6],
      [76, 31, 12], [84, 23, 18], [78, 16, -42], [68, 12, -58],
    ];
    route.forEach(([x, y, angle], index) => {
      const step = document.createElement('span');
      step.className = 'step';
      step.style.left = `${x}%`;
      step.style.top = `${y}%`;
      step.style.setProperty('--angle', `${angle}deg`);
      step.style.setProperty('--delay', `${0.38 + index * 0.13}s`);
      footprintTrack.appendChild(step);
    });
  }

  async function makePageBlob() {
    const points = strokes.flat();
    const pad = 32;
    let bx0 = innerWidth, by0 = innerHeight, bx1 = 0, by1 = 0;
    for (const p of points) {
      bx0 = Math.min(bx0, p.x);
      by0 = Math.min(by0, p.y);
      bx1 = Math.max(bx1, p.x);
      by1 = Math.max(by1, p.y);
    }
    const minX = Math.max(0, bx0 - pad);
    const minY = Math.max(0, by0 - pad);
    const maxX = Math.min(innerWidth, bx1 + pad);
    const maxY = Math.min(innerHeight, by1 + pad);
    const cropW = Math.max(1, maxX - minX);
    const cropH = Math.max(1, maxY - minY);
    const scale = Math.min(1, 1200 / Math.max(cropW, cropH));
    const page = document.createElement('canvas');
    page.width = Math.max(1, Math.round(cropW * scale));
    page.height = Math.max(1, Math.round(cropH * scale));
    const pageCtx = page.getContext('2d');
    pageCtx.fillStyle = '#ffffff';
    pageCtx.fillRect(0, 0, page.width, page.height);
    pageCtx.drawImage(
      canvas,
      minX * dpr, minY * dpr, cropW * dpr, cropH * dpr,
      0, 0, page.width, page.height
    );
    return new Promise(resolve => page.toBlob(resolve, 'image/png'));
  }

  function drinkInk() {
    return canvas.animate(
      [
        { filter: 'blur(0)', opacity: 1 },
        { filter: 'blur(1.8px)', opacity: 0.38 },
        { filter: 'blur(3px)', opacity: 0 },
      ],
      { duration: 1100, fill: 'forwards', easing: 'ease-in' }
    ).finished.then(() => {
      clearInk();
      canvas.style.opacity = '1';
      canvas.getAnimations().forEach(a => a.cancel());
    });
  }

  function clearInk() {
    ctx.clearRect(0, 0, innerWidth, innerHeight);
    strokes = [];
    current = null;
    gesture = null;
  }

  const delay = ms => new Promise(resolve => setTimeout(resolve, ms));

  addEventListener('pagehide', leavePresence);

  let hold = 0;
  let held = false;
  fs.addEventListener('pointerdown', () => {
    held = false;
    hold = setTimeout(() => {
      held = true;
      configure(true);
    }, 1200);
  });
  fs.addEventListener('pointerup', () => clearTimeout(hold));
  fs.addEventListener('pointercancel', () => clearTimeout(hold));
  fs.addEventListener('click', async () => {
    if (held) return;
    try {
      if (!document.fullscreenElement) await document.documentElement.requestFullscreen();
      else await document.exitFullscreen();
    } catch (_) {}
  });
})();
