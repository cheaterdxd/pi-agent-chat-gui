// Validate the bundled TrueType assets without extra packages or network access.
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { createHash } from 'node:crypto';

const bases = 'AaĂăÂâEeÊêIiOoÔôƠơUuƯưYy';
const tones = ['', '\u0300', '\u0301', '\u0303', '\u0309', '\u0323'];
const vietnamese = [...bases].flatMap(base => tones.map(tone => (base + tone).normalize('NFC'))).join('') + 'Đđ';
const sample = 'Tiếng Việt: Kết nối, hội thoại, cấu hình, Nguyễn, Trường, quyền riêng tư. Ắ Ằ Ẳ Ẵ Ặ Ấ Ầ Ẩ Ẫ Ậ Ế Ề Ể Ễ Ệ Ố Ồ Ổ Ỗ Ộ Ớ Ờ Ở Ỡ Ợ Ứ Ừ Ử Ữ Ự Ỳ Ỷ Ỹ Ỵ';
const required = new Set([...vietnamese, ...vietnamese.normalize('NFD'), ...sample, ...'0123456789', '·', '…']);

for (const [weightName, weight] of [['Regular', 400], ['Medium', 500], ['SemiBold', 600]]) {
  const filename = `BeVietnamPro-${weightName}.ttf`;
  const data = readFileSync(new URL(`../assets/fonts/${filename}`, import.meta.url));
  assert.equal(data.readUInt32BE(0), 0x00010000, `${filename}: TrueType signature`);
  const tables = new Map();
  for (let i = 0; i < data.readUInt16BE(4); i++) {
    const record = 12 + i * 16;
    tables.set(data.toString('ascii', record, record + 4), data.readUInt32BE(record + 8));
  }
  assert.equal(data.readUInt16BE(tables.get('OS/2') + 4), weight, `${filename}: actual weight`);
  const nameTable = tables.get('name');
  const names = [];
  for (let i = 0; i < data.readUInt16BE(nameTable + 2); i++) {
    const record = nameTable + 6 + i * 12;
    if (data.readUInt16BE(record) !== 3 || data.readUInt16BE(record + 6) !== 6) continue;
    const start = nameTable + data.readUInt16BE(nameTable + 4) + data.readUInt16BE(record + 10);
    const end = start + data.readUInt16BE(record + 8);
    let value = '';
    for (let offset = start; offset < end; offset += 2) value += String.fromCharCode(data.readUInt16BE(offset));
    names.push(value);
  }
  assert.ok(names.includes(`BeVietnamPro-${weightName}`), `${filename}: PostScript font identity`);
  const cmap = tables.get('cmap');
  let subtable;
  for (let i = 0; i < data.readUInt16BE(cmap + 2); i++) {
    const record = cmap + 4 + i * 8;
    const platform = data.readUInt16BE(record);
    const encoding = data.readUInt16BE(record + 2);
    const offset = cmap + data.readUInt32BE(record + 4);
    if ((platform === 0 || (platform === 3 && encoding === 1)) && data.readUInt16BE(offset) === 4) subtable = offset;
  }
  assert.notEqual(subtable, undefined, `${filename}: Unicode BMP cmap`);
  const segments = data.readUInt16BE(subtable + 6) / 2;
  const ends = subtable + 14;
  const starts = ends + segments * 2 + 2;
  const deltas = starts + segments * 2;
  const ranges = deltas + segments * 2;
  const glyph = cp => {
    for (let i = 0; i < segments; i++) {
      if (cp > data.readUInt16BE(ends + i * 2)) continue;
      const start = data.readUInt16BE(starts + i * 2);
      if (cp < start) return 0;
      const delta = data.readInt16BE(deltas + i * 2);
      const range = data.readUInt16BE(ranges + i * 2);
      if (!range) return (cp + delta) & 0xffff;
      const id = data.readUInt16BE(ranges + i * 2 + range + (cp - start) * 2);
      return id ? (id + delta) & 0xffff : 0;
    }
    return 0;
  };
  const missing = [...required].filter(character => !glyph(character.codePointAt(0)));
  assert.deepEqual(missing, [], `${filename}: missing Vietnamese/combining glyphs`);
  console.log(`${filename}: weight ${weight}, ${required.size} required glyphs present, ${data.length} bytes, SHA-256 ${createHash('sha256').update(data).digest('hex')}`);
}
assert.match(readFileSync(new URL('../assets/fonts/OFL.txt', import.meta.url), 'utf8'), /SIL OPEN FONT LICENSE Version 1\.1/);
console.log('Font coverage and bundled license checks passed. Actual IME and shaping acceptance remain native manual checks.');
