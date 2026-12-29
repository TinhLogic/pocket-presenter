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
  const hostAdbCommand = document.getElementById('hostAdbCommand');
  const hostBtnStartFullscreen = document.getElementById('hostBtnStartFullscreen');
  const hostBtnStartWindow = document.getElementById('hostBtnStartWindow');
  const hostTitlebarDrag = document.getElementById('hostTitlebarDrag');

  const isDesktopApp =
    new URLSearchParams(window.location.search).get('desktop') === '1';
  if (isDesktopApp) {
    document.documentElement.setAttribute('data-macos-vibrancy', 'true');
    if (hostTitlebarDrag) {
      hostTitlebarDrag.hidden = false;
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
      hostOtpModalCountdown.textContent = 'Đang đồng bộ…';
      return;
    }
    const remSec = Math.max(0, Math.ceil((otpExpiresAtMs - Date.now()) / 1000));
    const m = String(Math.floor(remSec / 60)).padStart(2, '0');
    const s = String(remSec % 60).padStart(2, '0');
    hostOtpModalCountdown.textContent = `Hết hạn sau ${m}:${s}`;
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

    otpEnabled = Boolean(data.otpEnabled);
    otpExpiresAtMs = Number(data.otpExpiresAtMs || 0);
    currentPairingStatus = data.pairingStatus || 'active';

    if (data.qrUsed) {
      hostQrBox?.classList.add('is-locked');
      hostQrImg.hidden = true;
      hostQrImg.removeAttribute('src');
      hostQrLockedPanel.hidden = false;
      if (currentPairingStatus === 'qr_claimed') {
        hostQrLockedTitle.textContent = 'Đã quét QR — chờ nhập OTP';
        hostQrLockedDesc.textContent =
          'Nhập mã OTP hiển thị trên máy Mac để hoàn tất kết nối';
      } else {
        hostQrLockedTitle.textContent = 'Đã kết nối phiên hiện tại';
        hostQrLockedDesc.textContent =
          'Mã QR đã khóa để không thể quét lại';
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
      sessionCount === 0 && currentPairingStatus === 'active';
    if (hostAdbCommand && data.port) {
      hostAdbCommand.textContent = `adb reverse tcp:${data.port} tcp:${data.port}`;
    }
    updateOtpCountdown();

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
        hostBtnStartFullscreen.textContent = 'Tắt toàn màn hình';
        hostBtnStartFullscreen.dataset.action = 'exit_show';
        hostBtnStartWindow.hidden = true;
        hostBtnStartWindow.textContent = 'Trình chiếu trong cửa sổ';
      } else {
        hostBtnStartFullscreen.disabled = !st.canLaunchPowerPoint;
        hostBtnStartFullscreen.textContent =
          st.source === 'pptx-file'
            ? 'Mở & trình chiếu toàn màn hình'
            : 'Trình chiếu toàn màn hình';
        hostBtnStartFullscreen.dataset.action = 'start_fullscreen';
        hostBtnStartWindow.hidden = !st.canLaunchPowerPoint;
        hostBtnStartWindow.disabled = !st.canLaunchPowerPoint;
        hostBtnStartWindow.textContent = 'Trình chiếu trong cửa sổ';
      }

      if (st.source === 'powerpoint-live') {
        hostSourceStatus.textContent = st.slideShowActive
          ? 'Đang trình chiếu trên PowerPoint'
          : 'Đã kết nối PowerPoint — đang soạn thảo';
      } else if (st.source === 'pptx-file') {
        hostSourceStatus.textContent = 'Đã nạp tệp .pptx — chưa trình chiếu';
      } else {
        hostSourceStatus.textContent = st.powerpointRunning
          ? 'Chưa mở bài trong PowerPoint'
          : 'Chưa có bài thuyết trình';
      }
    }

    endpointOptions = (data.endpoints || []).map((ep) => ({
      label: `${ep.label} — ${ep.url}`,
      url: ep.url,
    }));
    endpointOptions.push({
      label: `Cáp USB (adb reverse) — ${data.protocol}://localhost:${data.port}`,
      url: `${data.protocol}://localhost:${data.port}`,
    });

    selectedBaseUrl = data.selectedBaseUrl;
    netHiddenInput.value = selectedBaseUrl;
    const currentOpt =
      endpointOptions.find((o) => o.url === selectedBaseUrl) || endpointOptions[0];
    if (currentOpt) {
      netSelectedText.textContent = currentOpt.label;
    }
    buildNetworkListbox();
  }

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

  const wsProto = window.location.protocol === 'https:' ? 'wss:' : 'ws:';
  const ws = new WebSocket(`${wsProto}//${window.location.host}/ws?role=host`);

  ws.addEventListener('message', (event) => {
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

  hostBtnShowOtpModal.addEventListener('click', openHostOtpModal);
  hostModalBtnClose.addEventListener('click', closeHostOtpModal);
  hostModalBtnCloseIcon.addEventListener('click', closeHostOtpModal);
  hostOtpModalBackdrop.addEventListener('click', (e) => {
    if (e.target === hostOtpModalBackdrop) {
      closeHostOtpModal();
    }
  });
  document.addEventListener('keydown', (e) => {
    if (e.key === 'Escape' && !hostOtpModalBackdrop.hidden) {
      closeHostOtpModal();
    }
  });

  async function resetSessionAndCreateQr(triggerBtn) {
    triggerBtn.disabled = true;
    try {
      await fetch('/api/host/revoke-sessions', { method: 'POST' });
      otpModalDismissed = false;
    } finally {
      triggerBtn.disabled = false;
    }
    await refreshHostInfo();
  }

  hostBtnCreateQr.addEventListener('click', () => {
    void resetSessionAndCreateQr(hostBtnCreateQr);
  });

  hostBtnRevokeSessions.addEventListener('click', () => {
    void resetSessionAndCreateQr(hostBtnRevokeSessions);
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
    if (ws.readyState !== WebSocket.OPEN) return;
    hostBtnStartFullscreen.disabled = true;
    if (hostBtnStartFullscreen.dataset.action === 'exit_show') {
      hostBtnStartFullscreen.textContent = 'Đang tắt…';
      ws.send(JSON.stringify({ type: 'exit_show' }));
    } else {
      hostBtnStartFullscreen.textContent = 'Đang mở PowerPoint…';
      ws.send(JSON.stringify({ type: 'start_show', mode: 'fullscreen' }));
    }
    scheduleShowActionReset();
  });

  hostBtnStartWindow.addEventListener('click', () => {
    if (ws.readyState !== WebSocket.OPEN) return;
    hostBtnStartWindow.disabled = true;
    hostBtnStartWindow.textContent = 'Đang mở cửa sổ…';
    ws.send(JSON.stringify({ type: 'start_show', mode: 'window' }));
    scheduleShowActionReset();
  });

  async function uploadPptxFile(file) {
    if (!file || !file.name.toLowerCase().endsWith('.pptx')) {
      uploadStatusText.textContent = 'Vui lòng chọn tệp định dạng .pptx';
      return;
    }
    uploadStatusText.textContent = `Đang đọc ${file.name}…`;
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
      uploadStatusText.textContent = `Đã nạp ${out.deckName} (${out.totalSlides} slide) — bấm trình chiếu để bắt đầu`;
      void refreshHostInfo();
    } else {
      uploadStatusText.textContent = 'Không đọc được tệp .pptx này';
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

  void refreshHostInfo();
  window.setInterval(updateOtpCountdown, 1000);
  window.setInterval(refreshHostInfo, 4000);
})();
