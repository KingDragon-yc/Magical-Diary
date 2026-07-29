(() => {
  const modal = document.querySelector('#first-run');
  const form = document.querySelector('#first-run-form');
  const kimi = document.querySelector('#kimi-key');
  const error = document.querySelector('#first-run-error');
  const save = document.querySelector('#save-secrets');
  const logout = document.querySelector('#logout');
  let logoutArmed = false;
  let logoutTimer = 0;

  function setSaved(fieldId, input, saved) {
    const field = document.querySelector(fieldId);
    field.classList.toggle('is-saved', saved);
    input.disabled = saved;
    input.required = !saved;
    if (saved) input.value = '';
  }

  async function refresh() {
    try {
      const status = await fetch('/api/setup', { cache: 'no-store' }).then(r => r.json());
      setSaved('#kimi-field', kimi, status.kimi);
      modal.hidden = Boolean(status.ready);
      logout.hidden = !status.configured || status.mock;
      if (!modal.hidden) {
        const first = [kimi].find(input => !input.disabled);
        setTimeout(() => first?.focus(), 80);
      }
    } catch (_) {
      modal.hidden = false;
      kimi.required = true;
    }
  }

  form.addEventListener('submit', async event => {
    event.preventDefault();
    error.textContent = '';
    save.disabled = true;
    try {
      const response = await fetch('/api/setup', {
        method: 'POST',
        headers: {
          'Content-Type': 'application/json',
          'X-Riddle-Setup': '1',
        },
        body: JSON.stringify({
          kimi: kimi.value.trim(),
        }),
      });
      const result = await response.json().catch(() => ({}));
      if (!response.ok) throw new Error(result.error || 'The secrets could not be kept.');
      kimi.value = '';
      await refresh();
    } catch (reason) {
      error.textContent = reason.message || 'The secrets could not be kept.';
    } finally {
      save.disabled = false;
    }
  });

  logout.addEventListener('click', async () => {
    if (!logoutArmed) {
      logoutArmed = true;
      logout.textContent = 'Confirm log out';
      clearTimeout(logoutTimer);
      logoutTimer = setTimeout(() => {
        logoutArmed = false;
        logout.textContent = 'Log out';
      }, 3500);
      return;
    }
    logout.disabled = true;
    try {
      const response = await fetch('/api/logout', {
        method: 'POST',
        headers: { 'X-Riddle-Logout': '1' },
      });
      if (!response.ok) throw new Error('The keys would not leave.');
      logoutArmed = false;
      logout.textContent = 'Log out';
      await refresh();
    } catch (reason) {
      error.textContent = reason.message || 'The keys would not leave.';
    } finally {
      logout.disabled = false;
    }
  });

  refresh();
})();
