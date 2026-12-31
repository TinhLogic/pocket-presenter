// Khung Pocket Box trên điện thoại: Dock, Màn hình chính, Nghe nhạc và trạng thái ghi nhớ thiết bị.
// app.js giữ kết nối tới máy tính và chuyển các gói tin không thuộc phần trình chiếu sang đây.
(() => {
  'use strict';

  const VIEWS = ['home', 'music', 'presenter', 'settings'];
  const $ = (id) => document.getElementById(id);

  const dock = $('dock');
  const btnOpenDock = $('btnOpenDock');
  const player = $('player');
  const homePlayerSlot = $('homePlayerSlot');
  const viewMusic = $('viewMusic');

  let send = () => {};
  let haptic = () => {};
  let onViewChange = () => {};

  // =========================================================================
  // CHUYỂN MÀN HÌNH
  // =========================================================================
  const initialView = new URLSearchParams(window.location.search).get('view');
  let view = VIEWS.includes(initialView) ? initialView : 'home';

  function showView(next) {
    view = next;
    document.body.dataset.view = next;

    // Chỉ có một trình phát, dời qua lại giữa thẻ nhỏ ở màn hình chính và màn hình Nghe nhạc
    const slot = next === 'music' ? viewMusic : homePlayerSlot;
    if (player.parentElement !== slot) slot.appendChild(player);
    $('playerOpen').disabled = next === 'music';

    for (const panel of document.querySelectorAll('[data-view-panel]')) {
      panel.hidden = panel.dataset.viewPanel !== next;
    }
    for (const btn of dock.querySelectorAll('[data-view]')) {
      if (btn.dataset.view === next) btn.setAttribute('aria-current', 'page');
      else btn.removeAttribute('aria-current');
    }

    const params = new URLSearchParams(window.location.search);
    if (next === 'home') params.delete('view');
    else params.set('view', next);
    const qs = params.toString();
    window.history.replaceState(null, '', qs ? `?${qs}` : window.location.pathname);
    onViewChange();
  }

  dock.addEventListener('click', (e) => {
    const btn = e.target.closest('[data-view]');
    if (!btn) return;
    haptic(14);
    showView(btn.dataset.view);
  });

  // Ở màn hình trình chiếu bấm nút Home là về thẳng màn hình chính
  btnOpenDock.addEventListener('click', () => {
    haptic(14);
    showView('home');
  });

  // =========================================================================
  // ĐỒNG HỒ
  // =========================================================================
  const locale = document.documentElement.lang === 'en' ? 'en-US' : 'vi-VN';
  const dateFormat = new Intl.DateTimeFormat(locale, {
    weekday: 'long',
    day: 'numeric',
    month: 'long',
    year: 'numeric',
  });
  const pad2 = (n) => String(n).padStart(2, '0');

  function setText(el, text) {
    if (el.textContent !== text) el.textContent = text;
  }

  function tickClock() {
    const now = new Date();
    setText($('clockHours'), pad2(now.getHours()));
    setText($('clockMinutes'), pad2(now.getMinutes()));
    setText($('clockSeconds'), pad2(now.getSeconds()));
    setText($('clockDate'), dateFormat.format(now));
  }

  // =========================================================================
  // DÒNG TRẠNG THÁI: TÊN MÁY VÀ PIN
  // =========================================================================
  let connected = false;
  let boxStatus = null;

  // Phần tử SVG không có thuộc tính `hidden` như HTML nên phải đặt qua attribute
  function showIcon(id, visible) {
    $(id).toggleAttribute('hidden', !visible);
  }

  function renderBattery(textId, boltId, battery) {
    setText($(textId), battery ? `${battery.percent}%` : '--');
    showIcon(boltId, Boolean(battery?.charging));
  }

  function renderStatusLine() {
    $('homeConnDot').dataset.state = connected ? 'ok' : 'offline';
    let name = t('Đang kết nối…');
    if (connected && boxStatus?.deviceName) {
      name = boxStatus.userName
        ? `${boxStatus.deviceName} (${boxStatus.userName})`
        : boxStatus.deviceName;
    } else if (connected) {
      name = t('Đã kết nối');
    }
    setText($('homeDeviceName'), name);
    renderBattery(
      'homeComputerBattery',
      'homeComputerCharging',
      connected ? boxStatus?.battery : null
    );
  }

  // Chrome chỉ cho đọc pin trên trang an toàn (HTTPS hoặc localhost), Safari thì không hỗ trợ.
  // Mở qua mạng LAN bằng HTTP thì điện thoại sẽ hiện `--`.
  let phoneBattery = null;

  function reportPhoneBattery() {
    if (!phoneBattery) return;
    const battery = {
      percent: Math.round(phoneBattery.level * 100),
      charging: phoneBattery.charging,
    };
    renderBattery('homePhoneBattery', 'homePhoneCharging', battery);
    send({ type: 'device_battery', ...battery });
  }

  if (typeof navigator.getBattery === 'function') {
    navigator
      .getBattery()
      .then((battery) => {
        phoneBattery = battery;
        battery.addEventListener('levelchange', reportPhoneBattery);
        battery.addEventListener('chargingchange', reportPhoneBattery);
        reportPhoneBattery();
      })
      .catch(() => {});
  }

  // =========================================================================
  // THỜI TIẾT (mã WMO)
  // =========================================================================
  const WEATHER_STALE_MS = 60 * 60 * 1000;

  function describeWeather(code, isDay) {
    if (code === 0) {
      return isDay ? ['iconSun', t('Trời nắng')] : ['iconMoon', t('Trời quang')];
    }
    if (code === 1) return [isDay ? 'iconSun' : 'iconMoon', t('Ít mây')];
    if (code === 2) return [isDay ? 'iconPartly' : 'iconPartlyNight', t('Có mây')];
    if (code === 3) return ['iconCloud', t('Nhiều mây')];
    if (code === 45 || code === 48) return ['iconFog', t('Sương mù')];
    if ([56, 57, 66, 67].includes(code)) return ['iconRain', t('Mưa băng giá')];
    if (code >= 51 && code <= 55) return ['iconRain', t('Mưa phùn')];
    if (code === 61) return ['iconRain', t('Mưa nhỏ')];
    if (code === 63) return ['iconRain', t('Mưa vừa')];
    if (code === 65) return ['iconRain', t('Mưa to')];
    if (code >= 80 && code <= 82) return ['iconRain', t('Mưa rào')];
    if ((code >= 71 && code <= 77) || code === 85 || code === 86) {
      return ['iconSnow', t('Có tuyết')];
    }
    if (code >= 95) return ['iconStorm', t('Có dông')];
    return ['iconCloud', t('Có mây')];
  }

  let weather = null;
  let weatherClockOffsetMs = 0;

  function renderWeather() {
    $('homeWeather').hidden = !weather;
    if (!weather) return;
    const [icon, condition] = describeWeather(weather.code, weather.isDay);
    $('weatherIcon').setAttribute('href', `#${icon}`);
    setText($('weatherTemp'), `${Math.round(weather.temperature)}°`);
    setText($('weatherCondition'), weather.place ? `${condition} · ${weather.place}` : condition);
    const details = [
      t('Cao {high}° · Thấp {low}°', {
        high: Math.round(weather.high),
        low: Math.round(weather.low),
      }),
      t('Cảm giác như {value}°', { value: Math.round(weather.apparentTemperature) }),
    ];
    if (Date.now() + weatherClockOffsetMs - weather.fetchedAtMs > WEATHER_STALE_MS) {
      const at = new Date(weather.fetchedAtMs);
      details.push(
        t('Cập nhật lúc {time}', { time: `${pad2(at.getHours())}:${pad2(at.getMinutes())}` })
      );
    }
    setText($('weatherDetail'), details.join(' · '));
  }

  // =========================================================================
  // NGHE NHẠC
  // =========================================================================
  const playerArt = $('playerArt');
  const musicBackdrop = $('musicBackdrop');
  const musicBackdropImg = $('musicBackdropImg');
  const playerSeek = $('playerSeek');
  const playerVolume = $('playerVolume');
  const playerToggle = $('playerToggle');

  let track = null;
  let trackClockOffsetMs = 0;
  let sampledAtMs = 0;
  // Trong lúc kéo và ngay sau đó, số liệu máy tính gửi về vẫn là giá trị cũ nên phải bỏ qua
  let seekHeldUntil = 0;
  let volumeHeldUntil = 0;
  const HOLD_AFTER_INPUT_MS = 1800;

  function formatTime(ms) {
    const total = Math.max(0, Math.floor(ms / 1000));
    const hours = Math.floor(total / 3600);
    const minutes = Math.floor((total % 3600) / 60);
    const tail = pad2(total % 60);
    return hours > 0 ? `${hours}:${pad2(minutes)}:${tail}` : `${minutes}:${tail}`;
  }

  function paintSlider(slider) {
    const ratio = (slider.value - slider.min) / (slider.max - slider.min || 1);
    slider.style.setProperty('--fill', `${ratio * 100}%`);
  }

  let lastNonZeroVolume = 50;

  function paintVolume() {
    paintSlider(playerVolume);
    const vol = Number(playerVolume.value);
    if (vol > 0) lastNonZeroVolume = vol;
    setText($('playerVolumeText'), playerVolume.value);
    const muted = vol === 0;
    showIcon('playerIconVol', !muted);
    showIcon('playerIconMute', muted);
    $('playerMute').setAttribute('aria-label', muted ? t('Bật tiếng') : t('Tắt tiếng'));
  }

  function currentPositionMs() {
    if (!track || track.positionMs === null) return null;
    const elapsed =
      track.status === 'playing' ? Date.now() + trackClockOffsetMs - sampledAtMs : 0;
    const position = track.positionMs + Math.max(0, elapsed);
    return track.durationMs ? Math.min(position, track.durationMs) : position;
  }

  function renderProgress() {
    if (Date.now() < seekHeldUntil) return;
    const position = currentPositionMs();
    const hasTimeline = position !== null && Boolean(track?.durationMs);
    $('playerProgress').hidden = !hasTimeline;
    if (!hasTimeline) return;
    playerSeek.max = String(track.durationMs);
    playerSeek.value = String(position);
    playerSeek.setAttribute(
      'aria-valuetext',
      `${formatTime(position)} / ${formatTime(track.durationMs)}`
    );
    paintSlider(playerSeek);
    setText($('playerElapsed'), formatTime(position));
    setText($('playerDuration'), formatTime(track.durationMs));
  }

  function renderPlayState() {
    const status = track?.status ?? 'paused';
    showIcon('playerIconPlay', status === 'paused');
    showIcon('playerIconPause', status === 'playing');
    showIcon('playerIconBoth', status === 'unknown');
    playerToggle.setAttribute(
      'aria-label',
      status === 'playing' ? t('Tạm dừng') : status === 'paused' ? t('Phát') : t('Phát hoặc dừng')
    );
  }

  function renderArtwork(url) {
    if ((playerArt.getAttribute('src') || '') === (url || '')) return;
    playerArt.hidden = true;
    delete playerArt.parentElement.dataset.shape;
    if (url) {
      playerArt.src = url;
    } else {
      playerArt.removeAttribute('src');
      musicBackdrop.hidden = true;
      musicBackdropImg.removeAttribute('src');
      applyArtColor(null);
    }
  }
  playerArt.addEventListener('load', () => {
    playerArt.hidden = false;
    const ratio = playerArt.naturalWidth / (playerArt.naturalHeight || 1);
    playerArt.parentElement.dataset.shape = ratio > 1.35 ? 'wide' : 'square';
    const src = playerArt.getAttribute('src');
    if (src) {
      musicBackdropImg.src = src;
      musicBackdrop.hidden = false;
    }
    applyArtColor(readArtColor(playerArt));
  });
  playerArt.addEventListener('error', () => {
    delete playerArt.parentElement.dataset.shape;
    musicBackdrop.hidden = true;
    musicBackdropImg.removeAttribute('src');
  });

  const HUE_STEP = 24;

  /** Sắc màu nổi bật nhất của ảnh bìa. Ảnh gần như đen trắng thì trả về màu rất nhạt. */
  function readArtColor(image) {
    const size = 32;
    const canvas = document.createElement('canvas');
    canvas.width = size;
    canvas.height = size;
    const ctx = canvas.getContext('2d', { willReadFrequently: true });
    ctx.drawImage(image, 0, 0, size, size);
    const { data } = ctx.getImageData(0, 0, size, size);

    const groups = Array.from({ length: 360 / HUE_STEP }, () => ({ weight: 0, hue: 0 }));
    let total = 0;
    for (let i = 0; i < data.length; i += 4) {
      const [red, green, blue] = [data[i] / 255, data[i + 1] / 255, data[i + 2] / 255];
      const max = Math.max(red, green, blue);
      const chroma = max - Math.min(red, green, blue);
      if (chroma < 0.08) continue;
      let hue;
      if (max === red) hue = ((green - blue) / chroma + 6) % 6;
      else if (max === green) hue = (blue - red) / chroma + 2;
      else hue = (red - green) / chroma + 4;
      hue *= 60;
      // Vùng rực rỡ phải nặng ký hơn, nếu không nền tối của ảnh sẽ lấn át
      const weight = chroma * chroma;
      const group = groups[Math.floor(hue / HUE_STEP) % groups.length];
      group.weight += weight;
      group.hue += hue * weight;
      total += weight;
    }
    if (total < size * size * 0.01) return { hue: 230, saturation: 14 };
    const main = groups.reduce((a, b) => (b.weight > a.weight ? b : a));
    return { hue: Math.round(main.hue / main.weight), saturation: 72 };
  }

  function applyArtColor(color) {
    const { style } = document.documentElement;
    if (color) {
      style.setProperty('--art-hue', String(color.hue));
      style.setProperty('--art-saturation', `${color.saturation}%`);
    } else {
      style.removeProperty('--art-hue');
      style.removeProperty('--art-saturation');
    }
  }

  function renderMedia(media, serverTimeMs) {
    track = media.track;
    sampledAtMs = media.sampledAtMs;
    trackClockOffsetMs = serverTimeMs - Date.now();

    player.dataset.empty = track ? 'false' : 'true';
    $('playerPanel').hidden = !track;
    setText($('playerSource'), track?.source ?? '');
    setText($('playerTitle'), track?.title ?? t('Chưa phát nhạc'));
    setText(
      $('playerArtist'),
      track
        ? [track.artist, track.album].filter(Boolean).join(' · ')
        : t('Mở nhạc trên máy tính để điều khiển tại đây')
    );
    renderArtwork(track?.artworkUrl);
    renderPlayState();
    renderProgress();

    const issueHint = $('playerIssueHint');
    if (media.issue?.kind === 'browser-javascript' && media.issue.app) {
      setText(
        issueHint,
        t('Bật Allow JavaScript from Apple Events trong {app} để tua và xem thời lượng', {
          app: media.issue.app,
        })
      );
      issueHint.hidden = false;
    } else {
      issueHint.hidden = true;
    }

    $('playerVolumeRow').hidden = media.volume === null;
    if (media.volume !== null && Date.now() >= volumeHeldUntil) {
      playerVolume.value = String(media.volume);
      paintVolume();
    }
  }

  $('playerOpen').addEventListener('click', () => showView('music'));

  playerToggle.addEventListener('click', () => {
    haptic(18);
    send({ type: 'media_play_pause' });
    if (!track || track.status === 'unknown') return;
    // Đổi nút ngay cho nhạy tay, máy tính sẽ báo lại trạng thái thật
    const position = currentPositionMs();
    track = {
      ...track,
      positionMs: position,
      status: track.status === 'playing' ? 'paused' : 'playing',
    };
    sampledAtMs = Date.now() + trackClockOffsetMs;
    renderPlayState();
  });
  function seekBy(deltaSeconds) {
    haptic(14);
    send({ type: 'media_seek_relative', deltaSeconds });
    const pos = currentPositionMs();
    if (pos === null || !track) return;
    const max = track.durationMs || Infinity;
    track = {
      ...track,
      positionMs: Math.max(0, Math.min(max, pos + deltaSeconds * 1000)),
    };
    sampledAtMs = Date.now() + trackClockOffsetMs;
    seekHeldUntil = Date.now() + HOLD_AFTER_INPUT_MS;
    renderProgress();
  }

  $('playerBack10').addEventListener('click', () => seekBy(-10));
  $('playerFwd10').addEventListener('click', () => seekBy(10));
  $('playerPrev').addEventListener('click', () => {
    haptic(18);
    send({ type: 'media_prev' });
  });
  $('playerNext').addEventListener('click', () => {
    haptic(18);
    send({ type: 'media_next' });
  });
  $('playerMute').addEventListener('click', () => {
    haptic(14);
    const current = Number(playerVolume.value);
    const next = current === 0 ? lastNonZeroVolume || 50 : 0;
    volumeHeldUntil = Date.now() + HOLD_AFTER_INPUT_MS;
    playerVolume.value = String(next);
    paintVolume();
    send({ type: 'media_volume', percent: next });
  });

  playerSeek.addEventListener('input', () => {
    seekHeldUntil = Infinity;
    paintSlider(playerSeek);
    setText($('playerElapsed'), formatTime(Number(playerSeek.value)));
  });
  playerSeek.addEventListener('change', () => {
    seekHeldUntil = Date.now() + HOLD_AFTER_INPUT_MS;
    send({ type: 'media_seek', positionMs: Math.round(Number(playerSeek.value)) });
  });

  const VOLUME_SEND_INTERVAL_MS = 150;
  let volumeSendTimer = 0;

  function sendVolume() {
    volumeSendTimer = 0;
    send({ type: 'media_volume', percent: Number(playerVolume.value) });
  }

  playerVolume.addEventListener('input', () => {
    volumeHeldUntil = Date.now() + HOLD_AFTER_INPUT_MS;
    paintVolume();
    if (!volumeSendTimer) volumeSendTimer = window.setTimeout(sendVolume, VOLUME_SEND_INTERVAL_MS);
  });

  // =========================================================================
  // NỐI VỚI app.js
  // =========================================================================
  window.pocketBox = {
    get view() {
      return view;
    },

    connect(bridge) {
      ({ send, haptic, onViewChange } = bridge);
      showView(view);
    },

    setConnected(isConnected) {
      connected = isConnected;
      renderStatusLine();
      if (isConnected) reportPhoneBattery();
    },

    setTrusted(isTrusted) {
      setText(
        $('trustStatusText'),
        isTrusted
          ? t('Đã nhớ thiết bị này — lần sau mở là dùng ngay')
          : t('Chưa nhớ — bật Nhớ thiết bị trên máy tính rồi ghép nối lại')
      );
    },

    handleMessage(message) {
      if (message.type === 'box_status') {
        boxStatus = message.status;
        renderStatusLine();
      } else if (message.type === 'media_state') {
        renderMedia(message.media, message.serverTimeMs);
      } else if (message.type === 'weather_state') {
        weather = message.weather;
        weatherClockOffsetMs = message.serverTimeMs - Date.now();
        renderWeather();
      }
    },
  };

  // Mất Internet thì không có gói tin mới, nhãn giờ cập nhật phải tự hiện khi số liệu cũ đi
  window.setInterval(renderWeather, 60 * 1000);

  tickClock();
  window.setInterval(() => {
    tickClock();
    renderProgress();
  }, 500);
})();
