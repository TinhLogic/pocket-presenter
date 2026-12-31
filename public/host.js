(() => {
  'use strict';

  const hostQrBox = document.querySelector('.qr-box');
  const hostQrImg = document.getElementById('hostQrImg');
  const hostQrLockedPanel = document.getElementById('hostQrLockedPanel');
  const hostQrLockedTitle = document.getElementById('hostQrLockedTitle');
  const hostQrLockedDesc = document.getElementById('hostQrLockedDesc');
  const hostBtnShowOtpModal = document.getElementById('hostBtnShowOtpModal');
  const hostBtnCreateQr = document.getElementById('hostBtnCreateQr');
  const hostAuthActions = document.getElementById('hostAuthActions');
  const hostBtnRevokeSessions = document.getElementById('hostBtnRevokeSessions');
  const hostOtpModalBackdrop = document.getElementById('hostOtpModalBackdrop');
  const hostOtpModalCode = document.getElementById('hostOtpModalCode');
  const hostOtpModalCountdown = document.getElementById('hostOtpModalCountdown');
  const hostModalBtnClose = document.getElementById('hostModalBtnClose');
  const hostModalBtnCloseIcon = document.getElementById('hostModalBtnCloseIcon');
  const hostSourceStatus = document.getElementById('hostSourceStatus');
  const hostDeckName = document.getElementById('hostDeckName');
  const hostSlideProgress = document.getElementById('hostSlideProgress');
  const hostBtnStartFullscreen = document.getElementById('hostBtnStartFullscreen');
  const hostBtnStartWindow = document.getElementById('hostBtnStartWindow');
  const hostBtnAbout = document.getElementById('hostBtnAbout');
  const hostAboutBackdrop = document.getElementById('hostAboutBackdrop');
  const hostAboutBtnClose = document.getElementById('hostAboutBtnClose');
  const hostAboutVersion = document.getElementById('hostAboutVersion');
  const hostAboutAuthor = document.getElementById('hostAboutAuthor');
  const hostTitlebarDrag = document.getElementById('hostTitlebarDrag');
  const hostTabs = Array.from(document.querySelectorAll('.host-tab'));
  const hostMediaNotice = document.getElementById('hostMediaNotice');
  const hostRememberSwitch = document.getElementById('hostRememberSwitch');
  const hostTrustedList = document.getElementById('hostTrustedList');
  const hostTrustedEmpty = document.getElementById('hostTrustedEmpty');
  const hostBtnForgetAll = document.getElementById('hostBtnForgetAll');
  const hostWeatherForm = document.getElementById('hostWeatherForm');
  const hostWeatherCity = document.getElementById('hostWeatherCity');
  const hostWeatherHint = document.getElementById('hostWeatherHint');
  const hostBtnSaveCity = document.getElementById('hostBtnSaveCity');

  const isDesktopApp =
    new URLSearchParams(window.location.search).get('desktop') === '1';
  const isWindowsDesktop =
    isDesktopApp && /Windows/i.test(navigator.userAgent);
  if (isDesktopApp) {
    if (isWindowsDesktop) {
      document.documentElement.setAttribute('data-desktop-platform', 'windows');
    } else {
      document.documentElement.setAttribute('data-macos-vibrancy', 'true');
      if (hostTitlebarDrag) {
        hostTitlebarDrag.hidden = false;
      }
    }
  }

  const netSelectRoot = document.getElementById('netSelectRoot');
  const netHiddenInput = document.getElementById('netHiddenInput');
  const netTrigger = document.getElementById('netTrigger');
  const netSelectedText = document.getElementById('netSelectedText');
  const netListbox = document.getElementById('netListbox');

  const pptxDropzone = document.getElementById('pptxDropzone');
  const pptxFileInput = document.getElementById('pptxFileInput');
  const uploadStatusText = document.getElementById('uploadStatusText');

  let selectedBaseUrl = '';
  /** @type {Array<{label: string, url: string}>} */
  let endpointOptions = [];
  let otpExpiresAtMs = 0;
  let otpEnabled = true;
  let currentPairingStatus = 'active';
  let lastPairingStatus = '';
  let showActionResetTimer = 0;
  let otpModalDismissed = false;

  function openHostOtpModal() {
    otpModalDismissed = false;
    hostOtpModalBackdrop.hidden = false;
    hostModalBtnClose.focus();
  }

  function closeHostOtpModal() {
    otpModalDismissed = true;
    hostOtpModalBackdrop.hidden = true;
  }

  function updateOtpCountdown() {
    if (!otpEnabled || currentPairingStatus !== 'qr_claimed') {
      return;
    }
    if (!otpExpiresAtMs) {
      hostOtpModalCountdown.textContent = t('Đang đồng bộ…');
      return;
    }
    const remSec = Math.max(0, Math.ceil((otpExpiresAtMs - Date.now()) / 1000));
    const m = String(Math.floor(remSec / 60)).padStart(2, '0');
    const s = String(remSec % 60).padStart(2, '0');
    hostOtpModalCountdown.textContent = t('Hết hạn sau {time}', { time: `${m}:${s}` });
    if (remSec === 0) {
      otpExpiresAtMs = 0;
      void refreshHostInfo();
    }
  }

  async function refreshHostInfo() {
    const qs = selectedBaseUrl
      ? `?baseUrl=${encodeURIComponent(selectedBaseUrl)}`
      : '';
    const res = await fetch(`/api/host/info${qs}`);
    if (!res.ok) return;
    const data = await res.json();

    hostAboutVersion.textContent = data.app.version;
    hostAboutAuthor.textContent = data.app.author;

    otpEnabled = Boolean(data.otpEnabled);
    otpExpiresAtMs = Number(data.otpExpiresAtMs || 0);
    currentPairingStatus = data.pairingStatus || 'active';

    if (data.qrUsed) {
      hostQrBox?.classList.add('is-locked');
      hostQrImg.hidden = true;
      hostQrImg.removeAttribute('src');
      hostQrLockedPanel.hidden = false;
      if (currentPairingStatus === 'qr_claimed') {
        hostQrLockedTitle.textContent = t('Đã quét QR — đang chờ OTP');
        hostQrLockedDesc.textContent =
          t('Nhập mã OTP trên màn hình để hoàn tất kết nối');
      } else {
        hostQrLockedTitle.textContent = t('Thiết bị đã kết nối');
        hostQrLockedDesc.textContent =
          t('Mã QR đã khóa để tránh quét lại');
      }
    } else {
      hostQrBox?.classList.remove('is-locked');
      hostQrLockedPanel.hidden = true;
      hostQrImg.hidden = false;
      if (data.qrDataUrl) {
        hostQrImg.src = data.qrDataUrl;
      }
    }

    const isOtpRequested =
      otpEnabled && currentPairingStatus === 'qr_claimed' && Boolean(data.pin);

    if (isOtpRequested) {
      hostOtpModalCode.textContent = String(data.pin);
      hostBtnShowOtpModal.hidden = false;
      if (lastPairingStatus !== 'qr_claimed') {
        otpModalDismissed = false;
      }
      if (!otpModalDismissed) {
        hostOtpModalBackdrop.hidden = false;
      }
    } else {
      hostOtpModalCode.textContent = '------';
      hostBtnShowOtpModal.hidden = true;
      otpModalDismissed = false;
      hostOtpModalBackdrop.hidden = true;
    }
    lastPairingStatus = currentPairingStatus;
    const sessionCount = Number(data.activeSessions ?? 0);
    hostAuthActions.hidden = !otpEnabled;
    hostBtnRevokeSessions.disabled =
      sessionCount === 0 &&
      currentPairingStatus === 'active' &&
      Number(data.externalClients ?? 0) === 0;
    updateOtpCountdown();
    renderMediaNotice(data.mediaIssue);
    renderTrustedDevices(data.trustedDevices);
    renderSettings(data.settings, data.weather);

    const st = data.state;
    if (st) {
      if (showActionResetTimer) {
        clearTimeout(showActionResetTimer);
        showActionResetTimer = 0;
      }
      hostDeckName.textContent = st.deckName || '—';
      hostSlideProgress.textContent = `${st.currentSlide} / ${st.totalSlides}`;

      if (st.source === 'powerpoint-live' && st.slideShowActive) {
        hostBtnStartFullscreen.disabled = false;
        hostBtnStartFullscreen.textContent = t('Thoát toàn màn hình');
        hostBtnStartFullscreen.dataset.action = 'exit_show';
        hostBtnStartWindow.hidden = true;
        hostBtnStartWindow.textContent = t('Chiếu trong cửa sổ');
      } else {
        hostBtnStartFullscreen.disabled = !st.canLaunchPowerPoint;
        hostBtnStartFullscreen.textContent =
          st.source === 'pptx-file'
            ? t('Mở & chiếu toàn màn hình')
            : t('Chiếu toàn màn hình');
        hostBtnStartFullscreen.dataset.action = 'start_fullscreen';
        hostBtnStartWindow.hidden = !st.canLaunchPowerPoint;
        hostBtnStartWindow.disabled = !st.canLaunchPowerPoint;
        hostBtnStartWindow.textContent = t('Chiếu trong cửa sổ');
      }

      if (st.source === 'powerpoint-live') {
        hostSourceStatus.textContent = st.slideShowActive
          ? t('Đang chiếu trên PowerPoint')
          : t('Đã kết nối PowerPoint — đang chỉnh sửa');
      } else if (st.source === 'pptx-file') {
        hostSourceStatus.textContent = t('Đã mở file .pptx — chưa chiếu');
      } else {
        hostSourceStatus.textContent = st.powerpointRunning
          ? t('Chưa mở bài trong PowerPoint')
          : t('Chưa có bài');
      }
    }

    endpointOptions = (data.endpoints || []).map((ep) => ({
      label: ep.label,
      url: ep.url,
    }));

    selectedBaseUrl = data.selectedBaseUrl;
    netHiddenInput.value = selectedBaseUrl;
    const currentOpt =
      endpointOptions.find((o) => o.url === selectedBaseUrl) || endpointOptions[0];
    if (currentOpt) {
      netSelectedText.textContent = currentOpt.label;
    }
    buildNetworkListbox();
  }

  function mediaIssueText(issue) {
    if (issue.kind === 'automation') {
      return t(
        'Chưa đọc được nhạc từ {app}. Mở System Settings → Privacy & Security → Automation và cho phép Pocket Box',
        { app: issue.app }
      );
    }
    if (issue.kind === 'accessibility') {
      return t(
        'Để bấm phát hoặc chuyển bài trong trình duyệt, mở System Settings → Privacy & Security → Accessibility và cho phép Pocket Box'
      );
    }
    return issue.app === 'Safari'
      ? t(
          'Muốn hiện ảnh bìa và tua nhạc từ Safari, mở Safari → Settings → Developer và bật Allow JavaScript from Apple Events'
        )
      : t(
          'Muốn hiện ảnh bìa và tua nhạc từ Chrome, mở menu View → Developer và bật Allow JavaScript from Apple Events'
        );
  }

  function renderMediaNotice(issue) {
    const text = issue ? mediaIssueText(issue) : '';
    if (hostMediaNotice.textContent !== text) hostMediaNotice.textContent = text;
    hostMediaNotice.hidden = !issue;
  }

  const lastSeenFormat = new Intl.DateTimeFormat(
    document.documentElement.lang === 'en' ? 'en-US' : 'vi-VN',
    { dateStyle: 'medium', timeStyle: 'short' }
  );
  let trustedDevicesKey = '';

  function deviceDetail(device) {
    if (!device.connected) {
      return t('Lần cuối: {time}', { time: lastSeenFormat.format(device.lastSeenMs) });
    }
    return device.battery
      ? t('Đang kết nối · Pin {percent}%', { percent: device.battery.percent })
      : t('Đang kết nối');
  }

  function renderTrustedDevices(devices) {
    // Chỉ dựng lại khi có thay đổi, để không mất tiêu điểm bàn phím ở mỗi nhịp cập nhật
    const key = JSON.stringify(devices);
    if (key === trustedDevicesKey) return;
    trustedDevicesKey = key;
    hostTrustedEmpty.hidden = devices.length > 0;
    hostBtnForgetAll.hidden = devices.length === 0;
    hostTrustedList.replaceChildren(
      ...devices.map((device) => {
        const item = document.createElement('li');
        item.className = 'host-device';
        const text = document.createElement('span');
        text.className = 'setting-label-group';
        const label = document.createElement('span');
        label.className = 'setting-label';
        label.textContent = device.label;
        const detail = document.createElement('span');
        detail.className = 'setting-hint';
        detail.textContent = deviceDetail(device);
        text.append(label, detail);
        const forget = document.createElement('button');
        forget.type = 'button';
        forget.className = 'secondary-btn';
        forget.textContent = t('Quên thiết bị');
        forget.setAttribute('aria-label', t('Quên {device}', { device: device.label }));
        forget.addEventListener('click', () => void forgetDevices(forget, device.id));
        item.append(text, forget);
        return item;
      })
    );
  }

  function postJson(path, body) {
    return fetch(path, {
      method: 'POST',
      headers: { 'Content-Type': 'application/json' },
      body: JSON.stringify(body),
    });
  }

  async function forgetDevices(triggerBtn, deviceId) {
    triggerBtn.disabled = true;
    try {
      await postJson('/api/host/forget-devices', deviceId ? { deviceId } : {});
    } finally {
      triggerBtn.disabled = false;
    }
    await refreshHostInfo();
  }

  hostBtnForgetAll.addEventListener('click', () => void forgetDevices(hostBtnForgetAll));

  /** Tên thành phố đang lưu, để biết người dùng có đang gõ dở hay không. */
  let savedCity = '';
  let weatherError = '';

  function weatherHint(weather) {
    const shown = { place: weather.place, temperature: Math.round(weather.temperature) };
    if (weather.source === 'default') {
      return t(
        'Đang dùng mặc định: {place}, {temperature}°C. Hãy cho phép Pocket Box dùng vị trí trong cài đặt của máy, hoặc nhập tên thành phố',
        shown
      );
    }
    if (weather.source === 'network') {
      return t(
        'Đang đoán theo mạng: {place}, {temperature}°C, có thể sai. Hãy cho phép Pocket Box dùng vị trí trong cài đặt của máy, hoặc nhập tên thành phố',
        shown
      );
    }
    if (weather.source === 'chosen') {
      return t('Đang hiện: {place}, {temperature}°C. Để trống để theo vị trí của máy tính', shown);
    }
    // Windows chỉ cho biết tọa độ, không kèm tên nơi
    return weather.place
      ? t('Đang theo vị trí của máy tính: {place}, {temperature}°C', shown)
      : t('Đang theo vị trí của máy tính, {temperature}°C', { temperature: shown.temperature });
  }

  function renderSettings(settings, weather) {
    hostRememberSwitch.setAttribute('aria-checked', settings.rememberDevices ? 'true' : 'false');
    const city = settings.weatherCity || '';
    if (hostWeatherCity.value === savedCity) hostWeatherCity.value = city;
    savedCity = city;
    let hint = t('Để trống để theo vị trí của máy tính. Số liệu từ Open-Meteo');
    if (weatherError) hint = weatherError;
    else if (weather) hint = weatherHint(weather);
    if (hostWeatherHint.textContent !== hint) hostWeatherHint.textContent = hint;
  }

  hostRememberSwitch.addEventListener('click', async () => {
    const next = hostRememberSwitch.getAttribute('aria-checked') !== 'true';
    hostRememberSwitch.setAttribute('aria-checked', next ? 'true' : 'false');
    await postJson('/api/host/settings', { rememberDevices: next }).catch(() => {});
    await refreshHostInfo();
  });

  hostWeatherForm.addEventListener('submit', async (e) => {
    e.preventDefault();
    hostBtnSaveCity.disabled = true;
    weatherError = '';
    try {
      const res = await postJson('/api/host/settings', { weatherCity: hostWeatherCity.value });
      if (res.ok) {
        savedCity = hostWeatherCity.value;
      } else {
        const err = await res.json().catch(() => ({}));
        weatherError = err.error || t('Chưa lưu được, hãy thử lại');
      }
    } catch {
      weatherError = t('Chưa lưu được, hãy thử lại');
    } finally {
      hostBtnSaveCity.disabled = false;
      hostWeatherCity.setAttribute('aria-invalid', weatherError ? 'true' : 'false');
    }
    await refreshHostInfo();
  });

  function selectTab(tab) {
    for (const other of hostTabs) {
      const selected = other === tab;
      other.setAttribute('aria-selected', selected ? 'true' : 'false');
      other.tabIndex = selected ? 0 : -1;
      document.getElementById(other.getAttribute('aria-controls')).hidden = !selected;
    }
  }

  hostTabs.forEach((tab, idx) => {
    tab.addEventListener('click', () => selectTab(tab));
    tab.addEventListener('keydown', (e) => {
      if (e.key !== 'ArrowRight' && e.key !== 'ArrowLeft') return;
      e.preventDefault();
      const step = e.key === 'ArrowRight' ? 1 : -1;
      const next = hostTabs[(idx + step + hostTabs.length) % hostTabs.length];
      selectTab(next);
      next.focus();
    });
  });

  function buildNetworkListbox() {
    netListbox.replaceChildren();
    endpointOptions.forEach((opt) => {
      const li = document.createElement('li');
      li.className = 'custom-select-option';
      li.setAttribute('role', 'option');
      const isSel = opt.url === selectedBaseUrl;
      li.setAttribute('aria-selected', isSel ? 'true' : 'false');
      li.textContent = opt.label;
      li.addEventListener('click', () => {
        selectedBaseUrl = opt.url;
        netListbox.hidden = true;
        netTrigger.setAttribute('aria-expanded', 'false');
        void refreshHostInfo();
      });
      netListbox.appendChild(li);
    });
  }

  netTrigger.addEventListener('click', () => {
    const opening = netListbox.hidden;
    netListbox.hidden = !opening;
    netTrigger.setAttribute('aria-expanded', opening ? 'true' : 'false');
  });

  document.addEventListener('click', (e) => {
    if (!netListbox.hidden && !netSelectRoot.contains(e.target)) {
      netListbox.hidden = true;
      netTrigger.setAttribute('aria-expanded', 'false');
    }
  });

  /** @type {WebSocket | null} */
  let socket = null;

  function connectWebSocket() {
    const wsProto = window.location.protocol === 'https:' ? 'wss:' : 'ws:';
    socket = new WebSocket(`${wsProto}//${window.location.host}/ws?role=host`);

    socket.addEventListener('message', (event) => {
      try {
        const msg = JSON.parse(event.data);
        if (msg.type === 'auth_updated' && msg.reopenOtpModal) {
          otpModalDismissed = false;
        }
      } catch {
        // Bỏ qua nếu không phải JSON
      }
      void refreshHostInfo();
    });

    // Tạm dừng rồi bật lại server không tải lại trang này nên phải tự kết nối lại
    socket.addEventListener('close', () => {
      window.setTimeout(connectWebSocket, 1500);
    });
  }

  function sendAction(payload) {
    if (socket?.readyState !== WebSocket.OPEN) return false;
    socket.send(JSON.stringify(payload));
    return true;
  }

  hostBtnShowOtpModal.addEventListener('click', openHostOtpModal);
  hostModalBtnClose.addEventListener('click', closeHostOtpModal);
  hostModalBtnCloseIcon.addEventListener('click', closeHostOtpModal);
  hostOtpModalBackdrop.addEventListener('click', (e) => {
    if (e.target === hostOtpModalBackdrop) {
      closeHostOtpModal();
    }
  });
  document.addEventListener('keydown', (e) => {
    if (e.key !== 'Escape') return;
    if (!hostOtpModalBackdrop.hidden) {
      closeHostOtpModal();
    } else if (!hostAboutBackdrop.hidden) {
      closeHostAbout();
    }
  });

  function closeHostAbout() {
    hostAboutBackdrop.hidden = true;
    hostBtnAbout.focus();
  }

  hostBtnAbout.addEventListener('click', () => {
    hostAboutBackdrop.hidden = false;
    hostAboutBtnClose.focus();
  });
  hostAboutBtnClose.addEventListener('click', closeHostAbout);
  hostAboutBackdrop.addEventListener('click', (e) => {
    if (e.target === hostAboutBackdrop) closeHostAbout();
  });
  for (const btn of document.querySelectorAll('[data-project-link]')) {
    btn.addEventListener('click', () => {
      void fetch('/api/host/open-link', {
        method: 'POST',
        headers: { 'Content-Type': 'application/json' },
        body: JSON.stringify({ link: btn.dataset.projectLink }),
      });
    });
  }

  async function resetPairing(triggerBtn, path) {
    triggerBtn.disabled = true;
    try {
      await fetch(path, { method: 'POST' });
      otpModalDismissed = false;
    } finally {
      triggerBtn.disabled = false;
    }
    await refreshHostInfo();
  }

  hostBtnCreateQr.addEventListener('click', () => {
    // Chỉ đổi mã để ghép thêm thiết bị, thiết bị đã nhớ vẫn giữ kết nối
    void resetPairing(hostBtnCreateQr, '/api/host/rotate-pairing');
  });

  hostBtnRevokeSessions.addEventListener('click', () => {
    void resetPairing(hostBtnRevokeSessions, '/api/host/revoke-sessions');
  });

  function scheduleShowActionReset() {
    if (showActionResetTimer) {
      clearTimeout(showActionResetTimer);
    }
    showActionResetTimer = setTimeout(() => {
      showActionResetTimer = 0;
      void refreshHostInfo();
    }, 4500);
  }

  hostBtnStartFullscreen.addEventListener('click', () => {
    const isExit = hostBtnStartFullscreen.dataset.action === 'exit_show';
    const sent = sendAction(
      isExit ? { type: 'exit_show' } : { type: 'start_show', mode: 'fullscreen' }
    );
    if (!sent) return;
    hostBtnStartFullscreen.disabled = true;
    hostBtnStartFullscreen.textContent = isExit ? t('Đang thoát…') : t('Đang mở PowerPoint…');
    scheduleShowActionReset();
  });

  hostBtnStartWindow.addEventListener('click', () => {
    if (!sendAction({ type: 'start_show', mode: 'window' })) return;
    hostBtnStartWindow.disabled = true;
    hostBtnStartWindow.textContent = t('Đang mở…');
    scheduleShowActionReset();
  });

  async function uploadPptxFile(file) {
    if (!file || !file.name.toLowerCase().endsWith('.pptx')) {
      uploadStatusText.textContent = t('Hãy chọn file định dạng .pptx');
      return;
    }
    uploadStatusText.textContent = t('Đang tải {file}…', { file: file.name });
    const buf = await file.arrayBuffer();
    const res = await fetch('/api/host/upload-pptx', {
      method: 'POST',
      headers: {
        'Content-Type': 'application/octet-stream',
        'X-File-Name': encodeURIComponent(file.name),
      },
      body: buf,
    });
    if (res.ok) {
      const out = await res.json();
      uploadStatusText.textContent = t(
        'Đã mở {deck} ({count} slide) — bấm Chiếu để bắt đầu',
        { deck: out.deckName, count: out.totalSlides }
      );
      void refreshHostInfo();
    } else {
      uploadStatusText.textContent = t('Không đọc được file .pptx này');
    }
  }

  pptxDropzone.addEventListener('click', () => pptxFileInput.click());
  pptxDropzone.addEventListener('keydown', (e) => {
    if (e.key === 'Enter' || e.key === ' ') {
      e.preventDefault();
      pptxFileInput.click();
    }
  });

  pptxFileInput.addEventListener('change', () => {
    const file = pptxFileInput.files?.[0];
    if (file) void uploadPptxFile(file);
  });

  pptxDropzone.addEventListener('dragover', (e) => {
    e.preventDefault();
    pptxDropzone.classList.add('is-dragover');
  });

  pptxDropzone.addEventListener('dragleave', () => {
    pptxDropzone.classList.remove('is-dragover');
  });

  pptxDropzone.addEventListener('drop', (e) => {
    e.preventDefault();
    pptxDropzone.classList.remove('is-dragover');
    const file = e.dataTransfer?.files?.[0];
    if (file) void uploadPptxFile(file);
  });

  for (const btn of document.querySelectorAll('[data-language]')) {
    const isCurrent = btn.dataset.language === document.documentElement.lang;
    btn.setAttribute('aria-pressed', isCurrent ? 'true' : 'false');
    btn.addEventListener('click', async () => {
      if (isCurrent) return;
      const res = await fetch('/api/host/language', {
        method: 'POST',
        headers: { 'Content-Type': 'application/json' },
        body: JSON.stringify({ language: btn.dataset.language }),
      });
      if (res.ok) window.location.reload();
    });
  }

  connectWebSocket();
  void refreshHostInfo();
  window.setInterval(() => {
    updateOtpCountdown();
    // Đang chờ OTP thì hỏi server dày hơn để đóng popup và hiện QR mới ngay khi thiết bị rớt kết nối
    if (currentPairingStatus === 'qr_claimed') void refreshHostInfo();
  }, 1000);
  window.setInterval(refreshHostInfo, 4000);
})();
