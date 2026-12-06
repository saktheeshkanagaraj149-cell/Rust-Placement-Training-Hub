(() => {
  'use strict';

  const $ = (selector, root = document) => root.querySelector(selector);
  const $$ = (selector, root = document) => Array.from(root.querySelectorAll(selector));

  const store = {
    get(key, fallback) {
      try {
        const raw = localStorage.getItem(key);
        return raw ? JSON.parse(raw) : fallback;
      } catch (error) {
        return fallback;
      }
    },
    set(key, value) {
      try {
        localStorage.setItem(key, JSON.stringify(value));
      } catch (error) {
        /* Storage can be unavailable in private mode. */
      }
    },
    remove(key) {
      try {
        localStorage.removeItem(key);
      } catch (error) {
        /* Ignore. */
      }
    }
  };

  // Theme -------------------------------------------------------------------
  const themeToggle = $('[data-theme-toggle]');
  const themeIcon = $('[data-theme-icon]');

  function syncThemeControl() {
    const theme = document.documentElement.dataset.theme || 'light';
    if (themeIcon) themeIcon.textContent = theme === 'dark' ? '☀' : '◐';
    if (themeToggle) {
      themeToggle.setAttribute('aria-pressed', theme === 'dark' ? 'true' : 'false');
      themeToggle.setAttribute('aria-label', theme === 'dark' ? 'Switch to light mode' : 'Switch to dark mode');
    }
  }

  if (themeToggle) {
    themeToggle.addEventListener('click', () => {
      const next = document.documentElement.dataset.theme === 'dark' ? 'light' : 'dark';
      document.documentElement.dataset.theme = next;
      try {
        localStorage.setItem('pth-theme', next);
      } catch (error) {
        /* Ignore. */
      }
      syncThemeControl();
    });
  }
  syncThemeControl();

  // Schedule view toggle ----------------------------------------------------
  const viewButtons = $$('[data-view-toggle]');
  const views = {
    calendar: $('#calendar-view'),
    timeline: $('#timeline-view')
  };

  function setView(name, remember = true) {
    if (!views[name]) return;
    Object.entries(views).forEach(([key, element]) => {
      if (element) element.hidden = key !== name;
    });
    viewButtons.forEach((button) => {
      const active = button.dataset.viewToggle === name;
      button.classList.toggle('is-active', active);
      button.setAttribute('aria-pressed', active ? 'true' : 'false');
    });
    if (remember) {
      try {
        localStorage.setItem('pth-schedule-view', name);
      } catch (error) {
        /* Ignore. */
      }
    }
  }

  viewButtons.forEach((button) => {
    button.addEventListener('click', () => setView(button.dataset.viewToggle));
  });

  if (viewButtons.length) {
    let savedView = 'calendar';
    try {
      savedView = localStorage.getItem('pth-schedule-view') || 'calendar';
    } catch (error) {
      /* Ignore. */
    }
    setView(savedView, false);
  }

  // Jump to date ------------------------------------------------------------
  function jumpToDate(value) {
    if (!value) return;
    const url = new URL(window.location.href);
    url.searchParams.set('month', value.slice(0, 7));
    url.hash = `date-${value}`;
    window.location.href = url.toString();
  }

  const jumpDate = $('#jump-date');
  if (jumpDate) {
    jumpDate.addEventListener('change', () => jumpToDate(jumpDate.value));
  }
  const jumpToday = $('#jump-today');
  if (jumpToday) {
    jumpToday.addEventListener('click', () => jumpToDate(jumpToday.dataset.today));
  }

  // Countdown ---------------------------------------------------------------
  const countdown = $('[data-countdown]');
  if (countdown) {
    const start = new Date(countdown.dataset.start || '');
    const units = {
      days: $('[data-countdown-days]', countdown),
      hours: $('[data-countdown-hours]', countdown),
      minutes: $('[data-countdown-minutes]', countdown),
      seconds: $('[data-countdown-seconds]', countdown)
    };

    const tick = () => {
      if (Number.isNaN(start.getTime())) return;
      const remaining = start.getTime() - Date.now();
      if (remaining <= 0) {
        Object.values(units).forEach((unit) => {
          if (unit) unit.textContent = '00';
        });
        countdown.classList.add('is-live');
        return;
      }
      const totalSeconds = Math.floor(remaining / 1000);
      const days = Math.floor(totalSeconds / 86400);
      const hours = Math.floor((totalSeconds % 86400) / 3600);
      const minutes = Math.floor((totalSeconds % 3600) / 60);
      const seconds = totalSeconds % 60;
      if (units.days) units.days.textContent = String(days);
      if (units.hours) units.hours.textContent = String(hours).padStart(2, '0');
      if (units.minutes) units.minutes.textContent = String(minutes).padStart(2, '0');
      if (units.seconds) units.seconds.textContent = String(seconds).padStart(2, '0');
    };

    tick();
    window.setInterval(tick, 1000);
  }

  // Progress tracker --------------------------------------------------------
  const PROGRESS_KEY = 'pth-progress-v1';
  const progressChecks = $$('.progress-check');

  if (progressChecks.length) {
    const saved = store.get(PROGRESS_KEY, {});
    progressChecks.forEach((checkbox) => {
      checkbox.checked = Boolean(saved[checkbox.dataset.id]);
    });

    const updateProgress = () => {
      const checks = $$('.progress-check');
      $$('[data-progress-scope]').forEach((scope) => {
        const name = scope.dataset.progressScope;
        const relevant = name === 'overall'
          ? checks
          : checks.filter((checkbox) => checkbox.dataset.topic === name);
        const done = relevant.filter((checkbox) => checkbox.checked).length;
        const percent = relevant.length ? Math.round((done / relevant.length) * 100) : 0;
        const fill = $('[data-progress-fill]', scope);
        const label = $('[data-progress-label]', scope);
        const bar = $('.progress-bar', scope);
        if (fill) fill.style.width = `${percent}%`;
        if (label) label.textContent = `${percent}%`;
        if (bar) bar.setAttribute('aria-valuenow', String(percent));
      });
    };

    progressChecks.forEach((checkbox) => {
      checkbox.addEventListener('change', () => {
        const current = store.get(PROGRESS_KEY, {});
        if (checkbox.checked) {
          current[checkbox.dataset.id] = true;
        } else {
          delete current[checkbox.dataset.id];
        }
        store.set(PROGRESS_KEY, current);
        updateProgress();
      });
    });

    const reset = $('#progress-reset');
    if (reset) {
      reset.addEventListener('click', () => {
        if (!window.confirm('Clear all saved progress on this device?')) return;
        store.remove(PROGRESS_KEY);
        progressChecks.forEach((checkbox) => { checkbox.checked = false; });
        updateProgress();
      });
    }

    updateProgress();
  }

  // Interview application checklist ----------------------------------------
  const PREP_KEY = 'pth-prep-v1';
  const prepChecks = $$('.prep-check');

  if (prepChecks.length) {
    const saved = store.get(PREP_KEY, {});
    prepChecks.forEach((checkbox) => {
      checkbox.checked = Boolean(saved[checkbox.dataset.id]);
    });

    const updatePrep = () => {
      const checks = $$('.prep-check');
      const done = checks.filter((checkbox) => checkbox.checked).length;
      const percent = checks.length ? Math.round((done / checks.length) * 100) : 0;
      const fill = $('[data-prep-fill]');
      const label = $('[data-prep-label]');
      const bar = $('[data-prep-progress] .progress-bar');
      if (fill) fill.style.width = `${percent}%`;
      if (label) label.textContent = `${percent}%`;
      if (bar) bar.setAttribute('aria-valuenow', String(percent));
    };

    prepChecks.forEach((checkbox) => {
      checkbox.addEventListener('change', () => {
        const current = store.get(PREP_KEY, {});
        if (checkbox.checked) {
          current[checkbox.dataset.id] = true;
        } else {
          delete current[checkbox.dataset.id];
        }
        store.set(PREP_KEY, current);
        updatePrep();
      });
    });

    updatePrep();
  }

  // Search ------------------------------------------------------------------
  const searchInput = $('#search-input');
  if (searchInput) {
    const results = $$('.search-result');
    const count = $('#search-count');
    const empty = $('#search-empty');

    const applySearch = () => {
      const query = searchInput.value.trim().toLowerCase();
      const tokens = query.split(/\s+/).filter(Boolean);
      let visible = 0;
      results.forEach((result) => {
        const haystack = (result.dataset.search || '').toLowerCase();
        const matches = tokens.every((token) => haystack.includes(token));
        result.hidden = !matches;
        if (matches) visible += 1;
      });
      if (count) count.textContent = String(visible);
      if (empty) empty.hidden = visible !== 0;
    };

    const params = new URLSearchParams(window.location.search);
    const initialQuery = params.get('q');
    if (initialQuery) searchInput.value = initialQuery;
    searchInput.addEventListener('input', applySearch);
    applySearch();
  }

  // Print -------------------------------------------------------------------
  $$('[data-print]').forEach((button) => {
    button.addEventListener('click', () => window.print());
  });
})();
