import { addTempoButtons } from "./tempo.js";

const panel = document.querySelector("#practice-tools");
const toggle = document.querySelector("#practice");
const click = document.querySelector("#click-track");
const bpm = document.querySelector("#bpm");
const tap = document.querySelector("#tap");
let audio, timer, nextBeat, output, changePlaybackTempo;
let following = false;
let tempo = 120;
let manual = false;
let taps = [];

export function audioClock() {
  return audio ??= new AudioContext();
}

export function setTempo(value) {
  if (!Number.isFinite(value) || value <= 0) return;
  const changed = tempo !== value;
  tempo = value;
  if (changed && timer && !following) followPlayback(false);
  if (document.activeElement !== bpm) bpm.value = Math.max(1, Math.round(value));
}

export function bindTempo(handler) {
  changePlaybackTempo = handler;
  if (manual) handler(tempo);
}

export function usePdfTempo(value) {
  if (!manual) setTempo(value);
}

export function manualTempo() {
  return manual ? tempo : null;
}

// Disconnect queued clicks before seeking, changing rate or switching clocks.
export function followPlayback(active) {
  following = active;
  output?.disconnect();
  output = null;
  nextBeat = undefined;
  if (timer && !active) nextBeat = audio.currentTime + 60 / tempo;
}

function beat(when) {
  if (!output) {
    output = audio.createGain();
    output.connect(audio.destination);
  }
  const tone = audio.createOscillator();
  tone.frequency.value = 1200;
  const gain = audio.createGain();
  gain.gain.setValueAtTime(.18, when);
  gain.gain.exponentialRampToValueAtTime(.001, when + .04);
  tone.connect(gain).connect(output);
  tone.start(when);
  tone.stop(when + .045);
}

// Map quarter-note boundaries through the same MIDI tempo map as the piano.
export function scheduleBeats(header, now, position, until, audioTime) {
  if (!timer) return;
  nextBeat ??= Math.ceil(header.secondsToTicks(Math.max(position, now - .05)) / header.ppq);
  while (Number.isFinite(nextBeat)) {
    const seconds = header.ticksToSeconds(nextBeat * header.ppq);
    if (!Number.isFinite(seconds) || seconds >= until) break;
    if (seconds >= now - .05) beat(Math.max(audio.currentTime, audioTime(seconds)));
    nextBeat++;
  }
}

toggle.onclick = () => {
  panel.hidden = !panel.hidden;
  toggle.setAttribute("aria-expanded", !panel.hidden);
};

function schedule() {
  if (following) return;
  nextBeat = Math.max(audio.currentTime, nextBeat ?? 0);
  while (nextBeat < audio.currentTime + .08) {
    beat(nextBeat);
    nextBeat += Math.max(.01, 60 / tempo);
  }
}

function stop() {
  clearInterval(timer);
  timer = null;
  followPlayback(following);
  click.setAttribute("aria-pressed", "false");
  click.textContent = "Metronome";
  toggle.textContent = "Practice";
}

click.onclick = () => {
  if (timer) return stop();
  audioClock().resume();
  nextBeat = undefined;
  click.setAttribute("aria-pressed", "true");
  click.textContent = "Stop click";
  toggle.textContent = "Practice •";
  schedule();
  timer = setInterval(schedule, 30);
};
bpm.onchange = () => {
  if (!Number.isFinite(bpm.valueAsNumber)) {
    bpm.value = Math.round(tempo);
    return;
  }
  manual = true;
  bpm.value = Math.max(30, Math.min(240, Math.round(bpm.valueAsNumber)));
  setTempo(bpm.valueAsNumber);
  changePlaybackTempo?.(tempo);
};
// Keep the buttons outside the label so tapping them only changes the tempo.
const tempoGroup = document.createElement("div");
tempoGroup.className = "group";
bpm.parentElement.replaceWith(tempoGroup);
bpm.setAttribute("aria-label", "Metronome BPM");
tempoGroup.append(bpm, " BPM");
addTempoButtons(bpm, "metronome tempo", "metronome-slower", "metronome-faster");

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
