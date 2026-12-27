// 앱이 새 버전을 찾을 때 읽는 latest.json 을 만든다. 먼저 서명이 앱에 든 공개 키로 확인되는지 본다.
// 맞지 않는 파일을 릴리스하면 앱이 업데이트하지 못한다.
//   node scripts/release-manifest.mjs <exe> <exe.sig> <latest.json>
import { createHash, createPublicKey, verify } from 'node:crypto';
import { readFileSync, writeFileSync } from 'node:fs';

const [exe, sig, out] = process.argv.slice(2);
const read = (path) => readFileSync(new URL(`../${path}`, import.meta.url), 'utf8');
const { version } = JSON.parse(read('package.json'));
const { pubkey, endpoints } = JSON.parse(read('apps/desktop/src-tauri/tauri.conf.json')).plugins.updater;

const lines = (base64) => Buffer.from(base64, 'base64').toString().split('\n');
const signature = readFileSync(sig, 'utf8').trim();
// minisign: 알고리즘 2바이트, 키 번호 8바이트, 내용
const key = Buffer.from(lines(pubkey)[1] ?? '', 'base64');
const [, signed = '', comment = '', whole = ''] = lines(signature);
const body = Buffer.from(signed, 'base64');
if (key.length !== 42) throw new Error('tauri.conf.json 의 공개 키가 없거나 잘못됨');
if (!body.subarray(2, 10).equals(key.subarray(2, 10))) throw new Error('서명한 키가 앱의 공개 키와 다름');

const publicKey = createPublicKey({ key: Buffer.concat([Buffer.from('302a300506032b6570032100', 'hex'), key.subarray(10)]), format: 'der', type: 'spki' });
const trusted = comment.replace('trusted comment: ', '');
const hash = createHash('blake2b512').update(readFileSync(exe)).digest();
if (!verify(null, hash, publicKey, body.subarray(10))) throw new Error('서명이 파일과 맞지 않음');
if (!verify(null, Buffer.concat([body.subarray(10), Buffer.from(trusted)]), publicKey, Buffer.from(whole, 'base64'))) throw new Error('서명의 버전 정보가 바뀜');
if (!trusted.split('\t').includes(`version:${version}`)) throw new Error(`서명한 버전이 ${version} 이 아님`);

const url = `${endpoints[0].split('/latest/')[0]}/download/v${version}/modcube.exe`;
writeFileSync(out, `${JSON.stringify({ version, platforms: { 'windows-x86_64': { url, signature } } }, null, 2)}\n`);
