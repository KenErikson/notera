const panel = document.querySelector("#practice-tools");
const toggle = document.querySelector("#practice");
const click = document.querySelector("#click-track");
const bpm = document.querySelector("#bpm");
const tap = document.querySelector("#tap");
let audio, timer, nextBeat;
let taps = [];

toggle.onclick = () => {
  panel.hidden = !panel.hidden;
  toggle.setAttribute("aria-expanded", !panel.hidden);
};

function schedule() {
  // Queue short clicks on the Web Audio clock to avoid drifting with UI timers.
  const seconds = 60 / Math.min(240, Math.max(30, bpm.valueAsNumber || 80));
  nextBeat = Math.max(audio.currentTime, nextBeat);
  while (nextBeat < audio.currentTime + .08) {
    const tone = audio.createOscillator();
    tone.frequency.value = 1200;
    const gain = audio.createGain();
    gain.gain.setValueAtTime(.18, nextBeat);
    gain.gain.exponentialRampToValueAtTime(.001, nextBeat + .04);
    tone.connect(gain).connect(audio.destination);
    tone.start(nextBeat);
    tone.stop(nextBeat + .045);
    nextBeat += seconds;
  }
}

function stop() {
  clearInterval(timer);
  timer = null;
  click.setAttribute("aria-pressed", "false");
  click.textContent = "Metronome";
  toggle.textContent = "Practice";
}

click.onclick = () => {
  if (timer) return stop();
  audio ??= new AudioContext();
  audio.resume();
  nextBeat = audio.currentTime;
  click.setAttribute("aria-pressed", "true");
  click.textContent = "Stop click";
  toggle.textContent = "Practice •";
  schedule();
  timer = setInterval(schedule, 30);
};
bpm.onchange = () => {
  bpm.value = Math.max(30, Math.min(240, Math.round(bpm.valueAsNumber || 80)));
};
tap.onclick = () => {
  const now = performance.now();
  if (now - taps.at(-1) > 2200) taps = [];
  taps.push(now);
  if (taps.length > 6) taps.shift();
  if (taps.length > 1) {
    bpm.value = 60000 * (taps.length - 1) / (now - taps[0]);
    bpm.onchange();
  }
};
window.addEventListener("pagehide", stop);
