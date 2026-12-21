export async function usePhonon(profile) {
  await profile.addInitScript(() => {
    if (localStorage.getItem('narrator-web-voice') === null) {
      localStorage.setItem('narrator-web-voice', 'phonon');
    }
  });
}

export async function stopPlayback(page) {
  const settings = page.locator('#reader-options');
  if (!await settings.evaluate(element => element.open)) {
    await settings.locator('summary').click();
  }
  await settings.getByRole('button', { name: 'Stop playback' }).click();
}

export async function choosePlaybackRate(page, rate) {
  await page.locator('#playback-rate').click();
  await page.getByRole('group', { name: 'Playback speeds' }).getByRole('button', { name: `${rate}×`, exact: true }).click();
}
