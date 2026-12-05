'use strict';

const test = require('node:test');
const assert = require('node:assert/strict');

const {
  PACKAGE_JSON_URL,
  RELEASES_API_URL,
  RELEASES_PAGE_URL,
  parseVersion,
  compareVersions,
  extractRemoteVersion,
  checkLatestVersion,
} = require('./version.cjs');
const {
  ALLOWED_EXTERNAL_HOSTS,
  isAllowedExternalUrl,
} = require('./url-policy.cjs');

function jsonResponse(json, init = {}) {
  return {
    ok: init.ok !== undefined ? init.ok : true,
    status: init.status !== undefined ? init.status : 200,
    json: async () => json,
  };
}

test('parseVersion acepta semver con prefijo v y pre-release', () => {
  assert.deepEqual(parseVersion('1.2.3'), {
    major: '1',
    minor: '2',
    patch: '3',
    prerelease: [],
  });
  assert.deepEqual(parseVersion('v2.10.4'), {
    major: '2',
    minor: '10',
    patch: '4',
    prerelease: [],
  });
  assert.deepEqual(parseVersion('1.0.0-beta.2'), {
    major: '1',
    minor: '0',
    patch: '0',
    prerelease: ['beta', '2'],
  });
  assert.equal(parseVersion(''), null);
  assert.equal(parseVersion('1.2'), null);
  assert.equal(parseVersion('not-a-version'), null);
  assert.equal(parseVersion(null), null);
});

test('compareVersions compara números, tolera v y pre-release', () => {
  assert.equal(compareVersions('1.2.3', '1.2.3'), 0);
  assert.equal(compareVersions('v1.2.3', '1.2.3'), 0);
  assert.equal(compareVersions('1.2.3', '1.2.4'), -1);
  assert.equal(compareVersions('1.10.0', '1.9.9'), 1);
  assert.equal(compareVersions('2.0.0', '1.99.99'), 1);
  assert.equal(compareVersions('1.0.0-alpha', '1.0.0-beta'), -1);
  assert.equal(compareVersions('1.0.0-beta.2', '1.0.0-beta.10'), -1);
  assert.equal(compareVersions('1.0.0-beta', '1.0.0'), -1);
  assert.equal(compareVersions('1.0.0', '1.0.0-beta'), 1);
  assert.equal(compareVersions('garbage', '1.0.0'), null);
});

test('parseVersion rechaza núcleos con ceros iniciales y pre-release inválida', () => {
  const invalid = [
    '01.0.0',
    '1.01.0',
    '1.0.01',
    '00.0.0',
    '1.0.0-01',
    '1.0.0-01.2',
    '1.0.0-alpha..1',
    '1.0.0-',
    '1.0.0-alpha.',
    '1.0.0+build..1',
    '1.0',
    '1.0.0.0',
  ];
  for (const value of invalid) {
    assert.equal(parseVersion(value), null, `debería ser inválido: ${value}`);
  }

  // Casos límite que sí son válidos.
  assert.deepEqual(parseVersion('0.0.0').prerelease, []);
  assert.deepEqual(parseVersion('1.0.0-0').prerelease, ['0']);
  assert.deepEqual(parseVersion('1.0.0-0alpha').prerelease, ['0alpha']);
  assert.deepEqual(parseVersion('1.0.0-alpha.0').prerelease, ['alpha', '0']);
  assert.deepEqual(parseVersion('1.0.0+build.1').prerelease, []);
});

test('compareVersions ordena pre-release numérica gigante sin perder precisión', () => {
  const lower = '999999999999999999998';
  const higher = '999999999999999999999';

  assert.equal(compareVersions(`1.0.0-${lower}`, `1.0.0-${higher}`), -1);
  assert.equal(compareVersions(`1.0.0-${higher}`, `1.0.0-${lower}`), 1);
  assert.equal(compareVersions(`1.0.0-${higher}`, `1.0.0-${higher}`), 0);
  // Con `Number` ambos colapsaban al mismo valor; deben seguir siendo distintos.
  assert.notEqual(compareVersions(`1.0.0-${higher}`, `1.0.0-${lower}`), 0);
});

test('compareVersions ordena núcleos gigantes sin perder precisión', () => {
  const lower = '999999999999999999998';
  const higher = '999999999999999999999';

  assert.equal(compareVersions(`${lower}.0.0`, `${higher}.0.0`), -1);
  assert.equal(compareVersions(`${higher}.0.0`, `${lower}.0.0`), 1);
  assert.equal(compareVersions(`${higher}.0.0`, `${higher}.0.0`), 0);

  assert.equal(parseVersion(`${lower}.0.0`).major, lower);
  assert.equal(parseVersion(`1.${lower}.0`).minor, lower);
  assert.equal(parseVersion(`1.0.${lower}`).patch, lower);

  // Los mismos componentes gigantes también deben ordenar en minor/patch.
  assert.equal(compareVersions(`1.${lower}.0`, `1.${higher}.0`), -1);
  assert.equal(compareVersions(`1.0.${lower}`, `1.0.${higher}`), -1);
  assert.equal(compareVersions(`1.0.${higher}`, `1.0.${lower}`), 1);
});

test('compareVersions mantiene el orden correcto con núcleos normales', () => {
  assert.equal(compareVersions('1.2.3', '1.2.3'), 0);
  assert.equal(compareVersions('1.2.3', '1.2.4'), -1);
  assert.equal(compareVersions('1.10.0', '1.9.9'), 1);
  assert.equal(compareVersions('2.0.0', '1.99.99'), 1);
  assert.equal(compareVersions('10.0.0', '9.99.99'), 1);
  assert.equal(compareVersions('0.9.0', '0.10.0'), -1);
});

test('compareVersions respeta la comparación numérica en pre-release (beta.10 > beta.2)', () => {
  assert.equal(compareVersions('1.0.0-beta.10', '1.0.0-beta.2'), 1);
  assert.equal(compareVersions('1.0.0-beta.2', '1.0.0-beta.10'), -1);
  // Numérico < alfanumérico, y más identificadores > menos.
  assert.equal(compareVersions('1.0.0-1', '1.0.0-alpha'), -1);
  assert.equal(compareVersions('1.0.0-alpha', '1.0.0-1'), 1);
  assert.equal(compareVersions('1.0.0-alpha.1', '1.0.0-alpha'), 1);
});

test('compareVersions devuelve null ante inválidos y sigue funcionando con válidos', () => {
  assert.equal(compareVersions('01.0.0', '1.0.0'), null);
  assert.equal(compareVersions('1.0.0', '1.0.0-01'), null);
  assert.equal(compareVersions('1.0.0-alpha..1', '1.0.0'), null);
  assert.equal(compareVersions('1.0.0', '1.0.0'), 0);
  assert.equal(compareVersions('1.0.0+build.1', '1.0.0+build.2'), 0);
  assert.equal(compareVersions('1.0.0+build', '1.0.0'), 0);
  assert.equal(compareVersions('1.2.3', '1.2.4'), -1);
  assert.equal(compareVersions('v2.0.0', '1.9.9'), 1);
});

test('extractRemoteVersion acepta version y tag_name', () => {
  assert.equal(extractRemoteVersion({ version: '1.2.3' }), '1.2.3');
  assert.equal(extractRemoteVersion({ version: 'v1.2.3' }), '1.2.3');
  assert.equal(extractRemoteVersion({ tag_name: 'v1.5.0' }), '1.5.0');
  assert.equal(extractRemoteVersion({ tag_name: '1.5.0' }), '1.5.0');
  assert.equal(extractRemoteVersion({ version: '1.0.0', tag_name: 'v9.9.9' }), '1.0.0');
  assert.equal(extractRemoteVersion({ version: 'garbage' }), null);
  assert.equal(extractRemoteVersion({ version: '01.0.0' }), null);
  assert.equal(extractRemoteVersion({ version: '1.0.0-01' }), null);
  assert.equal(extractRemoteVersion({}), null);
  assert.equal(extractRemoteVersion(null), null);
  assert.equal(extractRemoteVersion('{"version":"3.1.4"}'), '3.1.4');
  assert.equal(extractRemoteVersion('not json'), null);
});

test('checkLatestVersion detecta una versión nueva (override de URL)', async () => {
  const requested = [];
  const result = await checkLatestVersion({
    localVersion: '1.0.0',
    url: 'https://example.test/package.json',
    timeoutMs: 500,
    fetchImpl: async (url) => {
      requested.push(url);
      return jsonResponse({ version: '1.2.0' });
    },
  });

  assert.deepEqual(requested, ['https://example.test/package.json']);
  assert.equal(result.status, 'update-available');
  assert.equal(result.localVersion, '1.0.0');
  assert.equal(result.remoteVersion, '1.2.0');
  assert.equal(result.updateUrl, RELEASES_PAGE_URL);
  assert.equal(result.error, undefined);
});

test('checkLatestVersion marca up-to-date con la misma versión', async () => {
  const result = await checkLatestVersion({
    localVersion: '1.0.0',
    timeoutMs: 500,
    fetchImpl: async () => jsonResponse({ version: 'v1.0.0' }),
  });

  assert.equal(result.status, 'up-to-date');
  assert.equal(result.remoteVersion, '1.0.0');
});

test('checkLatestVersion usa la API de releases como fallback', async () => {
  const requested = [];
  const result = await checkLatestVersion({
    localVersion: '1.0.0',
    timeoutMs: 1000,
    fetchImpl: async (url) => {
      requested.push(url);
      if (url.includes('raw.githubusercontent.com')) {
        throw new Error('raw caído');
      }
      return jsonResponse({ tag_name: 'v1.1.0' });
    },
  });

  assert.deepEqual(requested, [PACKAGE_JSON_URL, RELEASES_API_URL]);
  assert.equal(result.status, 'update-available');
  assert.equal(result.remoteVersion, '1.1.0');
});

test('checkLatestVersion cae al fallback si la fuente primaria se cuelga', async () => {
  const result = await checkLatestVersion({
    localVersion: '1.0.0',
    timeoutMs: 200,
    fetchImpl: async (url) => {
      if (url.includes('raw.githubusercontent.com')) {
        return new Promise(() => {});
      }
      return jsonResponse({ tag_name: 'v1.3.0' });
    },
  });

  assert.equal(result.status, 'update-available');
  assert.equal(result.remoteVersion, '1.3.0');
});

test('checkLatestVersion devuelve unknown si falla la red por completo', async () => {
  const result = await checkLatestVersion({
    localVersion: '1.0.0',
    timeoutMs: 500,
    fetchImpl: async () => {
      throw new Error('sin red');
    },
  });

  assert.equal(result.status, 'unknown');
  assert.equal(result.remoteVersion, null);
  assert.equal(result.updateUrl, RELEASES_PAGE_URL);
  assert.ok(result.error);
});

test('checkLatestVersion devuelve unknown ante HTTP no-ok', async () => {
  const result = await checkLatestVersion({
    localVersion: '1.0.0',
    timeoutMs: 500,
    fetchImpl: async () => jsonResponse({ version: '9.9.9' }, { ok: false, status: 500 }),
  });

  assert.equal(result.status, 'unknown');
});

test('checkLatestVersion respeta el timeout duro sin esperar 4 s', async () => {
  const started = Date.now();
  const result = await checkLatestVersion({
    localVersion: '1.0.0',
    timeoutMs: 40,
    fetchImpl: () => new Promise(() => {}),
  });
  const elapsed = Date.now() - started;

  assert.equal(result.status, 'unknown');
  assert.equal(result.error, 'timeout');
  assert.ok(elapsed < 1000, `el timeout tardó ${elapsed} ms`);
});

test('checkLatestVersion con disabled no llama a fetch y devuelve unknown', async () => {
  let calls = 0;
  const result = await checkLatestVersion({
    localVersion: '1.0.0',
    disabled: true,
    fetchImpl: async () => {
      calls += 1;
      return jsonResponse({ version: '9.9.9' });
    },
  });

  assert.equal(calls, 0);
  assert.equal(result.status, 'unknown');
  assert.equal(result.error, 'disabled');
});

test('checkLatestVersion no lanza si fetchImpl no es una función', async () => {
  const result = await checkLatestVersion({
    localVersion: '1.0.0',
    fetchImpl: null,
  });

  assert.equal(result.status, 'unknown');
  assert.equal(result.error, 'fetch-unavailable');
});

test('checkLatestVersion con versión remota menor queda up-to-date', async () => {
  const result = await checkLatestVersion({
    localVersion: '2.0.0',
    timeoutMs: 500,
    fetchImpl: async () => jsonResponse({ version: '1.9.9' }),
  });

  assert.equal(result.status, 'up-to-date');
});

test('isAllowedExternalUrl acepta los hosts de la lista blanca', () => {
  assert.deepEqual(ALLOWED_EXTERNAL_HOSTS, [
    'moriyashrine.org',
    'www.moriyashrine.org',
    'github.com',
    'www.github.com',
  ]);

  assert.equal(
    isAllowedExternalUrl('https://moriyashrine.org/resources/categories/games.5/'),
    true,
  );
  assert.equal(isAllowedExternalUrl('http://www.moriyashrine.org/'), true);
  assert.equal(
    isAllowedExternalUrl('https://github.com/Fxiz1386/touhou-launcher/releases'),
    true,
  );
  assert.equal(isAllowedExternalUrl('https://www.github.com/'), true);
  assert.equal(isAllowedExternalUrl('  https://GitHub.com/path  '), true);
});

test('isAllowedExternalUrl rechaza protocolos, hosts y trucos no permitidos', () => {
  const denied = [
    'https://evil.com',
    'https://github.com.evil.com/path',
    'https://evilgithub.com/',
    'https://github.com@evil.com/',
    'https://evil.com/#https://github.com',
    'https://evil.com/?next=https://github.com',
    'javascript:alert(1)',
    'file:///etc/passwd',
    'ftp://github.com/',
    'data:text/html,<h1>x</h1>',
    '',
    '   ',
    'not a url',
    null,
    undefined,
    42,
    {},
  ];

  for (const value of denied) {
    assert.equal(isAllowedExternalUrl(value), false, `debería rechazar: ${String(value)}`);
  }
});
