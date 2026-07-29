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
  const buildingDetailUse = document.querySelector('#building-detail-use');
  const buildingDetailClose = document.querySelector('#building-detail-close');
  const buildingLinks = [...document.querySelectorAll('.building-hotspot')];

  const BUILDINGS = {
    clock: { title: '钟楼', viewBox: '55 275 305 305' },
    admin: { title: '行政楼', viewBox: '220 490 205 180' },
    two: { title: '二号楼', viewBox: '370 260 235 220' },
    three: { title: '三号楼', viewBox: '530 360 225 220' },
  };

  let strokes = [];
  let current = null;
  let timer = 0;
  let busy = false;
  let dpr = 1;
  let last = null;
  let toastTimer = 0;
  let errorTimer = 0;
  let state = 'sealed';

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
  }

  function openBuilding(key) {
    if (state !== 'open' || !BUILDINGS[key]) return;
    const selected = BUILDINGS[key];
    buildingDetailTitle.textContent = selected.title;
    buildingDetailMap.setAttribute('viewBox', selected.viewBox);
    buildingDetailUse.setAttribute('href', `#building-${key}`);
    buildingDetail.hidden = false;
    shell.dataset.building = key;
    openHint.style.opacity = '0';
  }

  function closeBuilding() {
    buildingDetail.hidden = true;
    delete shell.dataset.building;
    if (state === 'open') openHint.style.opacity = '1';
  }

  buildingLinks.forEach(link => {
    link.addEventListener('click', event => {
      event.preventDefault();
      event.stopPropagation();
      const key = link.dataset.building;
      if (shell.dataset.building === key) closeBuilding();
      else openBuilding(key);
    });
    link.addEventListener('keydown', event => {
      if (event.key === 'Enter' || event.key === ' ') {
        event.preventDefault();
        openBuilding(link.dataset.building);
      }
    });
  });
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

  canvas.addEventListener('pointerdown', e => {
    if (busy || state === 'opening' || state === 'closing') return;
    if (e.pointerType === 'mouse' && e.button !== 0) return;
    e.preventDefault();
    canvas.setPointerCapture(e.pointerId);
    clearTimeout(timer);
    if (state === 'open') openHint.style.opacity = '0';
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
    if (!current || busy) return;
    e.preventDefault();
    const events = e.getCoalescedEvents ? e.getCoalescedEvents() : [e];
    for (const ev of events) {
      const p = point(ev);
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
    current = null;
    last = null;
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
    await delay(2250);
    setState('open');
    showToast('The map awakens.');
  }

  async function sealMap() {
    setState('closing');
    showToast('Mischief managed.');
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
  }

  const delay = ms => new Promise(resolve => setTimeout(resolve, ms));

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
