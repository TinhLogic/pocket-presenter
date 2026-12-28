import type { SlideData } from './types.ts';

function escapeXml(text: string): string {
  return text
    .replace(/&/g, '&amp;')
    .replace(/</g, '&lt;')
    .replace(/>/g, '&gt;')
    .replace(/"/g, '&quot;')
    .replace(/'/g, '&apos;');
}

function wrapTextLines(text: string, maxCharsPerLine: number, maxLines: number): string[] {
  const words = text.replace(/\s+/g, ' ').trim().split(' ').filter(Boolean);
  if (words.length === 0) return [];

  const lines: string[] = [];
  let current = '';

  for (const word of words) {
    const candidate = current ? `${current} ${word}` : word;
    if (candidate.length <= maxCharsPerLine) {
      current = candidate;
    } else {
      if (current) {
        lines.push(current);
        if (lines.length >= maxLines) {
          const lastIdx = lines.length - 1;
          lines[lastIdx] = `${lines[lastIdx]?.slice(0, Math.max(1, maxCharsPerLine - 1))}…`;
          return lines;
        }
      }
      current =
        word.length > maxCharsPerLine
          ? `${word.slice(0, maxCharsPerLine - 1)}…`
          : word;
    }
  }

  if (current && lines.length < maxLines) {
    lines.push(current);
  }
  return lines;
}

/**
 * Dựng thẻ xem trước slide dạng vector 16:9 (960x540) sắc nét, không CLS và chống XSS tuyệt đối.
 * Dùng làm ảnh xem trước tức thì (< 5ms) khi chưa xuất ảnh PNG từ PowerPoint.
 */
export function renderSlidePreviewSvg(
  slide: SlideData,
  totalSlides: number,
  deckName: string
): string {
  const titleLines = wrapTextLines(slide.title, 34, 2);
  const bullets = slide.bodyLines.slice(0, 4);

  const titleSvg = titleLines
    .map(
      (line, idx) =>
        `<text x="64" y="${138 + idx * 52}" fill="#F3F4F6" font-family="-apple-system, BlinkMacSystemFont, 'Segoe UI', Roboto, sans-serif" font-size="40" font-weight="600">${escapeXml(line)}</text>`
    )
    .join('');

  const bodyStartY = 138 + titleLines.length * 52 + 34;
  let currentY = bodyStartY;
  const bodyChunks: string[] = [];

  for (const rawBullet of bullets) {
    const wrapped = wrapTextLines(rawBullet, 52, 2);
    if (wrapped.length === 0 || currentY > 456) continue;
    bodyChunks.push(
      `<circle cx="74" cy="${currentY - 9}" r="4.5" fill="#D4A048" />`
    );
    wrapped.forEach((wLine, wIdx) => {
      bodyChunks.push(
        `<text x="96" y="${currentY + wIdx * 34}" fill="#B8C0CC" font-family="-apple-system, BlinkMacSystemFont, 'Segoe UI', Roboto, sans-serif" font-size="25" font-weight="400">${escapeXml(wLine)}</text>`
      );
    });
    currentY += wrapped.length * 34 + 18;
  }

  if (bodyChunks.length === 0) {
    const noteHint = slide.notes
      ? 'Slide có ghi chú diễn giả'
      : 'Slide không có văn bản phụ';
    bodyChunks.push(
      `<text x="64" y="${bodyStartY + 12}" fill="#6E7785" font-family="-apple-system, BlinkMacSystemFont, 'Segoe UI', Roboto, sans-serif" font-size="24">${escapeXml(noteHint)}</text>`
    );
  }

  const safeDeck = escapeXml(
    deckName.length > 48 ? `${deckName.slice(0, 47)}…` : deckName
  );
  const progressRatio =
    totalSlides > 0 ? Math.min(1, Math.max(0, slide.index / totalSlides)) : 0;
  const progressWidth = Math.round(960 * progressRatio);

  return `<?xml version="1.0" encoding="UTF-8"?>
<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 960 540" width="960" height="540" role="img" aria-label="Slide ${slide.index}">
  <rect width="960" height="540" fill="#15181D" />
  <text x="64" y="64" fill="#7D8694" font-family="-apple-system, BlinkMacSystemFont, 'Segoe UI', Roboto, sans-serif" font-size="20" font-weight="500">${safeDeck}</text>
  <text x="896" y="64" text-anchor="end" fill="#D4A048" font-family="ui-monospace, SFMono-Regular, Menlo, monospace" font-size="22" font-weight="600">${String(slide.index).padStart(2, '0')} / ${String(totalSlides).padStart(2, '0')}</text>
  <line x1="64" y1="86" x2="896" y2="86" stroke="#242932" stroke-width="1.5" />
  ${titleSvg}
  ${bodyChunks.join('\n  ')}
  <rect x="0" y="532" width="960" height="8" fill="#1E232B" />
  <rect x="0" y="532" width="${progressWidth}" height="8" fill="#D4A048" />
</svg>`;
}
