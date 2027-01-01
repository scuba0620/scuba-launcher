// Decorative only. Start timing after the real artwork has been painted.
const mark = document.querySelector('.mark');
// Odin mode: the launcher says so before this page loads (`startup.rs`).
if (window.SCUBA_ODIN) {
  document.body.classList.add('odin');
  mark.querySelector('img').src = 'odin.svg';
}
const frame = () => new Promise(resolve => requestAnimationFrame(resolve));

async function fillLogo() {
  await mark.querySelector('img').decode();
  await frame();
  await frame();
  mark.classList.add('filling');
  const rise = mark.querySelector('.level').getAnimations()[0];
  if (rise) await rise.finished;
  mark.className = 'mark complete';
  await new Promise(resolve => setTimeout(resolve, 320));
}

fillLogo().catch(() => {
  mark.className = 'mark complete';
}).finally(() => {
  // The native window has no title bar and grants no commands to this page.
  document.title = 'SCUBA-ready';
});
