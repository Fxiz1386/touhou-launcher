import test from 'node:test';
import assert from 'node:assert/strict';
import { parseStoredThemeMode, resolveEffectiveTheme, THEME_OPTIONS, DEFAULT_THEME } from './themeLogic.ts';

test('el tema por defecto es el oscuro', () => {
  assert.equal(DEFAULT_THEME, 'dark');
  assert.equal(parseStoredThemeMode(null), 'dark');
  assert.equal(parseStoredThemeMode(''), 'dark');
  assert.equal(parseStoredThemeMode('basura'), 'dark');
});

test('migra las preferencias de versiones anteriores', () => {
  assert.equal(parseStoredThemeMode('auto'), 'dark');
  assert.equal(parseStoredThemeMode('zun_pastel'), 'light');
  assert.equal(parseStoredThemeMode('light'), 'light');
  assert.equal(parseStoredThemeMode('dark'), 'dark');
});

test('solo hay dos temas y el efectivo es el elegido', () => {
  assert.deepEqual(THEME_OPTIONS.map((t) => t.id), ['dark', 'light']);
  assert.equal(resolveEffectiveTheme('light'), 'light');
  assert.equal(resolveEffectiveTheme('dark'), 'dark');
});
