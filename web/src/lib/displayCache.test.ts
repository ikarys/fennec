// The display prefs cache: a valid entry restores size and language, anything else falls back.
import { describe, it, expect, vi, beforeEach, afterEach } from 'vitest';
import { cacheDisplayPrefs, cachedDisplayPrefs } from './displayCache';
import { defaultDisplayPrefs } from './display';

beforeEach(() => {
  const store = new Map<string, string>();
  vi.stubGlobal('localStorage', {
    getItem: (key: string) => store.get(key) ?? null,
    setItem: (key: string, value: string) => {
      store.set(key, value);
    },
    removeItem: (key: string) => {
      store.delete(key);
    }
  });
});

afterEach(() => {
  vi.unstubAllGlobals();
});

describe('cachedDisplayPrefs', () => {
  it('is the defaults with nothing cached', () => {
    expect(cachedDisplayPrefs()).toEqual(defaultDisplayPrefs);
  });

  it('restores the size and language the server last sent', () => {
    cacheDisplayPrefs({ ...defaultDisplayPrefs, fontSize: 18, language: 'fr', sounds: false });
    expect(cachedDisplayPrefs()).toEqual({ ...defaultDisplayPrefs, fontSize: 18, language: 'fr' });
  });

  it('ignores a broken or out of range entry', () => {
    localStorage.setItem('fennec.display', 'not json');
    expect(cachedDisplayPrefs()).toEqual(defaultDisplayPrefs);
    localStorage.setItem('fennec.display', JSON.stringify({ fontSize: 400, language: 'de' }));
    expect(cachedDisplayPrefs()).toEqual(defaultDisplayPrefs);
    localStorage.setItem('fennec.display', 'null');
    expect(cachedDisplayPrefs()).toEqual(defaultDisplayPrefs);
  });
});
