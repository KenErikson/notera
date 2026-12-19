import { addTempoButtons } from "./tempo.js";

import { audioClock, bindTempo, followPlayback, scheduleBeats, setTempo } from "./practice.js?v=11";

export function readMidi(toolkit) {
  return new window.Midi(Uint8Array.from(atob(toolkit.renderToMIDI()), c => c.charCodeAt(0)));
}

export function scoreTempo(midi, seconds) {
  return midi.header.tempos.findLast(tempo => tempo.time <= seconds)?.bpm ?? 120;
}

// MIDI times are in score seconds. The audio clock advances in real seconds.
export function player(toolkit, follow, canScroll) {
  const midi = readMidi(toolkit);
  const notes = midi.tracks.flatMap(track => track.notes).sort((a,b) => a.time - b.time);
  if (!notes.length || !Number.isFinite(midi.duration)) throw new Error("No playable notes");
  const play = document.querySelector("#play");
  const clock = document.querySelector("#clock");
  // Older reader templates wrap the speed input or percentage menu in a label.
  let controls = document.querySelector("#speed-controls");
  if (!controls) {
    controls = document.createElement("div");
    controls.id = "speed-controls";
    controls.className = "group";
    const legacy = document.querySelector("#speed");
    if (legacy) (legacy.closest("label, .group") || legacy).replaceWith(controls);
    else clock.after(controls);
  }
  controls.innerHTML = `
    <label for="speed">BPM</label>
    <input id="speed" type="number" min="1" step="1">
  `;
  const speed = controls.querySelector("#speed");
  const seek = document.querySelector("#seek");
  seek.max = midi.duration;
  let audio, master, output, timer, startTime, cursor;
  // A running server can still be rendering the previous reader template.
  let volume = document.querySelector("#volume");
  if (!volume) {
    const label = document.createElement("label");
    label.className = "group";
    volume = document.createElement("input");
    volume.id = "volume";
    volume.type = "range";
    volume.value = "100";
    label.append("Volume ", volume);
    document.querySelector("#transport").append(label);
  }
  const volumeKey = "notera-volume";
  try {
    volume.value = localStorage.getItem(volumeKey) ?? volume.value;
  } catch {} // Playback also works when browser storage is blocked.
  const level = () => (volume.valueAsNumber / 100) ** 2;
  volume.oninput = () => {
    if (master) master.gain.setTargetAtTime(level(), audio.currentTime, .01);
    try { localStorage.setItem(volumeKey, volume.value); } catch {}
  };
  const samples = new Map();
  let loading = false;
  let position = 0;
  let rate = 1;
  // Scale the whole performance while showing the tempo at the playhead.
  function showTempo(seconds) {
    const current = scoreTempo(midi, seconds) * rate;
    setTempo(current);
    if (document.activeElement !== speed) speed.value = Math.max(1, Math.round(current));
  }
  let playing = false;
  let previousPage = 0;
  let loopStart = null;
  let loopEnd = null;
  const startButton = document.querySelector("#loop-start");
  const endButton = document.querySelector("#loop-end");
  const clearButton = document.querySelector("#clear-loop");
  const loopState = document.querySelector("#loop-state");
  document.querySelector("#loop-tools").hidden = false;
  const format = t => Math.floor(t/60) + ":" + String(Math.floor(t%60)).padStart(2, "0");
  const durationLabel = format(Math.ceil(midi.duration));
  function updateClock(seconds) {
    seek.value = seconds;
    showTempo(seconds);
    clock.textContent = format(seconds) + " / " + durationLabel;
  }
  function updateLoop() {
    endButton.disabled = clearButton.disabled = loopStart === null;
    loopState.textContent = loopStart === null ? "" : "A " + loopStart.toFixed(1) + "s";
    if (loopEnd !== null) loopState.textContent += " – B " + loopEnd.toFixed(1) + "s";
  }
  startButton.onclick = () => {
    loopStart = Math.min(time(),Math.max(0,midi.duration - .2));
    loopEnd = null;
    updateLoop();
  };
  endButton.onclick = () => {
    if (time() - loopStart < .2) {
      loopState.textContent = "Choose B after A.";
      return;
    }
    loopEnd = Math.min(midi.duration,time());
    updateLoop();
    jump(loopStart);
  };
  clearButton.onclick = () => {
    loopStart = loopEnd = null;
    updateLoop();
  };

  function time() {
    return playing ? position + (audio.currentTime - startTime) * rate : position;
  }

  function display(seconds) {
    updateClock(seconds);
    const active = toolkit.getElementsAtTime(Math.floor(seconds * 1000));
    if (active.page > 0 && active.page !== previousPage) {
      previousPage = active.page;
      follow(active.page);
    }
    for (const note of document.querySelectorAll(".playing")) note.classList.remove("playing");
    for (const id of active.notes || []) {
      const note = document.getElementById(toolkit.getNotatedIdForElement(id));
      if (!note) continue;
      note.classList.add("playing");
      const bounds = note.getBoundingClientRect();
      const stage = document.querySelector("#stage").getBoundingClientRect();
      if (playing && canScroll() && note.closest("#paper") && (bounds.bottom > stage.bottom || bounds.top < stage.top)) {
        note.scrollIntoView({block:"center",inline:"nearest"});
      }
    }
  }

  // The stereo recordings span A0–C8 in minor thirds.
  function sampleFor(note) {
    const key = Math.max(21, Math.min(108, Math.round(note.midi / 3) * 3));
    const layer = Math.max(4, Math.round(note.velocity * 4) * 4);
    const id = key + "-" + layer;
    if (!samples.has(id)) samples.set(id, { id, key, layer });
    return samples.get(id);
  }

  async function prepare() {
    if (!audio) {
      audio = audioClock();
      master = audio.createGain();
      master.gain.value = level();
      master.connect(audio.destination);
    }
    audio.resume();
    loading = true;
    play.textContent = "Cancel loading";
    for (const note of notes) sampleFor(note);
    await Promise.all(Array.from(samples.values(), async sample => {
      if (sample.buffer) return;
      sample.pending ??= fetch("/vendor/piano/" + sample.id + ".ogg")
        .then(response => {
          if (!response.ok) throw new Error(response.statusText);
          return response.arrayBuffer();
        })
        .then(bytes => audio.decodeAudioData(bytes))
        .catch(error => console.warn("Piano sample unavailable", sample.id, error));
      sample.buffer = await sample.pending;
    }));
    if (!loading) return;
    loading = false;
    start();
  }

  function sound(note, now) {
    const begin = Math.max(now, note.time);
    const end = Math.min(note.time + note.duration, loopEnd ?? midi.duration);
    if (end <= begin) return;
    const when = startTime + (begin - position) / rate;
    const release = startTime + (end - position) / rate;
    const {buffer, key, layer} = sampleFor(note);
    const gain = audio.createGain();
    let voice;
    if (buffer) {
      voice = audio.createBufferSource();
      voice.buffer = buffer;
      voice.playbackRate.value = 2 ** ((note.midi - key) / 12);
      // The recordings already capture the loudness of each strike.
      gain.gain.value = .72 * note.velocity * 16 / layer;
    } else {
      // Keep playback available on browsers without Ogg decoding.
      voice = audio.createOscillator();
      voice.type = "triangle";
      voice.frequency.value = 440 * 2 ** ((note.midi - 69) / 12);
      gain.gain.setValueAtTime(0, when);
      gain.gain.linearRampToValueAtTime(.14 * note.velocity, Math.min(when + .008, release));
    }
    const decay = note.midi < 48 ? .11 : .075;
    gain.gain.setTargetAtTime(0, release, decay);
    voice.connect(gain).connect(output);
    voice.start(when);
    voice.stop(release + 8 * decay);
  }

  function tick() {
    const now = time();
    if (loopEnd !== null && now >= loopEnd) {
      jump(loopStart);
      return;
    }
    if (now >= midi.duration) {
      pause(true);
      position = 0;
      updateClock(0);
      return;
    }
    while (cursor < notes.length && notes[cursor].time < now + .18 * rate) {
      sound(notes[cursor++], now);
    }
    scheduleBeats(midi.header, now, position, Math.min(now + .18 * rate, loopEnd ?? midi.duration),
      seconds => startTime + (seconds - position) / rate);
    display(now);
  }

  function pause(finished = false) {
    loading = false;
    play.textContent = "Play";
    if (!playing) return;
    position = time();
    playing = false;
    clearInterval(timer);
    followPlayback(false);
    const bus = output;
    if (!finished) bus.gain.setTargetAtTime(0, audio.currentTime, .005);
    setTimeout(() => bus.disconnect(), finished ? 1000 : 50);
    document.querySelectorAll(".playing").forEach(note => note.classList.remove("playing"));
  }

  function start() {
    output = audio.createGain();
    const compressor = audio.createDynamicsCompressor();
    compressor.threshold.value = -10;
    compressor.knee.value = 10;
    compressor.ratio.value = 4;
    output.connect(compressor).connect(master);
    if (loopEnd !== null && (position < loopStart || position >= loopEnd)) position = loopStart;
    else if (position >= midi.duration) position = 0;
    previousPage = 0;
    startTime = audio.currentTime;
    cursor = 0;
    playing = true;
    play.textContent = "Pause";
    followPlayback(true);
    timer = setInterval(tick, 40);
    tick();
  }

  function jump(seconds) {
    const resume = playing;
    pause();
    position = seconds;
    previousPage = 0;
    if (resume) start();
    else display(position);
  }

  play.onclick = () => playing || loading ? pause() : prepare();
  speed.onblur = () => showTempo(time());
  addTempoButtons(speed, "playback tempo", "slower", "faster");
  speed.onchange = applySpeed;
  function applySpeed() {
    const bpm = speed.valueAsNumber;
    if (!speed.validity.valid || !Number.isFinite(bpm)) {
      speed.value = Math.max(1, Math.round(scoreTempo(midi, time()) * rate));
      return;
    }
    changeTempo(bpm);
  }
  const requested = Number(new URLSearchParams(location.search).get("bpm"));
  if (requested >= 30 && requested <= 240) changeTempo(requested);
  bindTempo(changeTempo);
  function changeTempo(bpm) {
    const resume = playing;
    pause();
    rate = bpm / scoreTempo(midi, position);
    showTempo(position);
    if (resume) start();
  }
  seek.oninput = () => jump(Number(seek.value));
  document.querySelector("#restart").onclick = () => jump(loopStart ?? 0);
  document.querySelector("#stage").addEventListener("click", event => {
    const note = event.target.closest(".note");
    if (note) {
      const ms = toolkit.getTimeForElement(note.id);
      // Score and MIDI onsets can differ by a few milliseconds. Seek just
      // inside the note so the previous note isn't highlighted or retriggered.
      if (ms >= 0) {
        const onset = ms / 1000;
        jump(onset + Math.min(.005, Math.max(0, midi.duration - onset) / 2));
      }
    }
  });
  document.addEventListener("keydown", event => {
    if (event.code === "Space" && !event.target.matches("input,button,select,textarea,a")) {
      event.preventDefault();
      play.click();
    }
  });
  window.addEventListener("pagehide", () => pause());
  document.querySelector("#transport").hidden = false;
  updateClock(0);
  return pause;
}
