// Tells the player what to do now and with which buttons, and when a name is
// crossed off. Loaded by index.html, whose script calls it.
const ui = (() => {
  const get = (id) => document.getElementById(id);
  // A prompt is its key caps, then what they do. "*" marks the one that matters.
  const prompts = {
    keys: {
      out: [["W A S D", "Prowl"], ["Shift", "Run"], ["C", "Creep"], ["Space", "Jump · hold to pounce"], ["R", "Roar"], ["Drag", "Look"], ["Esc", "Menu"]],
      window: [["Mouse", "Look"], ["*Space", "Hiss"], ["E", "Tap glass"], ["M", "Meow"], ["R", "Roar"], ["S", "Leave"], ["Esc", "Menu"]],
    },
    pad: {
      out: [["L stick", "Prowl"], ["RT", "Run"], ["B", "Creep"], ["A", "Jump · hold to pounce"], ["Y", "Roar"], ["R stick", "Look"], ["≡", "Menu"]],
      window: [["L stick", "Look"], ["*A", "Hiss"], ["X", "Tap glass"], ["RB", "Meow"], ["Y", "Roar"], ["L stick ↓", "Leave"], ["≡", "Menu"]],
    },
  };
  let device = "keys";
  let where = "out";
  let next = null; // the nearest village with names left
  let timed = true;
  let finished = false; // scared one at this window
  let hour = -1;

  const NUMBERS = ["No", "One", "Two", "Three", "Four", "Five", "Six", "Seven", "Eight", "Nine", "Ten", "Eleven", "Twelve"];
  const spell = (n) => NUMBERS[n] ?? String(n);
  const MIDNIGHT_TO_SUNRISE = 609; // minutes

  function cap(text) {
    const main = text.startsWith("*");
    return Object.assign(document.createElement("kbd"), { textContent: main ? text.slice(1) : text, className: main ? "main" : "" });
  }

  // The mitten that has been knitted so far, in whole rows from the cuff up.
  const mitten = (done, scale) => YuleCat.garment("mitten", { done, scale });
  let rows = -1;
  function knit(done, all) {
    if (done / all === rows) return;
    rows = done / all;
    get("mitten").innerHTML = mitten(rows, 0.42);
  }

  // What they would see from inside the next house: nothing, eyes, or the cat.
  let seen = "";
  function look() {
    const far = where === "window" || next?.way === "here" ? 0 : next ? next.far : Infinity;
    const stage = far === 0 ? "here" : far <= 2 ? "near" : far < Infinity ? "far" : "none";
    if (stage === seen) return;
    seen = stage;
    const { cat } = YuleCat;
    get("window").className = stage;
    get("window").querySelector("i").innerHTML = { here: cat.face(150), near: cat.face(80), far: cat.eyes(50), none: "" }[stage];
    get("near").textContent = { here: "Here", near: "Near", far: "Far", none: "Not here" }[stage];
  }

  function draw() {
    get("keys").replaceChildren(...prompts[device][where].map(([keys, does]) => {
      const item = document.createElement("span");
      const caps = keys === "W A S D" ? keys.split(" ") : [keys];
      if (keys.startsWith("*")) item.className = "main";
      item.append(...caps.map(cap), Object.assign(document.createElement("em"), { textContent: does }));
      return item;
    }));
    aim();
  }

  function aim() {
    const creep = device === "pad" ? "B" : "C";
    let goal = "";
    if (where === "window" && finished) {
      goal = `Done here. ${device === "pad" ? "Pull down to" : "Press S to"} slink away.`;
    } else if (where === "window") {
      goal = "Find the child in patched grey. When they look at you, hiss.";
    } else if (next?.way === "here") {
      goal = `Hold ${creep} and creep up to a lit window.`;
    } else if (next) {
      goal = `Follow the light to ${next.village}, ${next.way.replaceAll(" ", "\u00a0")}`;
    }
    get("objective").textContent = goal;
    get("objective").hidden = !goal;
    look();
  }

  function banner(name, left) {
    finished = where === "window";
    aim();
    const at = get("banner");
    at.replaceChildren(`${name} is terrified`, Object.assign(document.createElement("span"),
      { textContent: left ? `${spell(left)} still to scare` : "The list is done" }));
    at.insertAdjacentHTML("beforeend", YuleCat.knit(YuleCat.band("teeth", 48)));
    at.classList.add("shown");
    clearTimeout(banner.gone);
    banner.gone = setTimeout(() => at.classList.remove("shown"), 3200);
  }

  function use(to) {
    if (to === device) return;
    device = to;
    draw();
  }
  addEventListener("keydown", () => use("keys"));
  addEventListener("mousedown", () => use("keys"));

  return {
    atWindow(is) {
      const to = is ? "window" : "out";
      if (to === where && get("keys").childElementCount) return;
      where = to;
      finished = false;
      draw();
    },
    // The gamepad, as the game reads it each frame.
    pad(p) {
      if (p.buttons.some((b) => b.pressed) || p.axes.some((a) => Math.abs(a) > 0.5)) use("pad");
    },
    // The list as the game sends it; see names() in index.html.
    list(text) {
      let village, way, done = 0, all = 0, best = Infinity;
      next = null;
      for (const line of text.split("\n").filter(Boolean)) {
        if (line.startsWith("=")) {
          [village, way] = line.slice(1).split("\t");
          const far = way === "here" ? 0 : way ? parseFloat(way.replace(/^\D+/, "")) : Infinity;
          if (far < best) { best = far; next = { village, way, far }; }
        } else {
          all++;
          if (line.startsWith("-")) done++;
        }
      }
      get("count").replaceChildren(Object.assign(document.createElement("b"), { textContent: done }), `of ${all} scared`);
      knit(done, all || 1);
      for (const li of get("names").querySelectorAll(".village")) {
        li.classList.toggle("next", li.firstChild.textContent === next?.village);
      }
      aim();
      return { done, all };
    },
    banner,
    // The meter under the goal, and what has just come off it.
    grace(left, why) {
      const before = Number(get("left").textContent);
      get("left").textContent = left;
      if (!why || left >= before) return;
      const lost = get("lost");
      lost.textContent = `${why}. ${before - left} grace gone.`;
      // Starts its time again if the last one is still up.
      lost.classList.remove("hit");
      void lost.offsetWidth;
      lost.classList.add("hit");
    },
    // How much of the night has gone, towards sunrise at 10:09.
    sun(minutes, free) {
      if (timed === free) get("sun").hidden = !(timed = !free);
      const now = Math.min(Math.floor(minutes / 60), 10);
      if (!timed || now === hour) return;
      hour = now;
      get("stick").innerHTML = Array.from({ length: 11 }, (_, i) =>
        `<li class="${i < now ? "cut" : i === now ? "now" : ""}">${i || 12}</li>`).join("") + `<li class="last">${YuleCat.cat.eyes(46)}</li>`;
      const left = Math.round((MIDNIGHT_TO_SUNRISE - now * 60) / 60);
      get("hours").textContent = left > 0 ? `${spell(left)} ${left === 1 ? "hour" : "hours"} to sunrise` : "The sun is coming up";
    },
    // The share of the game that has come down, in rows of a mitten.
    loading(share) {
      const row = Math.floor(share * 28);
      if (!get("loom") || row === ui.row) return;
      ui.row = row;
      get("loom").innerHTML = mitten(row / 28, 0.8);
    },
    // The plate for the last page: the cat is still there if anyone was missed.
    morning(scared, of) {
      get("ending").innerHTML = YuleCat.scene({ cat: scared < of, kid: true, snow: true });
    },
    spell,
    // Fills in the drawings once the page is there.
    start() {
      YuleCat.fill();
      this.loading(0);
    },
  };
})();
