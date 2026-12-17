export function addTempoButtons(input, name, slowerId, fasterId) {
  function button(id, delta) {
    const control = document.createElement("button");
    control.id = id;
    control.type = "button";
    control.textContent = delta < 0 ? "−" : "+";
    const direction = delta < 0 ? "Decrease" : "Increase";
    control.setAttribute("aria-label", `${direction} ${name} to the ${delta < 0 ? "previous" : "next"} multiple of 5 BPM`);
    control.onclick = () => {
      const round = delta > 0 ? Math.floor : Math.ceil;
      const bpm = input.valueAsNumber || Number(input.defaultValue);
      const next = round(bpm / 5) * 5 + delta;
      input.value = Math.max(Number(input.min), Math.min(input.max || Infinity, next));
      input.dispatchEvent(new Event("change", {bubbles:true}));
    };
    return control;
  }
  input.before(button(slowerId, -5));
  input.after(button(fasterId, 5));
}
