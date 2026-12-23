import { fingerprint, listBooks, listPreparedSpeechKeys, onPreparedSpeechEvicted, readBook, readBookEntry, readBookCover, readPreparedSpeechEntry, removeBook, saveBook, savePosition, savePreparedSpeech } from './storage.js';
import { SpeechPlayer, formatVoiceProgress, voiceProgressPercent } from './speech.js';
import { SleepTimer } from './sleep.js';
import { bookCompletionLabel, bookPercent, bookSentenceLayout, narrated, narrationSentenceIterator, startsWithDuplicateTitle } from './speech-segments.js';
import { isVisibleSegment, setSpokenWord } from './word-highlight.js';
import { formatRuns } from './format-runs.js';
import { chapterAudioStateAt, chapterPercent, chapterStateAt, chapterStateColor, chapterStateLabel, recordPreparedSentence, summarizeChapterTrack } from './timeline.js';
import { chapterMinimumTotal, estimateRemaining, estimateChapterDetails, formatClock, formatRemainingDuration, remainingMinimum, rememberDuration, unpreparedSentenceDuration } from './chapter-estimate.js';
import { searchExcerpt } from './search-result.js';
import { windowChapter } from './chapter-window.js';
import { GENERATION_SPEED_PRESETS, supportsGenerationSpeed } from './generation-speed.js';
import { preparedKey } from './prepared-model.js';

if ('serviceWorker' in navigator) {
  navigator.serviceWorker.register('./sw.js').catch(() => {
    // Reading still works online if the browser disallows service workers.
  });
}

const worker = new Worker('./reader.worker.js', { type: 'module' });
const file = document.querySelector('#file');
const dropBook = document.querySelector('#drop-book');
const openEpub = document.querySelector('#open-epub');
const chapter = document.querySelector('#chapter');
const showSearch = document.querySelector('#show-search');
const searchPanel = document.querySelector('#book-search');
const search = document.querySelector('#search');
const clearSearch = document.querySelector('#clear-search');
const status = document.querySelector('#status');
const readerHeader = document.querySelector('.reader-header');
const bookFeedback = document.querySelector('#book-feedback');
const openingBook = document.querySelector('#opening-book');
const importRecovery = document.querySelector('#import-recovery');
const importError = document.querySelector('#import-error');
const retryImport = document.querySelector('#retry-import');
const content = document.querySelector('#content');
const results = document.querySelector('#results');
const searchBody = document.querySelector('.search-body');
const searchStatus = document.querySelector('#search-status');
const searchPages = document.querySelector('#search-pages');
const searchPrevious = document.querySelector('#search-previous');
const searchNext = document.querySelector('#search-next');
const library = document.querySelector('#library');
const libraryView = document.querySelector('#library-view');
const libraryHeading = document.querySelector('#library-heading');
const libraryEmpty = document.querySelector('#library-empty');
const bookCardTemplate = document.querySelector('#book-card-template');
const continueReading = document.querySelector('#continue-reading');
const continueAudio = document.querySelector('#continue-audio');
const continueOpen = document.querySelector('#continue-open');
const readerView = document.querySelector('#reader-view');
const showLibrary = document.querySelector('#show-library');
const appTitle = document.querySelector('#app-title');
const play = document.querySelector('#play');
const playText = play.querySelector('span');
const stop = document.querySelector('#stop');
const playbackRate = document.querySelector('#playback-rate');
const playbackSpeedMenu = document.querySelector('#playback-speed-menu');
const speedChoices = Array.from(playbackSpeedMenu.querySelectorAll('button'));
const speedPresets = Array.from(speedChoices, choice => choice.cloneNode(true)).reverse();
document.querySelector('.playback-speed-presets').append(...speedPresets);
const recoveryContainer = document.querySelector('#playback-recovery');
let playbackRecovery = null;
let unpronounceableFailure = false;
function clearPlaybackRecovery() {
  playbackRecovery = null;
  unpronounceableFailure = false;
  recoveryContainer.replaceChildren();
  recoveryContainer.hidden = true;
}
const skipBack = document.querySelector('#skip-back');
const skipForward = document.querySelector('#skip-forward');
const sleep = document.querySelector('#sleep');
const sleepPreset = document.querySelector('#sleep-preset');
const sleepActive = document.querySelector('#sleep-active');
const sleepCountdown = document.querySelector('#sleep-countdown');
const cancelSleep = document.querySelector('#cancel-sleep');
const wordMode = document.querySelector('#word-mode');
const wordNote = document.querySelector('#word-note');
const wordHighlightSupported = !!globalThis.CSS?.highlights && typeof globalThis.Highlight === 'function';
wordMode.checked = wordHighlightSupported && setting('narrator-web-word-highlights') === 'on';
const voice = document.querySelector('#voice');
const savedVoice = setting('narrator-web-voice');
if ([...voice.options].some(option => option.value === savedVoice)) voice.value = savedVoice;
const leokaniNote = document.querySelector('#leokani-note');
const skyNote = document.querySelector('#sky-note');
const generationRate = document.querySelector('#generation-rate');
const generationRateRow = document.querySelector('#generation-rate-row');
const autoScroll = document.querySelector('#auto-scroll');
const followPositionRow = document.querySelector('#follow-position-row');
const backgroundPlayback = document.querySelector('#background-playback');
const chapterTimeline = document.querySelector('#chapter-timeline');
const playerFooter = document.querySelector('#player-footer');
const playerShell = playerFooter.querySelector('.shell');
const voiceLoading = document.querySelector('#voice-loading');
const voiceLoadingLabel = document.querySelector('#voice-loading-label');
const voiceLoadingMeter = voiceLoading.querySelector('progress');
const previousChapter = document.querySelector('#previous-chapter');
const nextChapter = document.querySelector('#next-chapter');
const sleepIndicator = document.querySelector('#sleep-indicator');
const readerOptions = document.querySelector('#reader-options');
const librarySettingsRow = readerOptions.parentElement;
const playbackControls = playerFooter.querySelector('.transport');
const settingsChapters = document.querySelector('#settings-chapters');
const settingsChapterList = document.querySelector('#settings-chapter-list');
const settingsChapterRange = document.querySelector('#settings-chapter-range');
const settingsChapterPrevious = document.querySelector('#settings-chapter-previous');
const settingsChapterNext = document.querySelector('#settings-chapter-next');
const CHAPTERS_PER_SETTINGS_PAGE = 50;
let settingsChapterPage = 0;

function renderSettingsChapters(page) {
  const total = book?.chapters.length ?? 0;
  settingsChapters.hidden = !total;
  const current = Number(chapter.value);
  const lastPage = Math.max(0, Math.ceil(total / CHAPTERS_PER_SETTINGS_PAGE) - 1);
  settingsChapterPage = Math.max(0, Math.min(page, lastPage));
  const start = settingsChapterPage * CHAPTERS_PER_SETTINGS_PAGE;
  const end = Math.min(total, start + CHAPTERS_PER_SETTINGS_PAGE);
  settingsChapterRange.parentElement.hidden = lastPage === 0;
  settingsChapterRange.textContent = lastPage ? `${start + 1}–${end} of ${total}` : '';
  settingsChapterPrevious.disabled = settingsChapterPage === 0;
  settingsChapterNext.disabled = settingsChapterPage === lastPage;
  const rows = document.createDocumentFragment();
  for (let index = start; index < end; index++) {
    const row = document.createElement('li');
    const button = document.createElement('button');
    const number = document.createElement('span');
    const title = document.createElement('span');
    const name = book.chapters[index].title?.trim() || `Chapter ${index + 1}`;
    button.type = 'button';
    button.dataset.chapter = String(index);
    button.setAttribute('aria-label', `Chapter ${index + 1}: ${name}`);
    if (index === current) button.setAttribute('aria-current', 'true');
    number.className = 'settings-chapter-number';
    number.textContent = String(index + 1);
    title.textContent = name;
    button.append(number, title);
    row.append(button);
    rows.append(row);
  }
  settingsChapterList.replaceChildren(rows);
}

for (const [button, delta, other] of [[settingsChapterPrevious, -1, settingsChapterNext], [settingsChapterNext, 1, settingsChapterPrevious]]) {
  button.addEventListener('click', () => {
    renderSettingsChapters(settingsChapterPage + delta);
    if (button.disabled) other.focus();
  });
}
settingsChapterList.addEventListener('click', event => {
  const button = event.target.closest('button[data-chapter]');
  if (!readerOptions.open || !button || !book?.chapters[Number(button.dataset.chapter)]) return;
  readerOptions.open = false;
  chapter.value = button.dataset.chapter;
  chapter.dispatchEvent(new Event('change'));
  window.scrollTo(0, 0);
  readerOptions.querySelector('summary').focus({ preventScroll: true });
});

function setPlayerVisible(visible) {
  if (playerFooter.hidden === !visible) return;
  if (!visible) {
    clearTimelineInteraction();
    playbackSpeedMenu.hidePopover();
    settingsChapters.hidden = true;
    settingsChapterList.replaceChildren();
  }
  playerFooter.hidden = !visible;
  readerOptions.open = false;
  (visible ? playbackControls : librarySettingsRow).append(readerOptions);
}
document.addEventListener('pointerdown', event => {
  if (readerOptions.open && !readerOptions.contains(event.target)) readerOptions.open = false;
});
document.addEventListener('keydown', event => {
  if (event.key !== 'Escape') return;
  if (timelinePreview != null) {
    event.preventDefault();
    cancelTimelineInteraction();
  } else if (!searchPanel.hidden) {
    event.preventDefault();
    closeSearch();
  } else if (readerOptions.open) {
    readerOptions.open = false;
    readerOptions.querySelector('summary')?.focus();
  }
});
readerOptions.addEventListener('toggle', () => {
  if (!readerOptions.open) return;
  playbackSpeedMenu.hidePopover();
  cancelTimelineInteraction();
  closeSearch(false);
  renderSettingsChapters(Math.floor(Number(chapter.value) / CHAPTERS_PER_SETTINGS_PAGE));
  sizePlaybackOverlays();
});
const chapterTrack = document.querySelector('#chapter-track');
const chapterMarker = document.querySelector('#chapter-marker');
const chapterSeekMarker = document.querySelector('#chapter-seek-marker');
const chapterHover = document.querySelector('#chapter-hover');
const chapterPosition = document.querySelector('#chapter-position');
const chapterQueue = document.querySelector('#chapter-queue');
const playbackWait = document.querySelector('#playback-wait');
const chapterActivity = document.querySelector('#chapter-activity');
const chapterEta = document.querySelector('#chapter-eta');
const chapterPreviewState = document.querySelector('#chapter-preview-state');
const chapterSeekPreview = document.querySelector('#chapter-seek-preview');
const chapterPreviewPosition = document.querySelector('#chapter-preview-position');
const chapterPreviewEta = document.querySelector('#chapter-preview-eta');
const chapterPassed = document.querySelector('#chapter-passed');
const chapterTts = document.querySelector('#chapter-tts');
const chapterTtsCompact = document.querySelector('#chapter-tts-compact');
const chapterGenerated = document.querySelector('#chapter-generated');
const chapterRetained = document.querySelector('#chapter-retained');
const chapterSaved = document.querySelector('#chapter-saved');
const chapterPreparedEarlier = document.querySelector('#chapter-prepared-earlier');
const chapterAligned = document.querySelector('#chapter-aligned');
const bookPosition = document.querySelector('#book-position');
const pagePosition = document.querySelector('#page-position');
const pageIndicator = document.querySelector('#page-indicator');
const widePageMargin = matchMedia('(width > 900px)');
const reducedPageMotion = matchMedia('(prefers-reduced-motion: reduce)');
let pageTurn;
reducedPageMotion.addEventListener('change', () => { if (reducedPageMotion.matches) pageTurn?.cancel(); });
const chapterRemaining = document.querySelector('#chapter-remaining');
const narrationRemaining = document.querySelector('#narration-remaining');
const chapterTime = document.querySelector('#chapter-time');
const readingPace = document.querySelector('#reading-pace');
const estimatedFinish = document.querySelector('#estimated-finish');
const chapterDetails = document.querySelector('.chapter-details');
const chapterDetailsBody = document.querySelector('#chapter-details-body');
const chapterDetailsToggle = chapterDetails.querySelector('.chapter-details-toggle');
const chapterStats = document.querySelector('#chapter-stats');
const wideChapterStats = matchMedia('(min-width: 768px)');
const sidePlayer = matchMedia('(min-width: 540px) and (max-height: 360px)');
const retryPreparation = document.querySelector('#retry-preparation');
wordMode.addEventListener('change', () => {
  saveSetting('narrator-web-word-highlights', wordMode.checked ? 'on' : 'off');
  wordNote.hidden = !wordMode.checked;
  if (!wordMode.checked) alignedByChapter.clear();
  if (book && !speaking && !readerView.hidden && voice.value !== 'leokani') startChapterPreparation();
  else updateTimeline();
});
const theme = document.querySelector('#theme');
let book;
let pagination;
let currentId;
let currentBookHash;
let requestId = 0;
let pending;
let pendingNarration;
let openIntent = 0;
let speaking = false;
let paused = false;
let displayedAlignmentWarning = null;
let playbackUiRevision = 0;
let libraryRevision = 0;
let previewWorker;
let removing = false;
let opening = false;
let resumeOnVisible = false;
function updateLibraryControls() {
  continueAudio.disabled = continueOpen.disabled = removing || opening;
  for (const button of library.querySelectorAll('.book-remove')) button.disabled = removing || opening;
  for (const link of library.querySelectorAll('.book-open')) {
    link.setAttribute('aria-disabled', String(removing));
    link.tabIndex = removing ? -1 : 0;
  }
  openingBook.hidden = !opening;
  file.disabled = dropBook.disabled = openEpub.disabled = retryImport.disabled = removing;
  showSearch.disabled = opening;
  if (removing) dropBook.classList.remove('drag-over');
}
function updateWordMode() {
  leokaniNote.hidden = voice.value !== 'leokani';
  skyNote.hidden = voice.value !== 'sky';
  generationRateRow.hidden = !supportsGenerationSpeed(voice.value);
  wordNote.textContent = voice.value === 'leokani'
    ? 'Leokani word boundaries are experimental model estimates and have not been validated against speech.'
    : 'Uses the optional local word-timing model to follow spoken words.';
  wordNote.hidden = !wordMode.checked;
  wordMode.disabled = speaking || !wordHighlightSupported;
  wordMode.title = wordHighlightSupported ? (voice.value === 'leokani' ? 'Experimental model-duration highlighting; word boundaries are not acoustically validated.' : '') :
    'Word highlighting is unavailable in this browser.';
}
updateWordMode();
voice.addEventListener('change', () => {
  saveSetting('narrator-web-voice', voice.value);
  generationRate.value = String(speech.generationSpeed(voice.value));
  const wasSpeaking = speaking;
  if (wasSpeaking) stopSpeech();
  clearPreparedAudio();
  clearPreparation();
  oversizedDurations.clear();
  preparedRanges.length = 0;
  ttsPlayed.clear();
  updateWordMode();
  if (wasSpeaking) status.textContent = 'Voice changed; press Play to start the new voice.';
  startChapterPreparation();
});
let currentSentence = 0;
let chapterWindow = null;
let windowedChapter = null;
let activeSpokenWord = null;

function sentenceElement(index, mount = false) {
  if (mount && chapterWindow) return chapterWindow.ensure(index);
  return document.getElementById(`sentence-${index}`);
}

function selectPlaybackSentence(chapterIndex, sentence) {
  content.querySelector('.sentence.selected')?.classList.remove('selected');
  currentSentence = sentence;
  sentenceElement(sentence)?.classList.add('selected');
  persistPosition(chapterIndex, sentence);
}

function clearActiveWord() {
  activeSpokenWord = null;
  setSpokenWord(null, '', null);
}

function paintActiveWord() {
  if (!activeSpokenWord) return true;
  const { segment, range, node } = activeSpokenWord;
  const root = sentenceElement(segment.start);
  if (node !== undefined && root === node) return true;
  activeSpokenWord.node = root;
  if (!root) return setSpokenWord(null, '', null);
  if (setSpokenWord(root, segment.text, range)) return true;
  displayedAlignmentWarning = 'Word highlighting unavailable for this text.';
  status.textContent = displayedAlignmentWarning;
  return false;
}

function closeChapterWindow() {
  chapterWindow?.dispose();
  chapterWindow = null;
  windowedChapter = null;
}

content.addEventListener('keydown', event => {
  if (!chapterWindow || event.key !== 'Tab' || event.altKey || event.ctrlKey || event.metaKey ||
      !event.target.matches('.sentence')) return;
  const index = Number(event.target.id.slice('sentence-'.length)) + (event.shiftKey ? -1 : 1);
  if (sentenceElement(index)) return;
  const next = sentenceElement(index, true);
  if (!next) return;
  event.preventDefault();
  next.focus({ preventScroll: true });
  next.scrollIntoView({ block: 'center' });
});
let sentenceQueueKnown = false;
let chapterCompleted = false;
let preparingSegment = null;
let preparingSourceSeconds = 0;
let bufferedDurationChanged = false;
let presentedSegment = null;
const STARTING_PLAYBACK = 'Starting playback…';
let presentedSourceStart = null;
let chapterPlaybackClock = null;
let completedChapterSeconds = null;
let lastEstimateRefresh = 0;
let preloadPreparing = null;
let preloadRevision = 0;
let preloadChapter = null;
let preloadStart = 0;
const retainedByChapter = new Map();
const savedByChapter = new Map();
let savedRevision = 0;
let savedCheckTimer = null;
let preloadMessage = '';
let preloadRemaining = 0;
let preloadSettledThrough = -1;
let preloadRunning = false;
let preloadError = false;
const preloadFailed = new Set();
const preloadOversized = new Set();
const oversizedDurations = new Map();
const playbackDurations = new Map();
// Sorted, disjoint waiting intervals ahead of the playhead. Earlier
// sentences count toward the queue but keep their Passed color.
let preloadWaiting = [];
let preloadWaitingHead = 0;
const preparedRanges = [];
let sentenceAudioStates = new Map();
let timelinePreview = null;
let timelinePointer = null;
let timelineHover = null;
const queuedSegments = new Map();
// Unlike the chapter's historical ASR count, this describes only the
// currently queued audio and is cleared when that audio is presented.
const queuedAligned = new Set();
const generatedByChapter = new Map();
const alignedByChapter = new Map();
const playedByChapter = new Map();
// The text highlight resets on a new playback run. The chapter statistic
// keeps completed playback across seeks within the same chapter.
const ttsPlayed = new Set();
let ttsChapter = -1;
const generatedDurations = [];
let bookLayout = { total: 0, chapters: [] };
const segmentKey = segment => `${segment.chapter}:${segment.start}`;

function persistPosition(index, sentence, finished = false) {
  const id = currentId;
  const completedChapterMs = finished && completedChapterSeconds !== null
    ? Math.floor(completedChapterSeconds * 1000) : undefined;
  savePosition(id, index, sentence, bookPercent(bookLayout, index, sentence, finished), finished,
    book?.chapters[index]?.title, completedChapterMs).catch(error => {
    if (id === currentId && !readerView.hidden) status.textContent = `Could not save position: ${error.message}`;
  });
}
const mediaSession = navigator.mediaSession;
let mediaBook = null, mediaChapter = -1, mediaState = null;
const mediaActions = {
    play: () => { if (book && (!speaking || paused)) play.click(); },
    pause: () => { if (speaking && !paused) play.click(); },
    nexttrack: () => stepSentence(1),
    previoustrack: () => stepSentence(-1),
    seekforward: () => skipSentences(4),
    seekbackward: () => skipSentences(-4),
};
function configureMediaSession(enabled) {
  if (!mediaSession) return;
  for (const [action, handler] of Object.entries(mediaActions)) {
    try { mediaSession.setActionHandler(action, enabled ? handler : null); } catch { /* Optional browser action. */ }
  }
  if (!enabled) {
    try { mediaSession.metadata = null; mediaSession.playbackState = 'none'; } catch { /* Optional browser support. */ }
    mediaBook = null; mediaChapter = -1; mediaState = null;
  } else updateMediaSession();
}
function updateMediaSession() {
  if (!mediaSession || !backgroundPlayback.checked || readerView.hidden) return;
  const index = Number(chapter.value);
  const current = book?.chapters[index];
  if (book !== mediaBook || index !== mediaChapter) {
    try {
      const artwork = typeof book?.cover === 'string' && book.cover.length <= 1_400_000 &&
        /^data:image\/(png|jpeg|webp|gif);base64,/i.test(book.cover)
        ? [{ src: book.cover }] : [];
      mediaSession.metadata = current && typeof MediaMetadata === 'function'
        ? new MediaMetadata({ title: current.title || '', artist: book.author || '', album: book.title || '', artwork })
        : null;
      mediaBook = book; mediaChapter = index;
    } catch { /* Metadata support varies between browsers. */ }
  }
  const state = speaking ? (paused ? 'paused' : 'playing') : 'none';
  if (state !== mediaState) {
    try { mediaSession.playbackState = state; mediaState = state; } catch { /* Optional browser support. */ }
  }
}

function updateVoiceLoading(progress) {
  if (voiceLoading.hidden !== !progress) voiceLoading.hidden = !progress;
  if (progress) {
    const label = formatVoiceProgress(progress);
    const percent = voiceProgressPercent(progress);
    if (voiceLoadingLabel.textContent !== label) voiceLoadingLabel.textContent = label;
    if (percent === null) voiceLoadingMeter.removeAttribute('value');
    else if (voiceLoadingMeter.getAttribute('value') !== String(percent)) voiceLoadingMeter.value = percent;
  }
  updatePlayLoading();
}

function updatePlayLoading() {
  const loading = !voiceLoading.hidden && !paused;
  if (play.hasAttribute('data-loading') === loading) return;
  play.toggleAttribute('data-loading', loading);
  if (loading) play.setAttribute('aria-describedby', 'voice-loading-label');
  else play.removeAttribute('aria-describedby');
}

function clearTimelineAudio() {
  updateVoiceLoading(null);
  queuedSegments.clear();
  queuedAligned.clear();
  preparingSegment = null;
  preparingSourceSeconds = 0;
  bufferedDurationChanged = false;
  playbackDurations.clear();
  presentedSegment = null;
  presentedSourceStart = null;
  chapterPlaybackClock = null;
  sentenceQueueKnown = false;
}

function clearPreparation() {
  updateVoiceLoading(null);
  preloadRevision++;
  preloadPreparing = null;
  preloadChapter = null;
  preloadStart = 0;
  preloadMessage = '';
  preloadRemaining = 0;
  preloadSettledThrough = -1;
  preloadRunning = false;
  preloadError = false;
  preloadFailed.clear();
  preloadOversized.clear();
  preloadWaiting = [];
  preloadWaitingHead = 0;
}

function clearPreparedAudio() {
  speech.clearPrepared();
  retainedByChapter.clear();
  savedByChapter.clear();
  alignedByChapter.clear();
}

function noteRetained(segment) {
  if (!book?.chapters[segment?.chapter]?.sentences[segment?.start] ||
      narrated(book.chapters[segment.chapter].sentences[segment.start]) !== segment.text) return;
  if (!retainedByChapter.has(segment.chapter)) retainedByChapter.set(segment.chapter, new Set());
  retainedByChapter.get(segment.chapter).add(segment.start);
  notePrepared(segment);
}

function notePrepared(segment) {
  if (segment.chapter !== ttsChapter) return;
  const visible = segment.start - Number(startsWithDuplicateTitle(book.chapters[segment.chapter]));
  if (visible >= 0) recordPreparedSentence(preparedRanges, visible);
}

function noteSaved(bookId, segment, key, frames, asr = false) {
  if (bookId !== currentId || !segment?.text || !book?.chapters[segment.chapter]?.sentences[segment.start] ||
      narrated(book.chapters[segment.chapter].sentences[segment.start]) !== segment.text) return;
  const selectedVoice = voice.value;
  const speed = speech.generationSpeed(selectedVoice);
  const timed = key === preparedKey(selectedVoice, segment.text, true, speed);
  if (!timed && key !== preparedKey(selectedVoice, segment.text, false, speed)) return;
  if (!savedByChapter.has(segment.chapter)) savedByChapter.set(segment.chapter, new Map());
  const entries = savedByChapter.get(segment.chapter);
  const entry = entries.get(key) ?? { timed, starts: new Set(), revision: 0 };
  entry.starts.add(segment.start);
  entry.seconds = frames / 24_000;
  entry.asr = asr;
  entry.revision = ++savedRevision;
  entries.set(key, entry);
  checkSavedAudio();
}

function checkSavedAudio() {
  if (savedCheckTimer !== null || !currentId || !savedByChapter.size) return;
  savedCheckTimer = setTimeout(async () => {
    savedCheckTimer = null;
    const id = currentId, revision = savedRevision;
    if (!id || !savedByChapter.size) return;
    const keys = await listPreparedSpeechKeys(id).catch(() => null);
    if (!keys || id !== currentId) return;
    for (const [chapterIndex, entries] of savedByChapter) {
      // A write observed after this query may be newer than the snapshot.
      for (const [key, entry] of entries) if (entry.revision <= revision && !keys.has(key)) entries.delete(key);
      if (!entries.size) savedByChapter.delete(chapterIndex);
    }
    updateTimeline();
  }, 100);
}

onPreparedSpeechEvicted(checkSavedAudio);

function savedAudioInChapter(index, hidden, retained) {
  const saved = new Set();
  for (const entry of savedByChapter.get(index)?.values() ?? []) {
    if (wordMode.checked && !entry.timed) continue;
    for (const start of entry.starts) if (start >= hidden && !retained.has(start - hidden)) saved.add(start - hidden);
  }
  return saved;
}

function noteAsrAligned(segment) {
  const chapter = book?.chapters[segment.chapter];
  if (!chapter?.sentences[segment.start] || narrated(chapter.sentences[segment.start]) !== segment.text ||
      segment.start < Number(startsWithDuplicateTitle(chapter))) return;
  if (!alignedByChapter.has(segment.chapter)) alignedByChapter.set(segment.chapter, new Set());
  alignedByChapter.get(segment.chapter).add(segment.start);
}

function alignedCoverage(index, hidden) {
  if (!wordMode.checked) return 0;
  const aligned = alignedByChapter.get(index);
  const saved = new Set();
  for (const entry of savedByChapter.get(index)?.values() ?? []) {
    if (!entry.asr) continue;
    for (const start of entry.starts) if (start >= hidden && !aligned?.has(start)) saved.add(start);
  }
  return (aligned?.size ?? 0) + saved.size;
}

async function createAlignmentClient(selectedVoice) {
  const { WordAlignmentClient } = await import('./alignment-service.js');
  return new WordAlignmentClient({ voice: selectedVoice });
}

function retainedAudioInChapter(index, chapterData, hidden) {
  const retained = new Set();
  const selectedVoice = voice.value;
  const tracked = retainedByChapter.get(index);
  for (const start of tracked ?? []) {
    const sentence = chapterData?.sentences[start];
    if (start >= hidden && sentence && speech.hasPrepared(selectedVoice, narrated(sentence), wordMode.checked)) {
      retained.add(start - hidden);
    } else tracked.delete(start);
  }
  return retained;
}

function knownChapterDurations(index, chapterData, hidden) {
  const known = new Map(oversizedDurations.get(index));
  const aligned = wordMode.checked;
  for (const entry of savedByChapter.get(index)?.values() ?? []) {
    if (aligned && !entry.timed) continue;
    for (const start of entry.starts) {
      if (start < hidden) continue;
      const sentence = start - hidden;
      const duration = known.get(sentence);
      if (!duration || duration.minimum || (entry.timed && duration.timed === false)) {
        known.set(sentence, { seconds: entry.seconds, timed: entry.timed });
      }
    }
  }
  const selectedVoice = voice.value;
  for (const start of retainedByChapter.get(index) ?? []) {
    const sentence = chapterData.sentences[start];
    if (start < hidden || !sentence) continue;
    // Playback checks the working cache before it restores a saved entry.
    const seconds = speech.preparedDuration(selectedVoice, narrated(sentence), aligned);
    if (seconds !== null) known.set(start - hidden, { seconds });
  }
  for (const [start, duration] of playbackDurations.get(index) ?? []) {
    if (start >= hidden) known.set(start - hidden, duration);
  }
  if (preparingSegment?.chapter === index && preparingSegment.start >= hidden) {
    const sentence = preparingSegment.start - hidden;
    const previous = known.get(sentence);
    // Once a partial sentence exceeds its estimate, it can only provide a lower bound.
    if ((!previous || previous.minimum) && preparingSourceSeconds >
        (previous?.seconds ?? unpreparedSentenceDuration(bookLayout.chapters[index], sentence, generatedDurations))) {
      known.set(sentence, { seconds: preparingSourceSeconds, minimum: true });
    }
  }
  return known;
}

function knownLaterDurations(currentIndex) {
  if (!bookLayout.chapters[currentIndex]?.spokenAfter) return undefined;
  const chapters = new Set([
    ...savedByChapter.keys(), ...retainedByChapter.keys(),
    ...oversizedDurations.keys(), ...playbackDurations.keys(),
  ]);
  if (preparingSegment) chapters.add(preparingSegment.chapter);
  const total = { count: 0, seconds: 0, bytes: 0, hasMinimum: false };
  for (const index of chapters) {
    const chapterData = book.chapters[index];
    if (index <= currentIndex || !chapterData || chapterData.linear === false) continue;
    const { hidden, length, textOffsets } = bookLayout.chapters[index];
    for (const [sentence, duration] of knownChapterDurations(index, chapterData, hidden)) {
      if (sentence < 0 || sentence >= length) continue;
      total.count++;
      total.seconds += duration.seconds;
      total.bytes += textOffsets[sentence + 1] - textOffsets[sentence];
      total.hasMinimum ||= duration.minimum === true;
    }
  }
  return total;
}

// Preparation visits the selected sentence and those ahead, then wraps to
// earlier sentences as capacity permits.
function preloadOrder(sentence, start, length) {
  return sentence >= start ? sentence : sentence + length;
}

function startChapterPreparation() {
  if (!book || speaking || readerView.hidden) return;
  const index = Number(chapter.value), current = book.chapters[index];
  if (!current) return;
  speech.cancelPreloading();
  clearPreparation();
  preloadChapter = index;
  const revision = preloadRevision, selectedBook = book, selectedVoice = voice.value;
  const hidden = Number(startsWithDuplicateTitle(current));
  const start = Math.max(hidden, currentSentence + Number(chapterCompleted));
  preloadStart = start;
  if (start >= current.sentences.length) { updateTimeline(); return; }
  for (let sentence = hidden; sentence < start; sentence++) {
    if (narrated(current.sentences[sentence])) preloadRemaining++;
  }
  for (let sentence = start; sentence < current.sentences.length; sentence++) {
    if (narrated(current.sentences[sentence])) {
      preloadRemaining++;
      const last = preloadWaiting.at(-1);
      if (last && last[1] === sentence) last[1]++;
      else preloadWaiting.push([sentence, sentence + 1]);
    }
  }
  preloadRunning = true;
  updateTimeline();
  function* segments() {
    for (let sentence = start; sentence < current.sentences.length; sentence++) {
      const text = narrated(current.sentences[sentence]);
      if (text) yield { chapter: index, start: sentence, text };
    }
    for (let sentence = hidden; sentence < start; sentence++) {
      const text = narrated(current.sentences[sentence]);
      if (text) yield { chapter: index, start: sentence, text, spareCapacityOnly: true };
    }
  }
  const createAligner = wordMode.checked && !wordMode.disabled && selectedVoice !== 'leokani'
    ? () => createAlignmentClient(selectedVoice) : null;
  void speech.preload({ [Symbol.iterator]: segments }, selectedVoice, state => {
    if (revision !== preloadRevision || book !== selectedBook || speaking ||
        Number(chapter.value) !== index || voice.value !== selectedVoice) return;
    updateVoiceLoading(state.phase === 'loading' ? state.progress : null);
    if ((state.phase === 'preparing' || state.phase === 'retained' || state.phase === 'saved') && state.segment.start >= start) {
      const sentence = state.segment.start;
      while (preloadWaitingHead < preloadWaiting.length && preloadWaiting[preloadWaitingHead][1] <= sentence) preloadWaitingHead++;
      const range = preloadWaiting[preloadWaitingHead];
      if (range && range[0] <= sentence && sentence < range[1]) {
        range[0] = sentence + 1;
        if (range[0] === range[1]) preloadWaitingHead++;
      }
    }
    if (state.phase === 'preparing') { preloadPreparing = state.segment; preloadMessage = ''; }
    else if (state.phase === 'retained' || state.phase === 'saved' || state.phase === 'unavailable' || state.phase === 'too-large') {
      if (state.phase === 'retained') noteRetained(state.segment);
      else if (state.phase === 'saved') notePrepared(state.segment);
      else if (state.phase === 'too-large') {
        const sentence = state.segment.start - hidden;
        preloadOversized.add(sentence);
        const seconds = state.minimumFrames / 24_000;
        if (Number.isFinite(seconds) && seconds > 0) {
          if (!oversizedDurations.has(index)) oversizedDurations.set(index, new Map());
          const known = oversizedDurations.get(index);
          const previous = known.get(sentence);
          if (!previous || (previous.minimum && seconds > previous.seconds)) known.set(sentence, { seconds, minimum: true });
        }
      }
      else preloadFailed.add(state.segment.start - hidden);
      preloadRemaining--;
      preloadSettledThrough = preloadOrder(state.segment.start, start, current.sentences.length);
      preloadPreparing = null;
      preloadMessage = '';
    }
    else if (state.phase === 'aligned') noteAsrAligned(state.segment);
    else if (state.phase === 'full') { preloadPreparing = null; preloadMessage = 'Audio cache full'; }
    else if (state.phase === 'error') {
      preloadPreparing = null;
      preloadError = true;
      preloadMessage = 'Preparation unavailable';
    }
    else if (state.phase === 'stopped') { preloadPreparing = null; preloadRunning = false; }
    updateTimeline();
  }, createAligner);
}

retryPreparation.addEventListener('click', () => {
  if (retryPreparation.hidden || speaking || opening || readerView.hidden || preloadRunning || timelinePreview != null ||
      Number(chapter.value) !== preloadChapter || currentSentence !== preloadStart) return;
  chapterDetails.querySelector('summary').focus({ preventScroll: true });
  startChapterPreparation();
});

function updateSentenceAudioStates(chapterIndex, retained, hidden) {
  const next = new Map();
  const add = (segment, state) => {
    if (segment?.chapter !== chapterIndex) return;
    const element = document.getElementById(`sentence-${segment.start}`);
    if (element) next.set(element, state);
  };
  if (speaking) {
    for (const segment of queuedSegments.values()) add(segment, 'queued');
    add(preparingSegment, 'preparing');
    if (presentedSegment?.start === currentSentence) add(presentedSegment, 'active');
  } else {
    for (const index of retained) {
      const start = index + hidden;
      if (start >= currentSentence) add({ chapter: chapterIndex, start }, 'queued');
    }
    add(preloadPreparing, 'preparing');
  }
  if (unpronounceableFailure) add({ chapter: chapterIndex, start: currentSentence }, 'failed');
  for (const [element, state] of sentenceAudioStates) {
    if (next.get(element) !== state) element.classList.remove(`audio-${state}`);
  }
  for (const [element, state] of next) {
    if (sentenceAudioStates.get(element) !== state) element.classList.add(`audio-${state}`);
  }
  sentenceAudioStates = next;
}

function updateTimeEstimates(preview = timelinePreview) {
  bufferedDurationChanged = false;
  const chapterIndex = Number(chapter.value);
  const current = book?.chapters[chapterIndex];
  if (!current) return;
  const hidden = Number(startsWithDuplicateTitle(current));
  const total = current.sentences.length - hidden;
  if (total <= 0) return;
  const selected = Math.max(0, Math.min(currentSentence - hidden, total - 1));
  const passed = selected + Number(chapterCompleted);
  const known = knownChapterDurations(chapterIndex, current, hidden);
  const later = knownLaterDurations(chapterIndex);
  const remaining = estimateRemaining(bookLayout, chapterIndex, passed, generatedDurations, known, later);
  const playbackRate = speech.rate;
  const played = speaking && presentedSourceStart !== null && presentedSegment?.chapter === chapterIndex
    && presentedSegment.start === currentSentence && !chapterCompleted ? speech.playedSourceSeconds() : null;
  const elapsed = Number.isFinite(played) ? Math.max(0, played - presentedSourceStart) / playbackRate : 0;
  const chapterLayout = bookLayout.chapters[chapterIndex];
  const base = estimateChapterDetails(chapterLayout, passed, generatedDurations, playbackRate, 0, known);
  const details = estimateChapterDetails(chapterLayout, passed, generatedDurations, playbackRate, elapsed, known);
  const currentElapsed = details && base ? details.elapsed - base.elapsed : 0;
  const chapterLeft = Math.max(0, remaining.chapter / playbackRate - currentElapsed);
  const narrationLeft = Math.max(0, remaining.narration / playbackRate - currentElapsed);
  const chapterMinimum = remainingMinimum(known, passed, playbackRate, elapsed);
  const narrationMinimum = remainingMinimum(known, passed, playbackRate, elapsed, later);
  const completion = bookCompletionLabel(bookLayout, chapterIndex, chapterCompleted);
  chapterEta.hidden = !completion && narrationLeft <= 0 && narrationMinimum === null;
  chapterEta.textContent = completion ?? (chapterEta.hidden ? '' : `${remaining.scope} ${formatRemainingDuration(narrationLeft, narrationMinimum)}`);
  const projected = preview == null ? null : estimateRemaining(bookLayout, chapterIndex, preview, generatedDurations, known, later);
  chapterPreviewEta.textContent = projected
    ? `After seek · ${projected.scope} ${formatRemainingDuration(projected.narration / playbackRate, remainingMinimum(known, preview, playbackRate, 0, later))}` : '';
  chapterRemaining.textContent = `Chapter left: ${formatRemainingDuration(chapterLeft, chapterMinimum)}${chapterMinimum === null && remaining.roughChapter ? ' (rough)' : ''}`;
  narrationRemaining.textContent = `${remaining.scope}: ${formatRemainingDuration(narrationLeft, narrationMinimum)}${narrationMinimum === null && remaining.roughNarration ? ' (rough)' : ''}`;
  const measured = completedChapterSeconds ?? observedChapterSeconds(chapterIndex);
  if (details) {
    const position = measured ?? details.elapsed;
    const totalMinimum = chapterCompleted ? null : measured === null ? remainingMinimum(known, 0, playbackRate)
      : chapterMinimumTotal(known, passed, playbackRate, elapsed, measured);
    const chapterTotal = totalMinimum === null ? `~${formatClock(measured === null ? details.total : measured + chapterLeft)}`
      : totalMinimum >= Math.floor(position) ? `at least ${formatClock(totalMinimum)}` : 'unknown';
    chapterTime.textContent = `Chapter time: ~${formatClock(position)} / ${chapterTotal}`;
  } else chapterTime.textContent = '';
  readingPace.textContent = details ? `Estimated pace: ${details.sentencesPerMinute.toFixed(1)} sentences/min` : '';
  const finish = Date.now() + narrationLeft * 1000;
  const showFinish = narrationMinimum === null && speaking && !paused && narrationLeft > 0 && Number.isFinite(finish) && Math.abs(finish) <= 8.64e15;
  estimatedFinish.hidden = !showFinish;
  estimatedFinish.textContent = showFinish ? `Estimated finish: ~${new Date(finish).toLocaleTimeString([], { hour: 'numeric', minute: '2-digit' })}` : '';
}

function observedChapterSeconds(index) {
  if (!speaking || chapterPlaybackClock?.chapter !== index) return null;
  const elapsed = speech.playedChapterSeconds(index);
  if (elapsed !== null) chapterPlaybackClock.elapsed = elapsed;
  return chapterPlaybackClock.prefix + chapterPlaybackClock.elapsed;
}
chapterDetails.addEventListener('toggle', () => { if (chapterDetails.open) updateTimeline(); });

function updateChapterTts(chapterIndex, total, hidden, retained, saved) {
  const coverageUnavailable = speaking && !sentenceQueueKnown;
  chapterTtsCompact.hidden = coverageUnavailable;
  if (coverageUnavailable) {
    const label = 'TTS unavailable during chapter streaming';
    if (chapterTts.textContent !== label) chapterTts.textContent = label;
    return;
  }
  const played = chapterIndex === ttsChapter ? ttsPlayed : null;
  const ready = new Set();
  const include = index => {
    if (index >= hidden && index < hidden + total && !played?.has(index)) ready.add(index);
  };
  for (const index of retained) include(index + hidden);
  for (const index of saved) include(index + hidden);
  for (const segment of queuedSegments.values()) {
    if (segment.chapter === chapterIndex && segment.ready) include(segment.start);
  }
  if (presentedSegment?.chapter === chapterIndex) include(presentedSegment.start);
  const covered = (played?.size ?? 0) + ready.size;
  const label = `TTS: ${covered}/${total} (${chapterPercent(covered, total)}%)`;
  if (chapterTts.textContent !== label) chapterTts.textContent = label;
  const compactLabel = `TTS ${covered}/${total}`;
  if (chapterTtsCompact.textContent !== compactLabel) chapterTtsCompact.textContent = compactLabel;
}

function updateReadingPage(chapterIndex) {
  const runs = book && pagination?.chapters[chapterIndex];
  if (!runs?.length) {
    if (pageIndicator.hasAttribute('aria-label')) {
      pageTurn?.cancel();
      pageIndicator.hidden = true;
      pageIndicator.removeAttribute('aria-label');
      pagePosition.textContent = '';
      pagePosition.hidden = true;
    }
    return;
  }
  let lo = 0, hi = runs.length;
  while (lo + 1 < hi) {
    const mid = Math.floor((lo + hi) / 2);
    if (runs[mid][0] <= currentSentence) lo = mid;
    else hi = mid;
  }
  const number = runs[lo][1];
  const label = `Page ${number} of ${pagination.total}`;
  if (pageIndicator.getAttribute('aria-label') !== label) {
    const pulse = !pageIndicator.hidden && widePageMargin.matches && !sidePlayer.matches && !reducedPageMotion.matches;
    pageIndicator.setAttribute('aria-label', label);
    pageIndicator.firstElementChild.textContent = String(number);
    pagePosition.textContent = `Page: ${number}/${pagination.total}`;
    pagePosition.hidden = false;
    pageTurn?.cancel();
    if (pulse) pageTurn = pageIndicator.animate([{ color: 'var(--text)' }, { color: 'var(--muted)' }],
      { duration: 400, easing: 'ease-out' });
  }
  pageIndicator.hidden = false;
}

function updateTimeline(preview = timelinePreview) {
  const chapterIndex = Number(chapter.value);
  updateMediaSession();
  if (readerView.hidden) {
    pageTurn?.cancel();
    pageIndicator.hidden = chapterSeekPreview.hidden = chapterHover.hidden = true;
    setPlayerVisible(false);
    return;
  }
  const waitingForAudio = showPlaybackWait();
  let advancedDuringWait = false;
  if (waitingForAudio && !chapterCompleted && presentedSegment?.chapter === chapterIndex &&
      presentedSegment.start === currentSentence && playedByChapter.get(chapterIndex)?.has(currentSentence)) {
    const next = narrationSentenceIterator(book, chapterIndex, currentSentence + 1).next().value;
    if (next?.chapter === chapterIndex && preparingSegment.chapter === chapterIndex && preparingSegment.start === next.start) {
      clearActiveWord();
      selectPlaybackSentence(chapterIndex, next.start);
      advancedDuringWait = true;
    } else if (preparingSegment.chapter > chapterIndex && currentSentence === book.chapters[chapterIndex].sentences.length - 1) {
      clearActiveWord();
      chapterCompleted = true;
      completedChapterSeconds = observedChapterSeconds(chapterIndex);
      persistPosition(chapterIndex, currentSentence, true);
    }
  }
  updateReadingPage(chapterIndex);
  const currentChapter = book?.chapters[chapterIndex];
  const hidden = currentChapter ? Number(startsWithDuplicateTitle(currentChapter)) : 0;
  const total = (currentChapter?.sentences.length ?? 0) - hidden;
  const retained = retainedAudioInChapter(chapterIndex, currentChapter, hidden);
  const saved = savedAudioInChapter(chapterIndex, hidden, retained);
  updateSentenceAudioStates(chapterIndex, retained, hidden);
  skipBack.disabled = skipForward.disabled = total === 0;
  setPlayerVisible(total > 0);
  previousChapter.disabled = !book || chapterIndex <= 0;
  nextChapter.disabled = !book || chapterIndex + 1 >= book.chapters.length;
  chapterTimeline.hidden = total === 0;
  if (!total) {
    chapterSeekPreview.hidden = chapterHover.hidden = true;
    return;
  }
  const selected = Math.max(0, Math.min(currentSentence - hidden, total - 1));
  const passed = selected + Number(chapterCompleted);
  const shown = preview == null ? selected : Math.max(0, Math.min(preview, total - 1));
  const currentFailed = !chapterCompleted && unpronounceableFailure;
  const samePreloadPlan = !chapterCompleted && preloadChapter === chapterIndex && preloadStart === selected + hidden;
  const countWaitingCacheHits = !speaking && samePreloadPlan && preloadRemaining > 0;
  const queued = new Set(), partial = new Set(), aligned = new Set();
  let readyAhead = 0, sentWithoutRetainedAudio = 0;
  let unvisitedAvailable = 0, retainedBeforePlayhead = 0;
  for (const index of retained) {
    const source = index + hidden;
    if (countWaitingCacheHits && source !== preloadPreparing?.start &&
        preloadOrder(source, preloadStart, currentChapter.sentences.length) > preloadSettledThrough) {
      unvisitedAvailable++;
    }
    if (index < selected) retainedBeforePlayhead++;
    if (index <= selected) continue;
    readyAhead++;
    if (wordMode.checked && speech.hasPreparedAsr(voice.value, narrated(currentChapter.sentences[source]))) aligned.add(index);
  }
  for (const [key, segment] of queuedSegments) {
    const index = segment.start - hidden;
    if (segment.chapter !== chapterIndex || index <= selected || index >= total) continue;
    if (segment.ready) {
      queued.add(index);
      if (!retained.has(index)) readyAhead++;
    } else {
      partial.add(index);
      if (!retained.has(index)) sentWithoutRetainedAudio++;
    }
    if (queuedAligned.has(key)) aligned.add(index);
  }
  const preparing = preparingSegment?.chapter === chapterIndex && preparingSegment.start >= hidden ? preparingSegment.start - hidden : null;
  const preparingAhead = preparing !== null && preparing > selected && preparing < total && !retained.has(preparing) &&
    !queuedSegments.has(segmentKey(preparingSegment));
  // A retained sentence can be partially submitted. Count it only once
  // when subtracting work that already has audio or is being prepared.
  let savedOutsideQueue = 0, savedAhead = 0, savedBeforePlayhead = 0;
  for (const index of saved) {
    const source = index + hidden;
    if (countWaitingCacheHits && source !== preloadPreparing?.start &&
        preloadOrder(source, preloadStart, currentChapter.sentences.length) > preloadSettledThrough) {
      unvisitedAvailable++;
    }
    if (index < selected) savedBeforePlayhead++;
    if (queued.has(index) || partial.has(index)) continue;
    savedOutsideQueue++;
    if (index > selected && index !== preparing) savedAhead++;
  }
  const toPrepare = total - selected - 1 - readyAhead - sentWithoutRetainedAudio - Number(preparingAhead) - savedAhead;
  const stoppedPreparing = preloadPreparing?.chapter === chapterIndex && preloadPreparing.start >= hidden ? preloadPreparing.start - hidden : null;
  chapterTrack.max = String(total);
  // Native keyboard input retains its pending value until the change event.
  if (preview == null || timelinePointer) chapterTrack.value = String(selected + 1);
  const waitingRanges = !speaking && preloadRunning && preloadChapter === chapterIndex
    ? preloadWaiting.slice(preloadWaitingHead).map(([start, end]) => [start - hidden, end - hidden]) : [];
  const trackPreparing = speaking ? preparing : stoppedPreparing;
  const unavailable = preloadChapter === chapterIndex ? preloadFailed : null;
  const oversized = preloadChapter === chapterIndex ? preloadOversized : null;
  const { gradient, preparedEarlier: preparedTail } = summarizeChapterTrack(total, passed, queued, trackPreparing,
    retained, waitingRanges, aligned, preparedRanges, unavailable, oversized, partial, saved, currentFailed);
  const preparedPrefix = !speaking && !chapterCompleted ? preparedRanges.reduce((count, [start, end]) =>
    count + Math.max(0, Math.min(selected, end) - start), 0) : 0;
  const preparedEarlier = preparedTail + Math.max(0, preparedPrefix - retainedBeforePlayhead - savedBeforePlayhead);
  if (chapterTrack.style.getPropertyValue('--timeline-background') !== gradient) {
    chapterTrack.style.setProperty('--timeline-background', gradient);
    // Reuse the same run boundaries for the inset fill and its high-contrast edge.
    const fillGradient = gradient.replace(/var\(--timeline-(passed|pending|retained|queued|preparing|waiting)\)/g, 'var(--timeline-$1-fill)');
    chapterTrack.style.setProperty('--timeline-fill-background', fillGradient);
  }
  const markerPosition = chapterCompleted ? 100 : (selected + 0.5) / total * 100;
  chapterMarker.style.setProperty('--chapter-marker-position', `${markerPosition}%`);
  chapterMarker.classList.toggle('failed', currentFailed);
  chapterSeekMarker.hidden = preview == null;
  if (preview != null) chapterSeekMarker.style.setProperty('--chapter-seek-position', `${(shown + 0.5) / total * 100}%`);
  const percent = chapterPercent(passed, total);
  const generated = generatedByChapter.get(chapterIndex)?.size ?? 0;
  chapterPassed.textContent = `Passed: ${passed}/${total} (${percent}%)`;
  updateChapterTts(chapterIndex, total, hidden, retained, saved);
  chapterGenerated.textContent = `Prepared in this playback: ${generated}/${total}`;
  chapterRetained.textContent = `Retained audio: ${retained.size}/${total}`;
  chapterSaved.hidden = savedOutsideQueue === 0;
  if (savedOutsideQueue) {
    const label = `Saved audio: ${savedOutsideQueue}/${total}`;
    if (chapterSaved.textContent !== label) chapterSaved.textContent = label;
  }
  const alignedCount = alignedCoverage(chapterIndex, hidden);
  chapterAligned.hidden = alignedCount === 0;
  chapterAligned.textContent = alignedCount ? `STT: ${alignedCount}/${total} (${chapterPercent(alignedCount, total)}%)` : '';
  const progress = bookPercent(bookLayout, chapterIndex, currentSentence, chapterCompleted);
  bookPosition.textContent = progress == null ? 'Book: —' : `Book: ${progress.toFixed(1)}%`;
  updateTimeEstimates(preview == null ? null : shown);
  const selectedAudioNotPresenting = !speaking || (sentenceQueueKnown &&
    (paused || waitingForAudio || presentedSegment?.chapter !== chapterIndex || presentedSegment.start !== selected + hidden));
  const hovered = timelineHover && timelineHover.book === book && timelineHover.chapter === chapterIndex && timelinePreview == null
    ? timelineHover.index : null;
  const previewingSelected = (preview == null ? hovered : shown) === selected;
  const selectedQueueKey = speaking && selectedAudioNotPresenting && previewingSelected
    ? segmentKey({ chapter: chapterIndex, start: selected + hidden }) : null;
  const queuedSelection = selectedQueueKey === null ? null : queuedSegments.get(selectedQueueKey);
  const retainedState = index => wordMode.checked && speech.hasPreparedAsr(voice.value, narrated(currentChapter.sentences[index + hidden]))
    ? 'Aligned' : 'Retained';
  const seekStateAt = index => {
    if (index === selected && currentFailed) return 'Could not speak';
    if (!chapterCompleted && index === selected && selectedAudioNotPresenting) {
      // The queue counters and painted tail deliberately exclude the playhead.
      // Read its own handoff for previews during preparation and pause.
      if (queuedSelection) {
        if (!queuedSelection.ready) return 'Partly sent';
        return queuedAligned.has(selectedQueueKey) || (retained.has(index) && retainedState(index) === 'Aligned')
          ? 'Aligned' : 'Queued';
      }
      const state = chapterAudioStateAt(index, queued, trackPreparing, retained, waitingRanges, aligned, preparedRanges, unavailable, oversized, partial, saved);
      return state === 'Retained' ? retainedState(index) : state;
    }
    if (index < passed) {
      if (retained.has(index)) return retainedState(index);
      if (saved.has(index)) return 'Saved audio';
    }
    return chapterStateAt(index, passed, queued, trackPreparing, retained, waitingRanges, aligned, preparedRanges, unavailable, oversized, partial, saved);
  };
  const seekLabelAt = (index, state) => {
    if (state === 'Saved audio' && wordMode.checked) {
      const start = index + hidden;
      const key = preparedKey(voice.value, narrated(currentChapter.sentences[start]), true, speech.generationSpeed(voice.value));
      const entry = savedByChapter.get(chapterIndex)?.get(key);
      if (entry?.asr && entry.starts.has(start)) return 'Saved audio, ASR Ready';
    }
    return chapterStateLabel(state, queued.has(index) || (index === selected && queuedSelection?.ready));
  };
  const state = preview == null ? '' : seekStateAt(shown);
  const previewLabel = preview == null ? '' : seekLabelAt(shown, state);
  chapterPosition.textContent = `Sentence ${selected + 1}/${total} · ${percent}%`;
  chapterPreviewPosition.textContent = preview == null ? '' : `Seek to sentence ${shown + 1}/${total}`;
  chapterPreviewState.textContent = previewLabel;
  if (preview != null) chapterPreviewState.style.setProperty('--state-dot', chapterStateColor(state));
  chapterSeekPreview.hidden = preview == null;
  const readyFromHere = readyAhead + Number(!chapterCompleted && retained.has(selected));
  const waiting = samePreloadPlan ? Math.max(0, preloadRemaining - Number(stoppedPreparing != null) - unvisitedAvailable) : 0;
  const failed = samePreloadPlan ? preloadFailed.size : 0;
  retryPreparation.hidden = speaking || preloadRunning || !samePreloadPlan || (!failed && !preloadError);
  const livePreparedEarlier = speaking && sentenceQueueKnown && preparedEarlier > 0;
  chapterPreparedEarlier.hidden = !livePreparedEarlier;
  if (livePreparedEarlier) {
    const label = `Prepared earlier: ${preparedEarlier}`;
    if (chapterPreparedEarlier.textContent !== label) chapterPreparedEarlier.textContent = label;
  }
  const oversizedCount = samePreloadPlan ? preloadOversized.size : 0;
  const savedLabel = savedOutsideQueue ? ` · ${savedOutsideQueue} saved` : '';
  let queueSummary = !speaking ? `${readyFromHere} ready${savedLabel}${preparedEarlier ? ` · ${preparedEarlier} prepared earlier` : ''}${failed ? ` · ${failed} could not prepare` : ''}${oversizedCount ? ` · ${oversizedCount} too large to cache` : ''}${stoppedPreparing != null ? ` · preparing ${stoppedPreparing + 1}` : ''}${waiting ? ` · ${waiting} ${preloadRunning ? 'waiting' : 'not prepared'}` : ''}${samePreloadPlan && preloadMessage ? ` · ${preloadMessage}` : ''}` : sentenceQueueKnown
    ? `${queued.size} queued · ${readyAhead} ready ahead${savedLabel}${partial.size ? ` · ${partial.size} sent ahead` : ''}${toPrepare > 0 ? ` · ${toPrepare} to prepare` : ''}${preparing != null ? ` · preparing ${preparing + 1}` : ''}`
    : 'Chapter audio streaming · sentence queue unavailable';
  if (speaking && chapterCompleted) queueSummary = `Chapter complete · ${queueSummary}`;
  if (chapterQueue.textContent !== queueSummary) {
    const metrics = queueSummary.split(' · ');
    chapterQueue.replaceChildren(...metrics.map((metric, index) => {
      const label = document.createElement('span');
      label.textContent = index === metrics.length - 1 ? metric : `${metric} · `;
      return label;
    }));
  }
  const waitLabel = waitingForAudio
    ? chapterCompleted && preparingSegment.chapter > chapterIndex
      ? `Preparing chapter ${preparingSegment.chapter + 1}` : 'Waiting for audio'
    : '';
  if (playbackWait.textContent !== waitLabel) {
    if (waitLabel && activeSpokenWord) clearActiveWord();
    playbackWait.textContent = waitLabel;
    if (status.textContent === 'Speaking…' || status.textContent === STARTING_PLAYBACK ||
        (!waitLabel && speaking && !paused && !status.textContent)) {
      showPlaybackStatus('Speaking…');
    }
  }
  const currentSummary = `${chapterPosition.textContent}. ${queueSummary}. ${chapterTts.textContent}${alignedCount ? `. ${chapterAligned.textContent}` : ''}${currentFailed ? `. Sentence ${selected + 1} could not be spoken` : ''}${livePreparedEarlier ? `. ${preparedEarlier} prepared earlier` : ''}${waitLabel ? `. ${waitLabel}` : ''}${!speaking && !voiceLoading.hidden ? `. ${voiceLoadingLabel.textContent}` : ''}`;
  const description = preview == null ? currentSummary
    : `${chapterPreviewPosition.textContent} · ${previewLabel}. ${chapterPreviewEta.textContent}.${chapterEta.hidden ? '' : ` Current ${chapterEta.textContent}.`} ${currentSummary}`;
  if (chapterTrack.getAttribute('aria-valuetext') !== description) chapterTrack.setAttribute('aria-valuetext', description);
  chapterHover.hidden = hovered == null || hovered < 0 || hovered >= total;
  if (!chapterHover.hidden) {
    const hoverState = hovered < passed ? 'Passed' : seekStateAt(hovered);
    const label = `${seekLabelAt(hovered, hoverState)} · ${hovered + 1}/${total}`;
    if (chapterHover.textContent !== label) chapterHover.textContent = label;
    chapterHover.style.setProperty('--state-dot', chapterStateColor(hoverState));
    if (!sidePlayer.matches) {
      const track = chapterTrack.getBoundingClientRect();
      chapterHover.style.setProperty('--hover-max-width', `${track.width}px`);
      const half = chapterHover.getBoundingClientRect().width / 2;
      const center = track.left + track.width * (hovered + 0.5) / total;
      const left = Math.max(track.left, Math.min(center - half, track.right - 2 * half));
      chapterHover.style.setProperty('--hover-left', `${left}px`);
    }
  }
  if (advancedDuringWait) revealNarration(false, true);
}

function commitTimelineSeek(target) {
  const index = Number(chapter.value);
  const ch = book?.chapters[index];
  const source = target + (ch ? Number(startsWithDuplicateTitle(ch)) : 0);
  if (!ch?.sentences[source]) { cancelTimelineInteraction(); return; }
  showChapter(index, false, source);
  sentenceElement(source, true)?.scrollIntoView({ block: 'center' });
  play.click();
}
function skipSentences(offset) {
  const ch = book?.chapters[Number(chapter.value)];
  const hidden = ch ? Number(startsWithDuplicateTitle(ch)) : 0;
  const total = (ch?.sentences.length ?? 0) - hidden;
  if (!total) return;
  commitTimelineSeek(Math.max(0, Math.min(currentSentence - hidden + offset, total - 1)));
}
function stepSentence(direction) {
  if (!book) return;
  let index = Number(chapter.value);
  let ch = book.chapters[index];
  if (!ch) return;
  let target = currentSentence + direction;
  if (target < Number(startsWithDuplicateTitle(ch)) || target >= ch.sentences.length) {
    do { index += direction; ch = book.chapters[index]; }
    while (ch && ch.sentences.length <= Number(startsWithDuplicateTitle(ch)));
    if (!ch) return;
    target = direction > 0 ? Number(startsWithDuplicateTitle(ch)) : ch.sentences.length - 1;
  }
  // A paused or stopped reader moves its selection without starting sound.
  // Crossing an armed chapter boundary expires the timer and stays stopped.
  const resume = speaking && !paused && !(sleepTimer.mode === 'chapter' && sleepTimer.chapter !== index);
  chapter.value = String(index);
  showChapter(index, false, target);
  sentenceElement(target, true)?.scrollIntoView({ block: 'center' });
  if (resume) play.click();
}
skipBack.addEventListener('click', () => skipSentences(-4));
skipForward.addEventListener('click', () => skipSentences(4));
document.addEventListener('keydown', event => {
  if (!book || readerView.hidden || !searchPanel.hidden || readerOptions.open || playbackSpeedMenu.matches(':popover-open') ||
      event.defaultPrevented || event.repeat || event.isComposing || event.altKey || event.ctrlKey || event.metaKey) return;
  const target = event.target instanceof Element ? event.target : null;
  if (target?.closest('input:not([type=range]), textarea, select, [contenteditable]:not([contenteditable="false"])')) return;
  if (event.key.toLowerCase() === 'm') {
    event.preventDefault();
    document.querySelector('#mute').click();
    return;
  }
  if (event.key.toLowerCase() === 't') {
    event.preventDefault();
    const themes = ['sepia', 'light', 'dark'];
    theme.value = themes[(themes.indexOf(theme.value) + 1) % themes.length];
    theme.dispatchEvent(new Event('change', { bubbles: true }));
    return;
  }
  if (event.shiftKey) return;
  if (event.key === '[' || event.key === ']') {
    event.preventDefault();
    const index = speedChoices.findIndex(choice => Number(choice.value) === speech.rate);
    const choice = speedChoices[index + (event.key === '[' ? 1 : -1)];
    if (choice) setPlaybackRate(Number(choice.value));
    return;
  }
  if (target?.closest('input, button, summary, a[href], #chapter-details-body, #chapter-stats, [role="button"], [role="slider"]')) return;
  if (event.key === ' ' && !play.disabled) {
    event.preventDefault();
    play.click();
    return;
  }
  if (event.key === 'ArrowUp' || event.key === 'ArrowDown') {
    if (!book?.chapters[Number(chapter.value)]?.sentences.length) return;
    event.preventDefault();
    stepSentence(event.key === 'ArrowUp' ? -1 : 1);
    return;
  }
  if (event.key === 'ArrowLeft' || event.key === 'ArrowRight') {
    if (!book?.chapters[Number(chapter.value)]?.sentences.length) return;
    event.preventDefault();
    skipSentences(event.key === 'ArrowLeft' ? -4 : 4);
  }
});
chapterTrack.addEventListener('input', () => {
  if (!timelinePointer) timelinePreview = Number(chapterTrack.value) - 1;
  updateTimeline();
});
chapterTrack.addEventListener('change', () => {
  if (!timelinePointer) commitTimelineSeek(Number(chapterTrack.value) - 1);
});
function clearTimelineInteraction() {
  const pointer = timelinePointer;
  const changed = timelinePreview != null || timelineHover != null;
  timelinePointer = null;
  timelinePreview = null;
  timelineHover = null;
  if (pointer) {
    playerFooter.style.removeProperty('--held-player-height');
    playerFooter.style.removeProperty('--held-activity-height');
    delete playerFooter.dataset.seekHeld;
    if (chapterTrack.hasPointerCapture(pointer.id)) chapterTrack.releasePointerCapture(pointer.id);
  }
  return changed;
}
function cancelTimelineInteraction() {
  if (clearTimelineInteraction()) updateTimeline();
}
function pointerSentence(event) {
  const rect = chapterTrack.getBoundingClientRect();
  const total = Number(chapterTrack.max);
  if (!rect.width || !Number.isSafeInteger(total) || total <= 0) return null;
  const fraction = Math.max(0, Math.min(1, (event.clientX - rect.left) / rect.width));
  return Math.min(total - 1, Math.floor(fraction * total));
}
function previewPointer(event) {
  const index = pointerSentence(event);
  if (index == null || timelinePreview === index) return;
  timelinePreview = index;
  updateTimeline();
}
chapterTrack.addEventListener('pointerdown', event => {
  if (timelinePointer != null || event.button !== 0) return;
  event.preventDefault();
  timelineHover = null;
  timelinePointer = { id: event.pointerId, book, chapter: Number(chapter.value) };
  const playerHeight = playerShell.getBoundingClientRect().height;
  const activityHeight = chapterActivity.hidden ? null : chapterActivity.getBoundingClientRect().height;
  playerFooter.style.setProperty('--held-player-height', `${playerHeight}px`);
  if (activityHeight !== null) playerFooter.style.setProperty('--held-activity-height', `${activityHeight}px`);
  playerFooter.dataset.seekHeld = '';
  chapterTrack.focus();
  chapterTrack.setPointerCapture(event.pointerId);
  previewPointer(event);
});
chapterTrack.addEventListener('pointermove', event => {
  if (timelinePointer?.id === event.pointerId && timelinePointer.book === book
      && timelinePointer.chapter === Number(chapter.value)) previewPointer(event);
  else if (!timelinePointer && (event.pointerType === 'mouse' || (event.pointerType === 'pen' && !event.buttons))) {
    const index = pointerSentence(event);
    if (index != null && (!timelineHover || timelineHover.book !== book || timelineHover.chapter !== Number(chapter.value) || timelineHover.index !== index)) {
      timelineHover = { book, chapter: Number(chapter.value), index };
      updateTimeline();
    }
  }
});
function clearTimelineHover() {
  if (timelineHover != null) { timelineHover = null; updateTimeline(); }
}
chapterTrack.addEventListener('pointerleave', clearTimelineHover);
chapterTrack.addEventListener('pointerup', event => {
  if (timelinePointer?.id !== event.pointerId) return;
  const current = timelinePointer.book === book && timelinePointer.chapter === Number(chapter.value);
  const target = current ? pointerSentence(event) : null;
  if (target == null) cancelTimelineInteraction();
  else commitTimelineSeek(target);
});
for (const kind of ['pointercancel', 'lostpointercapture']) {
  chapterTrack.addEventListener(kind, event => {
    if (timelinePointer?.id === event.pointerId) cancelTimelineInteraction();
  });
}
window.addEventListener('blur', cancelTimelineInteraction);
window.addEventListener('resize', () => {
  if (timelinePointer) cancelTimelineInteraction();
  else clearTimelineHover();
});
const sleepTimer = new SleepTimer();
sleepTimer.set('off', 0, null);
function setting(key) { try { return localStorage.getItem(key); } catch { return null; } }
function saveSetting(key, value) { try { localStorage.setItem(key, value); } catch {} }
backgroundPlayback.checked = setting('narrator-web-background-playback') === 'on';
configureMediaSession(false);
backgroundPlayback.addEventListener('change', () => {
  saveSetting('narrator-web-background-playback', backgroundPlayback.checked ? 'on' : 'off');
  resumeOnVisible = false;
  configureMediaSession(backgroundPlayback.checked && !readerView.hidden);
  if (!backgroundPlayback.checked && document.hidden && speaking && !paused) {
    resumeOnVisible = true;
    void setPlaybackPaused(true, 'Paused while the tab is hidden.', true, true);
  }
});
document.addEventListener('visibilitychange', () => {
  if (document.hidden) cancelTimelineInteraction();
  else checkSavedAudio();
  if (backgroundPlayback.checked) { resumeOnVisible = false; return; }
  if (document.hidden) {
    if (speaking && !paused) {
      resumeOnVisible = true;
      void setPlaybackPaused(true, 'Paused while the tab is hidden.', true, true);
    }
  } else if (resumeOnVisible) {
    resumeOnVisible = false;
    if (speaking && paused) void setPlaybackPaused(false, 'Speaking…', true, true);
  }
});
autoScroll.checked = setting('narrator-web-auto-scroll') !== 'off';
let followPosition = setting('narrator-web-follow-position') === 'top' ? 'top' : 'center';
followPositionRow.querySelector(`input[value="${followPosition}"]`).checked = true;
followPositionRow.hidden = !autoScroll.checked;
let followSuspended = false;
let skipSentenceFollow = false;
let followResumeTimer;
function suspendFollow(event) {
  if (!speaking || paused || !autoScroll.checked) return;
  if (event.target instanceof Element && event.target.closest('.reader-header, .player, .toolbar, .results')) return;
  clearTimeout(followResumeTimer);
  followSuspended = true;
}
// Observe explicit reading gestures rather than scroll events generated by our
// own reveal or by navigation. The preference remains enabled; the next
// sentence is left alone and following resumes on the sentence after it.
document.addEventListener('wheel', suspendFollow, { passive: true });
document.addEventListener('touchmove', suspendFollow, { passive: true });
document.addEventListener('keydown', event => {
  if (['PageUp', 'PageDown', 'Home', 'End'].includes(event.key)
      && !(event.target instanceof Element && event.target.closest('input, select, textarea, button, [contenteditable]'))) suspendFollow(event);
});
autoScroll.addEventListener('change', () => {
  saveSetting('narrator-web-auto-scroll', autoScroll.checked ? 'on' : 'off');
  followPositionRow.hidden = !autoScroll.checked;
  clearTimeout(followResumeTimer);
  followSuspended = skipSentenceFollow = false;
  if (autoScroll.checked && speaking && !paused) revealNarration(false, true);
});
followPositionRow.addEventListener('change', event => {
  if (!event.target.checked) return;
  followPosition = event.target.value;
  saveSetting('narrator-web-follow-position', followPosition);
  clearTimeout(followResumeTimer);
  followSuspended = skipSentenceFollow = false;
  if (autoScroll.checked && speaking && !paused) revealNarration(false, true);
});
// Keep the current word or sentence between the fixed header and player.
// Word bounds also handle sentences taller than the available reading area.
function revealNarration(preferWord = true, positionSentence = false) {
  if (!autoScroll.checked || followSuspended || skipSentenceFollow || paused) return;
  const sentence = sentenceElement(currentSentence, true);
  const highlighted = preferWord ? globalThis.CSS?.highlights?.get('narrator-spoken-word') : null;
  const range = highlighted ? [...highlighted][0] : null;
  const target = range ?? sentence;
  if (!target) return;
  const rect = target.getBoundingClientRect();
  const height = window.innerHeight;
  if (!height || !rect.height) return;
  const top = Math.max(0, document.querySelector('.reader-header').getBoundingClientRect().bottom);
  const bottom = readingBottom(height);
  const available = bottom - top;
  if (available <= 0) return;
  const delta = positionSentence
    ? rect.top - (top + (followPosition === 'center' && rect.height < available ? (available - rect.height) / 2 : 0))
    : rect.top < top ? rect.top - top : rect.bottom > bottom ?
      (rect.height > available ? rect.top - top : rect.bottom - bottom) : 0;
  if (delta) window.scrollBy({ top: delta, behavior: 'auto' });
}
let textSize = Math.min(32, Math.max(14, Number(setting('narrator-web-text-size')) || 20));
theme.value = ['dark', 'light', 'sepia'].includes(setting('narrator-web-theme')) ? setting('narrator-web-theme') : 'dark';
function applyAppearance() {
  document.documentElement.dataset.theme = theme.value;
  document.documentElement.style.setProperty('--reader-size', `${textSize}px`);
  chapterWindow?.resize();
}
applyAppearance();
theme.addEventListener('change', () => { saveSetting('narrator-web-theme', theme.value); applyAppearance(); });
for (const [selector, delta] of [['#smaller', -1], ['#larger', 1]]) {
  document.querySelector(selector).addEventListener('click', () => {
    textSize = Math.min(32, Math.max(14, textSize + delta));
    saveSetting('narrator-web-text-size', String(textSize));
    applyAppearance();
  });
}
function showPlaybackStatus(message) {
  const shownWithProgress = !voiceLoading.hidden && message === voiceLoadingLabel.textContent;
  const waitingInstead = message === 'Speaking…' && playbackWait.textContent;
  const starting = message === 'Speaking…' && speaking && !presentedSegment;
  status.textContent = shownWithProgress || waitingInstead ? '' : starting ? STARTING_PLAYBACK : message;
}

const speech = new SpeechPlayer(message => {
  // Loading and context-state callbacks can arrive after a newer button or
  // sleep-timer action. Keep the requested pause state visible in that case.
  if (speaking && paused && (message === 'Speaking…' || message === 'Paused.' || message.startsWith('Loading '))) return;
  if (speaking && !paused && message === 'Paused.') return;
  showPlaybackStatus(message === 'Playback failed: no pronounceable text' && unpronounceableFailure
    ? 'A sentence could not be spoken.' : message);
  if (message === 'Playback finished.' || message.startsWith('Playback failed:')) {
    accountSleepBeforeStop();
    const total = book?.chapters[Number(chapter.value)]?.sentences.length ?? 0;
    if (message === 'Playback finished.' && sentenceQueueKnown && total > 0 && currentSentence === total - 1) {
      chapterCompleted = true;
      completedChapterSeconds = observedChapterSeconds(Number(chapter.value));
      persistPosition(Number(chapter.value), currentSentence, true);
    }
    clearTimelineAudio();
    displayedAlignmentWarning = null;
    playbackUiRevision++;
    speaking = false;
    paused = false;
    setPlayLabel('Play');
    stop.disabled = true;
    updateWordMode();
    clearActiveWord();
    updateTimeline();
  }
}, {}, { bookId: () => currentId, read: readPreparedSpeechEntry, save: savePreparedSpeech, observe: noteSaved });
for (const model of ['sky', 'leokani', 'paradee']) {
  speech.setGenerationSpeed(Number(setting(`narrator-web-${model}-generation-rate`)), model);
}
generationRate.value = String(speech.generationSpeed(voice.value));
if (!savedVoice) {
  fetch('./vendor/paradee-8m-v1.3/config.json').then(async response => {
    if (!response.ok || typeof DecompressionStream !== 'function') return;
    const config = await response.json();
    if (config.model_type === 'paradee' && config.version === '1.3' &&
        !setting('narrator-web-voice') && !book && !opening && !speaking) {
      voice.value = 'paradee';
      generationRate.value = String(speech.generationSpeed('paradee'));
      updateWordMode();
    }
  }).catch(() => { /* Deployments can omit the optional local voice. */ });
}
generationRate.addEventListener('change', () => {
  const model = voice.value;
  const current = speech.generationSpeed(model);
  const next = Number(generationRate.value);
  if (next === current) return;
  if (!supportsGenerationSpeed(model) || !GENERATION_SPEED_PRESETS.includes(next)) {
    generationRate.value = String(current);
    return;
  }
  const wasSpeaking = speaking;
  if (wasSpeaking) stopSpeech();
  speech.setGenerationSpeed(next, model);
  retainedByChapter.clear();
  savedByChapter.clear();
  preparedRanges.length = 0;
  ttsPlayed.clear();
  clearPreparation();
  generatedByChapter.clear();
  alignedByChapter.clear();
  generatedDurations.length = 0;
  oversizedDurations.clear();
  saveSetting(`narrator-web-${model}-generation-rate`, String(next));
  if (book) status.textContent = wasSpeaking ? 'TTS speed changed. Press Play to continue.' : 'TTS speed changed. Preparing speech again.';
  updateTimeline();
  startChapterPreparation();
});

const volume = document.querySelector('#volume');
const volumeValue = document.querySelector('#volume-value');
const mute = document.querySelector('#mute');
const storedVolume = setting('narrator-web-volume');
const storedAudible = Number(setting('narrator-web-last-volume'));
let lastAudible = Number.isFinite(storedAudible) && storedAudible > 0 && storedAudible <= 100 ? storedAudible : 100;
let currentVolume = storedVolume !== null && Number.isFinite(Number(storedVolume))
  ? Math.max(0, Math.min(100, Number(storedVolume))) : 100;
function applyVolume(value) {
  currentVolume = Math.max(0, Math.min(100, value));
  if (currentVolume > 0) { lastAudible = currentVolume; saveSetting('narrator-web-last-volume', String(lastAudible)); }
  saveSetting('narrator-web-volume', String(currentVolume));
  volume.value = String(currentVolume);
  volumeValue.value = `${currentVolume}%`;
  mute.textContent = currentVolume === 0 ? 'Unmute' : 'Mute';
  mute.setAttribute('aria-label', currentVolume === 0 ? 'Unmute' : 'Mute');
  speech.setVolume(currentVolume / 100);
}
applyVolume(currentVolume);
volume.addEventListener('input', () => applyVolume(Number(volume.value)));
mute.addEventListener('click', () => applyVolume(currentVolume === 0 ? lastAudible : 0));
const storedRate = setting('narrator-web-playback-rate');
if (speedChoices.some(choice => choice.value === storedRate)) speech.setRate(Number(storedRate));
function renderPlaybackRate() {
  for (const choice of [...speedChoices, ...speedPresets]) {
    const selected = Number(choice.value) === speech.rate;
    choice.setAttribute('aria-pressed', String(selected));
    if (choice.parentElement === playbackSpeedMenu) choice.toggleAttribute('autofocus', selected);
  }
  playbackRate.textContent = `${speech.rate}×`;
  playbackRate.setAttribute('aria-label', `Playback speed, ${speech.rate}×`);
}
function setPlaybackRate(rate) {
  if (rate === speech.rate || !speech.setRate(rate)) return;
  saveSetting('narrator-web-playback-rate', String(rate));
  renderPlaybackRate();
  updateTimeline();
}
renderPlaybackRate();
playbackSpeedMenu.addEventListener('beforetoggle', event => {
  const opening = event.newState === 'open';
  playbackRate.setAttribute('aria-expanded', String(opening));
  if (opening) {
    cancelTimelineInteraction();
    readerOptions.open = false;
    closeSearch(false);
    sizePlaybackOverlays();
  }
});
playbackRate.addEventListener('keydown', event => {
  if (!['ArrowDown', 'ArrowUp'].includes(event.key) || event.altKey || event.ctrlKey || event.metaKey || event.shiftKey) return;
  event.preventDefault();
  playbackSpeedMenu.showPopover();
});
playbackSpeedMenu.addEventListener('keydown', event => {
  if (event.altKey || event.ctrlKey || event.metaKey || event.shiftKey) return;
  if (event.key === 'Escape') {
    event.preventDefault();
    event.stopPropagation();
    playbackSpeedMenu.hidePopover();
    playbackRate.focus({ preventScroll: true });
    return;
  }
  const index = speedChoices.indexOf(document.activeElement);
  let target;
  switch (event.key) {
    case 'ArrowDown': target = Math.min(index + 1, speedChoices.length - 1); break;
    case 'ArrowUp': target = Math.max(index - 1, 0); break;
    case 'Home': target = 0; break;
    case 'End': target = speedChoices.length - 1; break;
    default: return;
  }
  event.preventDefault();
  speedChoices[target].focus();
});
for (const choice of speedChoices) {
  choice.addEventListener('click', () => {
    setPlaybackRate(Number(choice.value));
    playbackSpeedMenu.hidePopover();
    playbackRate.focus({ preventScroll: true });
  });
}
for (const preset of speedPresets) {
  preset.addEventListener('click', () => setPlaybackRate(Number(preset.value)));
}

// Preserve the final rendered interval before a seek, stop, or completed
// session destroys its audio clock. Chapter deadlines use their own gate.
function accountSleepBeforeStop() {
  if (sleepTimer.mode === 'off' || sleepTimer.mode === 'chapter') return;
  if (sleepTimer.tick(speech.playedSeconds(), speaking && speech.isRunning(), Number(chapter.value))) {
    showSleepOff();
  } else updateSleepCountdown();
  sleepTimer.lastClock = null;
}

function setPlayLabel(label) {
  playText.textContent = label;
  play.title = label;
  play.setAttribute('aria-label', label);
  updatePlayLoading();
}

function stopSpeech() {
  clearPlaybackRecovery();
  clearTimeout(followResumeTimer);
  followSuspended = skipSentenceFollow = false;
  resumeOnVisible = false;
  playbackUiRevision++;
  accountSleepBeforeStop();
  speech.cancelPreloading();
  preloadRevision++;
  preloadPreparing = null;
  preloadRunning = false;
  preloadMessage = '';
  speech.stop();
  clearTimelineAudio();
  displayedAlignmentWarning = null;
  speaking = false;
  paused = false;
  setPlayLabel('Play');
  stop.disabled = true;
  updateWordMode();
  clearActiveWord();
  updateTimeline();
}
function finishChapterSleep(checkpoint, error) {
  if (sleepTimer.mode !== 'chapter') return;
  const target = sleepTimer.chapter;
  const last = (book?.chapters[target]?.sentences.length ?? 0) - 1;
  const finished = !error && playedByChapter.get(target)?.has(last);
  const elapsed = finished ? observedChapterSeconds(target) : null;
  sleepTimer.set('off', Number(chapter.value), null);
  showSleepOff();
  stopSpeech();
  if (finished) {
    chapter.value = String(target);
    const completedChapterMs = elapsed === null ? undefined : Math.floor(elapsed * 1000);
    showChapter(target, true, last, { chapter: target, sentence: last, finished: true, completedChapterMs });
    persistPosition(target, last, true);
  } else if (checkpoint && !error) {
    chapter.value = String(checkpoint.chapter);
    showChapter(checkpoint.chapter, true, checkpoint.start);
  }
  status.textContent = error ? 'Chapter timer could not be applied; playback stopped.' : 'Sleep timer finished.';
}
function armChapterSleep() {
  if (speech.armChapterSleep(sleepTimer.chapter, finishChapterSleep)) return true;
  if (speaking) finishChapterSleep(null, new Error('Audio cutoff unavailable'));
  return false;
}
async function setPlaybackPaused(value, message, preserveWarning = false, visibilityChange = false) {
  if (!visibilityChange) resumeOnVisible = false;
  const revision = ++playbackUiRevision;
  paused = value;
  clearTimeout(followResumeTimer);
  if (!value && followSuspended) {
    followResumeTimer = setTimeout(() => {
      if (speaking && !paused && followSuspended && autoScroll.checked && revision === playbackUiRevision) {
        followSuspended = false;
        skipSentenceFollow = true;
      }
    }, 2000);
  }
  setPlayLabel(value ? 'Resume' : 'Pause');
  updateMediaSession();
  updateTimeline();
  // Pausing does not make the current sentence's missing alignment valid.
  // Keep its warning visible until a later aligned sentence or an explicit
  // stop replaces it; the transport button still conveys the pause state.
  showPlaybackStatus(preserveWarning && displayedAlignmentWarning ? displayedAlignmentWarning : message);
  try {
    const applied = await (value ? speech.pause() : speech.resume());
    if (!applied && revision === playbackUiRevision && speaking) {
      stopSpeech();
      status.textContent = 'Audio control could not be applied.';
    }
  } catch (error) {
    if (revision !== playbackUiRevision || !speaking) return;
    stopSpeech();
    status.textContent = `Audio control failed: ${error.message}`;
  }
}
async function playBook(output = null) {
  if (readerView.hidden) return;
  resumeOnVisible = false;
  if (speaking) {
    void setPlaybackPaused(!paused, paused ? 'Speaking…' : 'Paused.', true);
    return;
  }
  if (opening || !book) return;
  discardPendingNarration();
  clearPlaybackRecovery();
  const playbackBook = book;
  const playbackBookId = currentId;
  const selectedVoice = voice.value;
  const aligned = wordMode.checked && !wordMode.disabled;
  document.documentElement.dataset.wordTiming = aligned && selectedVoice !== 'leokani' ? 'asr' : 'model';
  const currentChapter = Number(chapter.value);
  let segments = narrationSentenceIterator(book, currentChapter, currentSentence + Number(chapterCompleted));
  let first = segments.next();
  if (first.done && chapterCompleted) {
    // Play can still replay the last sentence of a completed book.
    segments = narrationSentenceIterator(book, currentChapter, currentSentence);
    first = segments.next();
  }
  if (first.done) {
    if (output) void output.context.close().catch(() => {});
    return;
  }
  function* pendingSegments() { yield first.value; yield* segments; }
  speech.cancelPreloading();
  preloadRevision++;
  preloadPreparing = null;
  preloadRunning = false;
  preloadMessage = '';
  preloadError = false;
  speaking = true;
  if (!chapterCompleted || first.value.chapter === currentChapter) {
    chapterCompleted = false;
    completedChapterSeconds = null;
  } else if (sleepTimer.navigate(first.value.chapter)) {
    showSleepOff();
  }
  clearTimelineAudio();
  generatedByChapter.clear();
  content.querySelectorAll('.audio-played').forEach(element => element.classList.remove('audio-played'));
  playedByChapter.clear();
  generatedDurations.length = 0;
  sentenceQueueKnown = true;
  playbackUiRevision++;
  paused = false;
  setPlayLabel('Pause');
  stop.disabled = false;
  wordMode.disabled = true;
  displayedAlignmentWarning = null;
  updateTimeline();
  const alignment = aligned ? {
    createAligner: () => createAlignmentClient(selectedVoice),
    onWarning: message => {
      displayedAlignmentWarning = message;
      status.textContent = message;
    },
    onWarningClear: () => {
      if (displayedAlignmentWarning && status.textContent === displayedAlignmentWarning) {
        showPlaybackStatus(paused ? 'Paused.' : 'Speaking…');
      }
      displayedAlignmentWarning = null;
    },
    onWord: (segment, range) => {
      if (!speaking || !isVisibleSegment(segment, Number(chapter.value), currentSentence)) return;
      if (range) {
        activeSpokenWord = { segment, range, node: undefined };
        if (paintActiveWord()) revealNarration();
      } else clearActiveWord();
    },
  } : null;
  const playback = speech.play(pendingSegments(), (_index, segment, sourceStart) => {
    const nextChapter = segment.chapter;
    if (chapterPlaybackClock?.chapter !== nextChapter) {
      const data = book.chapters[nextChapter];
      const hidden = Number(startsWithDuplicateTitle(data));
      const passed = segment.start - hidden;
      const known = knownChapterDurations(nextChapter, data, hidden);
      const prefix = estimateChapterDetails(bookLayout.chapters[nextChapter], passed, generatedDurations, speech.rate, 0, known)?.elapsed ?? 0;
      chapterPlaybackClock = { chapter: nextChapter, prefix, elapsed: 0 };
    }
    const nextSentence = !presentedSegment || presentedSegment.chapter !== nextChapter || presentedSegment.start !== segment.start;
    if (nextSentence) {
      for (const index of playbackDurations.keys()) {
        if (index < nextChapter) playbackDurations.delete(index);
      }
      const durations = playbackDurations.get(nextChapter);
      if (durations) {
        for (const start of durations.keys()) if (start < segment.start) durations.delete(start);
        if (!durations.size) playbackDurations.delete(nextChapter);
      }
      skipSentenceFollow = followSuspended;
      followSuspended = false;
      presentedSourceStart = sourceStart;
    }
    presentedSegment = segment;
    if (!paused && status.textContent === STARTING_PLAYBACK) showPlaybackStatus('Speaking…');
    for (const [key, queued] of queuedSegments) {
      if (queued.chapter < nextChapter || (queued.chapter === nextChapter && queued.start <= segment.start)) {
        queuedSegments.delete(key);
        queuedAligned.delete(key);
      }
    }
    if (Number(chapter.value) !== nextChapter || currentSentence !== segment.start) {
      clearActiveWord();
      const changedChapter = Number(chapter.value) !== nextChapter;
      if (changedChapter) {
        chapter.value = String(nextChapter);
        showChapter(nextChapter, true, segment.start);
      } else {
        selectPlaybackSentence(nextChapter, segment.start);
      }
      if (changedChapter) void tickSleep();
    }
    updateTimeline();
    revealNarration(false, nextSentence);
  }, alignment, selectedVoice, {
    onVoiceProgress: updateVoiceLoading,
    onPreparing: segment => {
      if (!speaking || !sentenceQueueKnown || !Number.isInteger(segment?.chapter) || !Number.isInteger(segment?.start)) return;
      queuedAligned.delete(segmentKey(segment));
      preparingSegment = segment;
      preparingSourceSeconds = 0;
      updateTimeline();
    },
    onBuffered: sourceSeconds => {
      if (!preparingSegment) return;
      preparingSourceSeconds = sourceSeconds;
      bufferedDurationChanged = true;
    },
    onQueued: segment => {
      if (!speaking || !sentenceQueueKnown || !Number.isInteger(segment?.chapter) || !Number.isInteger(segment?.start)) return;
      queuedSegments.set(segmentKey(segment), { ...segment, ready: false });
      updateTimeline();
    },
    onPrepared: (segment, info) => {
      if (!speaking || !book?.chapters[segment?.chapter]?.sentences[segment?.start]) return;
      const key = segmentKey(segment);
      const queued = queuedSegments.get(key);
      if (queued) queued.ready = true;
      if (info?.asrAligned && queued) queuedAligned.add(key);
      else queuedAligned.delete(key);
      if (!generatedByChapter.has(segment.chapter)) generatedByChapter.set(segment.chapter, new Set());
      const generated = generatedByChapter.get(segment.chapter);
      const known = oversizedDurations.get(segment.chapter);
      const visible = segment.start - Number(startsWithDuplicateTitle(book.chapters[segment.chapter]));
      const seconds = info?.durationSeconds;
      if (Number.isFinite(seconds) && seconds > 0) {
        if (!playbackDurations.has(segment.chapter)) playbackDurations.set(segment.chapter, new Map());
        playbackDurations.get(segment.chapter).set(segment.start, { seconds });
        if (known?.has(visible)) known.set(visible, { seconds });
        else if (!generated.has(segment.start)) rememberDuration(generatedDurations, seconds);
      }
      generated.add(segment.start);
      notePrepared(segment);
      if (segment.chapter === preloadChapter && preloadFailed.size) {
        preloadFailed.delete(segment.start - Number(startsWithDuplicateTitle(book.chapters[segment.chapter])));
      }
      if (info?.asrAligned) noteAsrAligned(segment);
      if (preparingSegment && segmentKey(preparingSegment) === segmentKey(segment)) preparingSegment = null;
      updateTimeline();
    },
    onPreparationStopped: () => {
      if (!speaking || !preparingSegment) return;
      preparingSegment = null;
      updateTimeline();
    },
    onFailure: (error, segment, drained) => {
      if (error?.message !== 'no pronounceable text' || !drained || !speaking || book !== playbackBook || currentId !== playbackBookId
          || !Number.isInteger(segment?.chapter) || !Number.isInteger(segment?.start)
          || !book.chapters[segment.chapter]?.sentences[segment.start]) return;
      unpronounceableFailure = true;
      chapter.value = String(segment.chapter);
      showChapter(segment.chapter, true, segment.start);
      const summary = document.createElement('p');
      summary.textContent = 'A sentence could not be spoken.';
      recoveryContainer.replaceChildren(summary);
      recoveryContainer.hidden = false;
      const item = narrationSentenceIterator(book, segment.chapter, segment.start + 1).next();
      if (item.done) return;
      const recovery = playbackRecovery = { book, id: currentId, failedChapter: segment.chapter, failedSentence: segment.start, target: item.value };
      const button = document.createElement('button');
      button.type = 'button';
      button.textContent = 'Skip sentence and continue';
      button.addEventListener('click', () => {
        if (playbackRecovery !== recovery || book !== recovery.book || currentId !== recovery.id || speaking
            || Number(chapter.value) !== recovery.failedChapter || currentSentence !== recovery.failedSentence) return;
        const expiresAtBoundary = sleepTimer.mode === 'chapter' && sleepTimer.chapter !== recovery.target.chapter;
        chapter.value = String(recovery.target.chapter);
        showChapter(recovery.target.chapter, false, recovery.target.start);
        if (!expiresAtBoundary) play.click();
      });
      recoveryContainer.append(button);
    },
    onRetained: segment => {
      if (!speaking) return;
      noteRetained(segment);
    },
    onPlayed: segment => {
      if (!speaking || !book?.chapters[segment?.chapter]?.sentences[segment?.start]) return;
      if (!playedByChapter.has(segment.chapter)) playedByChapter.set(segment.chapter, new Set());
      playedByChapter.get(segment.chapter).add(segment.start);
      if (segment.chapter === ttsChapter) ttsPlayed.add(segment.start);
      if (segment.chapter === Number(chapter.value)) {
        document.getElementById(`sentence-${segment.start}`)?.classList.add('audio-played');
        if (showPlaybackWait()) {
          updateTimeline();
          return;
        }
        const item = book.chapters[segment.chapter];
        const hidden = Number(startsWithDuplicateTitle(item));
        const retained = retainedAudioInChapter(segment.chapter, item, hidden);
        updateChapterTts(segment.chapter, item.sentences.length - hidden, hidden, retained,
          savedAudioInChapter(segment.chapter, hidden, retained));
      }
    },
  }, output);
  // play() constructs the new context synchronously. Anchor the countdown at
  // its zeroed rendered-audio clock before the first periodic timer tick.
  if (sleepTimer.mode !== 'off' && sleepTimer.mode !== 'chapter') {
    sleepTimer.lastClock = speech.playedSeconds();
  }
  void playback;
  if (speaking && sleepTimer.mode === 'chapter') armChapterSleep();
}
play.addEventListener('click', () => void playBook());
stop.addEventListener('click', () => {
  readerOptions.open = false;
  stopSpeech();
  play.focus({ preventScroll: true });
  status.textContent = 'Playback stopped.';
  startChapterPreparation();
});
function applySleepPreset() {
  // Once the audio clock reached the boundary, apply that cutoff before a
  // later UI event can unmute already-played future audio.
  if (!speech.disarmChapterSleep()) { showSleepOff(); return; }
  sleepTimer.set(sleep.value, Number(chapter.value), speech.playedSeconds());
  if (speaking && sleepTimer.mode === 'chapter') armChapterSleep();
  updateSleepIndicator();
}
sleep.addEventListener('change', () => {
  if (!sleepActive.hidden) {
    sleep.value = sleepTimer.mode;
    return;
  }
  applySleepPreset();
});
cancelSleep.addEventListener('click', () => {
  sleep.value = 'off';
  applySleepPreset();
});
let displayedSleepSeconds;
function updateSleepCountdown() {
  if (sleepActive.hidden) return;
  const seconds = sleepTimer.mode === 'chapter' ? null : Math.ceil(sleepTimer.remaining);
  if (displayedSleepSeconds === seconds) return;
  displayedSleepSeconds = seconds;
  sleepCountdown.textContent = seconds === null ? 'End of chapter' : `${formatClock(seconds)} left`;
}
function updateSleepIndicator() {
  const active = sleep.value !== 'off';
  const text = active ? '· Sleep' : '';
  const label = active ? 'Settings. Sleep timer active' : 'Settings';
  if (sleepIndicator.textContent !== text) sleepIndicator.textContent = text;
  const summary = readerOptions.querySelector('summary');
  if (summary.getAttribute('aria-label') !== label) summary.setAttribute('aria-label', label);
  const focused = document.activeElement;
  sleepPreset.hidden = active;
  sleepActive.hidden = !active;
  if (active && focused === sleep) cancelSleep.focus({ preventScroll: true });
  else if (!active && focused === cancelSleep) sleep.focus({ preventScroll: true });
  updateSleepCountdown();
}
function showSleepOff() {
  sleep.value = 'off';
  updateSleepIndicator();
}
updateSleepIndicator();
async function tickSleep() {
  if (sleepTimer.mode === 'off') return;
  if (speaking && sleepTimer.mode === 'chapter') {
    speech.checkChapterSleep();
    return;
  }
  const expired = sleepTimer.tick(speech.playedSeconds(), speaking && speech.isRunning(), Number(chapter.value));
  if (!expired) { updateSleepCountdown(); return; }
  showSleepOff();
  if (speaking) {
    await setPlaybackPaused(true, 'Sleep timer finished.');
  }
}
function showPlaybackWait() {
  return speaking && !paused && voiceLoading.hidden && preparingSegment !== null && speech.isWaitingForAudio();
}

setInterval(() => {
  void tickSleep();
  if (showPlaybackWait() !== Boolean(playbackWait.textContent)) {
    updateTimeline();
    return;
  }
  // Refresh just the clock unless a held seek also needs its track description updated.
  if (speaking && (!paused || bufferedDurationChanged) && Date.now() - lastEstimateRefresh >= 1000) {
    lastEstimateRefresh = Date.now();
    if (timelinePreview === null) updateTimeEstimates();
    else updateTimeline();
  }
}, 250);

function stopLibraryPreviews() {
  previewWorker?.terminate();
  previewWorker = undefined;
}

async function loadCardCover(card) {
  const id = card.dataset.bookId;
  const cover = await readBookCover(id).catch(() => null);
  if (!cover || !card.isConnected || libraryView.hidden || card.dataset.bookId !== id || card.querySelector('.book-cover img')) return;
  const picture = document.createElement('img');
  picture.alt = '';
  picture.decoding = 'async';
  picture.addEventListener('load', () => {
    if (!picture.parentElement) return;
    picture.parentElement.hidden = false;
    card.querySelector('.book-cover-fallback')?.remove();
  }, { once: true });
  picture.addEventListener('error', () => picture.remove(), { once: true });
  picture.src = cover;
  card.querySelector('.book-cover').prepend(picture);
}

const coverObserver = new IntersectionObserver(entries => {
  for (const { target, isIntersecting } of entries) {
    if (!isIntersecting) continue;
    coverObserver.unobserve(target);
    void loadCardCover(target);
  }
}, { rootMargin: '200px' });

function updateBookCard(card, entry) {
  const progress = entry.progress;
  const known = Number.isFinite(progress) && progress >= 0 && progress <= 100;
  card.querySelector('.book-progress-label').textContent = known ? `${progress}% read` : '';
  card.querySelector('.book-progress').hidden = !known || progress === 0;
  if (known) card.querySelector('.book-progress-value').style.width = `${progress}%`;
  if (entry.hasCover) coverObserver.observe(card);
}

const lastReadUnits = [
  ['month', 30 * 86_400], ['week', 7 * 86_400], ['day', 86_400], ['hour', 3600], ['minute', 60],
];

function formatLastRead(timestamp) {
  const seconds = Math.floor((Date.now() - timestamp) / 1000);
  const unit = lastReadUnits.find(([, length]) => seconds >= length);
  if (!unit) return 'Just now';
  const [name, length] = unit;
  const count = Math.floor(seconds / length);
  return `${count} ${name}${count === 1 ? '' : 's'} ago`;
}

function updateContinueReading(entry) {
  const lastRead = new Date(entry?.lastReadAt);
  continueReading.hidden = !entry?.lastReadAt || !Number.isFinite(lastRead.getTime());
  if (continueReading.hidden) return;
  if (continueReading.dataset.bookId !== entry.id) {
    const cover = continueReading.querySelector('.book-cover');
    cover.replaceChildren();
    cover.hidden = true;
  }
  continueReading.dataset.bookId = entry.id;
  document.querySelector('#continue-title').textContent = entry.title || 'Untitled';
  document.querySelector('#continue-author').textContent = entry.author;
  const chapterName = entry.chapterTitle || `Chapter ${(entry.chapter ?? 0) + 1}`;
  const progress = document.querySelector('#continue-progress');
  progress.hidden = !Number.isFinite(entry.progress);
  progress.value = entry.progress ?? 0;
  document.querySelector('#continue-position').textContent = progress.hidden ? chapterName : `${chapterName} · ${entry.progress}% read`;
  const lastReadTime = document.querySelector('#continue-last-read');
  lastReadTime.dateTime = lastRead.toISOString();
  lastReadTime.textContent = formatLastRead(lastRead.getTime());
  if (entry.hasCover) void loadCardCover(continueReading);
}

function startLibraryPreviews(entries, cards) {
  stopLibraryPreviews();
  const ids = entries.filter(entry => entry.hasCover === undefined).map(entry => entry.id);
  if (opening || !ids.length) return;
  const previews = previewWorker = new Worker('./reader.worker.js', { type: 'module' });
  previews.onmessage = ({ data }) => {
    if (previewWorker !== previews) return;
    if (data.type === 'library-preview') {
      const card = cards.get(data.entry.id);
      if (card?.isConnected) updateBookCard(card, data.entry);
      if (continueReading.dataset.bookId === data.entry.id) updateContinueReading(data.entry);
    } else stopLibraryPreviews();
  };
  previews.onerror = stopLibraryPreviews;
  previews.postMessage({ type: 'library-previews', ids });
}

async function refreshLibrary() {
  const revision = ++libraryRevision;
  const entries = await listBooks();
  if (revision !== libraryRevision || libraryView.hidden) return;
  coverObserver.disconnect();
  const cards = new Map();
  for (const entry of entries) {
    const card = bookCardTemplate.content.firstElementChild.cloneNode(true);
    card.dataset.bookId = entry.id;
    const title = entry.title || 'Untitled';
    card.querySelector('.book-cover-fallback').textContent = title;
    card.querySelector('.book-title').textContent = title;
    card.querySelector('.book-author').textContent = entry.author;
    const remove = card.querySelector('.book-remove');
    remove.setAttribute('aria-label', `Remove ${title} from library`);
    remove.addEventListener('click', () => { if (card.isConnected) void removeSavedBook(card); });
    const link = card.querySelector('.book-open');
    link.href = `#book=${entry.id}`;
    link.addEventListener('click', event => {
      if (!card.isConnected || removing) { event.preventDefault(); return; }
      if (event.button !== 0 || event.metaKey || event.ctrlKey || event.shiftKey || event.altKey) return;
      event.preventDefault();
      writeBookRoute(entry.id);
      syncBookRoute();
    });
    updateBookCard(card, entry);
    cards.set(entry.id, card);
  }
  library.replaceChildren(...cards.values());
  libraryEmpty.hidden = entries.length > 0;
  updateContinueReading(entries[0]);
  updateLibraryControls();
  startLibraryPreviews(entries, cards);
}

function refreshLibraryWithStatus() {
  return refreshLibrary().catch(error => {
    if (!libraryView.hidden) status.textContent = `Library unavailable: ${error.message}`;
  });
}

function readBookRoute() {
  const params = new URLSearchParams(location.hash.slice(1));
  const id = params.get('book');
  if (!/^[\da-f]{64}$/.test(id ?? '')) return null;
  const chapter = params.get('chapter');
  const sentence = params.get('sentence');
  const position = /^\d+$/.test(chapter ?? '') && /^\d+$/.test(sentence ?? '')
    ? { chapter: Number(chapter), sentence: Number(sentence) }
    : null;
  return { id, position, autoplay: params.get('autoplay') === 'true' };
}

function writeBookRoute(id, replace = false) {
  const url = new URL(location.href);
  url.hash = id ? `book=${id}` : '';
  if (url.href === location.href) return;
  if (replace) history.replaceState(null, '', url);
  else history.pushState(null, '', url);
}

function setReaderVisible(visible) {
  libraryView.hidden = visible;
  readerView.hidden = !visible;
  appTitle.hidden = visible;
  showLibrary.hidden = chapter.hidden = showSearch.hidden = openEpub.hidden = !visible;
  stop.hidden = !visible;
  if (visible) {
    coverObserver.disconnect();
    readerView.prepend(status);
    readerHeader.append(bookFeedback);
  } else {
    closeSearch(false);
    libraryView.prepend(status, bookFeedback);
  }
  configureMediaSession(visible && backgroundPlayback.checked);
}

function enterLibrary(focus = true) {
  if (book || pending) worker.postMessage({ type: 'close', requestId });
  openIntent++;
  requestId++;
  pending = undefined;
  discardPendingNarration();
  opening = false;
  readerOptions.open = false;
  setReaderVisible(false);
  stopSpeech();
  clearPreparedAudio();
  clearPreparation();
  oversizedDurations.clear();
  book = pagination = currentId = undefined;
  currentBookHash = undefined;
  chapter.replaceChildren();
  chapter.disabled = search.disabled = play.disabled = true;
  closeChapterWindow();
  content.replaceChildren();
  status.textContent = '';
  importRecovery.hidden = true;
  updateLibraryControls();
  window.scrollTo(0, 0);
  if (focus) {
    libraryHeading.focus({ preventScroll: true });
    void refreshLibraryWithStatus();
  }
}

function syncBookRoute() {
  if (removing) return;
  const route = readBookRoute();
  if (!route) {
    if (book || opening) enterLibrary();
    else void refreshLibraryWithStatus();
  } else if (readerView.hidden || currentBookHash !== location.hash || opening) {
    if (!readerView.hidden) enterLibrary(false);
    void openSavedBook(route.id, undefined, route);
  }
}

showLibrary.addEventListener('click', () => {
  writeBookRoute(null);
  enterLibrary();
});
window.addEventListener('popstate', syncBookRoute);

function beginBookOpen() {
  discardPendingNarration();
  importRecovery.hidden = true;
  opening = true;
  readerOptions.open = false;
  closeSearch(false);
  stopLibraryPreviews();
  updateLibraryControls();
  requestId++;
  pending = undefined;
  if (!libraryView.hidden) status.textContent = '';
  return ++openIntent;
}

function failBookOpen(message, fromRoute = false) {
  discardPendingNarration();
  if (fromRoute) writeBookRoute(null, true);
  opening = false;
  updateLibraryControls();
  if (message !== null) status.textContent = message;
  if (!libraryView.hidden) void refreshLibraryWithStatus();
}

function failEpubImport(message) {
  failBookOpen(null);
  importRecovery.hidden = false;
  importError.textContent = message.startsWith('invalid ZIP:') ? 'The EPUB archive is damaged or incomplete.' : message;
}

function dismissImportError() {
  importRecovery.hidden = true;
  (libraryView.hidden ? readerOptions.querySelector('summary') : dropBook).focus({ preventScroll: true });
}

async function importEpub(selected) {
  if (!selected || removing) return;
  if (readerView.hidden && readBookRoute()) writeBookRoute(null, true);
  const intent = beginBookOpen();
  try {
    if (!selected.name.toLowerCase().endsWith('.epub')) throw new Error('Choose an EPUB file (.epub).');
    const bytes = await selected.arrayBuffer();
    if (intent !== openIntent) return;
    const id = await fingerprint(bytes);
    if (intent !== openIntent) return;
    const saved = await readBookEntry(id);
    if (intent !== openIntent) return;
    openBytes(id, bytes, saved);
  } catch (error) {
    if (intent === openIntent) failEpubImport(error?.message ?? String(error));
  }
}

file.addEventListener('change', () => {
  const selected = file.files[0];
  // Allow the same file to be chosen again after removal or a failed import.
  file.value = '';
  void importEpub(selected);
});
dropBook.addEventListener('click', () => file.click());
openEpub.addEventListener('click', () => file.click());
retryImport.addEventListener('click', () => {
  if (importRecovery.hidden) return;
  dismissImportError();
  file.click();
});
document.querySelector('#dismiss-import').addEventListener('click', () => {
  if (!importRecovery.hidden) dismissImportError();
});
dropBook.addEventListener('dragover', event => {
  if (!event.dataTransfer.types.includes('Files')) return;
  event.preventDefault();
  event.dataTransfer.dropEffect = removing ? 'none' : 'copy';
  dropBook.classList.toggle('drag-over', !removing);
});
dropBook.addEventListener('dragleave', () => dropBook.classList.remove('drag-over'));
dropBook.addEventListener('drop', event => {
  if (!event.dataTransfer.types.includes('Files')) return;
  event.preventDefault();
  dropBook.classList.remove('drag-over');
  void importEpub(event.dataTransfer.files[0]);
});

function discardPendingNarration() {
  if (pendingNarration) void pendingNarration.context.close().catch(() => {});
  pendingNarration = undefined;
}

function requestNarrationOutput() {
  let context;
  try {
    context = new AudioContext({ sampleRate: 24000 });
    const ready = context.resume();
    void ready.catch(() => {});
    return { context, ready };
  } catch {
    if (context) void context.close().catch(() => {});
    return undefined;
  }
}

async function autoplayLinkedBook() {
  const revision = playbackUiRevision;
  const output = requestNarrationOutput();
  if (output) {
    pendingNarration = output;
    // Web Audio may leave resume() pending until the user interacts.
    // Keep the reader stopped until autoplay permission is confirmed.
    let timer;
    const ready = await Promise.race([
      output.ready.then(() => output.context.state === 'running', () => false),
      new Promise(resolve => { timer = setTimeout(() => resolve(false), 500); }),
    ]);
    clearTimeout(timer);
    if (pendingNarration !== output) return;
    if (revision !== playbackUiRevision || (document.hidden && !backgroundPlayback.checked)) {
      discardPendingNarration();
      return;
    }
    if (ready) {
      pendingNarration = undefined;
      void playBook(output);
      return;
    }
    discardPendingNarration();
  }
  status.textContent = 'Press Play to start narration.';
}

continueOpen.addEventListener('click', () => {
  writeBookRoute(continueReading.dataset.bookId);
  syncBookRoute();
});
continueAudio.addEventListener('click', () => {
  const id = continueReading.dataset.bookId;
  // Resume inside this click, before IndexedDB and EPUB parsing consume the gesture.
  const narration = requestNarrationOutput();
  writeBookRoute(id);
  void openSavedBook(id, narration);
});

async function openSavedBook(id, narration, route = {}) {
  const intent = beginBookOpen();
  pendingNarration = narration;
  try {
    const [saved, bytes] = await Promise.all([readBookEntry(id), readBook(id)]);
    if (intent !== openIntent) return;
    if (!saved || !bytes) throw new Error('Saved book is missing');
    openBytes(id, bytes, saved, route);
  } catch (error) {
    if (intent === openIntent) failBookOpen(`Could not open saved book: ${error.message}`, true);
  }
}

async function removeSavedBook(card) {
  if (libraryView.hidden || removing || opening || !confirm('Remove this book from your library?')) return;
  const id = card.dataset.bookId;
  removing = true;
  updateLibraryControls();
  let deleted = false;
  try {
    await removeBook(id);
    deleted = true;
    coverObserver.unobserve(card);
    card.remove();
    libraryHeading.focus({ preventScroll: true });
    await refreshLibrary();
    status.textContent = 'Book removed from your library.';
  } catch (error) {
    status.textContent = deleted
      ? `Book removed, but the library could not be refreshed: ${error.message}`
      : `Could not remove book: ${error.message}`;
  } finally {
    removing = false;
    updateLibraryControls();
    if (readBookRoute()) syncBookRoute();
  }
}

function openBytes(id, bytes, saved, route) {
  requestId++;
  const savedPosition = saved && Number.isInteger(saved.chapter) &&
    (!saved.positionVersion || typeof saved.chapterTitle === 'string')
    ? { chapter: saved.chapter, sentence: saved.sentence ?? 0, title: saved.positionVersion ? saved.chapterTitle : undefined }
    : undefined;
  pending = { id, bytes: route ? null : bytes.slice(0), saved, route };
  worker.postMessage({ type: 'open', requestId, bytes, savedPosition }, [bytes]);
}

chapter.addEventListener('change', () => {
  closeSearch(false);
  chooseChapter(Number(chapter.value));
});
function chooseChapter(index, sentence = 0) {
  sleepTimer.selectChapter(index);
  showChapter(index, false, sentence);
}
function openAdjacentChapter(delta) {
  const target = Number(chapter.value) + delta;
  if (!book || target < 0 || target >= book.chapters.length) return false;
  chapter.value = String(target);
  chooseChapter(target);
  return true;
}
for (const [button, delta] of [[previousChapter, -1], [nextChapter, 1]]) {
  button.addEventListener('click', () => openAdjacentChapter(delta));
}
let timer;
let searchOffset = 0;
let searchTotal = 0;
function readingBottom(viewportBottom) {
  if (playerFooter.hidden) return viewportBottom;
  const playerTop = sidePlayer.matches ? viewportBottom : playerFooter.getBoundingClientRect().top;
  const loadingTop = voiceLoading.hidden ? viewportBottom : voiceLoading.getBoundingClientRect().top;
  return Math.min(viewportBottom, playerTop, loadingTop);
}
function sizeSearchPanel() {
  if (searchPanel.hidden) return;
  const viewport = window.visualViewport;
  const viewportBottom = viewport ? viewport.height + viewport.offsetTop : window.innerHeight;
  const bottom = readingBottom(viewportBottom);
  searchPanel.style.maxHeight = `${Math.max(0, bottom - searchPanel.getBoundingClientRect().top)}px`;
}
window.addEventListener('resize', sizeSearchPanel, { passive: true });
window.visualViewport?.addEventListener('resize', sizeSearchPanel, { passive: true });
function sizePlaybackOverlays() {
  const height = sidePlayer.matches ? 0 : Math.ceil(playerFooter.getBoundingClientRect().height);
  document.documentElement.style.setProperty('--playback-footer-height', `${height}px`);
  document.documentElement.style.setProperty('--voice-loading-height', `${Math.ceil(voiceLoading.getBoundingClientRect().height)}px`);
  document.documentElement.style.setProperty('--reading-header-height', `${Math.ceil(readerHeader.getBoundingClientRect().height)}px`);
  sizeSearchPanel();
}
if (typeof ResizeObserver === 'function') {
  const observer = new ResizeObserver(sizePlaybackOverlays);
  observer.observe(playerFooter);
  observer.observe(voiceLoading);
  observer.observe(readerHeader);
}
function resetSearchResults() {
  clearTimeout(timer);
  searchOffset = searchTotal = 0;
  searchPages.hidden = true;
  results.replaceChildren();
  searchStatus.textContent = '';
  clearSearch.hidden = !search.value;
}
function closeSearch(restoreFocus = true) {
  if (searchPanel.hidden) return;
  searchPanel.hidden = true;
  showSearch.setAttribute('aria-expanded', 'false');
  search.value = '';
  resetSearchResults();
  if (restoreFocus) showSearch.focus({ preventScroll: true });
}
showSearch.addEventListener('click', () => {
  if (!searchPanel.hidden) { closeSearch(); return; }
  cancelTimelineInteraction();
  playbackSpeedMenu.hidePopover();
  readerOptions.open = false;
  searchPanel.hidden = false;
  showSearch.setAttribute('aria-expanded', 'true');
  sizeSearchPanel();
  search.focus({ preventScroll: true });
});
document.querySelector('#close-search').addEventListener('click', () => closeSearch());
clearSearch.addEventListener('click', () => {
  search.value = '';
  resetSearchResults();
  search.focus({ preventScroll: true });
});
search.addEventListener('input', () => {
  const query = search.value.trim();
  resetSearchResults();
  searchStatus.textContent = query.length === 0 ? '' : query.length < 2 ? 'Type at least 2 characters.' : 'Searching…';
  if (query.length < 2) return;
  timer = setTimeout(() => worker.postMessage({ type: 'search', requestId, query, offset: 0 }), 150);
});
function changeSearchPage(offset) {
  const query = search.value.trim();
  if (query.length < 2 || offset < 0 || offset >= searchTotal) return;
  searchOffset = offset;
  searchPrevious.disabled = searchNext.disabled = true;
  results.replaceChildren();
  searchStatus.textContent = 'Searching…';
  worker.postMessage({ type: 'search', requestId, query, offset });
}
searchPrevious.addEventListener('click', () => changeSearchPage(Math.max(0, searchOffset - 50)));
searchNext.addEventListener('click', () => changeSearchPage(searchOffset + 50));

function restoredBookPosition(document, layout, saved, route, migratedSentence) {
  if (!document.chapters.length) return null;
  const linked = route?.position;
  const linkedChapter = linked && document.chapters[linked.chapter];
  if (linkedChapter && linked.sentence < linkedChapter.sentences.length) {
    const sentence = Math.max(layout.chapters[linked.chapter].hidden, linked.sentence);
    return { chapter: linked.chapter, sentence, finished: false, chapterTitle: linkedChapter.title,
      progress: bookPercent(layout, linked.chapter, sentence) };
  }
  const chapter = Number.isInteger(saved?.chapter)
    ? Math.max(0, Math.min(saved.chapter, document.chapters.length - 1))
    : Math.max(0, document.chapters.findIndex(ch => ch.linear !== false));
  const { hidden, length } = layout.chapters[chapter];
  const initial = migratedSentence ?? saved?.sentence ?? 0;
  const sentence = Math.max(hidden, Math.min(Number.isInteger(initial) ? initial : 0, hidden + length - 1));
  const finished = !!saved?.finished && saved.chapter === chapter && Number.isInteger(saved.sentence)
    && initial === sentence && sentence === hidden + length - 1;
  const completedChapterMs = finished && Number.isSafeInteger(saved.completedChapterMs) && saved.completedChapterMs > 0
    ? saved.completedChapterMs : undefined;
  return { chapter, sentence, finished, chapterTitle: document.chapters[chapter].title,
    progress: bookPercent(layout, chapter, sentence, finished), completedChapterMs };
}

worker.onmessage = async ({ data }) => {
  if (data.requestId !== requestId) return;
  if (data.type === 'error') {
    if (data.query !== undefined) {
      if (!searchPanel.hidden && data.query === search.value.trim() && data.offset === searchOffset) {
        searchStatus.textContent = 'Search failed. Change the search to try again.';
        searchPrevious.disabled = searchOffset === 0;
        searchNext.disabled = true;
      }
      return;
    }
    if (pending) {
      const { route } = pending;
      pending = undefined;
      if (route) failBookOpen(data.message, true);
      else failEpubImport(data.message);
    }
    return;
  }
  if (data.type === 'opened') {
    const opened = pending;
    if (!opened) return;
    const layout = bookSentenceLayout(data.book, true);
    const initial = restoredBookPosition(data.book, layout, opened.saved, opened.route, data.migratedSentence);
    let saved, saveError;
    try { saved = await saveBook(opened.id, opened.bytes, data.book, opened.saved, initial); }
    catch (error) { saveError = error; }
    if (data.requestId !== requestId || pending !== opened) return;
    pending = undefined;
    if (saved === false) {
      worker.postMessage({ type: 'close', requestId });
      failBookOpen('Could not open saved book: Saved book is missing', true);
      return;
    }
    if (saved && !opened.route) writeBookRoute(opened.id);
    stopSpeech();
    clearPreparedAudio();
    clearPreparation();
    oversizedDurations.clear();
    worker.postMessage({ type: 'commit', requestId });
    pageTurn?.cancel();
    pageIndicator.hidden = true;
    book = data.book;
    pagination = data.pagination;
    generatedByChapter.clear();
    alignedByChapter.clear();
    playedByChapter.clear();
    ttsPlayed.clear();
    ttsChapter = -1;
    generatedDurations.length = 0;
    bookLayout = layout;
    currentId = opened.id;
    currentBookHash = location.hash;
    opening = false;
    updateLibraryControls();
    chapter.replaceChildren(...book.chapters.map((ch, i) => new Option(ch.title || `Chapter ${i + 1}`, String(i))));
    chapter.disabled = search.disabled = play.disabled = book.chapters.length === 0;
    status.textContent = `${book.title} — ${book.author}`;
    closeSearch(false);
    setReaderVisible(true);
    window.scrollTo(0, 0);
    // Storage may have kept a newer bookmark from another tab during parsing.
    const restored = saved ? restoredBookPosition(book, layout, saved, opened.route) : initial;
    if (restored) {
      chapter.value = String(restored.chapter);
      showChapter(restored.chapter, false, restored.sentence, restored);
      content.querySelector('.chapter-overline')?.focus({ preventScroll: true });
      if (restored.sentence > 0) sentenceElement(currentSentence, true)?.scrollIntoView({ block: 'center' });
    }
    if (saveError) status.textContent = `Could not save book: ${saveError.message}`;
    if (pendingNarration && !play.disabled) {
      const narration = pendingNarration;
      pendingNarration = undefined;
      void playBook(narration);
    } else if (opened.route?.autoplay && !play.disabled && (!document.hidden || backgroundPlayback.checked)) {
      void autoplayLinkedBook();
    } else discardPendingNarration();
  } else if (data.type === 'results') {
    if (opening || searchPanel.hidden || data.query !== search.value.trim() || data.offset !== searchOffset) return;
    searchTotal = data.total;
    searchStatus.textContent = data.total === 0 ? 'No matches found.' : data.total > data.results.length
      ? `Showing ${data.offset + 1}–${data.offset + data.results.length} of ${data.total} matches`
      : `${data.total} ${data.total === 1 ? 'match' : 'matches'}`;
    searchPages.hidden = data.total <= 50;
    searchPrevious.disabled = data.offset === 0;
    searchNext.disabled = data.offset + data.results.length >= data.total;
    const searchBook = book;
    results.replaceChildren(...data.results.map(result => {
      const button = document.createElement('button');
      const entry = book.chapters[result.chapterIndex].sentences[result.sentenceIndex];
      const title = document.createElement('span');
      title.className = 'search-result-chapter';
      title.textContent = book.chapters[result.chapterIndex].title || `Chapter ${result.chapterIndex + 1}`;
      const location = document.createElement('span');
      location.className = 'search-result-location';
      location.textContent = `Chapter ${result.chapterIndex + 1}, Page ${result.pageNumber}`;
      const snippet = document.createElement('span');
      snippet.className = 'search-result-text';
      const excerpt = searchExcerpt(entry.text, result.byteStart, result.byteEnd);
      snippet.append(document.createTextNode(excerpt.prefix));
      if (excerpt.match) {
        const match = document.createElement('mark');
        match.textContent = excerpt.match;
        snippet.append(match);
      }
      snippet.append(document.createTextNode(excerpt.suffix));
      button.append(title, location, snippet);
      button.addEventListener('click', () => {
        if (searchPanel.hidden || !button.isConnected || book !== searchBook || search.value.trim() !== data.query || searchOffset !== data.offset) return;
        closeSearch(false);
        chapter.value = String(result.chapterIndex);
        chooseChapter(result.chapterIndex, result.sentenceIndex);
        sentenceElement(currentSentence, true)?.scrollIntoView({ block: 'center' });
        content.focus({ preventScroll: true });
        play.click();
      });
      return button;
    }));
    searchBody.scrollTop = 0;
    // Keep the first match visible when the player and its loading strip
    // leave too little room for the pager and a result at large text sizes.
    const firstResult = results.firstElementChild;
    const firstMatch = firstResult?.querySelector('mark') ?? firstResult;
    if (firstMatch) {
      const hidden = firstMatch.getBoundingClientRect().bottom - searchBody.getBoundingClientRect().bottom;
      if (hidden > 0) searchBody.scrollTop = Math.ceil(hidden);
    }
  }
};

function showChapter(index, followPlayback = false, initialSentence = 0, restoring = null) {
  if (ttsChapter !== index) {
    ttsChapter = index;
    ttsPlayed.clear();
    preparedRanges.length = 0;
  }
  clearTimelineInteraction();
  if (!followPlayback) {
    const expired = sleepTimer.navigate(index);
    const wasSpeaking = speaking;
    stopSpeech();
    if (expired) { showSleepOff(); status.textContent = 'Sleep timer finished.'; }
    else if (wasSpeaking) status.textContent = 'Playback stopped.';
  }
  clearActiveWord();
  const ch = book.chapters[index];
  chapter.title = ch.title || `Chapter ${index + 1}`;
  if (readerOptions.open) {
    const previousChoice = settingsChapterList.querySelector('[aria-current]');
    const currentChoice = settingsChapterList.querySelector(`[data-chapter="${index}"]`);
    if (previousChoice !== currentChoice) {
      previousChoice?.removeAttribute('aria-current');
      currentChoice?.setAttribute('aria-current', 'true');
    }
  }
  const hidden = Number(startsWithDuplicateTitle(ch));
  currentSentence = Math.max(hidden, Math.min(initialSentence, Math.max(0, ch.sentences.length - 1)));
  chapterCompleted = !!restoring?.finished && restoring.chapter === index && restoring.sentence === currentSentence
    && initialSentence === currentSentence && currentSentence === ch.sentences.length - 1;
  completedChapterSeconds = chapterCompleted && restoring.completedChapterMs !== undefined
    ? restoring.completedChapterMs / 1000 : null;
  if (windowedChapter === ch) {
    content.querySelector('.sentence.selected')?.classList.remove('selected');
    sentenceElement(currentSentence)?.classList.add('selected');
    updateTimeline();
    if (!restoring) persistPosition(index, currentSentence);
    if (!followPlayback) startChapterPreparation();
    return;
  }
  closeChapterWindow();
  const fragment = document.createDocumentFragment();
  const overline = document.createElement('p');
  overline.className = 'chapter-overline';
  overline.tabIndex = -1;
  overline.textContent = `Chapter ${index + 1} of ${book.chapters.length}`;
  fragment.append(overline);
  const mergeHeading = !!hidden && !(ch.images ?? []).some(picture => picture.sentenceIndex <= 1);
  if (!mergeHeading) {
    const heading = document.createElement('h2');
    heading.className = 'chapter-title';
    heading.textContent = ch.title;
    fragment.append(heading);
  }
  const images = new Map();
  for (const picture of ch.images ?? []) {
    const at = Math.min(picture.sentenceIndex, ch.sentences.length);
    const group = images.get(at) ?? [];
    group.push(picture);
    images.set(at, group);
  }
  const rows = [];
  let row;
  ch.sentences.forEach((sentence, i) => {
    const pictures = images.get(i);
    const type = sentence.blockType ?? null;
    const level = sentence.blockLevel ?? null;
    if (pictures || sentence.isBlockStart || (row && (type !== row.type || level !== row.level))) row = null;
    for (const picture of pictures ?? []) rows.push({ start: i, end: i, picture });
    if (i < hidden) return;
    if (!row) {
      row = { start: i, type, level, merged: mergeHeading && i === hidden, characters: 0 };
      rows.push(row);
    }
    row.end = i + 1;
    row.characters += sentence.text.length + 1;
    if (sentence.isBlockEnd) row = null;
  });
  const length = ch.sentences.length;
  for (const picture of images.get(length) ?? []) rows.push({ start: length, end: length, picture });
  function renderRow(row) {
    const { start, end, type, level, merged, picture } = row;
    if (picture) return image(picture);
    const headingLevel = Number.isInteger(level) ? Math.max(1, Math.min(6, level)) : 2;
    const tag = merged ? 'h2' : type === 'heading' ? `h${headingLevel}` : type === 'blockquote' ? 'blockquote' : type === 'list-item' ? 'div' : 'p';
    const block = document.createElement(tag);
    if (merged) block.className = 'chapter-title';
    else if (type === 'heading') block.className = 'block-heading';
    else if (type === 'paragraph') block.className = 'block-paragraph';
    else if (type === 'list-item') {
      const depth = Number.isInteger(level) ? Math.max(1, Math.min(3, level)) : 1;
      block.className = `block-list-item level-${depth}`;
    }
    for (let i = start; i < end; i++) {
      if (i > start) block.append(document.createTextNode(' '));
      const span = document.createElement('span');
      span.id = `sentence-${i}`;
      span.className = 'sentence';
      if (playedByChapter.get(index)?.has(i)) span.classList.add('audio-played');
      span.tabIndex = 0;
      if (i === currentSentence) span.classList.add('selected');
      // Notes, tables and listings are shown but never read aloud.
      if (!narrated(ch.sentences[i])) span.classList.add('silent');
      const select = () => {
        if (span.classList.contains('silent')) return;
        stopSpeech();
        currentSentence = i;
        chapterCompleted = false;
        completedChapterSeconds = null;
        content.querySelector('.sentence.selected')?.classList.remove('selected');
        span.classList.add('selected');
        persistPosition(index, i);
        updateTimeline();
        play.click();
      };
      span.addEventListener('click', select);
      span.addEventListener('keydown', event => { if (event.key === 'Enter' || event.key === ' ') { event.preventDefault(); select(); } });
      appendFormatted(span, ch.sentences[i]);
      block.append(span);
    }
    return block;
  }
  if ((length - hidden > 160 || rows.length > 96) && 'IntersectionObserver' in globalThis) {
    windowedChapter = ch;
    chapterWindow = windowChapter(content, rows, renderRow, () => {
      updateSentenceAudioStates(index, retainedAudioInChapter(index, ch, hidden), hidden);
      paintActiveWord();
    });
    fragment.append(chapterWindow.fragment);
  } else {
    for (const item of rows) fragment.append(renderRow(item));
  }
  const end = document.createElement('section');
  end.className = 'chapter-end';
  const endLabel = document.createElement('p');
  endLabel.textContent = `End of ${ch.title.trim() || `Chapter ${index + 1}`}`;
  end.append(endLabel);
  if (index + 1 < book.chapters.length) {
    const next = document.createElement('button');
    next.type = 'button';
    next.textContent = 'Continue to next chapter';
    next.addEventListener('click', () => {
      if (!next.isConnected || Number(chapter.value) !== index || !openAdjacentChapter(1)) return;
      content.querySelector('.chapter-overline')?.focus({ preventScroll: true });
      window.scrollTo(0, 0);
    });
    end.append(next);
  } else {
    const finished = document.createElement('p');
    finished.textContent = 'You’ve reached the end of the book';
    end.append(finished);
  }
  fragment.append(end);
  content.replaceChildren(fragment);
  if (currentSentence === hidden) chapterWindow?.ensure(hidden);
  updateTimeline();
  if (!restoring) persistPosition(index, currentSentence);
  if (!followPlayback) startChapterPreparation();
}

function appendFormatted(parent, sentence) {
  const encoder = new TextEncoder();
  const decoder = new TextDecoder('utf-8', { fatal: true });
  const bytes = encoder.encode(sentence.text);
  const spans = (sentence.formatting ?? []).filter(span =>
    span.startIndex >= 0 && span.endIndex > span.startIndex && span.endIndex <= bytes.length,
  );
  // Parser-produced offsets are integers. Preserve the original conservative
  // behavior for malformed imported metadata rather than coercing it in the
  // fast planner.
  const integerOffsets = spans.every(span => Number.isSafeInteger(span.startIndex) && Number.isSafeInteger(span.endIndex));
  const runs = integerOffsets ? formatRuns(bytes.length, spans) : (() => {
    const boundaries = [...new Set([0, bytes.length, ...spans.flatMap(span => [span.startIndex, span.endIndex])])].sort((a, b) => a - b);
    return boundaries.slice(0, -1).map((start, index) => {
      const end = boundaries[index + 1];
      const styles = spans.filter(style => style.startIndex <= start && style.endIndex >= end).map(style => style.type);
      return { start, end, bold: styles.includes('bold'), italic: styles.includes('italic'), underline: styles.includes('underline') };
    });
  })();
  try {
    for (const run of runs) {
      const span = document.createElement('span');
      span.textContent = decoder.decode(bytes.subarray(run.start, run.end));
      if (run.bold) span.style.fontWeight = 'bold';
      if (run.italic) span.style.fontStyle = 'italic';
      if (run.underline) span.style.textDecoration = 'underline';
      parent.append(span);
    }
  } catch {
    // Reject invalid byte boundaries without dropping the sentence text.
    parent.textContent = sentence.text;
  }
}

function image(picture) {
  const img = document.createElement('img');
  // The parser resolves archive images to data URLs; do not load remote content.
  if (/^data:image\/(png|jpeg|gif|webp);base64,/i.test(picture.src)) img.src = picture.src;
  img.alt = picture.alt;
  return img;
}

function placeChapterTimeline() {
  const track = chapterTrack.parentElement;
  if (!sidePlayer.matches && chapterQueue.parentElement !== chapterActivity) {
    // The bottom player's queue needs the full width when its counts wrap.
    chapterActivity.append(playbackWait, chapterQueue);
    chapterActivity.hidden = false;
  } else if (sidePlayer.matches && chapterQueue.parentElement === chapterActivity) {
    track.after(playbackWait);
    chapterDetailsToggle.before(chapterQueue);
    chapterActivity.hidden = true;
  }
  if (wideChapterStats.matches && !sidePlayer.matches) {
    if (chapterStats.parentElement !== chapterDetails.parentElement) chapterDetails.after(chapterStats);
    chapterStats.tabIndex = 0;
  } else if (chapterStats.parentElement !== chapterDetailsBody) {
    retryPreparation.after(chapterStats);
    chapterStats.removeAttribute('tabindex');
  }
  updateTimeline();
}
placeChapterTimeline();
wideChapterStats.addEventListener('change', placeChapterTimeline);
sidePlayer.addEventListener('change', placeChapterTimeline);
syncBookRoute();
