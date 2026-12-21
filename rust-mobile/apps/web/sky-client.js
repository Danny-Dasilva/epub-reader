import { LeokaniClient } from './leokani-client.js';
import { defaultGenerationSpeed } from './generation-speed.js';

// Sky uses an independent, cancellable worker. It exposes raw audio only so
// the shared CTC path can align it; guessed word times are never substituted.
class WaveformVoiceClient {
  constructor(voice, voiceName, options = {}) {
    this.client = new LeokaniClient({ ...options, workerUrl: `./${voice}.worker.js`, voiceName,
      speedPercent: options.speedPercent ?? defaultGenerationSpeed(voice),
      legacySpeedPercent: voice === 'sky' ? defaultGenerationSpeed(voice) : undefined });
  }
  get sampleRate() { return this.client.sampleRate; }
  stream(text, options) { return this.client.stream(text, options); }
  close() { this.client.close(); }
}

export class SkyClient extends WaveformVoiceClient {
  constructor(options) { super('sky', 'Sky', options); }
}

export class ParadeeClient extends WaveformVoiceClient {
  constructor(options) { super('paradee', 'Paradee', options); }
}
