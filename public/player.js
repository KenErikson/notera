// MIDI times are in score seconds. The audio clock advances in real seconds.
export function player(toolkit, follow) {
  const midi = new window.Midi(Uint8Array.from(atob(toolkit.renderToMIDI()), c => c.charCodeAt(0)));
  const notes = midi.tracks.flatMap(track => track.notes).sort((a,b) => a.time - b.time);
  if (!notes.length || !Number.isFinite(midi.duration)) throw new Error("No playable notes");
  const play = document.querySelector("#play");
  const speed = document.querySelector("#speed");
  const seek = document.querySelector("#seek");
  const clock = document.querySelector("#clock");
  seek.max = midi.duration;
  let audio, output, timer, startTime, cursor;
  let position = 0;
  let rate = 1;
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
      const note = document.getElementById(id);
      if (!note) continue;
      note.classList.add("playing");
      const bounds = note.getBoundingClientRect();
      if (playing && (bounds.bottom > innerHeight || bounds.top < document.querySelector("#stage").getBoundingClientRect().top)) {
        note.scrollIntoView({block:"center",inline:"nearest"});
      }
    }
  }

  function sound(note, now) {
    const begin = Math.max(now, note.time);
    const end = Math.min(note.time + note.duration, loopEnd ?? midi.duration);
    if (end <= begin) return;
    const when = startTime + (begin - position) / rate;
    const release = startTime + (end - position) / rate;
    const voice = audio.createOscillator();
    voice.type = "triangle";
    voice.frequency.value = 440 * 2 ** ((note.midi - 69) / 12);
    const gain = audio.createGain();
    gain.gain.setValueAtTime(0, when);
    gain.gain.linearRampToValueAtTime(.14 * note.velocity, Math.min(when + .008, release));
    gain.gain.setTargetAtTime(0, release, .017);
    voice.connect(gain).connect(output);
    voice.start(when);
    voice.stop(release + .09);
  }

  function tick() {
    const now = time();
    if (loopEnd !== null && now >= loopEnd) {
      jump(loopStart);
      return;
    }
    if (now >= midi.duration) {
      pause();
      position = 0;
      updateClock(0);
      return;
    }
    while (cursor < notes.length && notes[cursor].time < now + .18 * rate) {
      sound(notes[cursor++], now);
    }
    display(now);
  }

  function pause() {
    if (!playing) return;
    position = time();
    playing = false;
    clearInterval(timer);
    output.disconnect();
    play.textContent = "Play";
    document.querySelectorAll(".playing").forEach(note => note.classList.remove("playing"));
  }

  function start() {
    audio ??= new AudioContext();
    audio.resume();
    output = audio.createDynamicsCompressor();
    output.connect(audio.destination);
    if (loopEnd !== null && (position < loopStart || position >= loopEnd)) position = loopStart;
    else if (position >= midi.duration) position = 0;
    previousPage = 0;
    startTime = audio.currentTime;
    cursor = 0;
    playing = true;
    play.textContent = "Pause";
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

  play.onclick = () => playing ? pause() : start();
  speed.onchange = () => {
    const resume = playing;
    pause();
    rate = Number(speed.value) / 100;
    if (resume) start();
  };
  seek.oninput = () => jump(Number(seek.value));
  document.querySelector("#restart").onclick = () => jump(loopStart ?? 0);
  document.querySelector("#paper").addEventListener("click", event => {
    const note = event.target.closest(".note");
    if (note) {
      const ms = toolkit.getTimeForElement(note.id);
      if (ms >= 0) jump(ms / 1000);
    }
  });
  document.addEventListener("keydown", event => {
    if (event.code === "Space" && !event.target.matches("input,button,select,textarea,a")) {
      event.preventDefault();
      play.click();
    }
  });
  window.addEventListener("pagehide", pause);
  document.querySelector("#transport").hidden = false;
  updateClock(0);
  return pause;
}
