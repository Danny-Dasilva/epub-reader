const OVERSCAN = 700;
const MAX_SENTENCES_PER_SECTION = 32;
const MAX_ROWS_PER_SECTION = 8;

// Keep each paragraph or figure intact. The shells preserve document scroll
// and give jumps a location even when the target text is outside the window.
export function windowChapter(container, rows, renderRow, onChange) {
  const sections = [];
  const sectionBySentence = new Map();
  const activeSections = new Set();
  let section, width, fontSize, lineHeight, focusFrame, disposed = false;
  for (const row of rows) {
    const count = row.end - row.start;
    if (!section || section.count + count > MAX_SENTENCES_PER_SECTION || section.rows.length >= MAX_ROWS_PER_SECTION) {
      const element = document.createElement('div');
      element.className = 'chapter-window';
      section = { element, rows: [], count: 0 };
      sections.push(section);
    }
    section.rows.push(row);
    section.count += count;
    for (let index = row.start; index < row.end; index++) sectionBySentence.set(index, section);
  }

  function estimate(section) {
    const columns = Math.max(12, width / (fontSize * .5));
    return section.rows.reduce((height, row) => height + (row.picture ? 240 :
      lineHeight * Math.max(1, Math.ceil(row.characters / columns)) + fontSize * 1.5), 0);
  }

  function resize() {
    const style = getComputedStyle(container);
    const nextWidth = container.clientWidth;
    const nextFontSize = parseFloat(style.fontSize) || 20;
    if (nextWidth === width && nextFontSize === fontSize) return;
    width = nextWidth;
    fontSize = nextFontSize;
    lineHeight = parseFloat(style.lineHeight) || fontSize * 1.9;
    for (const item of sections) {
      if (!activeSections.has(item)) item.element.style.blockSize = `${estimate(item)}px`;
    }
  }

  function mount(item) {
    if (activeSections.has(item)) return false;
    const fragment = document.createDocumentFragment();
    for (const row of item.rows) fragment.append(renderRow(row));
    item.element.replaceChildren(fragment);
    item.element.style.removeProperty('block-size');
    activeSections.add(item);
    return true;
  }

  function nearViewport(element) {
    const rect = element.getBoundingClientRect();
    return rect.bottom >= -OVERSCAN && rect.top <= innerHeight + OVERSCAN;
  }

  function unmount(item) {
    const element = item.element;
    if (!activeSections.has(item) || nearViewport(element) || element.contains(document.activeElement)) return false;
    const selection = document.getSelection();
    if (selection?.rangeCount && !selection.isCollapsed && selection.getRangeAt(0).intersectsNode(element)) return false;
    element.style.blockSize = `${element.getBoundingClientRect().height || estimate(item)}px`;
    element.replaceChildren();
    activeSections.delete(item);
    return true;
  }

  const sectionsByElement = new Map(sections.map(item => [item.element, item]));
  const observer = new IntersectionObserver(entries => {
    if (disposed) return;
    let changed = false;
    for (const entry of entries) {
      const item = sectionsByElement.get(entry.target);
      changed = (nearViewport(item.element) ? mount(item) : unmount(item)) || changed;
    }
    if (changed) onChange();
  }, { rootMargin: `${OVERSCAN}px 0px` });

  function pruneOnFocusChange() {
    if (focusFrame) return;
    focusFrame = requestAnimationFrame(() => {
      focusFrame = null;
      let changed = false;
      for (const item of activeSections) changed = unmount(item) || changed;
      if (changed) onChange();
    });
  }

  resize();
  const fragment = document.createDocumentFragment();
  for (const item of sections) {
    fragment.append(item.element);
    observer.observe(item.element);
  }
  container.addEventListener('focusout', pruneOnFocusChange);
  document.addEventListener('selectionchange', pruneOnFocusChange);
  window.addEventListener('resize', resize);
  return {
    fragment, resize,
    ensure(index) {
      const item = sectionBySentence.get(index);
      if (item && mount(item)) onChange();
      return document.getElementById(`sentence-${index}`);
    },
    dispose() {
      disposed = true;
      observer.disconnect();
      if (focusFrame) cancelAnimationFrame(focusFrame);
      container.removeEventListener('focusout', pruneOnFocusChange);
      document.removeEventListener('selectionchange', pruneOnFocusChange);
      window.removeEventListener('resize', resize);
    },
  };
}
