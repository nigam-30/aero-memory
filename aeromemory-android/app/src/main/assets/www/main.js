// AeroMemory Android WebView Frontend
const bridge = window.AeroBridge || null;

let isCleaning = false;
let excludedPackages = [];
const GAUGE_CIRCUMFERENCE = 515.22;

const gaugeFill = document.getElementById('gaugeFill');
const gaugePercent = document.getElementById('gaugePercent');
const gaugeSubtext = document.getElementById('gaugeSubtext');
const usageNotice = document.getElementById('usageNotice');
const grantUsageBtn = document.getElementById('grantUsageBtn');

const cleanBtn = document.getElementById('cleanBtn');
const feedbackBanner = document.getElementById('feedbackBanner');
const feedbackIcon = document.getElementById('feedbackIcon');
const feedbackText = document.getElementById('feedbackText');

const statAvail = document.getElementById('statAvail');
const statUsed = document.getElementById('statUsed');
const statCached = document.getElementById('statCached');
const statTotal = document.getElementById('statTotal');
const barAvail = document.getElementById('barAvail');
const barUsed = document.getElementById('barUsed');
const barCached = document.getElementById('barCached');

const optBgApps = document.getElementById('optBgApps');
const optRuntimeHeap = document.getElementById('optRuntimeHeap');
const optNotify = document.getElementById('optNotify');
const optAutoInterval = document.getElementById('optAutoInterval');
const autoIntervalSlider = document.getElementById('autoIntervalSlider');
const intervalLabel = document.getElementById('intervalLabel');
const optAutoThreshold = document.getElementById('optAutoThreshold');
const autoThresholdSlider = document.getElementById('autoThresholdSlider');
const thresholdLabel = document.getElementById('thresholdLabel');

const appList = document.getElementById('appList');
const refreshAppsBtn = document.getElementById('refreshAppsBtn');
const excludeList = document.getElementById('excludeList');
const policyModal = document.getElementById('policyModal');
const acceptPolicyBtn = document.getElementById('acceptPolicyBtn');
const openPolicyBtn = document.getElementById('openPolicyBtn');

let acceptedAgreement = false;

function formatBytesMB(mb) {
  if (mb >= 1024) return `${(mb / 1024).toFixed(1)} GB`;
  return `${mb} MB`;
}

function setGauge(percent) {
  const p = Math.min(Math.max(percent, 0), 100);
  const offset = GAUGE_CIRCUMFERENCE - (p / 100) * GAUGE_CIRCUMFERENCE;
  gaugeFill.style.strokeDashoffset = offset;
  gaugePercent.textContent = `${p}%`;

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

function refreshMemory() {
  if (!bridge) return;
  try {
    const mem = JSON.parse(bridge.getMemoryStatus());
    setGauge(mem.used_percent);

    statAvail.textContent = formatBytesMB(mem.avail_phys_mb);
    statUsed.textContent = formatBytesMB(mem.used_phys_mb);
    statCached.textContent = formatBytesMB(mem.cached_mb);
    statTotal.textContent = formatBytesMB(mem.total_phys_mb);

    const total = Math.max(mem.total_phys_mb, 1);
    barAvail.style.width = `${Math.min(100, (mem.avail_phys_mb / total) * 100)}%`;
    barUsed.style.width = `${mem.used_percent}%`;
    barCached.style.width = `${Math.min(100, (mem.cached_mb / total) * 100)}%`;
  } catch (err) {
    console.error('refreshMemory failed:', err);
  }
}

function refreshApps() {
  if (!bridge) return;
  try {
    const data = JSON.parse(bridge.getTopApps(10));
    usageNotice.classList.toggle('hidden', !!data.has_usage_permission);

    const apps = data.apps || [];
    appList.replaceChildren();
    if (apps.length === 0) {
      const empty = document.createElement('div');
      empty.className = 'process-loading';
      empty.textContent = 'No user background apps found.';
      appList.appendChild(empty);
      return;
    }

    const frag = document.createDocumentFragment();
    for (const app of apps) {
      const excluded = excludedPackages.includes(app.package_name);
      const row = document.createElement('div');
      row.className = 'process-row';

      const meta = document.createElement('div');
      meta.className = 'proc-meta';

      const nameEl = document.createElement('span');
      nameEl.className = 'process-name';
      nameEl.textContent = app.label;

      const pkgEl = document.createElement('span');
      pkgEl.className = 'process-pkg';
      pkgEl.textContent = `${app.package_name} · ${app.status}`;

      meta.append(nameEl, pkgEl);

      const actions = document.createElement('div');
      actions.style.display = 'flex';
      actions.style.gap = '6px';
      actions.style.flexShrink = '0';

      const infoBtn = document.createElement('button');
      infoBtn.type = 'button';
      infoBtn.className = 'btn-proc-exclude btn-app-info';
      infoBtn.title = 'Open App Info to Force Stop';
      infoBtn.textContent = '⚙️';
      infoBtn.addEventListener('click', () => {
        if (app.package_name && bridge && bridge.openAppInfo) {
          bridge.openAppInfo(app.package_name);
        }
      });

      const exBtn = document.createElement('button');
      exBtn.type = 'button';
      exBtn.className = `btn-proc-exclude ${excluded ? 'excluded' : ''}`;
      exBtn.textContent = excluded ? 'Excluded ✓' : '🛡️ Exclude';
      exBtn.addEventListener('click', () => {
        const pkg = app.package_name;
        if (!pkg) return;
        if (excludedPackages.includes(pkg)) {
          excludedPackages = excludedPackages.filter((p) => p !== pkg);
        } else {
          excludedPackages.push(pkg);
        }
        renderExclusions();
        refreshApps();
        persistSettings();
      });

      actions.append(infoBtn, exBtn);
      row.append(meta, actions);
      frag.appendChild(row);
    }
    appList.appendChild(frag);
  } catch (err) {
    console.error('refreshApps failed:', err);
  }
}

let feedbackTimer = null;

function renderExclusions() {
  excludeList.replaceChildren();
  if (excludedPackages.length === 0) {
    const empty = document.createElement('span');
    empty.className = 'exclude-empty';
    empty.textContent = 'No excluded apps';
    excludeList.appendChild(empty);
    return;
  }
  const frag = document.createDocumentFragment();
  excludedPackages.forEach((pkg, idx) => {
    const chip = document.createElement('span');
    chip.className = 'exclude-chip';

    const label = document.createElement('span');
    label.textContent = pkg;

    const btn = document.createElement('button');
    btn.type = 'button';
    btn.textContent = '×';
    btn.addEventListener('click', () => {
      excludedPackages.splice(idx, 1);
      renderExclusions();
      refreshApps();
      persistSettings();
    });

    chip.append(label, btn);
    frag.appendChild(chip);
  });
  excludeList.appendChild(frag);
}

function triggerClean() {
  if (isCleaning || !bridge) return;
  isCleaning = true;
  cleanBtn.disabled = true;
  cleanBtn.querySelector('.btn-title').textContent = 'OPTIMIZING...';
  cleanBtn.querySelector('.btn-spinner').classList.remove('hidden');

  setTimeout(() => {
    try {
      const payload = JSON.stringify({
        clean_background_apps: optBgApps.checked,
        clean_runtime_heap: optRuntimeHeap.checked,
        excluded_packages: excludedPackages,
      });
      const res = JSON.parse(bridge.cleanMemory(payload));
      feedbackBanner.classList.remove('hidden');
      if (res.freed_mb > 0) {
        feedbackIcon.textContent = '✨';
        feedbackText.textContent = `Reclaimed ${formatBytesMB(res.freed_mb)} (${res.killed_apps} apps trimmed) in ${res.duration_ms}ms!`;
      } else {
        feedbackIcon.textContent = '⚡';
        feedbackText.textContent = `Trimmed ${res.killed_apps} background apps in ${res.duration_ms}ms!`;
      }
      refreshMemory();
      refreshApps();
      if (feedbackTimer) clearTimeout(feedbackTimer);
      feedbackTimer = setTimeout(() => {
        feedbackBanner.classList.add('hidden');
        feedbackTimer = null;
      }, 5000);
    } catch (err) {
      console.error('clean failed:', err);
    } finally {
      isCleaning = false;
      cleanBtn.disabled = false;
      cleanBtn.querySelector('.btn-title').textContent = 'PURGE & OPTIMIZE';
      cleanBtn.querySelector('.btn-spinner').classList.add('hidden');
    }
  }, 50);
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

function persistSettings() {
  if (!bridge) return;
  const payload = JSON.stringify({
    auto_interval_enabled: optAutoInterval.checked,
    auto_interval_minutes: Number(autoIntervalSlider.value),
    auto_threshold_enabled: optAutoThreshold.checked,
    auto_threshold_free_percent: Number(autoThresholdSlider.value),
    clean_background_apps: optBgApps.checked,
    clean_runtime_heap: optRuntimeHeap.checked,
    notify_after_clean: optNotify.checked,
    accepted_agreement: acceptedAgreement,
    excluded_packages: excludedPackages,
  });
  bridge.saveSettings(payload);
}

function loadInitialSettings() {
  if (!bridge) {
    renderExclusions();
    updateSliderLabels();
    return;
  }
  try {
    const s = JSON.parse(bridge.getSettings());
    optAutoInterval.checked = s.auto_interval_enabled;
    autoIntervalSlider.value = s.auto_interval_minutes;
    optAutoThreshold.checked = s.auto_threshold_enabled;
    autoThresholdSlider.value = s.auto_threshold_free_percent;
    optBgApps.checked = s.clean_background_apps;
    optRuntimeHeap.checked = s.clean_runtime_heap;
    optNotify.checked = s.notify_after_clean;
    acceptedAgreement = !!s.accepted_agreement;
    policyModal.classList.toggle('hidden', acceptedAgreement);
    excludedPackages = Array.isArray(s.excluded_packages) ? s.excluded_packages : [];
    updateSliderLabels();
    renderExclusions();
  } catch (err) {
    console.error('loadInitialSettings failed:', err);
  }
}

cleanBtn.addEventListener('click', triggerClean);
refreshAppsBtn.addEventListener('click', refreshApps);
grantUsageBtn.addEventListener('click', () => bridge && bridge.requestUsagePermission());
openPolicyBtn.addEventListener('click', () => policyModal.classList.remove('hidden'));
acceptPolicyBtn.addEventListener('click', () => {
  acceptedAgreement = true;
  policyModal.classList.add('hidden');
  persistSettings();
});

[optBgApps, optRuntimeHeap, optNotify, optAutoInterval, optAutoThreshold].forEach((el) => {
  el.addEventListener('change', persistSettings);
});

[autoIntervalSlider, autoThresholdSlider].forEach((slider) => {
  slider.addEventListener('input', updateSliderLabels);
  slider.addEventListener('change', persistSettings);
});

let memTimer = null;
function startPolling() {
  if (!memTimer) {
    refreshMemory();
    memTimer = setInterval(refreshMemory, 2000);
  }
}
function stopPolling() {
  if (memTimer) {
    clearInterval(memTimer);
    memTimer = null;
  }
}

document.addEventListener('visibilitychange', () => {
  if (document.hidden) stopPolling();
  else {
    startPolling();
    refreshApps();
  }
});

loadInitialSettings();
refreshApps();
startPolling();
