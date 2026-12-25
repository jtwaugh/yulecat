// The page waits for this module before it starts the game, and does not start
// it if this fails, so a browser that cannot play says so instead of crashing.
function stop(title, text) {
  say(title, text, { trailer: true });
  throw new Error("no WebGPU");
}
// Waits for the player to say they want to try all the same.
const anyway = (title, text) => new Promise((go) => say(title, text, {
  trailer: true,
  button: "Load it anyway",
  then: () => {
    say("Yule Cat", "Loading Snæfellsnes…");
    const cover = document.getElementById("cover");
    cover.querySelector("p").id = "stage";
    cover.querySelector("p").before(Object.assign(document.createElement("div"), { id: "loom" }));
    cover.appendChild(Object.assign(document.createElement("progress"), { id: "loading" }));
    ui.row = -1;
    ui.loading(0);
    go();
  },
}));

const cannot = "This browser can’t run the Yule Cat";
if (!window.isSecureContext) {
  stop(cannot, "Browsers only allow the game’s graphics on a secure page. Open it over https.");
}
if (!navigator.gpu) {
  stop(cannot, "The game needs WebGPU. Try a current Chrome or Edge, Safari 26 or later, or Firefox on Windows or a Mac.");
}
// Some drivers never answer. Keep waiting, but say what for.
const slow = setTimeout(() => {
  const stage = document.getElementById("stage");
  if (stage) stage.textContent = "Still waiting for the graphics processor. If nothing happens, restart the browser.";
}, 10000);
const adapter = await navigator.gpu.requestAdapter().catch(() => null);
clearTimeout(slow);
if (!adapter) {
  stop(cannot, "This browser has WebGPU but found no graphics processor it can use. Check that hardware acceleration is turned on in its settings. On Linux, WebGPU may still be switched off.");
}
if (matchMedia("(pointer: coarse)").matches && !matchMedia("(any-pointer: fine)").matches) {
  await anyway("The Yule Cat wants a keyboard", "There are no touch controls. Play on a computer, or connect a gamepad or a keyboard first.");
} else if (adapter.info?.isFallbackAdapter) {
  await anyway("This will be very slow", "The browser is drawing without the graphics processor. Turn on hardware acceleration in its settings, then reload.");
}

// A lost graphics device would otherwise leave a frozen picture, and a shader the
// browser rejects would leave the loading page up: Bevy stops at the first error.
const request = GPUAdapter.prototype.requestDevice;
GPUAdapter.prototype.requestDevice = async function (...args) {
  const device = await request.apply(this, args);
  device.lost.then((info) => {
    if (info.reason !== "destroyed") {
      say("The graphics stopped", "The browser lost the graphics processor. Reload to carry on.",
        { button: "Reload", then: () => location.reload(), detail: info.message });
    }
  });
  // The first error is the cause; the rest follow from it.
  device.addEventListener("uncapturederror", ({ error }) => {
    if (window.yulecat.loaded) {
      say("The graphics stopped", "Something went wrong with the drawing. Reload to carry on.",
        { button: "Reload", then: () => location.reload(), detail: error.message });
    } else {
      say("The game could not start its graphics", "This browser or its graphics driver turned down part of the game. Try updating it, or use another browser.",
        { detail: error.message, trailer: true });
    }
  }, { once: true });
  return device;
};

// What Trunk calls as the game, map and all, comes down.
export default () => ({
  onProgress: ({ current, total }) => {
    const bar = document.getElementById("loading");
    if (!bar || !total) return;
    const share = Math.min(current / total, 1);
    bar.value = share;
    ui.loading(share);
    document.getElementById("stage").textContent = `Loading Snæfellsnes… ${Math.floor(share * 100)}%`;
  },
  onSuccess: () => {
    // Downloaded; the shaders still have to compile, for who knows how long.
    document.getElementById("loading")?.removeAttribute("value");
    const stage = document.getElementById("stage");
    if (stage) stage.textContent = "Laying the snow…";
    setTimeout(() => {
      if (!window.yulecat.loaded && stage?.isConnected) stage.textContent = "Still laying the snow. If nothing happens, reload the page.";
    }, 30000);
  },
  onFailure: (reason) => {
    // Bevy leaves its start-up through an exception that is not a failure.
    if (String(reason).includes("Using exceptions for control flow")) return;
    say("The game did not load", "Check your connection and reload.",
      { button: "Reload", then: () => location.reload(), detail: String(reason) });
  },
});
