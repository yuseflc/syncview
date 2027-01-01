// Saca una versión de la app: cambia el número, compila, firma y, si se confirma, la publica.
//
//   pnpm --dir app release 0.2.0
//
// Si algo falla se puede repetir con el mismo número. La contraseña de la clave la pide Tauri:
// este guion no la ve.

import { execFileSync } from 'node:child_process';
import { copyFileSync, existsSync, mkdirSync, readFileSync, writeFileSync } from 'node:fs';
import { homedir } from 'node:os';
import { join } from 'node:path';
import { createInterface } from 'node:readline/promises';

const NAME = 'SyncView';
const SERVER = 'https://syncview.yuseflc.dev';
const KEY = join(homedir(), '.tauri', 'syncview.key');

const root = join(import.meta.dirname, '..');
const app = join(root, 'app');
const output = join(root, 'target', 'release', 'bundle');
const releaseConfig = 'src-tauri/tauri.release.conf.json';
/** Archivos que llevan el número de versión. */
const numbered = ['Cargo.lock', 'Cargo.toml', 'app/package.json'];

function fail(message) {
  console.error(`\n${message}`);
  process.exit(1);
}

/** Ejecuta un programa y devuelve lo que escribe. */
function read(program, args) {
  try {
    return execFileSync(program, args, { cwd: root, encoding: 'utf8' }).trim();
  } catch {
    fail(`Ha fallado: ${program} ${args.join(' ')}`);
  }
}

/** Ejecuta un programa a la vista. */
function run(program, args, options = {}) {
  try {
    execFileSync(program, args, { cwd: root, stdio: 'inherit', ...options });
  } catch {
    fail(`Ha fallado: ${program} ${args.join(' ')}`);
  }
}

const tauri = (args, env = {}) =>
  run(process.execPath, [join(app, 'node_modules/@tauri-apps/cli/tauri.js'), ...args], {
    cwd: app,
    env: { ...process.env, ...env },
  });

function replace(file, pattern, text) {
  const path = join(root, file);
  const before = readFileSync(path, 'utf8');
  if (!pattern.test(before)) fail(`No encuentro el número de versión en ${file}.`);
  writeFileSync(path, before.replace(pattern, text));
}

function isNewer(version, than) {
  const [a, b] = [version, than].map((text) => text.split('.').map(Number));
  const different = a.findIndex((part, i) => part !== b[i]);
  return different >= 0 && a[different] > b[different];
}

/** Identificador de la clave con la que se ha hecho una firma, o el de una clave pública. */
function keyId(encoded) {
  const [, line] = Buffer.from(encoded, 'base64').toString().split('\n');
  return Buffer.from(line ?? '', 'base64').toString('hex', 2, 10);
}

// Comprobaciones, antes de la parte lenta.
const version = process.argv[2] ?? '';
if (!/^\d+\.\d+\.\d+$/.test(version)) fail('Di qué versión, por ejemplo: pnpm --dir app release 0.2.0');

const { pubkey, endpoints } = JSON.parse(readFileSync(join(app, releaseConfig), 'utf8')).plugins.updater;
const [, site, repository] =
  /^(https?:\/\/[^/]+\/([^/]+\/[^/]+)\/releases)\/latest\/download\/latest\.json$/.exec(endpoints[0]) ?? [];
if (!repository) fail(`No entiendo la dirección de ${releaseConfig}.`);
if (!pubkey) fail(`Falta la clave pública en ${releaseConfig}. Los pasos están en docs/DEVELOPMENT.md.`);
if (!existsSync(KEY)) fail(`No encuentro la clave privada en ${KEY}.`);

const pending = read('git', ['status', '--porcelain'])
  .split('\n')
  .filter((line) => line && !numbered.includes(line.trim().split(/\s+/).at(-1)));
if (pending.length > 0) fail(`Hay cambios sin commit:\n${pending.join('\n')}`);
read('git', ['fetch', '--quiet', 'origin']);
if (read('git', ['rev-list', '--count', 'HEAD..origin/staging']) !== '0') {
  fail('En staging hay cambios que no tienes. Haz antes: git rebase origin/staging');
}

if (JSON.parse(read('gh', ['repo', 'view', repository, '--json', 'visibility'])).visibility !== 'PUBLIC') {
  fail(`${repository} es privado: nadie podría descargar la versión.`);
}
const [published] = JSON.parse(
  read('gh', ['release', 'list', '--repo', repository, '--exclude-drafts', '--limit', '1', '--json', 'tagName']),
);
const last = published?.tagName.replace(/^v/, '');
if (last && !isNewer(version, last)) fail(`Ya está publicada la ${last}. La nueva tiene que ser mayor.`);

// Número, instalador y firma.
replace('Cargo.toml', /^version = ".*"$/m, `version = "${version}"`);
replace('app/package.json', /^( {2}"version": ").*(",)$/m, `$1${version}$2`);
run('cargo', ['update', '--workspace', '--offline', '--quiet']);
tauri(['build', '--bundles', 'nsis', '--config', releaseConfig], { SYNCVIEW_SERVER: SERVER });

const installer = join(output, 'nsis', `${NAME}_${version}_x64-setup.exe`);
console.log('\nContraseña de la clave que firma las versiones:');
tauri(['signer', 'sign', '--private-key-path', KEY, '--app-version', version, installer]);
const signature = readFileSync(`${installer}.sig`, 'utf8');
if (keyId(signature) !== keyId(pubkey)) {
  fail(`${KEY} no es la pareja de la clave pública de ${releaseConfig}: las apps rechazarían la versión.`);
}

// Lo que se publica. El instalador se llama siempre igual para que su enlace de descarga no cambie.
const folder = join(output, 'publicar');
mkdirSync(folder, { recursive: true });
const setup = join(folder, `${NAME}-setup.exe`);
const latest = join(folder, 'latest.json');
copyFileSync(installer, setup);
const url = `${site}/download/v${version}/${NAME}-setup.exe`;
writeFileSync(
  latest,
  `${JSON.stringify({ version, platforms: { 'windows-x86_64': { url, signature } } }, null, 2)}\n`,
);

const terminal = createInterface({ input: process.stdin, output: process.stdout });
const answer = await terminal.question(`\n¿Publicar ${NAME} ${version} en ${repository}? La verá todo el mundo. (s/n) `);
terminal.close();
if (!/^s[ií]?$/i.test(answer.trim())) fail(`No se ha publicado. El instalador está en ${folder}`);

if (read('git', ['status', '--porcelain', '--', ...numbered])) {
  run('git', ['commit', '--quiet', '-m', `chore(release): ${version}`, '--', ...numbered]);
}
// La etiqueta apunta al código exacto que se ha compilado.
run('git', ['push', '--quiet', 'origin', `HEAD:refs/tags/v${version}`]);
// Mientras sube los archivos es un borrador, así que nadie ve una versión a medias.
run('gh', [
  'release', 'create', `v${version}`, setup, latest,
  '--repo', repository, '--verify-tag', '--title', `${NAME} ${version}`,
  '--notes', `Download ${NAME}-setup.exe and open it. If you already have the app, it will offer you the update.`,
]);
console.log('\nPublicada. Falta subir el commit del número a staging, como cualquier otro cambio.');
