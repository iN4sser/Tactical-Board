// Steps under the film: they follow it, and a click jumps to that part of the move.
const film = document.getElementById('film');
const steps = [...document.querySelectorAll('.steps button')];
if (matchMedia('(prefers-reduced-motion: reduce)').matches) {
  film.removeAttribute('autoplay');
  film.controls = true;
  film.pause();
}
const follow = () => {
  let now = 0;
  steps.forEach((b, i) => { if (film.currentTime >= +b.dataset.at - 0.02) now = i; });
  steps.forEach((b, i) => (i === now ? b.setAttribute('aria-current', 'step') : b.removeAttribute('aria-current')));
};
steps.forEach((b) => b.addEventListener('click', () => { film.currentTime = +b.dataset.at; follow(); }));
film.addEventListener('timeupdate', follow);
follow();

// Mark the download for this computer in the list of three.
const agent = navigator.userAgent;
const os = /Android|iPhone|iPad/.test(agent) || navigator.maxTouchPoints > 2 && /Mac/.test(agent) ? null
  : /Windows/.test(agent) ? 'windows' : /Mac/.test(agent) ? 'macos' : /Linux/.test(agent) ? 'linux' : null;
const card = os && document.querySelector(`article[data-os=${os}]`);
if (card) card.classList.add('yours');

// The buttons at the top start the download and move on to the installation notes.
document.querySelectorAll('#get a').forEach((a) => a.addEventListener('click', () => {
  document.querySelectorAll('.download article').forEach((c) => c.classList.toggle('yours', c.dataset.os === a.dataset.os));
  document.getElementById('download').scrollIntoView();
}));
