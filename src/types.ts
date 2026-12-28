export interface SlideData {
  /** Thứ tự slide bắt đầu từ 1 / 1-based slide index */
  index: number;
  /** Tiêu đề slide / Slide title */
  title: string;
  /** Tóm tắt nội dung chính trên mặt slide / Summary lines shown on the slide */
  bodyLines: string[];
  /** Ghi chú nhắc bài của diễn giả / Speaker notes for the presenter */
  notes: string;
  /** Đường dẫn ảnh xem trước 16:9 / 16:9 preview image URL */
  previewUrl: string;
}

export type ScreenMode =
  | 'running'
  | 'black'
  | 'white'
  | 'paused'
  | 'editor'
  | 'standalone';

export type SourceKind = 'powerpoint-live' | 'pptx-file' | 'demo';

export type SlideShowLaunchMode = 'fullscreen' | 'window';

export interface TimerState {
  status: 'idle' | 'running' | 'paused';
  targetSeconds: number;
  accumulatedMs: number;
  startedAtMs: number | null;
}

export interface PresenterState {
  deckId: string;
  deckName: string;
  source: SourceKind;
  powerpointRunning: boolean;
  slideShowActive: boolean;
  canLaunchPowerPoint: boolean;
  canExportPng: boolean;
  pngExported: boolean;
  exportingPng: boolean;
  currentSlide: number;
  totalSlides: number;
  screenMode: ScreenMode;
  slides: SlideData[];
  timer: TimerState;
  serverTimeMs: number;
}

export type ClientActionMessage =
  | { type: 'next' }
  | { type: 'prev' }
  | { type: 'goto'; slide: number }
  | { type: 'toggle_black' }
  | { type: 'toggle_white' }
  | { type: 'start_show'; mode?: SlideShowLaunchMode }
  | { type: 'exit_show' }
  | { type: 'export_png' }
  | { type: 'timer_start' }
  | { type: 'timer_pause' }
  | { type: 'timer_reset' }
  | { type: 'timer_target'; targetSeconds: number }
  | { type: 'refresh' };
