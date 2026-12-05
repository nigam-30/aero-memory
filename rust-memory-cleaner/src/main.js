// AeroMemory PowerToys Dock Frontend
const invoke = window.__TAURI__ ? window.__TAURI__.core.invoke : async (cmd, args) => {
  console.log('[MOCK TAURI]', cmd, args);
  return null;
};

let isCleaning = false;
let excludedProcesses = [];
const MINI_GAUGE_CIRCUMFERENCE = 125.66; // 2 * PI * 20

// Header & Gauge Elements
const gaugeFill = document.getElementById('gaugeFill');
const gaugePercent = document.getElementById('gaugePercent');
const gaugeSubtext = document.getElementById('gaugeSubtext');
const adminBadge = document.getElementById('adminBadge');
const adminNotice = document.getElementById('adminNotice');
const elevateBtn = document.getElementById('elevateBtn');
const cleanBtn = document.getElementById('cleanBtn');
const hotkeyChip = document.getElementById('hotkeyChip');
const feedbackBanner = document.getElementById('feedbackBanner');
const feedbackText = document.getElementById('feedbackText');
const feedbackIcon = document.getElementById('feedbackIcon');

// Stats Elements
const statAvail = document.getElementById('statAvail');
const statUsed = document.getElementById('statUsed');
const statPagefile = document.getElementById('statPagefile');
const statTotal = document.getElementById('statTotal');
const barAvail = document.getElementById('barAvail');
const barUsed = document.getElementById('barUsed');
const barPagefile = document.getElementById('barPagefile');

// Options & Settings Elements
const optStandby = document.getElementById('optStandby');
const optWorkingSet = document.getElementById('optWorkingSet');
const optModified = document.getElementById('optModified');
const optFileCache = document.getElementById('optFileCache');

const optAutoInterval = document.getElementById('optAutoInterval');
const autoIntervalSlider = document.getElementById('autoIntervalSlider');
const intervalLabel = document.getElementById('intervalLabel');

const optAutoThreshold = document.getElementById('optAutoThreshold');
const autoThresholdSlider = document.getElementById('autoThresholdSlider');
const thresholdLabel = document.getElementById('thresholdLabel');

const optMinimizeTray = document.getElementById('optMinimizeTray');
const optStartup = document.getElementById('optStartup');
const optHotkey = document.getElementById('optHotkey');

// Processes & Exclusions
const procTabBtn = document.getElementById('procTabBtn');
const processList = document.getElementById('processList');
const refreshProcBtn = document.getElementById('refreshProcBtn');
const excludeInput = document.getElementById('excludeInput');
const addExcludeBtn = document.getElementById('addExcludeBtn');
const excludeList = document.getElementById('excludeList');

let activeTab = 'targets';
let feedbackTimer = null;

// Segmented Tab Switching
document.querySelectorAll('.dock-tab').forEach((tab) => {
  tab.addEventListener('click', () => {
    const target = tab.getAttribute('data-tab');
    activeTab = target;
    document.querySelectorAll('.dock-tab').forEach((t) => t.classList.remove('active'));
    document.querySelectorAll('.tab-panel').forEach((p) => p.classList.remove('active'));
    tab.classList.add('active');
    document.getElementById(`panel-${target}`).classList.add('active');
    syncProcessPolling();
  });
});

function formatBytesMB(mb) {
  if (mb >= 1024) {
    return `${(mb / 1024).toFixed(1)} GB`;
  }
  return `${mb} MB`;
}

function setGauge(mem) {
  const p = Math.min(Math.max(mem.used_percent, 0), 100);
  const offset = MINI_GAUGE_CIRCUMFERENCE - (p / 100) * MINI_GAUGE_CIRCUMFERENCE;
  gaugeFill.style.strokeDashoffset = offset;
  gaugePercent.textContent = `${p}%`;

  if (p >= 88) {
    gaugeFill.style.stroke = 'var(--danger)';
  } else if (p >= 72) {
    gaugeFill.style.stroke = 'var(--warning)';
  } else {
    gaugeFill.style.stroke = 'var(--primary)';
  }

  gaugeSubtext.textContent = `${formatBytesMB(mem.avail_phys_mb)} Free · ${formatBytesMB(mem.used_phys_mb)} Used · ${formatBytesMB(mem.total_phys_mb)} Total`;
}

async function refreshMemory() {
  try {
    const mem = await invoke('get_memory_status');
    if (!mem) return;

    if (mem.is_admin) {
      adminBadge.className = 'status-pill admin';
      adminBadge.innerHTML = '<span class="pill-dot"></span><span class="pill-text">ADMIN</span>';
      adminNotice.classList.add('hidden');
    } else {
      adminBadge.className = 'status-pill user';
      adminBadge.innerHTML = '<span class="pill-dot"></span><span class="pill-text">USER MODE</span>';
      adminNotice.classList.remove('hidden');
    }

    setGauge(mem);

    statAvail.textContent = formatBytesMB(mem.avail_phys_mb);
    statUsed.textContent = formatBytesMB(mem.used_phys_mb);
    statPagefile.textContent = formatBytesMB(mem.used_page_mb);
    statTotal.textContent = formatBytesMB(mem.total_phys_mb);

    const availPercent = mem.total_phys_mb > 0 ? ((mem.avail_phys_mb / mem.total_phys_mb) * 100).toFixed(0) : '0';
    barAvail.style.width = `${availPercent}%`;
    barUsed.style.width = `${Math.min(Math.max(mem.used_percent, 0), 100)}%`;

    const pagefilePercent = mem.total_page_mb > 0 ? ((mem.used_page_mb / mem.total_page_mb) * 100).toFixed(0) : '0';
    barPagefile.style.width = `${Math.min(Number(pagefilePercent), 100)}%`;
  } catch (err) {
    console.error('Failed to get memory status:', err);
  }
}

function isProcessExcluded(name) {
  const lower = name.toLowerCase();
  const stem = lower.replace(/\.exe$/, '');
  return excludedProcesses.some((ex) => {
    const exLower = ex.toLowerCase();
    return exLower === lower || exLower.replace(/\.exe$/, '') === stem;
  });
}

async function refreshProcesses() {
  try {
    const procs = await invoke('get_top_processes', { limit: 8 });
    if (!procs || procs.length === 0) {
      procTabBtn.textContent = 'Processes (0)';
      processList.innerHTML = '<div class="process-loading">No process data available.</div>';
      return;
    }

    procTabBtn.textContent = `Processes (${procs.length})`;
    processList.replaceChildren();
    const frag = document.createDocumentFragment();
    for (const p of procs) {
      const excluded = isProcessExcluded(p.name);
      const row = document.createElement('div');
      row.className = 'process-row';

      const nameEl = document.createElement('span');
      nameEl.className = 'process-name';
      nameEl.title = `${p.name} (PID: ${p.pid})`;
      nameEl.textContent = p.name;

      const right = document.createElement('div');
      right.className = 'process-right';

      const memEl = document.createElement('span');
      memEl.className = 'process-mem';
      memEl.textContent = formatBytesMB(p.memory_mb);

      const btn = document.createElement('button');
      btn.type = 'button';
      btn.className = `btn-proc-exclude ${excluded ? 'excluded' : ''}`;
      btn.textContent = excluded ? 'Excluded ✓' : '🛡️ Exclude';
      btn.addEventListener('click', () => {
        if (isProcessExcluded(p.name)) {
          const stem = p.name.toLowerCase().replace(/\.exe$/, '');
          excludedProcesses = excludedProcesses.filter(
            (ex) => ex.toLowerCase() !== p.name.toLowerCase() && ex.toLowerCase().replace(/\.exe$/, '') !== stem
          );
        } else {
          excludedProcesses.push(p.name);
        }
        renderExclusions();
        refreshProcesses();
        persistSettings();
      });

      right.append(memEl, btn);
      row.append(nameEl, right);
      frag.appendChild(row);
    }
    processList.appendChild(frag);
  } catch (err) {
    console.error('Failed to get top processes:', err);
  }
}

async function triggerClean() {
  if (isCleaning) return;
  isCleaning = true;

  cleanBtn.disabled = true;
  cleanBtn.querySelector('.btn-title').textContent = 'Purging...';
  cleanBtn.querySelector('.btn-spinner').classList.remove('hidden');

  try {
    const opts = {
      clean_standby: optStandby.checked,
      clean_working_set: optWorkingSet.checked,
      clean_modified: optModified.checked,
      clean_file_cache: optFileCache.checked,
      excluded_processes: excludedProcesses,
    };

    const res = await invoke('clean_memory', { options: opts });
    showFeedback(res);
    await refreshMemory();
    await refreshProcesses();
  } catch (err) {
    console.error('Optimization error:', err);
    feedbackBanner.classList.remove('hidden');
    feedbackIcon.textContent = '⚠️';
    feedbackText.textContent = `Error: ${err}`;
  } finally {
    isCleaning = false;
    cleanBtn.disabled = false;
    cleanBtn.querySelector('.btn-title').textContent = 'Optimize Now';
    cleanBtn.querySelector('.btn-spinner').classList.add('hidden');
  }
}

function showFeedback(res) {
  if (!res) return;
  feedbackBanner.classList.remove('hidden');
  if (res.freed_mb > 0) {
    feedbackIcon.textContent = '✨';
    feedbackText.textContent = res.message || `Reclaimed ${formatBytesMB(res.freed_mb)} in ${res.duration_ms}ms!`;
  } else {
    feedbackIcon.textContent = res.success === false ? '⚠️' : '⚡';
    feedbackText.textContent = res.message || `All target lists flushed in ${res.duration_ms}ms!`;
  }
  if (feedbackTimer) {
    clearTimeout(feedbackTimer);
  }
  feedbackTimer = setTimeout(() => {
    feedbackBanner.classList.add('hidden');
    feedbackTimer = null;
  }, 5000);
}

function formatInterval(mins) {
  const m = Number(mins);
  if (m < 60) return `Every ${m} min`;
  const h = Math.floor(m / 60);
  const rem = m % 60;
  return rem === 0 ? `Every ${h} hr` : `Every ${h} hr ${rem} min`;
}

function updateSliderLabels() {
  intervalLabel.textContent = formatInterval(autoIntervalSlider.value);
  thresholdLabel.textContent = `When free RAM < ${autoThresholdSlider.value}%`;
}

function renderExclusions() {
  excludeList.replaceChildren();
  if (excludedProcesses.length === 0) {
    const empty = document.createElement('span');
    empty.className = 'exclude-empty';
    empty.textContent = 'No excluded processes';
    excludeList.appendChild(empty);
    return;
  }
  const frag = document.createDocumentFragment();
  excludedProcesses.forEach((name, idx) => {
    const chip = document.createElement('span');
    chip.className = 'exclude-chip';

    const label = document.createElement('span');
    label.textContent = name;

    const btn = document.createElement('button');
    btn.type = 'button';
    btn.title = 'Remove';
    btn.textContent = '×';
    btn.addEventListener('click', () => {
      excludedProcesses.splice(idx, 1);
      renderExclusions();
      refreshProcesses();
      persistSettings();
    });

    chip.append(label, btn);
    frag.appendChild(chip);
  });
  excludeList.appendChild(frag);
}

async function persistSettings() {
  hotkeyChip.classList.toggle('disabled', !optHotkey.checked);

  const payload = {
    minimize_to_tray: optMinimizeTray.checked,
    run_on_startup: optStartup.checked,
    auto_interval_enabled: optAutoInterval.checked,
    auto_interval_minutes: Number(autoIntervalSlider.value),
    auto_threshold_enabled: optAutoThreshold.checked,
    auto_threshold_free_percent: Number(autoThresholdSlider.value),
    excluded_processes: excludedProcesses,
    hotkey_enabled: optHotkey.checked,
    clean_standby: optStandby.checked,
    clean_working_set: optWorkingSet.checked,
    clean_modified: optModified.checked,
    clean_file_cache: optFileCache.checked,
  };

  try {
    const saved = await invoke('save_app_settings', { newSettings: payload });
    if (saved) {
      optStartup.checked = saved.run_on_startup;
    }
  } catch (err) {
    console.error('Failed to save settings:', err);
  }
}

async function loadInitialSettings() {
  try {
    const s = await invoke('get_settings');
    if (!s) {
      renderExclusions();
      updateSliderLabels();
      return;
    }
    optMinimizeTray.checked = s.minimize_to_tray;
    optStartup.checked = s.run_on_startup;
    optAutoInterval.checked = s.auto_interval_enabled;
    autoIntervalSlider.value = s.auto_interval_minutes;
    optAutoThreshold.checked = s.auto_threshold_enabled;
    autoThresholdSlider.value = s.auto_threshold_free_percent;
    optHotkey.checked = s.hotkey_enabled;
    hotkeyChip.classList.toggle('disabled', !s.hotkey_enabled);
    optStandby.checked = s.clean_standby;
    optWorkingSet.checked = s.clean_working_set;
    optModified.checked = s.clean_modified;
    optFileCache.checked = s.clean_file_cache;
    excludedProcesses = Array.isArray(s.excluded_processes) ? s.excluded_processes : [];
    updateSliderLabels();
    renderExclusions();
  } catch (err) {
    console.error('Failed to load settings:', err);
  }
}

function addExclusionFromInput() {
  const raw = excludeInput.value.trim();
  if (!raw) return;
  const parts = raw.split(',').map((p) => p.trim()).filter(Boolean);
  let added = false;
  for (const p of parts) {
    if (!excludedProcesses.some((e) => e.toLowerCase() === p.toLowerCase())) {
      excludedProcesses.push(p);
      added = true;
    }
  }
  excludeInput.value = '';
  if (added) {
    renderExclusions();
    refreshProcesses();
    persistSettings();
  }
}

// Event Listeners
cleanBtn.addEventListener('click', triggerClean);
refreshProcBtn.addEventListener('click', refreshProcesses);

[optStandby, optWorkingSet, optModified, optFileCache, optAutoInterval, optAutoThreshold, optMinimizeTray, optStartup, optHotkey].forEach((el) => {
  el.addEventListener('change', persistSettings);
});

[autoIntervalSlider, autoThresholdSlider].forEach((slider) => {
  slider.addEventListener('input', updateSliderLabels);
  slider.addEventListener('change', persistSettings);
});

addExcludeBtn.addEventListener('click', addExclusionFromInput);
excludeInput.addEventListener('keydown', (e) => {
  if (e.key === 'Enter') {
    e.preventDefault();
    addExclusionFromInput();
  }
});

elevateBtn.addEventListener('click', async () => {
  try {
    await invoke('relaunch_as_admin');
  } catch (err) {
    alert(`Elevation failed: ${err}`);
  }
});

if (window.__TAURI__ && window.__TAURI__.event) {
  window.__TAURI__.event.listen('memory-cleaned', (event) => {
    showFeedback(event.payload);
    refreshMemory();
    refreshProcesses();
  });
}

// Initialization & Visibility-Aware Polling (zero background polling when hidden in tray)
let memTimer = null;
let procTimer = null;

function syncProcessPolling() {
  if (!document.hidden && activeTab === 'processes') {
    if (!procTimer) {
      refreshProcesses();
      procTimer = setInterval(refreshProcesses, 6000);
    }
  } else if (procTimer) {
    clearInterval(procTimer);
    procTimer = null;
  }
}

function startPolling() {
  if (!memTimer) {
    refreshMemory();
    memTimer = setInterval(refreshMemory, 1600);
  }
  syncProcessPolling();
}

function stopPolling() {
  if (memTimer) {
    clearInterval(memTimer);
    memTimer = null;
  }
  if (procTimer) {
    clearInterval(procTimer);
    procTimer = null;
  }
}

document.addEventListener('visibilitychange', () => {
  if (document.hidden) {
    stopPolling();
  } else {
    startPolling();
  }
});

loadInitialSettings();
if (!document.hidden) {
  startPolling();
}
