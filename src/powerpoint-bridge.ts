import { execFile } from 'node:child_process';
import crypto from 'node:crypto';
import fs from 'node:fs';
import path from 'node:path';
import { promisify } from 'node:util';
import { parsePptxBuffer } from './pptx-parser.ts';
import type {
  ScreenMode,
  SlideData,
  SlideShowLaunchMode,
} from './types.ts';

const execFileAsync = promisify(execFile);

export interface PowerPointLiveStatus {
  running: boolean;
  hasPresentation: boolean;
  presentationName: string;
  presentationPath: string;
  totalSlides: number;
  slideShowActive: boolean;
  currentSlide: number;
  screenMode: ScreenMode;
}

interface CachedDeckEntry {
  deckId: string;
  deckName: string;
  filePath: string;
  mtimeMs: number;
  totalSlides: number;
  slides: Omit<SlideData, 'previewUrl'>[];
  pngDir: string;
  pngFilesBySlide: Map<number, string>;
}

function escapeAppleScriptString(input: string): string {
  return input.replace(/\\/g, '\\\\').replace(/"/g, '\\"');
}

async function isPowerPointProcessRunning(): Promise<boolean> {
  try {
    await execFileAsync('pgrep', ['-x', 'Microsoft PowerPoint']);
    return true;
  } catch {
    return false;
  }
}

async function runAppleScript(script: string, timeoutMs = 8000): Promise<string> {
  const { stdout } = await execFileAsync('osascript', ['-e', script], {
    timeout: timeoutMs,
    maxBuffer: 8 * 1024 * 1024,
  });
  return stdout.trim();
}

function mapRawSlideState(raw: string, slideShowActive: boolean): ScreenMode {
  if (!slideShowActive) {
    return 'editor';
  }
  const normalized = raw.toLowerCase();
  if (normalized.includes('black')) return 'black';
  if (normalized.includes('white')) return 'white';
  if (normalized.includes('paused')) return 'paused';
  return 'running';
}

export class MacPowerPointBridge {
  private readonly cacheRoot: string;
  private cachedDeck: CachedDeckEntry | null = null;
  private exportingPngPromise: Promise<boolean> | null = null;

  constructor(cacheRoot: string) {
    this.cacheRoot = cacheRoot;
    fs.mkdirSync(this.cacheRoot, { recursive: true });
  }

  public isExportingPng(): boolean {
    return this.exportingPngPromise !== null;
  }

  public getExportedPngPath(deckId: string, slideIndex: number): string | null {
    if (!this.cachedDeck || this.cachedDeck.deckId !== deckId) {
      return null;
    }
    const found = this.cachedDeck.pngFilesBySlide.get(slideIndex);
    if (found && fs.existsSync(found)) {
      return found;
    }
    return null;
  }

  /**
   * Đọc trạng thái thời gian thực của Microsoft PowerPoint mà không tự ý khởi chạy ứng dụng khi đang đóng.
   */
  public async pollStatus(): Promise<PowerPointLiveStatus> {
    const running = await isPowerPointProcessRunning();
    if (!running) {
      return {
        running: false,
        hasPresentation: false,
        presentationName: '',
        presentationPath: '',
        totalSlides: 0,
        slideShowActive: false,
        currentSlide: 1,
        screenMode: 'standalone',
      };
    }

    const script = `
tell application "Microsoft PowerPoint"
  if (count of presentations) is 0 then
    return "NO_DECK"
  end if
  set p to active presentation
  set pName to name of p
  set pPath to ""
  try
    set pPath to full name of p
  end try
  set totalCnt to count of slides of p
  set isShow to false
  set curPos to 1
  set stText to "editor"
  if (count of slide show windows) > 0 then
    set isShow to true
    try
      set ssv to slideshow view of slide show window 1
      set curPos to current show position of ssv
      set stText to (slide state of ssv) as text
    end try
  else if (count of document windows) > 0 then
    try
      set curPos to slide index of slide of view of active window
    end try
  end if
  set sep to character id 31
  return "OK" & sep & pName & sep & pPath & sep & (totalCnt as text) & sep & (isShow as text) & sep & (curPos as text) & sep & stText
end tell`;

    try {
      const out = await runAppleScript(script, 3000);
      if (!out || out === 'NO_DECK') {
        return {
          running: true,
          hasPresentation: false,
          presentationName: '',
          presentationPath: '',
          totalSlides: 0,
          slideShowActive: false,
          currentSlide: 1,
          screenMode: 'editor',
        };
      }

      const parts = out.split('\u001f');
      if (parts[0] !== 'OK') {
        return {
          running: true,
          hasPresentation: false,
          presentationName: '',
          presentationPath: '',
          totalSlides: 0,
          slideShowActive: false,
          currentSlide: 1,
          screenMode: 'editor',
        };
      }

      const presentationName = parts[1] ?? 'Untitled Presentation';
      const presentationPath = this.normalizeMacPath(parts[2] ?? '');
      const totalSlides = Math.max(0, Number.parseInt(parts[3] ?? '0', 10) || 0);
      const slideShowActive = parts[4] === 'true';
      const rawSlide = Number.parseInt(parts[5] ?? '1', 10) || 1;
      const currentSlide =
        totalSlides > 0
          ? Math.min(Math.max(1, rawSlide), totalSlides)
          : 1;
      const screenMode = mapRawSlideState(parts[6] ?? '', slideShowActive);

      return {
        running: true,
        hasPresentation: totalSlides > 0,
        presentationName,
        presentationPath,
        totalSlides,
        slideShowActive,
        currentSlide,
        screenMode,
      };
    } catch {
      return {
        running: true,
        hasPresentation: false,
        presentationName: '',
        presentationPath: '',
        totalSlides: 0,
        slideShowActive: false,
        currentSlide: 1,
        screenMode: 'editor',
      };
    }
  }

  /**
   * Chuẩn hóa đường dẫn trả về từ PowerPoint trên macOS (có thể ở dạng POSIX "/Users/..." hoặc HFS "Macintosh HD:Users:...").
   */
  private normalizeMacPath(rawPath: string): string {
    const trimmed = rawPath.trim();
    if (!trimmed) return '';
    if (trimmed.startsWith('/')) {
      return trimmed;
    }
    if (trimmed.includes(':') && !trimmed.startsWith('http')) {
      const colonIdx = trimmed.indexOf(':');
      const posixCandidate = '/' + trimmed.slice(colonIdx + 1).replace(/:/g, '/');
      if (fs.existsSync(posixCandidate)) {
        return posixCandidate;
      }
    }
    return trimmed;
  }

  public async ensureDeckLoaded(
    status: PowerPointLiveStatus,
    fallbackFilePath?: string | null
  ): Promise<{
    deckId: string;
    slides: SlideData[];
    pngExported: boolean;
    canExportPng: boolean;
  }> {
    let resolvedPptxPath = '';
    if (
      status.presentationPath &&
      fs.existsSync(status.presentationPath) &&
      status.presentationPath.toLowerCase().endsWith('.pptx')
    ) {
      resolvedPptxPath = status.presentationPath;
    } else if (
      fallbackFilePath &&
      fs.existsSync(fallbackFilePath) &&
      fallbackFilePath.toLowerCase().endsWith('.pptx')
    ) {
      const cleanLive = status.presentationName
        .replace(/\s*\[[^\]]+\]\s*$/g, '')
        .replace(/\.pptx$/i, '')
        .trim()
        .toLowerCase();
      const cleanFallback = path
        .basename(fallbackFilePath)
        .replace(/\.pptx$/i, '')
        .trim()
        .toLowerCase();
      if (
        cleanLive === cleanFallback ||
        cleanLive.includes(cleanFallback) ||
        cleanFallback.includes(cleanLive)
      ) {
        resolvedPptxPath = fallbackFilePath;
      }
    }

    const localFileExists = Boolean(resolvedPptxPath);
    const mtimeMs = localFileExists ? fs.statSync(resolvedPptxPath).mtimeMs : 0;

    const identityKey = localFileExists
      ? `${resolvedPptxPath}:${mtimeMs}:${status.totalSlides}`
      : `ram:${status.presentationName}:${status.totalSlides}`;

    const deckId =
      'ppt-' +
      crypto.createHash('sha1').update(identityKey).digest('hex').slice(0, 10);

    if (!this.cachedDeck || this.cachedDeck.deckId !== deckId) {
      let rawSlides: Omit<SlideData, 'previewUrl'>[] = [];

      if (localFileExists) {
        try {
          const buf = fs.readFileSync(resolvedPptxPath);
          rawSlides = parsePptxBuffer(new Uint8Array(buf)).slides;
        } catch {
          rawSlides = [];
        }
      }

      if (rawSlides.length === 0) {
        rawSlides = await this.extractSlidesViaAppleScript(status.totalSlides);
      }

      const pngDir = path.join(this.cacheRoot, deckId);
      const pngFilesBySlide = this.scanExportedPngs(pngDir);

      this.cachedDeck = {
        deckId,
        deckName: status.presentationName,
        filePath: resolvedPptxPath || status.presentationPath,
        mtimeMs,
        totalSlides: status.totalSlides,
        slides: rawSlides,
        pngDir,
        pngFilesBySlide,
      };
    }

    const activeCache = this.cachedDeck;
    const pngExported = activeCache.pngFilesBySlide.size >= activeCache.slides.length && activeCache.slides.length > 0;

    const slides: SlideData[] = activeCache.slides.map((s) => {
      const hasPng = activeCache.pngFilesBySlide.has(s.index);
      return {
        ...s,
        previewUrl: hasPng
          ? `/api/slides/${activeCache.deckId}/${s.index}.png?v=${Math.trunc(activeCache.mtimeMs)}`
          : `/api/slides/${activeCache.deckId}/${s.index}.svg`,
      };
    });

    return {
      deckId: activeCache.deckId,
      slides,
      pngExported,
      canExportPng: status.running && status.hasPresentation,
    };
  }

  private scanExportedPngs(pngDir: string): Map<number, string> {
    const map = new Map<number, string>();
    if (!fs.existsSync(pngDir)) {
      return map;
    }

    const collectPngFiles = (dir: string): string[] => {
      const entries = fs.readdirSync(dir, { withFileTypes: true });
      const results: string[] = [];
      for (const entry of entries) {
        const full = path.join(dir, entry.name);
        if (entry.isDirectory()) {
          results.push(...collectPngFiles(full));
        } else if (entry.isFile() && /\.(png|jpg|jpeg)$/i.test(entry.name)) {
          results.push(full);
        }
      }
      return results;
    };

    const files = collectPngFiles(pngDir).sort((a, b) => {
      const na = Number.parseInt(/(\d+)(?=\.[^.]+$)/.exec(a)?.[1] ?? '0', 10);
      const nb = Number.parseInt(/(\d+)(?=\.[^.]+$)/.exec(b)?.[1] ?? '0', 10);
      return na - nb;
    });

    files.forEach((filePath, idx) => {
      const numMatch = /(\d+)(?=\.[^.]+$)/.exec(path.basename(filePath));
      const slideNum = numMatch?.[1] ? Number.parseInt(numMatch[1], 10) : idx + 1;
      map.set(slideNum, filePath);
    });

    return map;
  }

  /**
   * Trích xuất trực tiếp tiêu đề và ghi chú từ RAM của PowerPoint khi bài thuyết trình chưa lưu ra đĩa thành file .pptx.
   */
  private async extractSlidesViaAppleScript(
    expectedCount: number
  ): Promise<Omit<SlideData, 'previewUrl'>[]> {
    const script = `
tell application "Microsoft PowerPoint"
  if (count of presentations) is 0 then return ""
  set p to active presentation
  set slideCnt to count of slides of p
  set recSep to character id 30
  set fldSep to character id 31
  set outList to ""
  repeat with i from 1 to slideCnt
    set s to slide i of p
    set slideTitle to ""
    set bodyAcc to ""
    repeat with shp in shapes of s
      if has text frame of shp then
        if has text of text frame of shp then
          set txt to content of text range of text frame of shp
          if slideTitle is "" then
            set slideTitle to txt
          else
            set bodyAcc to bodyAcc & txt & linefeed
          end if
        end if
      end if
    end repeat
    set noteAcc to ""
    try
      set np to notes page of s
      repeat with nshp in shapes of np
        if has text frame of nshp then
          if has text of text frame of nshp then
            set ntxt to content of text range of text frame of nshp
            if ntxt is not (i as text) then
              set noteAcc to noteAcc & ntxt & linefeed
            end if
          end if
        end if
      end repeat
    end try
    set outList to outList & (i as text) & fldSep & slideTitle & fldSep & bodyAcc & fldSep & noteAcc & recSep
  end repeat
  return outList
end tell`;

    try {
      const raw = await runAppleScript(script, 10000);
      if (!raw) {
        return Array.from({ length: expectedCount }, (_, idx) => ({
          index: idx + 1,
          title: `Slide ${idx + 1}`,
          bodyLines: [],
          notes: '',
        }));
      }

      const records = raw.split('\u001e').filter((r) => r.trim().length > 0);
      return records.map((rec, idx) => {
        const fields = rec.split('\u001f');
        const index = Number.parseInt(fields[0] ?? '', 10) || idx + 1;
        const title = (fields[1] ?? '').replace(/\r/g, '\n').trim() || `Slide ${index}`;
        const bodyLines = (fields[2] ?? '')
          .replace(/\r/g, '\n')
          .split('\n')
          .map((l) => l.trim())
          .filter(Boolean)
          .slice(0, 6);
        const notes = (fields[3] ?? '').replace(/\r/g, '\n').trim();
        return { index, title, bodyLines, notes };
      });
    } catch {
      return Array.from({ length: expectedCount }, (_, idx) => ({
        index: idx + 1,
        title: `Slide ${idx + 1}`,
        bodyLines: [],
        notes: '',
      }));
    }
  }

  /**
   * Xuất ảnh PNG thực tế của từng slide từ Microsoft PowerPoint vào thư mục đệm.
   */
  public async exportCurrentDeckPngs(): Promise<boolean> {
    if (this.exportingPngPromise) {
      return this.exportingPngPromise;
    }
    if (!this.cachedDeck) {
      return false;
    }

    const targetDir = this.cachedDeck.pngDir;
    fs.mkdirSync(targetDir, { recursive: true });
    const escapedDir = escapeAppleScriptString(targetDir);

    this.exportingPngPromise = (async () => {
      try {
        const script = `
tell application "Microsoft PowerPoint"
  if (count of presentations) is 0 then return "NO_DECK"
  set p to active presentation
  set wasSaved to saved of p
  save p in (POSIX file "${escapedDir}") as save as PNG
  if wasSaved then
    try
      set saved of p to true
    end try
  end if
  return "OK"
end tell`;
        const res = await runAppleScript(script, 30000);
        if (res === 'OK' && this.cachedDeck) {
          this.cachedDeck.pngFilesBySlide = this.scanExportedPngs(targetDir);
          return this.cachedDeck.pngFilesBySlide.size > 0;
        }
        return false;
      } catch {
        return false;
      } finally {
        this.exportingPngPromise = null;
      }
    })();

    return this.exportingPngPromise;
  }

  public async nextSlide(): Promise<void> {
    const script = `
tell application "Microsoft PowerPoint"
  if (count of slide show windows) > 0 then
    go to next slide (slideshow view of slide show window 1)
  else if (count of document windows) > 0 and (count of presentations) > 0 then
    set totalCnt to count of slides of active presentation
    set curIdx to slide index of slide of view of active window
    if curIdx < totalCnt then
      go to slide (view of active window) number (curIdx + 1)
    end if
  end if
end tell`;
    await runAppleScript(script, 3000);
  }

  public async prevSlide(): Promise<void> {
    const script = `
tell application "Microsoft PowerPoint"
  if (count of slide show windows) > 0 then
    go to previous slide (slideshow view of slide show window 1)
  else if (count of document windows) > 0 then
    set curIdx to slide index of slide of view of active window
    if curIdx > 1 then
      go to slide (view of active window) number (curIdx - 1)
    end if
  end if
end tell`;
    await runAppleScript(script, 3000);
  }

  public async gotoSlide(targetSlide: number): Promise<void> {
    const safeTarget = Math.max(1, Math.trunc(targetSlide));
    const script = `
tell application "Microsoft PowerPoint"
  if (count of presentations) is 0 then return
  set totalCnt to count of slides of active presentation
  set targetNum to ${safeTarget}
  if targetNum > totalCnt then set targetNum to totalCnt
  if (count of slide show windows) > 0 then
    set ssv to slideshow view of slide show window 1
    if targetNum is 1 then
      go to first slide ssv
    else if targetNum is totalCnt then
      go to last slide ssv
    else
      repeat with guardStep from 1 to 250
        set curPos to current show position of ssv
        if curPos is targetNum then exit repeat
        if curPos < targetNum then
          go to next slide ssv
        else
          go to previous slide ssv
        end if
      end repeat
    end if
  end if
  if (count of document windows) > 0 then
    try
      go to slide (view of active window) number targetNum
    end try
  end if
end tell`;
    await runAppleScript(script, 6000);
  }

  public async toggleScreenState(target: 'black' | 'white'): Promise<void> {
    const enumValue =
      target === 'black'
        ? 'slide show state black screen'
        : 'slide show state white screen';
    const matchWord = target === 'black' ? 'black' : 'white';

    const script = `
tell application "Microsoft PowerPoint"
  if (count of slide show windows) > 0 then
    set ssv to slideshow view of slide show window 1
    set stText to ((slide state of ssv) as text)
    if stText contains "${matchWord}" then
      set slide state of ssv to slide show state running
    else
      set slide state of ssv to ${enumValue}
    end if
  end if
end tell`;
    await runAppleScript(script, 3000);
  }

  public async startSlideShow(
    mode: SlideShowLaunchMode = 'fullscreen',
    startSlide?: number
  ): Promise<void> {
    const showTypeEnum =
      mode === 'window'
        ? 'slide show type window'
        : 'slide show type speaker';

    const script = `
tell application "Microsoft PowerPoint"
  activate
  if (count of presentations) > 0 then
    if (count of slide show windows) is 0 then
      set sss to slide show settings of active presentation
      set show type of sss to ${showTypeEnum}
      run slide show sss
      repeat 25 times
        if (count of slide show windows) > 0 then exit repeat
        delay 0.1
      end repeat
    end if
  end if
end tell`;
    await runAppleScript(script, 8000);
    if (startSlide && startSlide > 1) {
      await this.gotoSlide(startSlide);
    }
  }

  /**
   * Mở trực tiếp một file .pptx trên đĩa vào Microsoft PowerPoint rồi bật ngay chế độ trình chiếu (Full màn hình hoặc Cửa sổ) đúng trang đang xem.
   */
  public async openFileAndStartSlideShow(
    filePath: string,
    startSlide = 1,
    mode: SlideShowLaunchMode = 'fullscreen'
  ): Promise<boolean> {
    if (!filePath || !fs.existsSync(filePath)) {
      return false;
    }

    await execFileAsync('open', ['-a', 'Microsoft PowerPoint', filePath]);

    // Chờ PowerPoint nạp xong bài thuyết trình (tối đa ~10 giây khi khởi động lạnh)
    let ready = false;
    for (let attempt = 0; attempt < 32; attempt += 1) {
      await new Promise((r) => setTimeout(r, 320));
      const st = await this.pollStatus();
      if (st.running && st.hasPresentation) {
        ready = true;
        break;
      }
    }

    if (!ready) {
      return false;
    }

    await this.startSlideShow(mode, startSlide);
    return true;
  }

  public async exitSlideShow(): Promise<void> {
    const script = `
tell application "Microsoft PowerPoint"
  if (count of slide show windows) > 0 then
    exit slide show (slideshow view of slide show window 1)
  end if
end tell`;
    await runAppleScript(script, 3000);
  }
}
