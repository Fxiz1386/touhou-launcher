import test from 'node:test';
import assert from 'node:assert/strict';
import { archiveKind, fileNameOf, formatBytes, guessGameFromFilename, isPasswordError } from './archiveLogic.ts';

test('los spin-offs ganan a la saga principal con prefijo común', () => {
  assert.equal(guessGameFromFilename('th123_hisoutensoku.zip'), 'TH123');
  assert.equal(guessGameFromFilename('Touhou 12.5 Double Spoiler.7z'), 'TH125');
  assert.equal(guessGameFromFilename('Touhou 18.5 ~ 100th Black Market [OPUS].7z'), 'TH185');
});

test('saga principal por código o por título', () => {
  assert.equal(guessGameFromFilename('2009.08.15 - [TH12] 東方星蓮船 ~ Undefined Fantastic Object.7z'), 'TH12');
  assert.equal(guessGameFromFilename('Perfect Cherry Blossom.rar'), 'TH07');
  assert.equal(guessGameFromFilename('TH06.zip'), 'TH06');
  assert.equal(guessGameFromFilename('algo.zip'), 'Touhou');
});

test('errores de contraseña y nombre de archivo', () => {
  assert.equal(isPasswordError('Contraseña incorrecta'), true);
  assert.equal(isPasswordError('Wrong password'), true);
  assert.equal(isPasswordError('Archivo dañado'), false);
  assert.equal(isPasswordError(null), false);
  assert.equal(fileNameOf('/home/u/Descargas/th06.zip'), 'th06.zip');
});

test('tipo de archivo decide el flujo', () => {
  assert.equal(archiveKind('Touhou 18.5.7z'), 'archive');
  assert.equal(archiveKind('TH06.ZIP'), 'archive');
  assert.equal(archiveKind('juegos.tar.zst'), 'bundle');
  assert.equal(archiveKind('notas.txt'), null);
  assert.equal(formatBytes(13.2 * 1024 ** 3), '13.2 GB');
  assert.equal(formatBytes(300 * 1024 ** 2), '300 MB');
});
