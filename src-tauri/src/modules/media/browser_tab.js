// Chạy trong tab đang mở trang nghe nhạc. Trả JSON mô tả bài đang phát, hoặc thực hiện lệnh.
((command, value) => {
  const elements = [...document.querySelectorAll('video, audio')].filter(
    (el) => el.duration > 0 || !el.paused
  );
  const media = elements.find((el) => !el.paused) || elements[0];
  const session = navigator.mediaSession;

  if (command === 'read') {
    const meta = session?.metadata;
    let status = 'none';
    if (media) status = media.paused ? 'paused' : 'playing';
    else if (session && session.playbackState !== 'none') status = session.playbackState;
    else if (meta) status = 'unknown';
    const covers = [...(meta?.artwork || [])].map((a) => a.src).filter((s) => s.startsWith('https:'));
    let artwork = covers[covers.length - 1] || '';
    if (!artwork) {
      const host = location.hostname.replace(/^www\./, '');
      if (host === 'youtube.com' || host === 'm.youtube.com' || host === 'music.youtube.com') {
        const params = new URLSearchParams(location.search);
        const pathMatch = location.pathname.match(/^\/(?:shorts|live)\/([A-Za-z0-9_-]{6,32})/);
        const vid = params.get('v') || (pathMatch && pathMatch[1]) || '';
        if (/^[A-Za-z0-9_-]{6,32}$/.test(vid)) {
          artwork = `https://i.ytimg.com/vi/${vid}/maxresdefault.jpg`;
        }
      }
    }
    if (!artwork) {
      const poster = media?.poster || '';
      const og = document.querySelector('meta[property="og:image"]')?.content || '';
      const fallback = poster.startsWith('https:') ? poster : og.startsWith('https:') ? og : '';
      artwork = fallback;
    }
    return JSON.stringify({
      status,
      title: meta?.title || '',
      artist: meta?.artist || '',
      album: meta?.album || '',
      artwork,
      position: media ? media.currentTime : null,
      // Buổi phát trực tiếp có thời lượng vô hạn, JSON sẽ ghi thành null
      duration: media ? media.duration : null,
    });
  }

  if (command === 'seek') {
    if (!media) return 'miss';
    media.currentTime = value;
    return 'ok';
  }

  if (command === 'seekBy') {
    if (!media) return 'miss';
    const max = Number.isFinite(media.duration) ? media.duration : Infinity;
    media.currentTime = Math.max(0, Math.min(max, media.currentTime + value));
    return 'ok';
  }

  if (command === 'toggle' && media) {
    if (media.paused) media.play()?.catch(() => {});
    else media.pause();
    return 'ok';
  }

  const buttons = {
    toggle: ['[data-testid="control-button-playpause"]', '.playControl', '#play-pause-button'],
    next: [
      '.ytp-next-button',
      'ytmusic-player-bar .next-button',
      '[data-testid="control-button-skip-forward"]',
      '.skipControl__next',
    ],
    prev: [
      'ytmusic-player-bar .previous-button',
      '[data-testid="control-button-skip-back"]',
      '.skipControl__previous',
      '.ytp-prev-button',
    ],
  };
  const button = (buttons[command] || [])
    .map((selector) => document.querySelector(selector))
    .find((el) => el && !el.disabled);
  if (!button) return 'miss';
  button.click();
  return 'ok';
})
