import { unzipSync, strFromU8 } from 'fflate';
import path from 'node:path';
import type { SlideData } from './types.ts';

interface ParsedDeck {
  slides: Omit<SlideData, 'previewUrl'>[];
}

function decodeXmlEntities(raw: string): string {
  return raw
    .replace(/&#x([0-9a-fA-F]+);/g, (_, hex: string) =>
      String.fromCodePoint(Number.parseInt(hex, 16))
    )
    .replace(/&#([0-9]+);/g, (_, dec: string) =>
      String.fromCodePoint(Number.parseInt(dec, 10))
    )
    .replace(/&quot;/g, '"')
    .replace(/&apos;/g, "'")
    .replace(/&lt;/g, '<')
    .replace(/&gt;/g, '>')
    .replace(/&amp;/g, '&');
}

function parseRelationships(relsXml: string): Map<string, string> {
  const map = new Map<string, string>();
  const relRegex = /<Relationship\b([^>]*?)\/?>/g;
  let match: RegExpExecArray | null;
  while ((match = relRegex.exec(relsXml)) !== null) {
    const attrs = match[1] ?? '';
    const idMatch = /\bId="([^"]+)"/.exec(attrs);
    const targetMatch = /\bTarget="([^"]+)"/.exec(attrs);
    if (idMatch?.[1] && targetMatch?.[1]) {
      map.set(idMatch[1], targetMatch[1]);
    }
  }
  return map;
}

function findRelationshipByTypeSuffix(
  relsXml: string,
  typeSuffix: string
): string | null {
  const relRegex = /<Relationship\b([^>]*?)\/?>/g;
  let match: RegExpExecArray | null;
  while ((match = relRegex.exec(relsXml)) !== null) {
    const attrs = match[1] ?? '';
    const typeMatch = /\bType="([^"]+)"/.exec(attrs);
    const targetMatch = /\bTarget="([^"]+)"/.exec(attrs);
    if (
      typeMatch?.[1]?.endsWith(typeSuffix) &&
      targetMatch?.[1]
    ) {
      return targetMatch[1];
    }
  }
  return null;
}

function resolveZipPath(baseFile: string, relativeTarget: string): string {
  if (relativeTarget.startsWith('/')) {
    return relativeTarget.slice(1);
  }
  const baseDir = path.posix.dirname(baseFile);
  return path.posix.normalize(path.posix.join(baseDir, relativeTarget));
}

function extractParagraphsFromTxBody(txBodyXml: string): string[] {
  const paragraphs: string[] = [];
  const pRegex = /<a:p\b[^>]*>([\s\S]*?)<\/a:p>/g;
  let pMatch: RegExpExecArray | null;

  while ((pMatch = pRegex.exec(txBodyXml)) !== null) {
    const pInner = pMatch[1] ?? '';
    // Tách theo thẻ xuống dòng <a:br/> và thẻ văn bản <a:t>
    const tokenRegex = /<a:br\b[^>]*\/?>|<a:t\b[^>]*>([\s\S]*?)<\/a:t>/g;
    let tok: RegExpExecArray | null;
    let buf = '';
    while ((tok = tokenRegex.exec(pInner)) !== null) {
      if (tok[0].startsWith('<a:br')) {
        buf += '\n';
      } else if (tok[1] !== undefined) {
        buf += decodeXmlEntities(tok[1]);
      }
    }
    const cleaned = buf.replace(/\r?\n/g, ' ').replace(/[ \t]+/g, ' ').trim();
    if (cleaned.length > 0) {
      paragraphs.push(cleaned);
    }
  }

  return paragraphs;
}

interface ExtractedShape {
  placeholderType: string | null;
  paragraphs: string[];
}

function extractShapes(xml: string): ExtractedShape[] {
  const shapes: ExtractedShape[] = [];
  const spRegex = /<p:sp\b[^>]*>([\s\S]*?)<\/p:sp>/g;
  let match: RegExpExecArray | null;

  while ((match = spRegex.exec(xml)) !== null) {
    const spXml = match[1] ?? '';
    const phMatch = /<p:ph\b([^>]*?)\/?>/.exec(spXml);
    let placeholderType: string | null = null;
    if (phMatch) {
      const typeAttr = /\btype="([^"]+)"/.exec(phMatch[1] ?? '');
      // Theo chuẩn ECMA-376, thẻ <p:ph/> không ghi type mặc định là body/object
      placeholderType = typeAttr?.[1] ?? 'body';
    }

    const txMatch = /<p:txBody\b[^>]*>([\s\S]*?)<\/p:txBody>/.exec(spXml);
    if (!txMatch?.[1]) {
      continue;
    }

    const paragraphs = extractParagraphsFromTxBody(txMatch[1]);
    if (paragraphs.length > 0) {
      shapes.push({ placeholderType, paragraphs });
    }
  }

  return shapes;
}

/**
 * Đọc trực tiếp file .pptx (OpenXML ZIP) theo đồ thị quan hệ chuẩn ECMA-376:
 * presentation.xml -> presentation.xml.rels -> slideX.xml -> slideX.xml.rels -> notesSlideY.xml.
 * Cách này bảo toàn đúng thứ tự slide sau khi kéo thả và không ghép nhầm ghi chú khi có slide không có notes.
 */
export function parsePptxBuffer(buffer: Uint8Array): ParsedDeck {
  const entries = unzipSync(buffer);
  const readEntryText = (entryPath: string): string | null => {
    const bytes = entries[entryPath];
    return bytes ? strFromU8(bytes) : null;
  };

  let orderedSlidePaths: string[] = [];
  const presentationXml = readEntryText('ppt/presentation.xml');
  const presentationRelsXml = readEntryText('ppt/_rels/presentation.xml.rels');

  if (presentationXml && presentationRelsXml) {
    const relMap = parseRelationships(presentationRelsXml);
    const sldIdListMatch = /<p:sldIdLst\b[^>]*>([\s\S]*?)<\/p:sldIdLst>/.exec(
      presentationXml
    );
    if (sldIdListMatch?.[1]) {
      const sldIdRegex = /<p:sldId\b[^>]*?\br:id="([^"]+)"[^>]*\/?>/g;
      let m: RegExpExecArray | null;
      while ((m = sldIdRegex.exec(sldIdListMatch[1])) !== null) {
        const rId = m[1];
        const relTarget = rId ? relMap.get(rId) : undefined;
        if (relTarget) {
          orderedSlidePaths.push(
            resolveZipPath('ppt/presentation.xml', relTarget)
          );
        }
      }
    }
  }

  if (orderedSlidePaths.length === 0) {
    orderedSlidePaths = Object.keys(entries)
      .filter((k) => /^ppt\/slides\/slide\d+\.xml$/.test(k))
      .sort((a, b) => {
        const na = Number.parseInt(/\d+/.exec(a)?.[0] ?? '0', 10);
        const nb = Number.parseInt(/\d+/.exec(b)?.[0] ?? '0', 10);
        return na - nb;
      });
  }

  const ignoredSlidePlaceholders = new Set(['sldNum', 'dt', 'ftr', 'hdr']);
  const ignoredNotesPlaceholders = new Set([
    'sldImg',
    'sldNum',
    'dt',
    'ftr',
    'hdr',
  ]);

  const isCounterBadge = (text: string): boolean =>
    /^(?:#|0)?\d{1,2}[.)]?$/.test(text.trim());

  const slides: Omit<SlideData, 'previewUrl'>[] = orderedSlidePaths.map(
    (slidePath, idx) => {
      const slideIndex = idx + 1;
      const slideXml = readEntryText(slidePath) ?? '';
      const slideShapes = extractShapes(slideXml);

      let title = '';
      const rawBodyLines: string[] = [];

      for (const shape of slideShapes) {
        if (
          shape.placeholderType &&
          ignoredSlidePlaceholders.has(shape.placeholderType)
        ) {
          continue;
        }
        if (
          !title &&
          (shape.placeholderType === 'title' ||
            shape.placeholderType === 'ctrTitle')
        ) {
          const candidate = shape.paragraphs.join(' ').trim();
          if (candidate && !isCounterBadge(candidate)) {
            title = candidate;
          }
        } else {
          rawBodyLines.push(...shape.paragraphs);
        }
      }

      const substantiveLines = rawBodyLines.filter((l) => !isCounterBadge(l));
      const bodyLines =
        substantiveLines.length > 0 ? substantiveLines : rawBodyLines;

      if (!title && bodyLines.length > 0) {
        title = bodyLines.shift() ?? `Slide ${slideIndex}`;
      }
      if (!title) {
        title = `Slide ${slideIndex}`;
      }

      // Tra cứu file notesSlide tương ứng qua slideX.xml.rels
      const slideFileName = path.posix.basename(slidePath);
      const slideRelsPath = path.posix.join(
        path.posix.dirname(slidePath),
        '_rels',
        `${slideFileName}.rels`
      );
      const slideRelsXml = readEntryText(slideRelsPath);
      let notes = '';

      if (slideRelsXml) {
        const notesRelTarget = findRelationshipByTypeSuffix(
          slideRelsXml,
          '/notesSlide'
        );
        if (notesRelTarget) {
          const notesPath = resolveZipPath(slidePath, notesRelTarget);
          const notesXml = readEntryText(notesPath);
          if (notesXml) {
            const noteShapes = extractShapes(notesXml);
            const noteParagraphs: string[] = [];
            for (const shape of noteShapes) {
              if (
                shape.placeholderType &&
                ignoredNotesPlaceholders.has(shape.placeholderType)
              ) {
                continue;
              }
              noteParagraphs.push(...shape.paragraphs);
            }
            notes = noteParagraphs.join('\n\n').trim();
          }
        }
      }

      return {
        index: slideIndex,
        title,
        bodyLines: bodyLines.slice(0, 6),
        notes,
      };
    }
  );

  return { slides };
}
