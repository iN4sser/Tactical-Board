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

// Offer the right download first. Phones and tablets keep the link to the list.
const agent = navigator.userAgent;
const os = /Android|iPhone|iPad/.test(agent) || navigator.maxTouchPoints > 2 && /Mac/.test(agent) ? null
  : /Windows/.test(agent) ? 'windows' : /Mac/.test(agent) ? 'macos' : /Linux/.test(agent) ? 'linux' : null;
const card = os && document.querySelector(`[data-os=${os}]`);
if (card) {
  card.classList.add('yours');
  const get = document.getElementById('get');
  get.textContent += ` · ${card.querySelector('h3').textContent}`;
}
