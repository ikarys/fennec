// The last display prefs the server sent, kept in localStorage so the first
// render already has the human's text size and language instead of jumping
// once the settings arrive. The server stays the source of truth.
import type { DisplayPrefs } from './api';
import { defaultDisplayPrefs } from './display';
import { readStored, writeStored } from './storage';

const STORAGE_KEY = 'fennec.display';

/** The defaults with the cached text size and language, each only when valid. */
export function cachedDisplayPrefs(): DisplayPrefs {
  const prefs = { ...defaultDisplayPrefs };
  let stored: unknown;
  try {
    stored = JSON.parse(readStored(STORAGE_KEY) ?? 'null');
  } catch {
    return prefs;
  }
  if (typeof stored !== 'object' || stored === null) return prefs;
  const { fontSize, language } = stored as Record<string, unknown>;
  if (typeof fontSize === 'number' && Number.isInteger(fontSize) && fontSize >= 11 && fontSize <= 24) {
    prefs.fontSize = fontSize;
  }
  if (language === 'en' || language === 'fr') prefs.language = language;
  return prefs;
}

export function cacheDisplayPrefs({ fontSize, language }: DisplayPrefs): void {
  writeStored(STORAGE_KEY, JSON.stringify({ fontSize, language }));
}
