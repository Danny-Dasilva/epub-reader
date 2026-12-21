const $ = id => document.getElementById(id);
const setup = $('setup'), trial = $('trial'), done = $('done'), error = $('error');
let files, urls, assignments, results, current, playback;

// The two variants must not play over one another. Record observable media
// events to help reviewers identify unanswered or skipped listening trials;
// these events do not prove that the listener heard the audio.
for (const [id, other] of [['a', 'b'], ['b', 'a']]) {
  $(id).addEventListener('play', () => {
    $(other).pause();
    if (!trial.hidden && playback) playback[id].play_events++;
  });
  $(id).addEventListener('ended', () => {
    if (!trial.hidden && playback) playback[id].ended = true;
  });
}

async function digest(file) {
  const hash = await crypto.subtle.digest('SHA-256', await file.arrayBuffer());
  return Array.from(new Uint8Array(hash), value => value.toString(16).padStart(2, '0')).join('');
}

// Keep the file appearing on side A balanced over the session while shuffling
// the order. For an odd number of trials, randomize which file gets the extra
// appearance. This limits side-position bias in the small listening sessions
// this tool is intended for; it does not make repeated stimuli independent.
function balancedAssignments(count) {
  const randomIndex = size => {
    const limit = Math.floor(0x100000000 / size) * size;
    const value = new Uint32Array(1);
    do { crypto.getRandomValues(value); } while (value[0] >= limit);
    return value[0] % size;
  };
  const sides = Array.from({ length: count }, (_, index) => index % 2);
  if (count % 2) sides[count - 1] = randomIndex(2);
  for (let i = sides.length - 1; i > 0; i--) {
    const j = randomIndex(i + 1);
    [sides[i], sides[j]] = [sides[j], sides[i]];
  }
  return sides.map(side => side ? [1, 0] : [0, 1]);
}

function drawTrial() {
  playback = { a: { play_events: 0, ended: false }, b: { play_events: 0, ended: false } };
  $('trial-number').textContent = `Trial ${current + 1} of ${assignments.length}`;
  const order = assignments[current];
  $('a').src = urls[order[0]];
  $('b').src = urls[order[1]];
  document.querySelectorAll('input[name="choice"]').forEach(input => { input.checked = false; });
  $('notes').value = '';
  error.textContent = '';
}

function releaseAudio() {
  for (const id of ['a', 'b']) { $(id).pause(); $(id).removeAttribute('src'); $(id).load(); }
  for (const url of urls ?? []) URL.revokeObjectURL(url);
  urls = undefined;
}

$('start').addEventListener('click', async () => {
  const a = $('first').files[0], b = $('second').files[0];
  const count = Number($('trials').value);
  if (!a || !b || !Number.isInteger(count) || count < 1 || count > 20) {
    error.textContent = 'Select two audio files and choose 1–20 trials.'; return;
  }
  $('start').disabled = true;
  try {
    files = await Promise.all([a, b].map(async file => ({ name: file.name, size: file.size, sha256: await digest(file) })));
    if (files[0].sha256 === files[1].sha256) throw new Error('The two files are identical. Choose different audio.');
    urls = [URL.createObjectURL(a), URL.createObjectURL(b)];
    assignments = balancedAssignments(count);
    results = []; current = 0;
    setup.hidden = true; done.hidden = true; trial.hidden = false;
    drawTrial();
  } catch (reason) { releaseAudio(); error.textContent = `Could not start: ${reason.message}`; }
  finally { $('start').disabled = false; }
});

$('next').addEventListener('click', () => {
  const selected = document.querySelector('input[name="choice"]:checked');
  if (!selected) { error.textContent = 'Choose an answer before continuing.'; return; }
  const choice = selected.value;
  const order = assignments[current];
  results.push({ trial: current + 1, a: order[0], b: order[1], choice,
    selected_file: choice === 'a' ? order[0] : choice === 'b' ? order[1] : null,
    notes: $('notes').value, playback });
  $('a').pause(); $('b').pause();
  current++;
  if (current < assignments.length) drawTrial();
  else { trial.hidden = true; done.hidden = false; error.textContent = ''; releaseAudio(); }
});

$('download').addEventListener('click', () => {
  const data = { schema: 1, created_utc: new Date().toISOString(), assignment_method: 'counterbalanced-shuffled-v1', files, trials: results,
    limitation: 'Listener-selected files; randomized labels only. Media events do not prove audible playback or that the listener heard the audio. Not a double-blind or device timing measurement.' };
  const url = URL.createObjectURL(new Blob([JSON.stringify(data, null, 2)], { type: 'application/json' }));
  const link = document.createElement('a'); link.href = url; link.download = 'sentence-listening-results.json'; link.click();
  setTimeout(() => URL.revokeObjectURL(url), 1000);
});
$('restart').addEventListener('click', () => { releaseAudio(); done.hidden = true; setup.hidden = false; });
