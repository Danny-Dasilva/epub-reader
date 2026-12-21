import { parseEpub } from '../../src/lib/epub/parser';

// This entry is only bundled into a disposable benchmark page.
(window as Window & { currentParser: typeof parseEpub }).currentParser = parseEpub;
