// AeroMemory Frontend Logic
const invoke = window.__TAURI__ ? window.__TAURI__.core.invoke : async (cmd, args) => {
  console.log('[MOCK TAURI]', cmd, args);
  return null;
};

// State
let isCleaning = false;
let autoWatchInterval = null;
const GAUGE_CIRCUMFERENCE = 515.22; // 2 * PI * 82

// Elements
const gaugeFill = document.getElementById('gaugeFill');
const gaugePercent = document.getElementById('gaugePercent');
const gaugeSubtext = document.getElementById('gaugeSubtext');
const adminBadge = document.getElementById('adminBadge');
const adminNotice = document.getElementById('adminNotice');
const elevateBtn = document.getElementById('elevateBtn');
const cleanBtn = document.getElementById('cleanBtn');
const feedbackBanner = document.getElementById('feedbackBanner');
const feedbackText = document.getElementById('feedbackText');
const feedbackIcon = document.getElementById('feedbackIcon');

const statAvail = document.getElementById('statAvail');
const statUsed = document.getElementById('statUsed');
const statPagefile = document.getElementById('statPagefile');
const statTotal = document.getElementById('statTotal');

const barAvail = document.getElementById('barAvail');
const barUsed = document.getElementById('barUsed');
const barPagefile = document.getElementById('barPagefile');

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

const excludeInput = document.getElementById('excludeInput');
const addExcludeBtn = document.getElementById('addExcludeBtn');
const excludeList = document.getElementById('excludeList');

let excludedProcesses = [];

const processList = document.getElementById('processList');
const refreshProcBtn = document.getElementById('refreshProcBtn');

// Format MB to GB or MB string
function formatBytesMB(mb) {
  if (mb >= 1024) {
    return `${(mb / 1024).toFixed(1)} GB`;
  }
  return `${mb} MB`;
}

// Update Radial Gauge Visuals
function setGauge(percent) {
  const p = Math.min(Math.max(percent, 0), 100);
  const offset = GAUGE_CIRCUMFERENCE - (p / 100) * GAUGE_CIRCUMFERENCE;
  gaugeFill.style.strokeDashoffset = offset;
  gaugePercent.textContent = `${p}%`;

  // Solid state color based on load
  if (p >= 88) {
    gaugeFill.style.stroke = 'var(--danger)';
    gaugeSubtext.textContent = 'Critical Memory Pressure';
    gaugeSubtext.style.color = 'var(--danger)';
  } else if (p >= 72) {
    gaugeFill.style.stroke = 'var(--warning)';
    gaugeSubtext.textContent = 'High Memory Usage';
    gaugeSubtext.style.color = 'var(--warning)';
  } else {
    gaugeFill.style.stroke = 'var(--primary)';
    gaugeSubtext.textContent = 'System Optimal';
    gaugeSubtext.style.color = 'var(--text-muted)';
  }
}

// Fetch and render Memory Snapshot
async function refreshMemory() {
  try {
    const mem = await invoke('get_memory_status');
    if (!mem) return;

    // Admin pill
    if (mem.is_admin) {
      adminBadge.className = 'status-pill admin';
      adminBadge.innerHTML = '<span class="pill-dot"></span><span class="pill-text">ADMIN</span>';
      adminNotice.classList.add('hidden');
    } else {
      adminBadge.className = 'status-pill user';
      adminBadge.innerHTML = '<span class="pill-dot"></span><span class="pill-text">USER MODE</span>';
      adminNotice.classList.remove('hidden');
    }

    // Gauge
    setGauge(mem.used_percent);

    // Cards
    statAvail.textContent = formatBytesMB(mem.avail_phys_mb);
    statUsed.textContent = formatBytesMB(mem.used_phys_mb);
    statPagefile.textContent = formatBytesMB(mem.used_page_mb);
    statTotal.textContent = formatBytesMB(mem.total_phys_mb);

    // Bars
    const availPercent = ((mem.avail_phys_mb / mem.total_phys_mb) * 100).toFixed(0);
    barAvail.style.width = `${availPercent}%`;
    barUsed.style.width = `${mem.used_percent}%`;

    const pagefilePercent = ((mem.used_page_mb / mem.total_page_mb) * 100).toFixed(0);
    barPagefile.style.width = `${Math.min(pagefilePercent, 100)}%`;
  } catch (err) {
    console.error('Failed to get memory status:', err);
  }
}

// Fetch and render Top Processes
async function refreshProcesses() {
  try {
    const procs = await invoke('get_top_processes', { limit: 6 });
    if (!procs || procs.length === 0) {
      processList.innerHTML = '<div class="process-loading">No process data available.</div>';
      return;
    }

    processList.innerHTML = procs
      .map(
        (p) => `
        <div class="process-row">
          <span class="process-name" title="${p.name} (PID: ${p.pid})">${p.name}</span>
          <span class="process-mem">${formatBytesMB(p.memory_mb)}</span>
        </div>
      `
      )
      .join('');
  } catch (err) {
    console.error('Failed to get top processes:', err);
  }
}

// Execute Clean Action
async function triggerClean(isAuto = false) {
  if (isCleaning) return;
  isCleaning = true;

  cleanBtn.disabled = true;
  cleanBtn.querySelector('.btn-title').textContent = isAuto ? 'AUTO PURGING...' : 'PURGING MEMORY...';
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

    // Show feedback banner
    feedbackBanner.classList.remove('hidden');
    if (res.freed_mb > 0) {
      feedbackIcon.textContent = '✨';
      feedbackText.textContent = `Reclaimed ${formatBytesMB(res.freed_mb)} in ${res.duration_ms}ms!`;
    } else {
      feedbackIcon.textContent = '⚡';
      feedbackText.textContent = `All target lists flushed in ${res.duration_ms}ms!`;
    }

    // Refresh immediately
    await refreshMemory();
    await refreshProcesses();

    // Auto-hide banner after 5s
    setTimeout(() => {
      feedbackBanner.classList.add('hidden');
    }, 5000);
  } catch (err) {
    console.error('Optimization error:', err);
    feedbackBanner.classList.remove('hidden');
    feedbackIcon.textContent = '⚠️';
    feedbackText.textContent = `Error: ${err}`;
  } finally {
    isCleaning = false;
    cleanBtn.disabled = false;
    cleanBtn.querySelector('.btn-title').textContent = 'PURGE & OPTIMIZE';
    cleanBtn.querySelector('.btn-spinner').classList.add('hidden');
  }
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
  if (excludedProcesses.length === 0) {
    excludeList.innerHTML = '<span class="exclude-empty">No excluded processes</span>';
    return;
  }
  excludeList.innerHTML = excludedProcesses
    .map(
      (name, idx) => `
      <span class="exclude-chip">
        <span>${name}</span>
        <button type="button" data-idx="${idx}" title="Remove">×</button>
      </span>
    `
    )
    .join('');

  excludeList.querySelectorAll('button[data-idx]').forEach((btn) => {
    btn.addEventListener('click', () => {
      const i = Number(btn.getAttribute('data-idx'));
      excludedProcesses.splice(i, 1);
      renderExclusions();
      persistSettings();
    });
  });
}

async function persistSettings() {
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
    persistSettings();
  }
}

// Event Listeners
cleanBtn.addEventListener('click', () => triggerClean(false));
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
    const res = event.payload;
    if (!res) return;
    feedbackBanner.classList.remove('hidden');
    feedbackIcon.textContent = res.freed_mb > 0 ? '✨' : '⚡';
    feedbackText.textContent = res.message || 'Memory optimized!';
    refreshMemory();
    refreshProcesses();
    setTimeout(() => {
      feedbackBanner.classList.add('hidden');
    }, 5000);
  });
}

// Initialization
loadInitialSettings();
refreshMemory();
refreshProcesses();

// Real-time polling
setInterval(refreshMemory, 1600);
setInterval(refreshProcesses, 6000);
