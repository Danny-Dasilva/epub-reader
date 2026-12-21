// Plan the exact byte-boundary segments used for inline reader formatting.
// Unknown styles still contribute boundaries, matching the original renderer.
const BOLD = 1, ITALIC = 2, UNDERLINE = 4;

export function formatRuns(length, spans) {
  const events = [[0, 0, 0], [length, 0, 0]];
  for (const span of spans) {
    const kind = span.type === 'bold' ? BOLD : span.type === 'italic' ? ITALIC : span.type === 'underline' ? UNDERLINE : 0;
    events.push([span.startIndex, kind, 1], [span.endIndex, kind, -1]);
  }
  events.sort((a, b) => a[0] - b[0]);
  const counts = [0, 0, 0, 0, 0];
  const runs = [];
  let i = 0;
  while (i < events.length) {
    const start = events[i][0];
    do {
      const [, kind, delta] = events[i++];
      counts[kind] += delta;
    } while (i < events.length && events[i][0] === start);
    if (i === events.length) break;
    const end = events[i][0];
    if (end > start) runs.push({ start, end, bold: counts[BOLD] > 0, italic: counts[ITALIC] > 0, underline: counts[UNDERLINE] > 0 });
  }
  return runs;
}
