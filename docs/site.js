const shots = [...document.querySelectorAll('.screens figure')];
const links = [...document.querySelectorAll('.picker a')];

function showShot(id) {
  for (const shot of shots) shot.hidden = shot.id !== id;
  for (const link of links) {
    if (link.hash === '#' + id) link.setAttribute('aria-current', 'true');
    else link.removeAttribute('aria-current');
  }
}

function readHash() {
  const shot = shots.find(item => '#' + item.id === location.hash);
  if (shot) showShot(shot.id);
}

showShot('library');
readHash();
window.addEventListener('hashchange', readHash);
for (const link of links) {
  link.addEventListener('click', event => {
    if (event.metaKey || event.ctrlKey || event.shiftKey || event.altKey) return;
    event.preventDefault();
    showShot(link.hash.slice(1));
    history.replaceState(null, '', link.hash);
  });
}

document.querySelector('#sample-help').hidden = false;
const words = document.querySelectorAll('[data-word]');
function highlight(key) {
  for (const word of words) word.classList.toggle('selected', word.dataset.word === key);
}

for (const word of words) {
  word.disabled = false;
  const match = [...words].find(other => other !== word && other.dataset.word === word.dataset.word);
  word.setAttribute('aria-label', word.textContent + ' / ' + match.textContent);
  word.addEventListener('pointerenter', () => highlight(word.dataset.word));
  word.addEventListener('focus', () => highlight(word.dataset.word));
  word.addEventListener('click', () => {
    highlight(word.dataset.word);
    if (!window.speechSynthesis) return;
    const voice = new SpeechSynthesisUtterance(word.textContent);
    voice.lang = word.closest('[lang]').lang === 'pl' ? 'pl-PL' : 'en-US';
    speechSynthesis.cancel();
    speechSynthesis.speak(voice);
  });
}

const copy = document.querySelector('[data-copy]');
if (navigator.clipboard) {
  copy.hidden = false;
  copy.addEventListener('click', async () => {
    const command = document.querySelector('.cmd code');
    const status = document.querySelector('.copy-status');
    try {
      await navigator.clipboard.writeText(command.textContent);
      status.textContent = 'Commands copied.';
    } catch {
      const range = document.createRange();
      range.selectNodeContents(command);
      const selection = window.getSelection();
      selection.removeAllRanges();
      selection.addRange(range);
      status.textContent = 'Commands selected. Use your device’s copy command.';
    }
  });
}
