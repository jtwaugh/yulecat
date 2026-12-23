// Every sound is made here from noise and simple waves; there are no recordings.
// The game asks for them by name; see crates/game/src/visit.rs. The wind, the
// purr, the paws and the music follow how things stand; see `ambience` below.
(() => {
  let audio = null;
  let still = 0; // until when everything but the scare itself holds its breath
  let out = null;
  let noise = null;

  let volume = 1;
  window.setVolume = (to) => {
    volume = to;
    if (out) out.gain.value = 0.6 * volume;
  };

  // Browsers let a page make a sound only once the player has done something.
  function wake() {
    if (!audio) {
      audio = new AudioContext();
      const squash = audio.createDynamicsCompressor();
      out = audio.createGain();
      out.gain.value = 0.6 * volume;
      out.connect(squash).connect(audio.destination);
      noise = audio.createBuffer(1, audio.sampleRate * 2, audio.sampleRate);
      const data = noise.getChannelData(0);
      for (let i = 0; i < data.length; i++) data[i] = Math.random() * 2 - 1;
    }
    if (audio.state === "suspended") audio.resume();
  }
  for (const type of ["pointerdown", "keydown"]) addEventListener(type, wake, { capture: true });

  // Follows points of [seconds, value] from `at`.
  function trace(param, at, points) {
    param.setValueAtTime(points[0][1], at + points[0][0]);
    for (const [t, value] of points.slice(1)) param.linearRampToValueAtTime(value, at + t);
  }
  function through(source, at, loud, filter, to = out) {
    const gain = audio.createGain();
    gain.gain.value = 0;
    trace(gain.gain, at, loud);
    let last = source;
    if (filter) {
      const f = audio.createBiquadFilter();
      f.type = filter.type;
      f.Q.value = filter.q ?? 1;
      trace(f.frequency, at, filter.hz);
      last = last.connect(f);
    }
    last.connect(gain).connect(to);
    source.start(at);
    source.stop(at + loud.at(-1)[0] + 0.05);
  }
  function hush(at, loud, filter, to) {
    const source = audio.createBufferSource();
    source.buffer = noise;
    source.loop = true;
    source.loopStart = Math.random();
    through(source, at, loud, filter, to);
  }
  function tone(at, type, hz, loud, filter, wobble, to) {
    const source = audio.createOscillator();
    source.type = type;
    trace(source.frequency, at, hz);
    if (wobble) {
      const by = audio.createOscillator();
      const depth = audio.createGain();
      by.frequency.value = wobble[0];
      depth.gain.value = wobble[1];
      by.connect(depth).connect(source.frequency);
      by.start(at);
      by.stop(at + loud.at(-1)[0] + 0.05);
    }
    through(source, at, loud, filter, to);
  }

  function roar(at, loud, long, to) {
    const swell = (v) => [[0, 0], [0.08, v * loud], [long * 0.55, v * loud * 0.8], [long, 0]];
    const throat = { type: "lowpass", q: 3, hz: [[0, 300], [0.2, 1100], [long, 220]] };
    tone(at, "sawtooth", [[0, 70], [0.2, 118], [long, 42]], swell(0.7), throat, [27, 22], to);
    tone(at, "sawtooth", [[0, 104], [0.25, 171], [long, 60]], swell(0.4), throat, [33, 30], to);
    hush(at, swell(0.8), { type: "bandpass", q: 0.8, hz: [[0, 300], [0.25, 900], [long, 200]] }, to);
  }

  const sounds = {
    roar: (at) => roar(at, 1, 1.5),
    // Out in the open it comes back off the mountain.
    "far roar"(at) {
      roar(at, 0.9, 1.9);
      const far = audio.createBiquadFilter();
      far.type = "lowpass";
      far.frequency.value = 420;
      far.connect(out);
      roar(at + 1.3, 0.3, 2.2, far);
      roar(at + 2.5, 0.14, 2.6, far);
      hush(at + 0.4, [[0, 0], [0.8, 0.12], [3, 0]], { type: "lowpass", hz: [[0, 500], [3, 120]] });
    },
    hiss(at) {
      hush(at, [[0, 0], [0.03, 0.8], [0.35, 0.5], [0.6, 0]], { type: "bandpass", q: 0.7, hz: [[0, 3200], [0.1, 6200], [0.6, 3600]] });
      tone(at, "sawtooth", [[0, 160], [0.3, 90]], [[0, 0], [0.03, 0.12], [0.3, 0]], { type: "lowpass", hz: [[0, 700], [0.3, 300]] }, [40, 30]);
    },
    // Small and sorry: it rises, then sags.
    meow(at) {
      tone(at, "sawtooth", [[0, 520], [0.22, 700], [0.85, 390]], [[0, 0], [0.09, 0.22], [0.5, 0.17], [0.88, 0]], { type: "bandpass", q: 2.2, hz: [[0, 2100], [0.25, 1500], [0.88, 620]] }, [6, 14]);
      tone(at, "sine", [[0, 520], [0.22, 700], [0.85, 390]], [[0, 0], [0.09, 0.12], [0.88, 0]], null, [6, 14]);
    },
    tap(at) {
      for (const t of [0.09, 0.32, 0.55]) {
        tone(at + t, "sine", [[0, 2900], [0.05, 2500]], [[0, 0.5], [0.09, 0]]);
        tone(at + t, "triangle", [[0, 5200], [0.03, 4900]], [[0, 0.25], [0.04, 0]]);
      }
    },
    gasp(at) {
      hush(at, [[0, 0], [0.16, 0.22], [0.22, 0]], { type: "bandpass", q: 2.5, hz: [[0, 900], [0.2, 2300]] });
    },
    // The lamp sputters and everything else stops: see `still`.
    hush(at) {
      still = at + 0.72;
      hush(at, [[0, 0], [0.02, 0.1], [0.09, 0.02], [0.14, 0.08], [0.24, 0]], { type: "bandpass", q: 2, hz: [[0, 1800], [0.24, 500]] });
    },
    // The frozen moment first, then all of it.
    yelp(at) {
      const pitch = 1 + Math.random() * 0.25;
      tone(at + 0.14, "sawtooth", [[0, 420 * pitch], [0.1, 1150 * pitch], [0.42, 640 * pitch]], [[0, 0], [0.03, 0.38], [0.3, 0.3], [0.45, 0]], { type: "bandpass", q: 1.2, hz: [[0, 900], [0.1, 1900], [0.45, 1100]] }, [21, 45]);
      hush(at + 0.63, [[0, 0], [0.02, 0.4], [0.16, 0]], { type: "lowpass", hz: [[0, 500], [0.16, 120]] });
    },
    // Lantern bells: something is ahead.
    bells(at) {
      [1320, 1760].forEach((hz, i) => tone(at + i * 0.13, "sine", [[0, hz], [0.4, hz]], [[0, 0], [0.01, 0.16], [0.5, 0]]));
    },
    sleigh(at) {
      for (let i = 0; i < 14; i++) {
        const hz = 2300 + (i % 3) * 260;
        tone(at + i * 0.11, "triangle", [[0, hz], [0.08, hz]], [[0, 0], [0.005, i % 2 ? 0.07 : 0.13], [0.09, 0]]);
      }
    },
    feat(at) {
      hush(at, [[0, 0], [0.12, 0.25], [0.5, 0]], { type: "bandpass", q: 0.8, hz: [[0, 500], [0.2, 2400], [0.5, 900]] });
      [659, 880].forEach((hz, i) => tone(at + 0.05 + i * 0.1, "triangle", [[0, hz], [0.3, hz]], [[0, 0], [0.01, 0.18], [0.35, 0]]));
    },
    caught(at) {
      sounds.yelp(at);
      sounds.feat(at + 0.4);
    },
    // Poles and stones.
    clatter(at) {
      hush(at, [[0, 0.7], [0.2, 0]], { type: "lowpass", hz: [[0, 900], [0.2, 150]] });
      for (let i = 0; i < 7; i++) {
        const hz = 240 + Math.random() * 380;
        tone(at + i * 0.07 + Math.random() * 0.04, "triangle", [[0, hz], [0.07, hz * 0.7]], [[0, 0.32 - i * 0.035], [0.08, 0]]);
      }
    },
    "quick knit": (at) => sounds.knit(at, 0.5),
    knit(at, long = 1.2) {
      // Needles, faster and faster.
      let t = 0;
      for (let i = 0; t < long; i++) {
        const hz = (i % 2 ? 1900 : 2350) * (1 + t * 0.12);
        tone(at + t, "square", [[0, hz], [0.02, hz * 0.8]], [[0, 0.11], [0.028, 0]], { type: "bandpass", q: 4, hz: [[0, hz], [0.03, hz]] });
        t += Math.max(0.036, 0.1 - t * 0.09);
      }
    },
    done(at) {
      hush(at, [[0, 0.5], [0.09, 0]], { type: "lowpass", hz: [[0, 1400], [0.09, 300]] });
      [523, 659, 784, 1047].forEach((hz, i) => tone(at + 0.22 + i * 0.09, "triangle", [[0, hz], [0.5, hz]], [[0, 0], [0.01, 0.2], [0.55, 0]]));
      // And the cat is pleased.
      hush(at + 0.9, Array.from({ length: 50 }, (_, i) => [i * 0.022, i % 2 ? 0.26 * Math.sin((i / 49) * Math.PI) : 0]), { type: "lowpass", hz: [[0, 210], [1.1, 170]] });
    },
    cry(at) {
      for (const [t, hz] of [[0.35, 620], [1.15, 580], [1.95, 540], [2.7, 500]]) {
        tone(at + t, "sawtooth", [[0, hz * 0.8], [0.12, hz], [0.55, hz * 0.7]], [[0, 0], [0.08, 0.16], [0.4, 0.12], [0.6, 0]], { type: "bandpass", q: 1.6, hz: [[0, 700], [0.15, 1300], [0.6, 750]] }, [7, 26]);
      }
    },
    hide(at) {
      hush(at, [[0, 0], [0.05, 0.16], [0.22, 0]], { type: "bandpass", hz: [[0, 500], [0.2, 1500]] });
    },
    // Tin on tin, and the milk going round in it.
    pail(at) {
      for (const [t, loud] of [[0, 1], [0.19, 0.55], [0.34, 0.3]]) {
        for (const hz of [610, 1460, 2350]) tone(at + t, "triangle", [[0, hz], [0.3, hz * 0.97]], [[0, 0], [0.005, 0.13 * loud], [0.32, 0]]);
      }
      hush(at + 0.1, [[0, 0], [0.2, 0.12], [0.7, 0]], { type: "bandpass", q: 3, hz: [[0, 500], [0.3, 900], [0.7, 400]] });
    },
    // Nothing strikes it: it only takes up the hum.
    bell(at) {
      for (const [hz, loud] of [[196, 0.22], [233, 0.1], [392.5, 0.09], [587, 0.04]]) {
        tone(at, "sine", [[0, hz], [4, hz]], [[0, 0], [0.7, loud], [4, 0]], null, [3.1, hz * 0.004]);
      }
    },
    morning(at) {
      [262, 330, 392, 523].forEach((hz, i) => tone(at + i * 0.35, "triangle", [[0, hz], [4, hz]], [[0, 0], [0.6, 0.11], [3.5, 0]]));
    },
    peek(at) {
      hush(at, [[0, 0], [0.25, 0.14], [0.7, 0]], { type: "lowpass", hz: [[0, 300], [0.7, 700]] });
    },
    leave(at) {
      hush(at, [[0, 0], [0.1, 0.12], [0.4, 0]], { type: "lowpass", hz: [[0, 800], [0.4, 250]] });
    },
  };

  // ---- What goes on without being asked: wind, purr, paws and music.

  let bed = null; // everything here goes through it, so it can be hushed as one
  function loop(filter, q, to) {
    const source = audio.createBufferSource();
    source.buffer = noise;
    source.loop = true;
    const f = audio.createBiquadFilter();
    f.type = filter;
    f.Q.value = q;
    const gain = audio.createGain();
    gain.gain.value = 0;
    source.connect(f).connect(gain).connect(to);
    source.start(0, Math.random() * 2);
    return { hz: f.frequency, loud: gain.gain };
  }
  function build() {
    const all = audio.createGain();
    all.gain.value = 0;
    all.connect(out);
    const wind = loop("lowpass", 0.7, all);
    const howl = loop("bandpass", 11, all);
    // A howl never holds one note.
    const sway = audio.createOscillator();
    const depth = audio.createGain();
    sway.frequency.value = 0.23;
    depth.gain.value = 90;
    sway.connect(depth).connect(howl.hz);
    sway.start();
    // The purr is a low rumble chopped some twenty-five times a second.
    const chop = audio.createGain();
    chop.gain.value = 0.5;
    chop.connect(all);
    const purr = loop("lowpass", 1, chop);
    purr.hz.value = 240;
    const beat = audio.createOscillator();
    const half = audio.createGain();
    beat.type = "triangle";
    beat.frequency.value = 24;
    half.gain.value = 0.5;
    beat.connect(half).connect(chop.gain);
    beat.start();
    // The music has an echo, as off a mountain.
    const music = audio.createGain();
    const echo = audio.createDelay(2);
    const again = audio.createGain();
    echo.delayTime.value = 0.75;
    again.gain.value = 0.35;
    music.connect(all);
    music.connect(echo).connect(again).connect(echo);
    again.connect(all);
    bed = { all, wind, howl, purr, beat: beat.frequency, music, next: 0, step: 0, paw: 0 };
  }

  // The night theme, written for this game: eight bars of eight half-beats, in D.
  // Each number is semitones above D4, and a gap is silence.
  const _ = null;
  const theme = [
    0, _, _, _, 7, _, _, _, 3, _, 2, _, _, _, _, _,
    -4, _, _, _, 3, _, _, _, 5, _, _, _, _, _, _, _,
    7, _, _, _, 10, _, 12, _, _, _, 7, _, _, _, _, _,
    5, _, 2, _, _, _, -2, _, 0, _, _, _, _, _, _, _,
  ];
  // The bass note under each bar.
  const roots = [0, 0, -4, -2, 3, 0, -2, -5];
  const HALF_BEAT = 0.42;
  const pitch = (semitones) => 293.66 * 2 ** (semitones / 12);
  function pluck(at, hz, loud, long, type = "triangle") {
    tone(at, type, [[0, hz], [long, hz]], [[0, 0], [0.015, loud], [long, 0]], null, null, bed.music);
  }
  // `layers` counts the dawn warnings gone by, 0 to 3.
  function play(at, step, layers) {
    const bar = Math.floor(step / 8) % roots.length;
    const root = roots[bar];
    const note = theme[step % theme.length];
    if (note !== _) pluck(at, pitch(note), 0.11, 2.2);
    // First light: a low drone.
    if (layers >= 1 && step % 8 === 0) {
      for (const [up, loud] of [[-24, 0.09], [-17, 0.05]]) {
        tone(at, "sine", [[0, pitch(root + up)], [3.5, pitch(root + up)]], [[0, 0], [0.8, loud], [2.6, loud * 0.8], [3.5, 0]], null, null, bed.music);
      }
    }
    // The second warning: something that will not sit still.
    if (layers >= 2) pluck(at, pitch(root - 12 + [0, 7, 12, 7][step % 4]), 0.05, 0.4);
    // The last: a drum like a heart, and a thin high bell.
    if (layers >= 3) {
      if (step % 4 < 2) tone(at, "sine", [[0, 110], [0.18, 45]], [[0, 0], [0.01, step % 4 ? 0.14 : 0.26], [0.22, 0]], null, null, bed.music);
      if (step % 8 === 6) pluck(at, pitch(root + 24), 0.04, 1.4, "sine");
    }
  }

  window.ambience = (on, minutes, rush, near, atWindow, paw, over) => {
    if (audio?.state !== "running") return;
    if (!bed) build();
    const now = audio.currentTime;
    const to = (param, value, slow = 0.25) => param.setTargetAtTime(value, now, slow);
    to(bed.all.gain, on && now > still ? 1 : 0, now > still ? 0.08 : 0.03);
    if (!on) return;
    const indoors = atWindow ? 0.12 : 1;
    // Near silence at a creep; a howl flat out.
    to(bed.wind.loud, (0.02 + 0.5 * rush ** 1.4) * indoors);
    to(bed.wind.hz, 220 + 1500 * rush);
    to(bed.howl.loud, 1.3 * rush ** 3 * indoors, 0.4);
    to(bed.howl.hz, 420 + 520 * rush, 0.6);
    to(bed.purr.loud, 0.9 * near ** 2 * (1 - rush), 0.5);
    to(bed.beat, 21 + 8 * near, 0.5);
    to(bed.music.gain, over ? 0 : atWindow ? 0.45 : 1, over ? 1.2 : 0.4);
    if (paw && !atWindow && now - bed.paw > 0.085) {
      bed.paw = now;
      const loud = (0.16 + 0.5 * rush) * (0.8 + Math.random() * 0.4);
      hush(now, [[0, 0], [0.008, loud], [0.09, 0]], { type: "lowpass", hz: [[0, 420], [0.09, 110]] }, bed.all);
    }
    // Written a little ahead. After a pause, start from now rather than catch up.
    const layers = [390, 452, 523].filter((warning) => minutes >= warning).length;
    if (bed.next < now) bed.next = now + 0.05;
    while (!over && bed.next < now + 0.25) {
      play(bed.next, bed.step++, layers);
      bed.next += HALF_BEAT;
    }
  };

  // A hidden page stops asking, so the wind must not go on by itself.
  addEventListener("visibilitychange", () => {
    if (document.hidden) audio?.suspend();
    else audio?.resume();
  });

  window.playSound = (name) => {
    if (audio?.state === "running") sounds[name]?.(audio.currentTime + 0.005);
  };
})();
