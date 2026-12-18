// Classic single-disk ZIP. Read metadata and audio payloads only.
// The server independently validates the complete archive at submission.
function check(ok) {
  if (!ok) throw new Error('Unsupported history');
}

async function header(blob) {
  const view = new DataView(await blob.arrayBuffer());
  return {
    short: offset => view.getUint16(offset, true),
    long: offset => view.getUint32(offset, true),
    name: (offset, length) => new TextDecoder().decode(new Uint8Array(view.buffer, offset, length)),
  };
}

async function platforms(zip) {
  check(zip.size <= 95_000_000 && zip.size >= 22);
  const tail = zip.slice(-65557); // End record plus maximum ZIP comment
  const end = await header(tail);
  let pos = tail.size - 22;
  while (pos >= 0 && (end.long(pos) !== 0x06054b50 || pos + 22 + end.short(pos + 20) !== tail.size)) pos--;
  check(pos >= 0 && !end.long(pos + 4));
  const count = end.short(pos + 10);
  const size = end.long(pos + 12);
  const start = end.long(pos + 16);
  check(count <= 4096 && size <= 4_000_000 && start + size === zip.size - tail.size + pos);
  const directory = await header(zip.slice(start, start + size));
  const names = new Set();
  let budget = 500_000_000;
  let offset = 0;
  for (let i = 0; i < count; i++) {
    const at = offset;
    check(directory.long(at) === 0x02014b50);
    const length = directory.short(at + 28);
    offset += 46 + length + directory.short(at + 30) + directory.short(at + 32);
    const name = directory.name(at + 46, length).toLowerCase();
    if (!name.includes('streaming_history_audio') || !name.endsWith('.json')) continue;

    const method = directory.short(at + 10);
    const compressed = directory.long(at + 20);
    const bytes = directory.long(at + 24);
    const local = directory.long(at + 42);
    check(!(directory.short(at + 8) & 1) && (method === 0 || method === 8));
    check(bytes <= 64_000_000 && bytes <= budget);
    budget -= bytes;
    const entry = await header(zip.slice(local, local + 30));
    check(entry.long(0) === 0x04034b50);
    const data = local + 30 + entry.short(26) + entry.short(28);
    check(data + compressed <= start);
    const stream = zip.slice(data, data + compressed).stream();
    const records = await history(method === 8 ? stream.pipeThrough(new DecompressionStream('deflate-raw')) : stream, bytes);
    for (const record of records) {
      const value = record?.platform;
      if (typeof value !== 'string' || !value) continue;
      check(value.length <= 512 && !/[\r\n\0]/.test(value));
      names.add(value);
      check(names.size <= 256);
    }
  }
  check(offset === size);
  return [...names].sort();
}

async function history(stream, bytes) {
  // Enforce the limit on actual output, even for forged ZIP sizes.
  const buffer = new Uint8Array(bytes);
  let used = 0;
  const reader = stream.getReader();
  while (true) {
    const { done, value } = await reader.read();
    if (done) break;
    buffer.set(value, used);
    used += value.length;
  }
  check(used === bytes);
  const records = JSON.parse(new TextDecoder('utf-8', { fatal: true }).decode(buffer));
  check(Array.isArray(records));
  return records;
}

self.onmessage = async event => {
  try {
    self.postMessage(await platforms(event.data));
  } catch {
    self.postMessage(null);
  }
};
