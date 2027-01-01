(function (players, order, pictures) {
  for (const player of players) {
    player.dataset.on = "";
    const [image, button, slider, again] = ["img", "button", "input", "label input"].map((s) => player.querySelector(s));
    let timer = null;
    const show = () => { image.src = "data:image/png;base64," + pictures[order[slider.value][0]]; };
    const stop = () => { clearTimeout(timer); timer = null; button.textContent = "\u25b6"; button.ariaLabel = "play"; };
    const wait = () => { timer = setTimeout(next, order[slider.value][1]); };
    const next = () => {
      if (+slider.value < order.length - 1) slider.value = +slider.value + 1;
      else if (again.checked) slider.value = 0;
      else return stop();
      show();
      wait();
    };
    const play = () => {
      if (+slider.value === order.length - 1) { slider.value = 0; show(); }
      button.textContent = "\u275a\u275a";
      button.ariaLabel = "pause";
      wait();
    };
    button.onclick = () => (timer === null ? play() : stop());
    slider.oninput = () => { stop(); show(); };
    show();
    if (!matchMedia("(prefers-reduced-motion: reduce)").matches) play();
  }
})