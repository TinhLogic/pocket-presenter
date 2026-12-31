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
    return JSON.stringify({
      status,
      title: meta?.title || '',
      artist: meta?.artist || '',
      album: meta?.album || '',
      artwork: covers[covers.length - 1] || '',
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
