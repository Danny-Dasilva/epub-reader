const $ = id => document.getElementById(id);
const audio = $('audio'), canvas = $('wave'), context = canvas.getContext('2d');
let decoded, original, hash, rows, selected, viewStart, viewLength, cursor, audioUrl;

function setError(message = '') { $('error').textContent = message; }
function frame(value) { return Math.max(0, Math.min(decoded.length, Math.round(value))); }
function syncCursor(value, seek = true) {
  cursor = frame(value);
  $('frame').value = String(cursor);
  $('position').textContent = `${(cursor / decoded.sampleRate).toFixed(3)} s / ${decoded.duration.toFixed(3)} s · ${decoded.sampleRate} frames/s`;
  if (seek) audio.currentTime = cursor / decoded.sampleRate;
  draw();
}
function draw() {
  if (!decoded) return;
  const data = decoded.getChannelData(0), width = canvas.width, height = canvas.height;
  context.clearRect(0, 0, width, height);
  context.strokeStyle = '#415569'; context.beginPath();
  const end = Math.min(data.length, viewStart + viewLength);
  for (let x = 0; x < width; x++) {
    const a = Math.floor(viewStart + (end - viewStart) * x / width);
    const b = Math.max(a + 1, Math.floor(viewStart + (end - viewStart) * (x + 1) / width));
    let low = 0, high = 0;
    for (let i = a; i < Math.min(b, data.length); i++) { low = Math.min(low, data[i]); high = Math.max(high, data[i]); }
    context.moveTo(x, height * (0.5 - high * 0.48)); context.lineTo(x, height * (0.5 - low * 0.48));
  }
  context.stroke();
  for (const [value, color] of [[rows[selected].reference?.[0], '#16834b'], [rows[selected].reference?.[1], '#a43b37'], [cursor, '#2368bc']]) {
    if (value == null || value < viewStart || value > end) continue;
    const x = (value - viewStart) / Math.max(1, end - viewStart) * width;
    context.strokeStyle = color; context.beginPath(); context.moveTo(x, 0); context.lineTo(x, height); context.stroke();
  }
}
function showWord() {
  const row = rows[selected];
  $('word').textContent = `${selected + 1} / ${rows.length}: ${row.text}`;
  const [start, end] = row.reference ?? [];
  $('bounds').textContent = `Start: ${start ?? 'unmarked'} · End: ${end ?? 'unmarked'} (frames)`;
  $('previous').disabled = selected === 0;
  $('next').disabled = selected === rows.length - 1;
  draw();
}
function center() { viewStart = Math.max(0, Math.min(decoded.length - viewLength, cursor - viewLength / 2)); draw(); }
async function sha256(file) {
  const digest = await crypto.subtle.digest('SHA-256', await file.arrayBuffer());
  return Array.from(new Uint8Array(digest), b => b.toString(16).padStart(2, '0')).join('');
}
function release() {
  audio.pause(); audio.removeAttribute('src'); audio.load();
  if (audioUrl) URL.revokeObjectURL(audioUrl);
  audioUrl = undefined;
}
$('start').addEventListener('click', async () => {
  const file = $('file').files[0];
  const words = $('words').value.split(/\r?\n/).map(word => word.trim()).filter(Boolean);
  if (!file || !words.length) { setError('Choose an audio file and enter at least one spoken word.'); return; }
  $('start').disabled = true;
  let decoder;
  try {
    // Use the TTS output rate for reference-frame numbers. Browsers may
    // resample during decoding; the reported rate is the decoded rate.
    decoder = new AudioContext({ sampleRate: 24000 });
    const [buffer, digest] = await Promise.all([decoder.decodeAudioData(await file.arrayBuffer()), sha256(file)]);
    if (!buffer.length || buffer.numberOfChannels !== 1) throw new Error('Use a nonempty mono recording.');
    release(); decoded = buffer; original = { name: file.name, size: file.size }; hash = digest;
    rows = words.map((text, index) => ({ id: `word-${String(index + 1).padStart(4, '0')}`, text, reference: null, predicted: null }));
    selected = 0; viewStart = 0; viewLength = decoded.length; cursor = 0;
    audioUrl = URL.createObjectURL(file);
    // Do not accept frame marks until the media element can seek. Otherwise an
    // early seek can be clamped before its duration has been discovered.
    await new Promise((resolve, reject) => {
      audio.onloadedmetadata = () => { audio.onloadedmetadata = audio.onerror = null; resolve(); };
      audio.onerror = () => { audio.onloadedmetadata = audio.onerror = null; reject(new Error('Audio cannot be played')); };
      audio.src = audioUrl;
    });
    $('setup').hidden = true; $('marking').hidden = false; setError();
    syncCursor(0, false); showWord();
  } catch (error) { release(); decoded = undefined; setError(`Could not open audio: ${error.message}`); }
  finally { if (decoder) await decoder.close(); $('start').disabled = false; }
});
canvas.addEventListener('click', event => {
  const bounds = canvas.getBoundingClientRect();
  syncCursor(viewStart + viewLength * Math.max(0, Math.min(1, (event.clientX - bounds.left) / bounds.width)));
});
$('frame').addEventListener('change', () => {
  const value = Number($('frame').value);
  if (!Number.isFinite(value)) { setError('Enter a valid frame.'); return; }
  setError(); syncCursor(value);
});
audio.addEventListener('seeked', () => { if (decoded) syncCursor(audio.currentTime * decoded.sampleRate, false); });
for (const [id, ratio] of [['zoom-in', 0.5], ['zoom-out', 2]]) {
  $(id).addEventListener('click', () => { viewLength = Math.min(decoded.length, Math.max(Math.min(decoded.length, 2400), viewLength * ratio)); center(); });
}
$('center').addEventListener('click', center);
$('mark-start').addEventListener('click', () => { const old = rows[selected].reference; rows[selected].reference = [cursor, old?.[1] ?? null]; setError(); showWord(); });
$('mark-end').addEventListener('click', () => { const old = rows[selected].reference; rows[selected].reference = [old?.[0] ?? null, cursor]; setError(); showWord(); });
$('previous').addEventListener('click', () => { if (selected > 0) { selected--; showWord(); } });
$('next').addEventListener('click', () => { if (selected + 1 < rows.length) { selected++; showWord(); } });
$('reset').addEventListener('click', () => { release(); decoded = undefined; $('marking').hidden = true; $('setup').hidden = false; setError(); });
$('export').addEventListener('click', () => {
  let lastEnd = 0;
  for (const row of rows) {
    const bounds = row.reference;
    if (!bounds || !Number.isInteger(bounds[0]) || !Number.isInteger(bounds[1]) ||
        bounds[0] < lastEnd || bounds[0] >= bounds[1] || bounds[1] > decoded.length) {
      setError(`Mark valid, ordered, non-overlapping boundaries for ${row.id}: ${row.text}.`); return;
    }
    lastEnd = bounds[1];
  }
  const result = { schema: 1, audio_sha256: hash, audio: original, sample_rate: decoded.sampleRate,
    frames: decoded.length, words: rows, note: 'Human reference marks; predicted boundaries have not been supplied.' };
  const url = URL.createObjectURL(new Blob([JSON.stringify(result, null, 2)], { type: 'application/json' }));
  const link = document.createElement('a'); link.href = url; link.download = 'word-annotations.json'; link.click();
  setTimeout(() => URL.revokeObjectURL(url), 1000); setError();
});
