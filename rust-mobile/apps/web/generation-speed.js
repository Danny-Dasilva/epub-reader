export const GENERATION_SPEED_PRESETS = Object.freeze([90, 100, 105, 110, 125, 150]);

export function supportsGenerationSpeed(voice) {
  return voice === 'sky' || voice === 'leokani' || voice === 'paradee';
}

export function defaultGenerationSpeed(voice) {
  return voice === 'sky' || voice === 'paradee' ? 105 : 100;
}
