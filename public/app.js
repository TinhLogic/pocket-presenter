(() => {
  'use strict';

  const DURATION_OPTIONS = [300, 600, 900, 1200, 1800, 2700, 3600].map((value) => ({
    value,
    label: t('{minutes} phút', { minutes: value / 60 }),
  }));

  const THEME_OPTIONS = [
    { value: 'dark', label: t('Tối dịu (IPS)') },
    { value: 'oled', label: t('Đen tuyền (OLED)') },
    { value: 'light', label: t('Sáng (Phòng sáng)') },
  ];

  const THEME_META_COLORS = {
    dark: '#111316',
    oled: '#000000',
    light: '#f4f5f7',
  };

  // iPadOS Safari mặc định gửi User-Agent dạng Macintosh nên kết hợp maxTouchPoints > 1 để nhận diện đúng iPad Gen 11
  const isIpadDevice =
    /iPad/i.test(navigator.userAgent) ||
    (/Macintosh/i.test(navigator.userAgent) && (navigator.maxTouchPoints || 0) > 1);
  const isIosDevice = /iPhone|iPod/i.test(navigator.userAgent) || isIpadDevice;
  const isStandalonePwa = () =>
    Boolean('standalone' in navigator && navigator.standalone) ||
    window.matchMedia('(display-mode: standalone)').matches;

  /** @type {any | null} */
  let presenterState = null;
  /** @type {WebSocket | null} */
  let socket = null;
  let reconnectTimer = null;
  let clockOffsetMs = 0;
  let lastRenderedSlideKey = '';
  let searchQuery = '';
  let searchDebounceTimer = null;

  // Đọc cấu hình hiển thị từ URL query params (Deep Linking)
  // Mặc định chọn Đen tuyền OLED (#000000) trên iPhone 15 / 17 Pro, và Tối dịu IPS (#111316) trên Xperia XZ2 & iPad Gen 11 (IPS LCD)
  const initialParams = new URLSearchParams(window.location.search);
  const defaultDeviceTheme = isIosDevice && !isIpadDevice ? 'oled' : 'dark';
  const defaultNotesFontSize = isIpadDevice ? 24 : 22;
  const rawThemeParam = initialParams.get('theme');
  let theme =
    rawThemeParam === 'oled' || rawThemeParam === 'light' || rawThemeParam === 'dark'
      ? rawThemeParam
      : defaultDeviceTheme;
  let showPreview = initialParams.get('preview') !== '0';
  let notesFontSize = Math.min(
    36,
    Math.max(
      16,
      Number.parseInt(initialParams.get('font') || String(defaultNotesFontSize), 10) ||
        defaultNotesFontSize
    )
  );

  // Tham chiếu DOM
  const docEl = document.documentElement;

  const metaThemeColor = document.getElementById('metaThemeColor');
  const progressFill = document.getElementById('progressFill');
  const connDot = document.getElementById('connDot');
  const slideCounter = document.getElementById('slideCounter');
  const btnOpenSlides = document.getElementById('btnOpenSlides');
  const btnOpenTimer = document.getElementById('btnOpenTimer');
  const timerDisplay = document.getElementById('timerDisplay');
  const btnTogglePreview = document.getElementById('btnTogglePreview');
  const btnOpenSettings = document.getElementById('btnOpenSettings');
  const noticeBanner = document.getElementById('noticeBanner');
  const noticeText = document.getElementById('noticeText');
  const noticeActionBtn = document.getElementById('noticeActionBtn');

  const previewStrip = document.getElementById('previewStrip');
  const curPreviewBadge = document.getElementById('curPreviewBadge');
  const curPreviewFrame = document.getElementById('curPreviewFrame');
  const curSkeleton = document.getElementById('curSkeleton');
  const curPreviewImg = document.getElementById('curPreviewImg');
  const nextPreviewBadge = document.getElementById('nextPreviewBadge');
  const nextPreviewFrame = document.getElementById('nextPreviewFrame');
  const nextSkeleton = document.getElementById('nextSkeleton');
  const nextPreviewImg = document.getElementById('nextPreviewImg');
  const nextPreviewEnd = document.getElementById('nextPreviewEnd');
  const btnZoomCurrent = document.getElementById('btnZoomCurrent');
  const btnZoomNext = document.getElementById('btnZoomNext');
  const slideViewer = document.getElementById('slideViewer');
  const viewerCurImg = document.getElementById('viewerCurImg');
  const viewerNext = document.getElementById('viewerNext');
  const viewerNextImg = document.getElementById('viewerNextImg');
  const viewerCounter = document.getElementById('viewerCounter');
  const btnViewerPrev = document.getElementById('btnViewerPrev');
  const btnViewerNext = document.getElementById('btnViewerNext');
  const btnViewerClose = document.getElementById('btnViewerClose');

  const slideTitle = document.getElementById('slideTitle');
  const nextCueCaption = document.getElementById('nextCueCaption');
  const notesScrollWrap = document.getElementById('notesScrollWrap');
  const notesScroller = document.getElementById('notesScroller');
  const notesContent = document.getElementById('notesContent');

  const thumbBar = document.querySelector('.thumb-bar');
  const dockTooltip = document.getElementById('dockTooltip');
  const ctrlHoldSlots = Array.from(document.querySelectorAll('.ctrl-hold-slot'));
  const btnPrev = document.getElementById('btnPrev');
  const btnBlack = document.getElementById('btnBlack');
  const btnShowFullscreen = document.getElementById('btnShowFullscreen');
  const iconShowEnter = document.getElementById('iconShowEnter');
  const iconShowExit = document.getElementById('iconShowExit');
  const btnNext = document.getElementById('btnNext');
  const keepAwakeVideo = document.getElementById('keepAwakeVideo');
  const iosHapticLabel = document.getElementById('iosHapticLabel');

  // Modals
  const slidesBackdrop = document.getElementById('slidesBackdrop');
  const slidesDialog = document.getElementById('slidesDialog');
  const btnCloseSlides = document.getElementById('btnCloseSlides');
  const slideSearchInput = document.getElementById('slideSearchInput');
  const btnClearSearch = document.getElementById('btnClearSearch');
  const slideListContainer = document.getElementById('slideListContainer');
  const slideSearchEmpty = document.getElementById('slideSearchEmpty');
  const btnResetSearchEmpty = document.getElementById('btnResetSearchEmpty');

  const settingsBackdrop = document.getElementById('settingsBackdrop');
  const settingsDialog = document.getElementById('settingsDialog');
  const btnCloseSettings = document.getElementById('btnCloseSettings');
  const timerDetailText = document.getElementById('timerDetailText');
  const btnTimerToggle = document.getElementById('btnTimerToggle');
  const btnTimerReset = document.getElementById('btnTimerReset');
  const fontStepButtons = Array.from(document.querySelectorAll('[data-font-step]'));
  const fontSizeHints = Array.from(document.querySelectorAll('[data-font-hint]'));
  const wakeLockStatusText = document.getElementById('wakeLockStatusText');
  const btnEnableWake = document.getElementById('btnEnableWake');
  const fullscreenHints = Array.from(document.querySelectorAll('[data-fullscreen-hint]'));
  const fullscreenToggleButtons = Array.from(document.querySelectorAll('[data-fullscreen-toggle]'));
  const pptSourceHint = document.getElementById('pptSourceHint');
  const btnToggleShow = document.getElementById('btnToggleShow');

  // Custom Select 1: Duration
  const durationSelectRoot = document.getElementById('durationSelectRoot');
  const durationHiddenInput = document.getElementById('durationHiddenInput');
  const durationTrigger = document.getElementById('durationTrigger');
  const durationSelectedText = document.getElementById('durationSelectedText');
  const durationListbox = document.getElementById('durationListbox');

  // Custom Select 2: Theme (IPS Dark / OLED Pitch Black / Light)
  const themeSelectRoot = document.getElementById('themeSelectRoot');
  const themeHiddenInput = document.getElementById('themeHiddenInput');
  const themeTrigger = document.getElementById('themeTrigger');
  const themeSelectedText = document.getElementById('themeSelectedText');
  const themeListbox = document.getElementById('themeListbox');

  // PIN / OTP 2FA Auth
  const pinOverlay = document.getElementById('pinOverlay');
  const pinForm = document.getElementById('pinForm');
  const pinDialogTitle = document.getElementById('pinDialogTitle');
  const pinDialogDesc = document.getElementById('pinDialogDesc');
  const pinInput = document.getElementById('pinInput');
  const pinErrorText = document.getElementById('pinErrorText');
  const btnSubmitPin = document.getElementById('btnSubmitPin');
  const btnClaimDirectOtp = document.getElementById('btnClaimDirectOtp');
  const btnRequestOtpDisplay = document.getElementById('btnRequestOtpDisplay');
  const btnRecheckSession = document.getElementById('btnRecheckSession');

  /** @type {HTMLElement | null} */
  let lastFocusedTrigger = null;

  function syncUrlPreferences() {
    const params = new URLSearchParams(window.location.search);
    if (showPreview) {
      params.delete('preview');
    } else {
      params.set('preview', '0');
    }
    if (notesFontSize === defaultNotesFontSize) {
      params.delete('font');
    } else {
      params.set('font', String(notesFontSize));
    }
    if (theme === defaultDeviceTheme) {
      params.delete('theme');
    } else {
      params.set('theme', theme);
    }
    const qs = params.toString();
    const nextUrl = qs ? `${window.location.pathname}?${qs}` : window.location.pathname;
    window.history.replaceState(null, '', nextUrl);
  }

  function applyLocalVisualPrefs() {
    docEl.setAttribute('data-theme', theme);
    if (metaThemeColor) {
      metaThemeColor.setAttribute('content', THEME_META_COLORS[theme] || '#111316');
    }
    docEl.style.setProperty('--notes-font-size', `${notesFontSize}px`);
    for (const hint of fontSizeHints) hint.textContent = `${notesFontSize} px`;
    previewStrip.hidden = !showPreview;
    btnTogglePreview.setAttribute('aria-expanded', showPreview ? 'true' : 'false');
    syncThemeSelectUi();
    syncUrlPreferences();
  }

  /**
   * Phản hồi xúc giác đa nền tảng:
   * - Android (Sony Xperia XZ2): dùng Vibration API chuẩn.
   * - iOS 18+ Safari (iPhone 15 / iPhone 17 Pro): kích hoạt Taptic Engine qua <input type="checkbox" switch>.
   */
  function vibrateHaptic(pattern) {
    if (typeof navigator.vibrate === 'function') {
      try {
        navigator.vibrate(pattern);
        return;
      } catch {
        // Rơi xuống nhánh fallback
      }
    }
    if (isIosDevice && !isIpadDevice && iosHapticLabel) {
      try {
        iosHapticLabel.click();
      } catch {
        // Bỏ qua trên phiên bản iOS cũ hơn hoặc iPad không có Taptic Engine
      }
    }
  }

  // =========================================================================
  // GIỮ MÀN HÌNH LUÔN SÁNG (WakeLock API + đồng bộ user-gesture video trên WebKit iOS & Android LAN)
  // =========================================================================
  /** @type {any} */
  let wakeLockSentinel = null;
  let videoKeepAwakeActive = false;

  function activateKeepAwakeFromGesture() {
    const canUseNativeWakeLock =
      'wakeLock' in navigator &&
      window.isSecureContext &&
      // Trên một số bản iOS WebKit, standalone PWA bị giới hạn wakeLock nên chạy song song video câm dự phòng
      !(isIosDevice && isStandalonePwa());

    // Gọi keepAwakeVideo.play() ĐỒNG BỘ ngay trong luồng sự kiện click/touchend để Safari iOS cấp quyền phát media
    if (!canUseNativeWakeLock && keepAwakeVideo instanceof HTMLVideoElement) {
      if (keepAwakeVideo.paused) {
        const playPromise = keepAwakeVideo.play();
        if (playPromise && typeof playPromise.then === 'function') {
          playPromise
            .then(() => {
              videoKeepAwakeActive = !keepAwakeVideo.paused;
              updateWakeStatusUi();
            })
            .catch(() => {
              videoKeepAwakeActive = false;
              updateWakeStatusUi();
            });
        }
      } else {
        videoKeepAwakeActive = true;
      }
    }

    if ('wakeLock' in navigator && window.isSecureContext) {
      navigator.wakeLock
        .request('screen')
        .then((sentinel) => {
          wakeLockSentinel = sentinel;
          wakeLockSentinel.addEventListener('release', updateWakeStatusUi);
          updateWakeStatusUi();
        })
        .catch(() => {
          // Nếu native wakeLock bị từ chối, bật ngay video câm dự phòng
          if (keepAwakeVideo instanceof HTMLVideoElement && keepAwakeVideo.paused) {
            keepAwakeVideo
              .play()
              .then(() => {
                videoKeepAwakeActive = true;
                updateWakeStatusUi();
              })
              .catch(() => updateWakeStatusUi());
          } else {
            updateWakeStatusUi();
          }
        });
    }

    updateWakeStatusUi();
  }

  function updateWakeStatusUi() {
    const nativeOn = Boolean(wakeLockSentinel && !wakeLockSentinel.released);
    const videoOn =
      keepAwakeVideo instanceof HTMLVideoElement && !keepAwakeVideo.paused;
    if (nativeOn) {
      wakeLockStatusText.textContent = t('Đang bật (Wake Lock)');
      btnEnableWake.textContent = t('Đang bật');
    } else if (videoOn || videoKeepAwakeActive) {
      wakeLockStatusText.textContent = t('Đang bật (giữ sáng qua LAN)');
      btnEnableWake.textContent = t('Đang bật');
    } else {
      wakeLockStatusText.textContent = t('Chạm nút bất kỳ để bật');
      btnEnableWake.textContent = t('Bật');
    }
  }

  document.addEventListener('visibilitychange', () => {
    if (document.visibilityState === 'visible') {
      activateKeepAwakeFromGesture();
    }
  });

  // Safari iOS yêu cầu sự kiện touchend hoặc click để mở khóa phát media giữ sáng
  const unlockEvents = ['touchend', 'click'];
  const onFirstUserGesture = () => {
    activateKeepAwakeFromGesture();
    if (
      (wakeLockSentinel && !wakeLockSentinel.released) ||
      (keepAwakeVideo instanceof HTMLVideoElement && !keepAwakeVideo.paused)
    ) {
      for (const evt of unlockEvents) {
        document.removeEventListener(evt, onFirstUserGesture);
      }
    }
  };
  for (const evt of unlockEvents) {
    document.addEventListener(evt, onFirstUserGesture, { passive: true });
  }

  // =========================================================================
  // SCROLL SHADOWS CHO VÙNG ĐỌC SPEAKER NOTES
  // =========================================================================
  function updateNotesScrollShadows() {
    const top = notesScroller.scrollTop > 6;
    const bottom =
      notesScroller.scrollHeight - notesScroller.clientHeight - notesScroller.scrollTop > 6;
    notesScrollWrap.setAttribute('data-scrolled-top', top ? 'true' : 'false');
    notesScrollWrap.setAttribute('data-scrolled-bottom', bottom ? 'true' : 'false');
  }

  notesScroller.addEventListener('scroll', updateNotesScrollShadows, { passive: true });
  window.addEventListener('resize', updateNotesScrollShadows);

  // =========================================================================
  // ZERO-CLS IMAGE LOADER KÈM SKELETON SHIMMER
  // =========================================================================
  function loadPreviewImage(imgEl, frameEl, skeletonEl, url) {
    if (imgEl.dataset.loadedUrl === url) {
      return;
    }
    imgEl.dataset.loadedUrl = url;
    frameEl.setAttribute('aria-busy', 'true');
    const shimmerTimer = window.setTimeout(() => {
      skeletonEl.hidden = false;
    }, 150);

    const done = () => {
      window.clearTimeout(shimmerTimer);
      skeletonEl.hidden = true;
      frameEl.setAttribute('aria-busy', 'false');
    };

    imgEl.onload = done;
    imgEl.onerror = done;
    imgEl.src = url;
  }

  // =========================================================================
  // XEM SLIDE PHÓNG TO
  // =========================================================================
  /** Slide hiện tại và kế tiếp theo trạng thái mới nhất, hoặc null khi chưa có bài. */
  let viewerSlides = null;

  function setViewerImage(imgEl, slide) {
    if (imgEl.getAttribute('src') !== slide.previewUrl) {
      imgEl.src = slide.previewUrl;
    }
  }

  function renderSlideViewer() {
    if (slideViewer.hidden) return;
    if (!viewerSlides) {
      closeAllDialogs();
      return;
    }
    const { current, next, currentIdx, total } = viewerSlides;
    setViewerImage(viewerCurImg, current);
    viewerNext.hidden = !next;
    if (next) setViewerImage(viewerNextImg, next);
    viewerCounter.textContent = `${currentIdx} / ${total}`;
    btnViewerPrev.disabled = currentIdx <= 1;
    btnViewerNext.disabled = currentIdx >= total;
  }

  for (const trigger of [btnZoomCurrent, btnZoomNext]) {
    trigger.addEventListener('click', () => {
      openDialog(slideViewer, slideViewer, trigger, btnViewerClose);
      renderSlideViewer();
    });
  }
  btnViewerPrev.addEventListener('click', () => btnPrev.click());
  btnViewerNext.addEventListener('click', () => btnNext.click());
  btnViewerClose.addEventListener('click', () => closeAllDialogs());

  // Vuốt ngang để chuyển slide. Chỉ gắn ở khung phóng to: ở vùng ghi chú sẽ lẫn với cuộn đọc.
  const SWIPE_MIN_DISTANCE = 50;
  const viewerStage = slideViewer.querySelector('.viewer-stage');
  /** @type {{ x: number, y: number } | null} */
  let swipeStart = null;

  viewerStage.addEventListener(
    'touchstart',
    (e) => {
      // Hai ngón là phóng to; đang phóng to thì kéo ngang là để xem phần khác của slide
      const isZoomed = (window.visualViewport?.scale ?? 1) > 1.01;
      swipeStart =
        e.touches.length === 1 && !isZoomed
          ? { x: e.touches[0].clientX, y: e.touches[0].clientY }
          : null;
    },
    { passive: true }
  );
  viewerStage.addEventListener(
    'touchend',
    (e) => {
      if (!swipeStart) return;
      const dx = e.changedTouches[0].clientX - swipeStart.x;
      const dy = e.changedTouches[0].clientY - swipeStart.y;
      swipeStart = null;
      if (Math.abs(dx) < SWIPE_MIN_DISTANCE || Math.abs(dx) < Math.abs(dy) * 2) return;
      (dx < 0 ? btnViewerNext : btnViewerPrev).click();
    },
    { passive: true }
  );
  viewerStage.addEventListener('touchcancel', () => {
    swipeStart = null;
  });

  // =========================================================================
  // GHI CHÚ CÓ CHỮ ĐẬM & DANH SÁCH
  // =========================================================================
  function appendNoteRuns(parent, runs) {
    for (const run of runs) {
      if (run.bold) {
        const strong = document.createElement('strong');
        strong.textContent = run.text;
        parent.appendChild(strong);
      } else {
        parent.appendChild(document.createTextNode(run.text));
      }
    }
  }

  // Hai danh sách liền nhau cùng cấp nhưng khác kiểu đánh số hoặc số bắt đầu là hai danh sách riêng
  function isSameNoteList(a, b) {
    return a.kind === b.kind && a.format === b.format && a.start === b.start;
  }

  function renderRichNotes(container, paragraphs) {
    /** Các danh sách đang mở, từ cấp ngoài vào cấp trong. */
    let openLists = [];
    for (const { runs, list, level } of paragraphs) {
      if (!list) {
        openLists = [];
        const p = document.createElement('p');
        p.className = 'notes-paragraph';
        appendNoteRuns(p, runs);
        container.appendChild(p);
        continue;
      }
      openLists = openLists.filter(
        (l) => l.level < level || (l.level === level && isSameNoteList(l.list, list))
      );
      let target = openLists[openLists.length - 1];
      if (!target || target.level < level) {
        const el = document.createElement(list.kind === 'number' ? 'ol' : 'ul');
        el.className = 'notes-list';
        if (list.kind === 'number') {
          el.start = list.start;
          el.type = list.format;
        }
        (target ? target.el.lastElementChild : container).appendChild(el);
        target = { el, level, list };
        openLists.push(target);
      }
      const li = document.createElement('li');
      appendNoteRuns(li, runs);
      target.el.appendChild(li);
    }
  }

  // =========================================================================
  // RENDER TRẠNG THÁI PRESENTER
  // =========================================================================
  function pad2(n) {
    return String(Math.max(0, Math.trunc(n))).padStart(2, '0');
  }

  function formatDuration(totalSeconds) {
    const abs = Math.max(0, Math.floor(totalSeconds));
    const hrs = Math.floor(abs / 3600);
    const mins = Math.floor((abs % 3600) / 60);
    const secs = abs % 60;
    if (hrs > 0) {
      return `${pad2(hrs)}:${pad2(mins)}:${pad2(secs)}`;
    }
    return `${pad2(mins)}:${pad2(secs)}`;
  }

  let currentNoticeAction = null;
  let currentNoticePendingLabel = t('Đang xử lý…');

  function renderBanner(
    message,
    tone = 'warn',
    actionLabel = '',
    onAction = null,
    pendingLabel = t('Đang xử lý…')
  ) {
    if (!message) {
      noticeBanner.hidden = true;
      noticeText.textContent = '';
      noticeActionBtn.hidden = true;
      currentNoticeAction = null;
      return;
    }
    noticeBanner.dataset.tone = tone;
    noticeText.textContent = message;
    if (actionLabel && typeof onAction === 'function') {
      noticeActionBtn.textContent = actionLabel;
      noticeActionBtn.disabled = false;
      noticeActionBtn.hidden = false;
      currentNoticeAction = onAction;
      currentNoticePendingLabel = pendingLabel;
    } else {
      noticeActionBtn.hidden = true;
      currentNoticeAction = null;
    }
    noticeBanner.hidden = false;
  }

  noticeActionBtn.addEventListener('click', () => {
    if (typeof currentNoticeAction === 'function') {
      vibrateHaptic(22);
      noticeActionBtn.disabled = true;
      noticeActionBtn.textContent = currentNoticePendingLabel;
      currentNoticeAction();
    }
  });

  function renderPresenterState(state) {
    presenterState = state;
    clockOffsetMs = (state.serverTimeMs || Date.now()) - Date.now();

    const total = Math.max(0, state.totalSlides || 0);
    const hasSlides = total > 0;
    const currentIdx = hasSlides
      ? Math.min(Math.max(1, state.currentSlide || 1), total)
      : 0;
    slideCounter.textContent = `${pad2(currentIdx)} / ${pad2(total)}`;

    const ratio = total > 0 ? currentIdx / total : 0;
    progressFill.style.transform = `scaleX(${Math.min(1, Math.max(0, ratio))})`;

    connDot.dataset.state = state.source === 'empty' ? 'demo' : 'ok';

    btnPrev.disabled = !hasSlides || currentIdx <= 1;
    btnNext.disabled = !hasSlides || currentIdx >= total;
    btnBlack.disabled = !hasSlides;

    const isBlack = state.screenMode === 'black';
    btnBlack.setAttribute('aria-pressed', isBlack ? 'true' : 'false');

    const isShowActive =
      state.source === 'powerpoint-live' && Boolean(state.slideShowActive);
    const canToggleShow =
      state.source === 'powerpoint-live' || Boolean(state.canLaunchPowerPoint);
    btnShowFullscreen.disabled = !canToggleShow;
    btnShowFullscreen.setAttribute('aria-pressed', isShowActive ? 'true' : 'false');
    btnShowFullscreen.setAttribute(
      'aria-label',
      isShowActive
        ? t('Thoát trình chiếu toàn màn hình')
        : t('Bật trình chiếu toàn màn hình')
    );
    // Phần tử SVG không có thuộc tính `hidden` như HTML nên phải đặt qua attribute
    iconShowEnter.toggleAttribute('hidden', isShowActive);
    iconShowExit.toggleAttribute('hidden', !isShowActive);

    if (!navigator.onLine) {
      renderBanner(t('Mất kết nối tới máy tính'), 'danger');
    } else if (isBlack) {
      renderBanner(
        t('Màn hình đang được che đen'),
        'warn',
        t('Chiếu tiếp'),
        () => sendAction({ type: 'toggle_black' }),
        t('Đang chiếu lại…')
      );
    } else if (state.source === 'pptx-file') {
      renderBanner(
        t('Đang xem trước file (chưa chiếu trên máy tính)'),
        'warn',
        state.canLaunchPowerPoint ? t('Trình chiếu') : '',
        state.canLaunchPowerPoint
          ? () => sendAction({ type: 'start_show', mode: 'fullscreen' })
          : null,
        t('Đang mở PowerPoint…')
      );
    } else if (state.source === 'powerpoint-live' && !state.slideShowActive) {
      renderBanner(
        t('PowerPoint chưa bật trình chiếu'),
        'warn',
        t('Chiếu toàn màn hình'),
        () => sendAction({ type: 'start_show', mode: 'fullscreen' }),
        t('Đang mở PowerPoint…')
      );
    } else if (state.source === 'empty' || !hasSlides) {
      renderBanner(
        t('Chưa có bài — hãy mở file .pptx trên máy tính'),
        'warn'
      );
    } else {
      renderBanner('');
    }

    const slides = Array.isArray(state.slides) ? state.slides : [];
    const curSlide = hasSlides
      ? slides.find((s) => s.index === currentIdx) ||
        slides[currentIdx - 1] || {
          index: currentIdx,
          title: `Slide ${currentIdx}`,
          bodyLines: [],
          notes: '',
          previewUrl: `/api/slides/${state.deckId}/${currentIdx}.svg`,
        }
      : {
          index: 0,
          title: t('Chưa có bài'),
          bodyLines: [],
          notes: '',
          previewUrl: '',
        };
    const nextSlide =
      hasSlides && currentIdx < total
        ? slides.find((s) => s.index === currentIdx + 1) || slides[currentIdx]
        : null;

    if (!hasSlides) {
      curPreviewBadge.textContent = t('Chưa có slide');
      curSkeleton.hidden = true;
      curPreviewFrame.setAttribute('aria-busy', 'false');
      curPreviewImg.hidden = true;
      curPreviewImg.removeAttribute('src');

      nextPreviewBadge.textContent = '—';
      nextSkeleton.hidden = true;
      nextPreviewFrame.setAttribute('aria-busy', 'false');
      nextPreviewImg.hidden = true;
      nextPreviewImg.removeAttribute('src');
      nextPreviewEnd.hidden = true;
      nextCueCaption.textContent = t('Mở file .pptx trên máy tính');
    } else {
      curPreviewBadge.textContent = `Slide ${currentIdx}`;
      curPreviewImg.hidden = false;
      loadPreviewImage(curPreviewImg, curPreviewFrame, curSkeleton, curSlide.previewUrl);

      if (nextSlide) {
        nextPreviewBadge.textContent = `Slide ${nextSlide.index}`;
        nextPreviewImg.hidden = false;
        nextPreviewEnd.hidden = true;
        loadPreviewImage(
          nextPreviewImg,
          nextPreviewFrame,
          nextSkeleton,
          nextSlide.previewUrl
        );
        nextCueCaption.textContent = t('Tiếp: {title}', { title: nextSlide.title });
      } else {
        nextPreviewBadge.textContent = t('Hết bài');
        nextSkeleton.hidden = true;
        nextPreviewFrame.setAttribute('aria-busy', 'false');
        nextPreviewImg.hidden = true;
        nextPreviewEnd.hidden = false;
        nextCueCaption.textContent = t('Slide cuối');
      }
    }

    btnZoomCurrent.hidden = !hasSlides;
    btnZoomNext.hidden = !nextSlide;
    viewerSlides = hasSlides ? { current: curSlide, next: nextSlide, currentIdx, total } : null;
    renderSlideViewer();

    const slideRenderKey = `${state.deckId}:${currentIdx}:${curSlide.notes.length}:${curSlide.title}`;
    if (slideRenderKey !== lastRenderedSlideKey) {
      lastRenderedSlideKey = slideRenderKey;
      slideTitle.textContent = curSlide.title;
      notesContent.replaceChildren();

      if (curSlide.noteParagraphs?.length > 0) {
        renderRichNotes(notesContent, curSlide.noteParagraphs);
      } else if (curSlide.notes && curSlide.notes.trim().length > 0) {
        const paragraphs = curSlide.notes.split(/\n{2,}/);
        for (const para of paragraphs) {
          const trimmed = para.trim();
          if (!trimmed) continue;
          const p = document.createElement('p');
          p.className = 'notes-paragraph';
          const lines = trimmed.split('\n');
          lines.forEach((line, idx) => {
            if (idx > 0) p.appendChild(document.createElement('br'));
            p.appendChild(document.createTextNode(line));
          });
          notesContent.appendChild(p);
        }
      } else {
        const heading = document.createElement('p');
        heading.className = 'notes-fallback-caption';
        if (!hasSlides) {
          heading.textContent =
            t('Mở bài trong PowerPoint hoặc kéo thả file .pptx vào app trên máy tính để xem ghi chú');
        } else {
          heading.textContent =
            curSlide.bodyLines && curSlide.bodyLines.length > 0
              ? t('Slide chưa có ghi chú — nội dung trên slide:')
              : t('Slide này không có ghi chú');
        }
        notesContent.appendChild(heading);

        if (curSlide.bodyLines && curSlide.bodyLines.length > 0) {
          const ul = document.createElement('ul');
          ul.className = 'notes-fallback-list';
          for (const line of curSlide.bodyLines) {
            const li = document.createElement('li');
            li.textContent = line;
            ul.appendChild(li);
          }
          notesContent.appendChild(ul);
        }
      }

      notesScroller.scrollTop = 0;
      window.requestAnimationFrame(updateNotesScrollShadows);
    }

    if (state.source === 'powerpoint-live') {
      pptSourceHint.textContent = state.slideShowActive
        ? t('Đang chiếu: {deck}', { deck: state.deckName })
        : t('Đang chỉnh sửa: {deck}', { deck: state.deckName });
      btnToggleShow.disabled = false;
      btnToggleShow.textContent = state.slideShowActive
        ? t('Thoát toàn màn hình')
        : t('Chiếu toàn màn hình');
    } else if (state.source === 'pptx-file') {
      pptSourceHint.textContent = t('Đã mở file: {deck}', { deck: state.deckName });
      btnToggleShow.disabled = !state.canLaunchPowerPoint;
      btnToggleShow.textContent = state.canLaunchPowerPoint
        ? t('Mở & trình chiếu')
        : t('PowerPoint chưa mở');
    } else {
      pptSourceHint.textContent = state.powerpointRunning
        ? t('PowerPoint đang mở (chưa có bài)')
        : t('PowerPoint chưa mở');
      btnToggleShow.disabled = true;
      btnToggleShow.textContent = t('Chưa mở bài');
    }

    syncDurationSelectValue(state.timer?.targetSeconds || 900);
    updateTimerTick();
    if (!slidesBackdrop.hidden) {
      renderSlidePickerList();
    }
  }

  // =========================================================================
  // ĐỒNG HỒ ĐẾM GIỜ SÂN KHẤU (Cảnh báo 20% còn lại & quá giờ)
  // =========================================================================
  // Dài hơn hẳn các nhịp rung khi bấm nút (14–24 ms) để nhận ra mà không cần nhìn màn hình
  const TIMER_CUE_PATTERNS = {
    warn: [250, 150, 250],
    overtime: [600, 200, 600, 200, 600],
  };
  /** @type {{ urgency: string, targetSec: number } | null} */
  let lastTimerCue = null;

  // Chỉ rung khi đồng hồ tự chạy qua mốc, không rung khi vừa mở trang hoặc vừa đổi thời lượng
  function cueTimerMilestone(urgency, targetSec, isRunning) {
    const crossed =
      isRunning &&
      lastTimerCue !== null &&
      lastTimerCue.targetSec === targetSec &&
      lastTimerCue.urgency !== urgency;
    lastTimerCue = { urgency, targetSec };
    if (crossed && TIMER_CUE_PATTERNS[urgency]) {
      vibrateHaptic(TIMER_CUE_PATTERNS[urgency]);
    }
  }

  function updateTimerTick() {
    if (!presenterState || !presenterState.timer) return;
    const timer = presenterState.timer;
    const nowServer = Date.now() + clockOffsetMs;
    const runningDelta =
      timer.status === 'running' && typeof timer.startedAtMs === 'number'
        ? Math.max(0, nowServer - timer.startedAtMs)
        : 0;
    const elapsedSec = Math.floor((timer.accumulatedMs + runningDelta) / 1000);
    const targetSec = Math.max(60, timer.targetSeconds || 900);

    timerDisplay.textContent = formatDuration(elapsedSec);
    timerDetailText.textContent = `${formatDuration(elapsedSec)} / ${formatDuration(targetSec)}`;

    if (timer.status === 'running') {
      btnTimerToggle.textContent = t('Tạm dừng');
    } else if (timer.status === 'paused') {
      btnTimerToggle.textContent = t('Tiếp tục');
    } else {
      btnTimerToggle.textContent = t('Bắt đầu');
    }

    const remainingRatio = (targetSec - elapsedSec) / targetSec;
    let urgency = 'normal';
    if (elapsedSec >= targetSec) {
      urgency = 'overtime';
    } else if (remainingRatio <= 0.2 && elapsedSec > 0) {
      urgency = 'warn';
    }
    btnOpenTimer.dataset.urgency = urgency;
    cueTimerMilestone(urgency, targetSec, timer.status === 'running');
  }

  window.setInterval(updateTimerTick, 500);

  // =========================================================================
  // GIAO TIẾP WEBSOCKET & OPTIMISTIC UI
  // =========================================================================
  function sendAction(payload) {
    if (socket && socket.readyState === WebSocket.OPEN) {
      socket.send(JSON.stringify(payload));
    }
  }

  function connectWebSocket() {
    if (reconnectTimer) {
      window.clearTimeout(reconnectTimer);
      reconnectTimer = null;
    }
    const wsProto = window.location.protocol === 'https:' ? 'wss:' : 'ws:';
    const wsUrl = `${wsProto}//${window.location.host}/ws`;
    socket = new WebSocket(wsUrl);

    socket.addEventListener('open', () => {
      connDot.dataset.state = presenterState?.source === 'empty' ? 'demo' : 'ok';
      window.pocketBox.setConnected(true);
    });

    socket.addEventListener('message', (event) => {
      try {
        const data = JSON.parse(event.data);
        if (data.type === 'state' && data.state) {
          renderPresenterState(data.state);
        } else {
          window.pocketBox.handleMessage(data);
        }
      } catch {
        // Bỏ qua gói lỗi
      }
    });

    socket.addEventListener('close', (event) => {
      connDot.dataset.state = 'offline';
      window.pocketBox.setConnected(false);
      const delay = event.code === 4001 ? 100 : 1500;
      reconnectTimer = window.setTimeout(() => {
        void checkSessionAndConnect();
      }, delay);
    });
  }

  function focusOtpInput() {
    if (pinOverlay.hidden || pinInput.hidden || pinInput.disabled) return;
    try {
      pinInput.focus({ preventScroll: true });
    } catch {
      pinInput.focus();
    }
  }

  function isVirtualKeyboardOpen() {
    const viewport = window.visualViewport;
    return Boolean(viewport) && viewport.height * viewport.scale < window.innerHeight - 120;
  }

  // iOS/Android chỉ bật bàn phím khi focus nằm trong thao tác chạm. Ô đã được focus tự động
  // từ trước thì focus() lần nữa không có tác dụng, nên phải blur trước.
  function openOtpKeyboard() {
    if (document.activeElement === pinInput && !isVirtualKeyboardOpen()) {
      pinInput.blur();
    }
    focusOtpInput();
  }

  const OTP_HEARTBEAT_MS = 2000;
  let otpHeartbeatTimer = 0;
  let otpSubmitting = false;

  function stopOtpHeartbeat() {
    window.clearInterval(otpHeartbeatTimer);
    otpHeartbeatTimer = 0;
  }

  // Báo cho máy tính biết thiết bị vẫn đang chờ nhập OTP; im lặng thì máy tính tự đổi mã QR mới
  function startOtpHeartbeat() {
    stopOtpHeartbeat();
    const timer = window.setInterval(async () => {
      try {
        const res = await fetch('/api/session', { credentials: 'same-origin' });
        const info = await res.json();
        // Bỏ kết quả cũ nếu trong lúc chờ đã gửi OTP hoặc đã rời màn hình nhập OTP
        if (timer !== otpHeartbeatTimer || otpSubmitting) return;
        if (!info.authenticated && !info.qrScanned) renderAuthGate(info);
      } catch {
        // Mất mạng tạm thời: thử lại ở nhịp sau
      }
    }, OTP_HEARTBEAT_MS);
    otpHeartbeatTimer = timer;
  }

  function renderAuthGate(info, keepError = false) {
    if (!keepError) {
      pinErrorText.hidden = true;
    }
    pinOverlay.hidden = false;
    if (info.qrScanned) {
      pinDialogTitle.textContent = t('Nhập mã OTP');
      pinDialogDesc.textContent =
        navigator.maxTouchPoints > 0
          ? t('Nhập 6 số OTP trên máy tính để kết nối. Chạm vào màn hình để mở bàn phím')
          : t('Nhập 6 số OTP trên máy tính để kết nối');
      pinInput.hidden = false;
      btnSubmitPin.hidden = false;
      btnClaimDirectOtp.hidden = true;
      btnRequestOtpDisplay.hidden = false;
      btnRecheckSession.hidden = true;
      startOtpHeartbeat();
      focusOtpInput();
      window.requestAnimationFrame(focusOtpInput);
      window.setTimeout(focusOtpInput, 80);
    } else {
      stopOtpHeartbeat();
      const standalone = isStandalonePwa();
      pinDialogTitle.textContent = standalone
        ? t('Kết nối toàn màn hình')
        : t('Quét mã QR để kết nối');
      pinDialogDesc.textContent = info.networkMismatch
        ? t('Mạng vừa thay đổi sau khi quét QR — hãy quét mã QR mới trên máy tính')
        : standalone
          ? t('Bấm nút bên dưới để hiện mã OTP trên máy tính, rồi nhập 6 số vào đây')
          : t('Dùng camera quét mã QR trên máy tính, rồi nhập mã OTP');
      pinInput.hidden = true;
      btnSubmitPin.hidden = true;
      btnClaimDirectOtp.hidden = false;
      btnClaimDirectOtp.textContent = standalone
        ? t('Hiện mã OTP trên máy tính')
        : t('Lấy mã OTP trên máy tính');
      btnClaimDirectOtp.className = standalone
        ? 'ctrl-btn ctrl-btn-next pin-submit-btn'
        : 'secondary-btn pin-secondary-btn';
      btnRequestOtpDisplay.hidden = true;
      btnRecheckSession.hidden = standalone;
    }
  }

  btnClaimDirectOtp.addEventListener('click', async () => {
    btnClaimDirectOtp.disabled = true;
    pinErrorText.hidden = true;
    try {
      const res = await fetch('/api/auth/claim-direct', {
        method: 'POST',
        credentials: 'same-origin',
      });
      const data = await res.json().catch(() => ({}));
      if (res.ok) {
        await checkSessionAndConnect();
        return;
      }
      if (res.status === 429 && data.retryAfterSeconds) {
        startOtpLockCountdown(data.retryAfterSeconds);
        return;
      }
      pinErrorText.textContent = data.error || t('Hãy quét mã QR mới trên máy tính');
      pinErrorText.hidden = false;
    } catch {
      pinErrorText.textContent = t('Không kết nối được với máy tính');
      pinErrorText.hidden = false;
    } finally {
      btnClaimDirectOtp.disabled = false;
    }
  });

  pinOverlay.addEventListener('click', (e) => {
    if (pinInput.hidden || e.target.closest('button, input')) return;
    openOtpKeyboard();
  });

  btnRequestOtpDisplay.addEventListener('click', async () => {
    btnRequestOtpDisplay.disabled = true;
    try {
      const res = await fetch('/api/auth/request-otp-display', {
        method: 'POST',
        credentials: 'same-origin',
      });
      if (!res.ok) {
        const err = await res.json().catch(() => ({}));
        pinErrorText.textContent = err.error || t('Hãy quét mã QR mới trên máy tính');
        pinErrorText.hidden = false;
        if (err.qrRequired) {
          renderAuthGate({ qrScanned: false }, true);
        }
      }
    } finally {
      btnRequestOtpDisplay.disabled = false;
    }
  });

  btnRecheckSession.addEventListener('click', () => {
    void checkSessionAndConnect();
  });

  async function checkSessionAndConnect() {
    try {
      const res = await fetch('/api/session', { credentials: 'same-origin' });
      const info = await res.json();
      if (!info.authenticated && info.pinRequired) {
        renderAuthGate(info);
        return;
      }
      stopOtpHeartbeat();
      pinOverlay.hidden = true;
      window.pocketBox.setTrusted(Boolean(info.trusted));
      connectWebSocket();
    } catch {
      connDot.dataset.state = 'offline';
      renderBanner(t('Đang kết nối lại…'), 'danger');
      reconnectTimer = window.setTimeout(() => {
        void checkSessionAndConnect();
      }, 2000);
    }
  }

  let otpLockTimer = null;

  function startOtpLockCountdown(seconds) {
    if (otpLockTimer) {
      window.clearInterval(otpLockTimer);
      otpLockTimer = null;
    }
    let remaining = Math.max(1, Math.trunc(seconds));
    btnSubmitPin.disabled = true;
    pinErrorText.textContent = t('Nhập sai quá nhiều — thử lại sau {seconds} giây', { seconds: remaining });
    pinErrorText.hidden = false;
    pinInput.setAttribute('aria-invalid', 'true');

    otpLockTimer = window.setInterval(() => {
      remaining -= 1;
      if (remaining <= 0) {
        window.clearInterval(otpLockTimer);
        otpLockTimer = null;
        btnSubmitPin.disabled = false;
        pinErrorText.hidden = true;
        pinInput.setAttribute('aria-invalid', 'false');
        pinInput.focus();
        return;
      }
      pinErrorText.textContent = t('Nhập sai quá nhiều — thử lại sau {seconds} giây', { seconds: remaining });
    }, 1000);
  }

  pinForm.addEventListener('submit', async (e) => {
    e.preventDefault();
    const pinVal = pinInput.value.trim();
    if (!pinVal) return;

    otpSubmitting = true;
    btnSubmitPin.disabled = true;
    pinErrorText.hidden = true;
    pinInput.setAttribute('aria-invalid', 'false');

    try {
      const res = await fetch('/api/auth', {
        method: 'POST',
        headers: { 'Content-Type': 'application/json' },
        credentials: 'same-origin',
        body: JSON.stringify({ otp: pinVal, tablet: isIpadDevice }),
      });
      if (res.ok) {
        const paired = await res.json().catch(() => ({}));
        window.pocketBox.setTrusted(Boolean(paired.trusted));
        if (otpLockTimer) {
          window.clearInterval(otpLockTimer);
          otpLockTimer = null;
        }
        stopOtpHeartbeat();
        pinInput.value = '';
        pinOverlay.hidden = true;
        connectWebSocket();
      } else {
        const err = await res.json().catch(() => ({}));
        if (res.status === 429 && typeof err.retryAfterSeconds === 'number') {
          startOtpLockCountdown(err.retryAfterSeconds);
          return;
        }
        pinErrorText.textContent = err.error || t('Mã OTP không đúng');
        pinErrorText.hidden = false;
        pinInput.setAttribute('aria-invalid', 'true');
        if (err.qrRequired || err.otpExpired || err.pairLocked || err.otpRotated) {
          renderAuthGate({ qrScanned: false }, true);
          return;
        }
        pinInput.select();
      }
    } catch {
      pinErrorText.textContent = t('Không kết nối được với máy tính');
      pinErrorText.hidden = false;
    } finally {
      otpSubmitting = false;
      if (!otpLockTimer) {
        btnSubmitPin.disabled = false;
      }
    }
  });

  window.addEventListener('offline', () => {
    connDot.dataset.state = 'offline';
    window.pocketBox.setConnected(false);
    renderBanner(t('Không có kết nối Wi-Fi hoặc Hotspot'), 'danger');
  });

  window.addEventListener('online', () => {
    void checkSessionAndConnect();
  });

  // =========================================================================
  // CỤM NÚT ĐIỀU KHIỂN SLIDE + HAPTIC (Android Vibration & iOS Taptic)
  // =========================================================================
  // Khi đang trình chiếu, một lần bấm có thể chỉ chạy thêm một bước hiệu ứng mà chưa sang trang,
  // nên số trang phải đợi máy tính báo về; đoán trước sẽ làm giao diện nhảy tới rồi giật lùi.
  function previewSlideStep(delta) {
    if (!presenterState || presenterState.slideShowActive) return;
    const target = presenterState.currentSlide + delta;
    if (target < 1 || target > presenterState.totalSlides) return;
    renderPresenterState({ ...presenterState, currentSlide: target });
  }

  btnNext.addEventListener('click', () => {
    vibrateHaptic(22);
    previewSlideStep(1);
    sendAction({ type: 'next' });
  });

  btnPrev.addEventListener('click', () => {
    vibrateHaptic(18);
    previewSlideStep(-1);
    sendAction({ type: 'prev' });
  });

  btnBlack.addEventListener('click', () => {
    vibrateHaptic([24, 40, 24]);
    sendAction({ type: 'toggle_black' });
  });

  btnShowFullscreen.addEventListener('click', () => {
    if (!presenterState) return;
    vibrateHaptic(22);
    btnShowFullscreen.disabled = true;
    if (
      presenterState.source === 'powerpoint-live' &&
      presenterState.slideShowActive
    ) {
      sendAction({ type: 'exit_show' });
    } else {
      sendAction({ type: 'start_show', mode: 'fullscreen' });
    }
    window.setTimeout(() => {
      if (presenterState) {
        const canToggle =
          presenterState.source === 'powerpoint-live' ||
          Boolean(presenterState.canLaunchPowerPoint);
        btnShowFullscreen.disabled = !canToggle;
      }
    }, 3000);
  });

  // =========================================================================
  // TOOLTIP KHI NHẤN GIỮ (LONG-PRESS) 2 NÚT GIỮA TRÊN THANH CÔNG CỤ DƯỚI
  // =========================================================================
  const HOLD_TOOLTIP_DELAY_MS = 420;
  let dockTooltipHideTimer = 0;

  function hideDockTooltip() {
    if (dockTooltipHideTimer) {
      window.clearTimeout(dockTooltipHideTimer);
      dockTooltipHideTimer = 0;
    }
    if (dockTooltip) {
      dockTooltip.hidden = true;
      dockTooltip.textContent = '';
    }
  }

  function getDockTooltipText(kind) {
    const hasDeck = Boolean(presenterState && (presenterState.totalSlides || 0) > 0);
    if (kind === 'black') {
      if (!hasDeck) return t('Che đen màn hình (mở bài trước)');
      return presenterState.screenMode === 'black'
        ? t('Đang che đen — chạm để chiếu lại')
        : t('Che đen màn hình');
    }
    if (kind === 'show') {
      if (!hasDeck) return t('Chiếu toàn màn hình (mở bài trước)');
      return presenterState.source === 'powerpoint-live' &&
        presenterState.slideShowActive
        ? t('Thoát trình chiếu toàn màn hình')
        : t('Bật trình chiếu toàn màn hình');
    }
    return '';
  }

  function showDockTooltip(slotEl, kind) {
    if (!thumbBar || !dockTooltip) return;
    const text = getDockTooltipText(kind);
    if (!text) return;
    if (dockTooltipHideTimer) {
      window.clearTimeout(dockTooltipHideTimer);
      dockTooltipHideTimer = 0;
    }
    dockTooltip.textContent = text;
    dockTooltip.hidden = false;

    const barRect = thumbBar.getBoundingClientRect();
    const slotRect = slotEl.getBoundingClientRect();
    const tipWidth = dockTooltip.offsetWidth;
    const minLeft = 12;
    const maxLeft = Math.max(minLeft, barRect.width - tipWidth - 12);
    const rawCenter = slotRect.left - barRect.left + slotRect.width / 2 - tipWidth / 2;
    const clampedLeft = Math.min(maxLeft, Math.max(minLeft, rawCenter));
    dockTooltip.style.transform = `translateX(${Math.round(clampedLeft)}px)`;
  }

  for (const slot of ctrlHoldSlots) {
    const kind = slot.dataset.tooltipKind || '';
    let holdTimer = 0;
    let startX = 0;
    let startY = 0;
    let suppressNextClick = false;

    const cancelPendingHold = () => {
      if (holdTimer) {
        window.clearTimeout(holdTimer);
        holdTimer = 0;
      }
    };

    slot.addEventListener('pointerdown', (e) => {
      if (e.pointerType === 'mouse' && e.button !== 0) return;
      cancelPendingHold();
      suppressNextClick = false;
      startX = e.clientX;
      startY = e.clientY;
      holdTimer = window.setTimeout(() => {
        holdTimer = 0;
        suppressNextClick = true;
        vibrateHaptic(14);
        showDockTooltip(slot, kind);
      }, HOLD_TOOLTIP_DELAY_MS);
    });

    slot.addEventListener('pointermove', (e) => {
      if (!holdTimer) return;
      if (Math.abs(e.clientX - startX) > 14 || Math.abs(e.clientY - startY) > 14) {
        cancelPendingHold();
      }
    });

    const onRelease = () => {
      cancelPendingHold();
      if (suppressNextClick) {
        dockTooltipHideTimer = window.setTimeout(() => {
          hideDockTooltip();
          suppressNextClick = false;
        }, 2200);
      }
    };

    slot.addEventListener('pointerup', onRelease);
    slot.addEventListener('pointercancel', onRelease);
    slot.addEventListener('contextmenu', (e) => e.preventDefault());
    slot.addEventListener(
      'click',
      (e) => {
        if (suppressNextClick) {
          e.preventDefault();
          e.stopPropagation();
          suppressNextClick = false;
        } else {
          hideDockTooltip();
        }
      },
      true
    );
  }

  document.addEventListener('pointerdown', (e) => {
    if (dockTooltip && !dockTooltip.hidden && !thumbBar?.contains(e.target)) {
      hideDockTooltip();
    }
  });

  btnTogglePreview.addEventListener('click', () => {
    showPreview = !showPreview;
    applyLocalVisualPrefs();
    window.requestAnimationFrame(updateNotesScrollShadows);
  });

  // =========================================================================
  // MODAL DIALOGS + FOCUS TRAP + CẤM MODAL CHỒNG MODAL
  // =========================================================================
  function getFocusableElements(container) {
    return Array.from(
      container.querySelectorAll(
        'button:not([disabled]), input:not([disabled]):not([tabindex="-1"]), [tabindex]:not([tabindex="-1"])'
      )
    ).filter((el) => !el.closest('[hidden]'));
  }

  function closeAllListboxes() {
    closeDurationListbox();
    closeThemeListbox();
  }

  function closeAllDialogs() {
    closeAllListboxes();
    slidesBackdrop.hidden = true;
    settingsBackdrop.hidden = true;
    slideViewer.hidden = true;
    if (lastFocusedTrigger && typeof lastFocusedTrigger.focus === 'function') {
      lastFocusedTrigger.focus();
      lastFocusedTrigger = null;
    }
  }

  function openDialog(backdropEl, dialogEl, triggerEl, initialFocusEl) {
    closeAllListboxes();
    slidesBackdrop.hidden = true;
    settingsBackdrop.hidden = true;
    slideViewer.hidden = true;
    lastFocusedTrigger = triggerEl;
    backdropEl.hidden = false;
    const focusTarget = initialFocusEl || getFocusableElements(dialogEl)[0];
    if (focusTarget) {
      window.requestAnimationFrame(() => focusTarget.focus());
    }
  }

  document.addEventListener('keydown', (e) => {
    if (e.key === 'Escape' && dockTooltip && !dockTooltip.hidden) {
      hideDockTooltip();
    }

    const activeDialog = !slidesBackdrop.hidden
      ? slidesDialog
      : !settingsBackdrop.hidden
      ? settingsDialog
      : !slideViewer.hidden
      ? slideViewer
      : null;

    if (activeDialog) {
      if (activeDialog === slideViewer && pinOverlay.hidden) {
        if (e.key === 'ArrowRight' || e.key === 'PageDown') {
          e.preventDefault();
          btnNext.click();
          return;
        }
        if (e.key === 'ArrowLeft' || e.key === 'PageUp') {
          e.preventDefault();
          btnPrev.click();
          return;
        }
      }
      if (e.key === 'Escape') {
        if (!durationListbox.hidden) {
          e.preventDefault();
          closeDurationListbox();
          durationTrigger.focus();
          return;
        }
        e.preventDefault();
        closeAllDialogs();
        return;
      }

      if (e.key === 'Tab') {
        const focusables = getFocusableElements(activeDialog);
        if (focusables.length === 0) return;
        const first = focusables[0];
        const last = focusables[focusables.length - 1];
        if (e.shiftKey && document.activeElement === first) {
          e.preventDefault();
          last.focus();
        } else if (!e.shiftKey && document.activeElement === last) {
          e.preventDefault();
          first.focus();
        }
      }
      return;
    }

    if (!pinOverlay.hidden) {
      return;
    }

    // Phím tắt điều khiển slide chỉ có nghĩa khi đang mở màn hình trình chiếu
    if (window.pocketBox.view !== 'presenter') {
      return;
    }

    if ((e.metaKey || e.ctrlKey) && e.key.toLowerCase() === 'k') {
      e.preventDefault();
      openSlidePicker(btnOpenSlides);
    } else if (e.key === '/' && document.activeElement?.tagName !== 'INPUT') {
      e.preventDefault();
      openSlidePicker(btnOpenSlides);
    } else if (
      (e.key === 'b' || e.key === 'B') &&
      document.activeElement?.tagName !== 'INPUT'
    ) {
      e.preventDefault();
      btnBlack.click();
    } else if (e.key === 'ArrowRight' || e.key === 'PageDown') {
      e.preventDefault();
      btnNext.click();
    } else if (e.key === 'ArrowLeft' || e.key === 'PageUp') {
      e.preventDefault();
      btnPrev.click();
    }
  });

  for (const backdrop of [slidesBackdrop, settingsBackdrop]) {
    backdrop.addEventListener('click', (e) => {
      if (e.target === backdrop) closeAllDialogs();
    });
  }

  btnCloseSlides.addEventListener('click', closeAllDialogs);
  btnCloseSettings.addEventListener('click', closeAllDialogs);

  // =========================================================================
  // SLIDE PICKER SHEET + TÌM KIẾM DEBOUNCE 300MS
  // =========================================================================
  function openSlidePicker(triggerEl) {
    renderSlidePickerList();
    openDialog(slidesBackdrop, slidesDialog, triggerEl, slideSearchInput);
  }

  function renderSlidePickerList() {
    slideListContainer.replaceChildren();
    const slides = presenterState?.slides || [];
    const q = searchQuery.trim().toLowerCase();

    const filtered = q
      ? slides.filter(
          (s) =>
            String(s.index) === q ||
            s.title.toLowerCase().includes(q) ||
            (s.notes && s.notes.toLowerCase().includes(q))
        )
      : slides;

    if (filtered.length === 0) {
      slideSearchEmpty.hidden = false;
      return;
    }

    slideSearchEmpty.hidden = true;
    for (const s of filtered) {
      const li = document.createElement('li');
      const btn = document.createElement('button');
      btn.type = 'button';
      btn.className = 'slide-list-btn';
      if (presenterState && s.index === presenterState.currentSlide) {
        btn.setAttribute('aria-current', 'true');
      }

      const num = document.createElement('span');
      num.className = 'slide-list-num tabular';
      num.textContent = pad2(s.index);

      const textWrap = document.createElement('span');
      textWrap.className = 'slide-list-text';

      const titleSpan = document.createElement('span');
      titleSpan.className = 'slide-list-title';
      titleSpan.textContent = s.title;

      const subSpan = document.createElement('span');
      subSpan.className = 'slide-list-sub';
      subSpan.textContent = s.notes
        ? s.notes.replace(/\s+/g, ' ').slice(0, 80)
        : t('Không có ghi chú');

      textWrap.appendChild(titleSpan);
      textWrap.appendChild(subSpan);
      btn.appendChild(num);
      btn.appendChild(textWrap);

      btn.addEventListener('click', () => {
        vibrateHaptic(20);
        sendAction({ type: 'goto', slide: s.index });
        closeAllDialogs();
      });

      li.appendChild(btn);
      slideListContainer.appendChild(li);
    }
  }

  btnOpenSlides.addEventListener('click', () => openSlidePicker(btnOpenSlides));

  slideSearchInput.addEventListener('input', () => {
    const val = slideSearchInput.value;
    btnClearSearch.hidden = val.length === 0;
    if (searchDebounceTimer) {
      window.clearTimeout(searchDebounceTimer);
    }
    searchDebounceTimer = window.setTimeout(() => {
      searchQuery = val;
      renderSlidePickerList();
    }, 300);
  });

  function clearSlideSearch() {
    slideSearchInput.value = '';
    searchQuery = '';
    btnClearSearch.hidden = true;
    renderSlidePickerList();
    slideSearchInput.focus();
  }

  btnClearSearch.addEventListener('click', clearSlideSearch);
  btnResetSearchEmpty.addEventListener('click', clearSlideSearch);

  // =========================================================================
  // SETTINGS SHEET & 2 CUSTOM LISTBOXES (WAI-ARIA: Duration & Theme)
  // =========================================================================
  btnOpenTimer.addEventListener('click', () =>
    openDialog(settingsBackdrop, settingsDialog, btnOpenTimer, btnTimerToggle)
  );
  btnOpenSettings.addEventListener('click', () =>
    openDialog(
      settingsBackdrop,
      settingsDialog,
      btnOpenSettings,
      settingsDialog.querySelector('[data-font-step]')
    )
  );

  btnTimerToggle.addEventListener('click', () => {
    vibrateHaptic(18);
    if (presenterState?.timer?.status === 'running') {
      sendAction({ type: 'timer_pause' });
    } else {
      sendAction({ type: 'timer_start' });
    }
  });

  btnTimerReset.addEventListener('click', () => {
    vibrateHaptic(18);
    sendAction({ type: 'timer_reset' });
  });

  for (const btn of fontStepButtons) {
    btn.addEventListener('click', () => {
      const next = notesFontSize + Number(btn.dataset.fontStep);
      notesFontSize = Math.min(36, Math.max(16, next));
      applyLocalVisualPrefs();
      updateNotesScrollShadows();
    });
  }

  btnEnableWake.addEventListener('click', () => {
    activateKeepAwakeFromGesture();
  });

  btnToggleShow.addEventListener('click', () => {
    if (!presenterState) return;
    vibrateHaptic(22);
    if (
      presenterState.source === 'powerpoint-live' &&
      presenterState.slideShowActive
    ) {
      sendAction({ type: 'exit_show' });
    } else {
      btnToggleShow.disabled = true;
      btnToggleShow.textContent = t('Đang mở PowerPoint…');
      sendAction({ type: 'start_show', mode: 'fullscreen' });
    }
  });

  function createCheckIcon() {
    const checkSvg = document.createElementNS('http://www.w3.org/2000/svg', 'svg');
    checkSvg.setAttribute('class', 'icon');
    checkSvg.setAttribute('viewBox', '0 0 24 24');
    checkSvg.setAttribute('aria-hidden', 'true');
    const poly = document.createElementNS('http://www.w3.org/2000/svg', 'polyline');
    poly.setAttribute('points', '20 6 9 17 4 12');
    checkSvg.appendChild(poly);
    return checkSvg;
  }

  // --- Custom Listbox 1: Thời lượng mục tiêu ---
  let activeDurationIdx = 2;

  function buildDurationListbox() {
    durationListbox.replaceChildren();
    DURATION_OPTIONS.forEach((opt, idx) => {
      const li = document.createElement('li');
      li.className = 'custom-select-option tabular';
      li.id = `dur-opt-${opt.value}`;
      li.setAttribute('role', 'option');
      const selected = Number(durationHiddenInput.value) === opt.value;
      li.setAttribute('aria-selected', selected ? 'true' : 'false');

      const labelSpan = document.createElement('span');
      labelSpan.textContent = opt.label;
      li.appendChild(labelSpan);
      if (selected) li.appendChild(createCheckIcon());

      li.addEventListener('click', () => {
        selectDurationOption(idx);
        closeDurationListbox();
        durationTrigger.focus();
      });

      durationListbox.appendChild(li);
    });
  }

  function syncDurationSelectValue(seconds) {
    durationHiddenInput.value = String(seconds);
    const matchIdx = DURATION_OPTIONS.findIndex((o) => o.value === seconds);
    if (matchIdx >= 0) {
      activeDurationIdx = matchIdx;
      durationSelectedText.textContent = DURATION_OPTIONS[matchIdx].label;
    } else {
      durationSelectedText.textContent = t('{minutes} phút', { minutes: Math.round(seconds / 60) });
    }
    buildDurationListbox();
  }

  function highlightActiveDurationOption() {
    const items = Array.from(durationListbox.children);
    items.forEach((el, idx) => {
      el.classList.toggle('is-active', idx === activeDurationIdx);
      if (idx === activeDurationIdx) {
        durationTrigger.setAttribute('aria-activedescendant', el.id);
        el.scrollIntoView({ block: 'nearest' });
      }
    });
  }

  function openDurationListbox() {
    closeThemeListbox();
    buildDurationListbox();
    durationListbox.hidden = false;
    durationTrigger.setAttribute('aria-expanded', 'true');
    durationSelectRoot.closest('.setting-row')?.classList.add('is-select-open');
    highlightActiveDurationOption();
  }

  function closeDurationListbox() {
    durationListbox.hidden = true;
    durationTrigger.setAttribute('aria-expanded', 'false');
    durationTrigger.removeAttribute('aria-activedescendant');
    durationSelectRoot.closest('.setting-row')?.classList.remove('is-select-open');
  }

  function selectDurationOption(idx) {
    const chosen = DURATION_OPTIONS[idx];
    if (!chosen) return;
    activeDurationIdx = idx;
    syncDurationSelectValue(chosen.value);
    sendAction({ type: 'timer_target', targetSeconds: chosen.value });
  }

  durationTrigger.addEventListener('click', () => {
    if (durationListbox.hidden) openDurationListbox();
    else closeDurationListbox();
  });

  durationTrigger.addEventListener('keydown', (e) => {
    if (durationListbox.hidden) {
      if (['ArrowDown', 'ArrowUp', 'Enter', ' '].includes(e.key)) {
        e.preventDefault();
        openDurationListbox();
      }
      return;
    }
    if (e.key === 'ArrowDown') {
      e.preventDefault();
      activeDurationIdx = (activeDurationIdx + 1) % DURATION_OPTIONS.length;
      highlightActiveDurationOption();
    } else if (e.key === 'ArrowUp') {
      e.preventDefault();
      activeDurationIdx =
        (activeDurationIdx - 1 + DURATION_OPTIONS.length) % DURATION_OPTIONS.length;
      highlightActiveDurationOption();
    } else if (e.key === 'Home') {
      e.preventDefault();
      activeDurationIdx = 0;
      highlightActiveDurationOption();
    } else if (e.key === 'End') {
      e.preventDefault();
      activeDurationIdx = DURATION_OPTIONS.length - 1;
      highlightActiveDurationOption();
    } else if (e.key === 'Enter' || e.key === ' ') {
      e.preventDefault();
      selectDurationOption(activeDurationIdx);
      closeDurationListbox();
    } else if (e.key === 'Escape') {
      e.preventDefault();
      closeDurationListbox();
    }
  });

  // --- Custom Listbox 2: Tông màu tấm nền (IPS / OLED / Light) ---
  let activeThemeIdx = Math.max(
    0,
    THEME_OPTIONS.findIndex((o) => o.value === theme)
  );

  function buildThemeListbox() {
    themeListbox.replaceChildren();
    THEME_OPTIONS.forEach((opt, idx) => {
      const li = document.createElement('li');
      li.className = 'custom-select-option';
      li.id = `theme-opt-${opt.value}`;
      li.setAttribute('role', 'option');
      const selected = theme === opt.value;
      li.setAttribute('aria-selected', selected ? 'true' : 'false');

      const labelSpan = document.createElement('span');
      labelSpan.textContent = opt.label;
      li.appendChild(labelSpan);
      if (selected) li.appendChild(createCheckIcon());

      li.addEventListener('click', () => {
        theme = opt.value;
        activeThemeIdx = idx;
        applyLocalVisualPrefs();
        closeThemeListbox();
        themeTrigger.focus();
      });

      themeListbox.appendChild(li);
    });
  }

  function syncThemeSelectUi() {
    themeHiddenInput.value = theme;
    const matchIdx = THEME_OPTIONS.findIndex((o) => o.value === theme);
    if (matchIdx >= 0) {
      activeThemeIdx = matchIdx;
      themeSelectedText.textContent = THEME_OPTIONS[matchIdx].label;
    }
    buildThemeListbox();
  }

  function highlightActiveThemeOption() {
    const items = Array.from(themeListbox.children);
    items.forEach((el, idx) => {
      el.classList.toggle('is-active', idx === activeThemeIdx);
      if (idx === activeThemeIdx) {
        themeTrigger.setAttribute('aria-activedescendant', el.id);
        el.scrollIntoView({ block: 'nearest' });
      }
    });
  }

  function openThemeListbox() {
    closeDurationListbox();
    buildThemeListbox();
    themeListbox.hidden = false;
    themeTrigger.setAttribute('aria-expanded', 'true');
    themeSelectRoot.closest('.setting-row')?.classList.add('is-select-open');
    highlightActiveThemeOption();
  }

  function closeThemeListbox() {
    themeListbox.hidden = true;
    themeTrigger.setAttribute('aria-expanded', 'false');
    themeTrigger.removeAttribute('aria-activedescendant');
    themeSelectRoot.closest('.setting-row')?.classList.remove('is-select-open');
  }

  themeTrigger.addEventListener('click', () => {
    if (themeListbox.hidden) openThemeListbox();
    else closeThemeListbox();
  });

  themeTrigger.addEventListener('keydown', (e) => {
    if (themeListbox.hidden) {
      if (['ArrowDown', 'ArrowUp', 'Enter', ' '].includes(e.key)) {
        e.preventDefault();
        openThemeListbox();
      }
      return;
    }
    if (e.key === 'ArrowDown') {
      e.preventDefault();
      activeThemeIdx = (activeThemeIdx + 1) % THEME_OPTIONS.length;
      highlightActiveThemeOption();
    } else if (e.key === 'ArrowUp') {
      e.preventDefault();
      activeThemeIdx =
        (activeThemeIdx - 1 + THEME_OPTIONS.length) % THEME_OPTIONS.length;
      highlightActiveThemeOption();
    } else if (e.key === 'Home') {
      e.preventDefault();
      activeThemeIdx = 0;
      highlightActiveThemeOption();
    } else if (e.key === 'End') {
      e.preventDefault();
      activeThemeIdx = THEME_OPTIONS.length - 1;
      highlightActiveThemeOption();
    } else if (e.key === 'Enter' || e.key === ' ') {
      e.preventDefault();
      const chosen = THEME_OPTIONS[activeThemeIdx];
      if (chosen) {
        theme = chosen.value;
        applyLocalVisualPrefs();
      }
      closeThemeListbox();
    } else if (e.key === 'Escape') {
      e.preventDefault();
      closeThemeListbox();
    }
  });

  document.addEventListener('click', (e) => {
    if (!durationListbox.hidden && !durationSelectRoot.contains(e.target)) {
      closeDurationListbox();
    }
    if (!themeListbox.hidden && !themeSelectRoot.contains(e.target)) {
      closeThemeListbox();
    }
  });

  // Khởi động
  const isIphoneDevice = isIosDevice && !isIpadDevice;
  const rootEl = document.documentElement;
  const canUseFullscreenApi = () =>
    Boolean(
      !isIphoneDevice &&
        (typeof rootEl.requestFullscreen === 'function' ||
          typeof rootEl.webkitRequestFullscreen === 'function')
    );
  const isDocumentFullscreen = () =>
    Boolean(document.fullscreenElement || document.webkitFullscreenElement);

  function syncScreenFullscreenUi(customHint = '') {
    const standalone = isStandalonePwa();
    const supported = canUseFullscreenApi();
    const active = isDocumentFullscreen();

    for (const hint of fullscreenHints) {
      if (standalone) {
        hint.textContent = t('Đang mở toàn màn hình từ Màn hình chính');
      } else if (customHint) {
        hint.textContent = customHint;
      } else if (supported) {
        hint.textContent = active
          ? t('Đang bật — vuốt mép màn hình hoặc bấm Thoát để trở lại')
          : t('Ẩn thanh địa chỉ trình duyệt khi trình chiếu');
      } else {
        hint.textContent = t('Mở bằng Safari → Chia sẻ → Thêm vào MH chính để dùng toàn màn hình');
      }
    }

    for (const btn of fullscreenToggleButtons) {
      if (standalone) {
        btn.hidden = false;
        btn.disabled = true;
        btn.setAttribute('aria-pressed', 'true');
        btn.textContent = t('Đang bật');
      } else if (supported) {
        btn.hidden = false;
        btn.disabled = false;
        btn.setAttribute('aria-pressed', active ? 'true' : 'false');
        btn.textContent = active ? t('Thoát') : t('Bật');
      } else {
        btn.hidden = true;
      }
    }
  }

  async function toggleScreenFullscreen() {
    activateKeepAwakeFromGesture();
    if (isStandalonePwa() || !canUseFullscreenApi()) {
      syncScreenFullscreenUi();
      return;
    }
    try {
      if (isDocumentFullscreen()) {
        if (typeof document.exitFullscreen === 'function') {
          await document.exitFullscreen();
        } else if (typeof document.webkitExitFullscreen === 'function') {
          document.webkitExitFullscreen();
        }
      } else if (typeof rootEl.requestFullscreen === 'function') {
        try {
          await rootEl.requestFullscreen({ navigationUI: 'hide' });
        } catch {
          await rootEl.requestFullscreen();
        }
      } else if (typeof rootEl.webkitRequestFullscreen === 'function') {
        rootEl.webkitRequestFullscreen();
      }
      syncScreenFullscreenUi();
    } catch {
      syncScreenFullscreenUi(
        t(
          'Trình duyệt chặn toàn màn hình trên HTTP — hãy chọn Thêm vào màn hình chính trong menu trình duyệt'
        )
      );
    }
  }

  for (const btn of fullscreenToggleButtons) {
    btn.addEventListener('click', () => {
      vibrateHaptic(16);
      void toggleScreenFullscreen();
    });
  }
  document.addEventListener('fullscreenchange', () => syncScreenFullscreenUi());
  document.addEventListener('webkitfullscreenchange', () => syncScreenFullscreenUi());

  window.pocketBox.connect({
    send: sendAction,
    haptic: vibrateHaptic,
    // Vùng ghi chú chỉ đo được chiều cao sau khi màn hình trình chiếu hiện ra
    onViewChange: updateNotesScrollShadows,
  });
  applyLocalVisualPrefs();
  syncScreenFullscreenUi();
  buildDurationListbox();
  void checkSessionAndConnect();
})();
